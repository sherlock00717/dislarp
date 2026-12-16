//! Voice Messages (Privacy plugin): record a voice message from the chosen
//! microphone and send it as a Discord voice message (1 channel, 48 kHz,
//! 32 kbit/s Opus in Ogg; see `docs/discord-voice-message.md`).
//!
//! The plugin is opt-in and off by default. Nothing leaves the machine until
//! the person records a message and presses Send. Recordings are never kept
//! on disk or after the send; settings hold only the maximum length.

use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
    thread::JoinHandle,
    time::Duration,
};

use serde::{Deserialize, Serialize};

use crate::audio_io::Input;

/// Sample rate Discord voice messages use: 48 kHz mono.
pub const SAMPLE_RATE: u32 = 48_000;
/// One waveform point per 100 ms at most; Discord keeps at most 256 points.
pub const WAVEFORM_STEP: usize = SAMPLE_RATE as usize / 10;
pub const MAX_WAVEFORM_POINTS: usize = 256;
/// The shortest recording accepted, in samples (100 ms).
pub const MIN_SAMPLES: usize = WAVEFORM_STEP;
/// Limits for the saved maximum duration, in seconds.
pub const MIN_MAX_DURATION_SECS: u64 = 5;
pub const MAX_MAX_DURATION_SECS: u64 = 600;
pub const DEFAULT_MAX_DURATION_SECS: u64 = 120;
/// A hard cap on the Ogg upload, below Discord's 20 MiB default.
pub const MAX_OGG_BYTES: usize = 8 * 1024 * 1024;

static ENABLED: AtomicBool = AtomicBool::new(false);
static SETTINGS: Mutex<Settings> = Mutex::new(Settings::DEFAULT);

/// Settings kept in layout.json on this device.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The longest recording accepted, in seconds.
    pub max_duration_secs: u64,
}

impl Settings {
    pub const DEFAULT: Self = Self {
        max_duration_secs: DEFAULT_MAX_DURATION_SECS,
    };
}

impl Default for Settings {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Why `settings` can't be used, if it can't.
pub fn validate(settings: &Settings) -> Result<(), String> {
    if !(MIN_MAX_DURATION_SECS..=MAX_MAX_DURATION_SECS).contains(&settings.max_duration_secs) {
        return Err(format!(
            "Maximum voice message length must be between {MIN_MAX_DURATION_SECS} and {MAX_MAX_DURATION_SECS} seconds."
        ));
    }
    Ok(())
}

pub fn set_enabled(on: bool) {
    ENABLED.store(on, Ordering::Relaxed);
}

pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

pub fn settings() -> Settings {
    *SETTINGS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Keeps `settings` if they are valid; returns why not otherwise.
pub fn set(settings: Settings) -> Result<(), String> {
    validate(&settings)?;
    *SETTINGS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = settings;
    Ok(())
}

/// Resets the saved settings to defaults (the clear-all control).
pub fn clear_settings() {
    *SETTINGS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = Settings::DEFAULT;
}

/// The waveform preview: one byte per 100 ms of `samples`, mapped from the
/// bucket's RMS amplitude to 0..=255, then averaged down to at most
/// [`MAX_WAVEFORM_POINTS`] points. Silence is all zeros.
pub fn waveform(samples: &[f32]) -> Vec<u8> {
    let mut points = Vec::with_capacity(
        samples
            .len()
            .div_ceil(WAVEFORM_STEP)
            .min(MAX_WAVEFORM_POINTS),
    );
    for bucket in samples.chunks(WAVEFORM_STEP) {
        let power = bucket
            .iter()
            .map(|sample| sample.clamp(-1.0, 1.0))
            .map(|sample| sample * sample)
            .sum::<f32>()
            / bucket.len().max(1) as f32;
        let level = (power.sqrt() * 3.0).min(1.0);
        points.push((level * 255.0).round() as u8);
    }
    while points.len() > MAX_WAVEFORM_POINTS {
        let mut next = Vec::with_capacity(points.len().div_ceil(2));
        for pair in points.chunks(2) {
            let sum: u16 = pair.iter().map(|&point| u16::from(point)).sum();
            next.push((sum / pair.len() as u16) as u8);
        }
        points = next;
    }
    points
}

/// A recording ready to upload as a voice message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prepared {
    /// The Ogg/Opus file.
    pub ogg: Vec<u8>,
    /// The recording's length, in milliseconds.
    pub duration_ms: u64,
    /// The waveform preview, one byte per point.
    pub waveform: Vec<u8>,
}

impl Prepared {
    /// The waveform as Discord's attachment expects it: base64 of the bytes.
    #[cfg(feature = "discord")]
    pub fn waveform_base64(&self) -> String {
        use base64::Engine;
        base64::engine::general_purpose::STANDARD.encode(&self.waveform)
    }
}

/// Checks and encodes `samples` (mono 48 kHz f32) as a Discord voice message.
/// The plugin must be enabled, the length within the saved maximum and the
/// encoded size within [`MAX_OGG_BYTES`].
pub fn prepare(samples: &[f32]) -> Result<Prepared, String> {
    if !enabled() {
        return Err("Enable the Voice Messages plugin first.".into());
    }
    let settings = settings();
    validate(&settings)?;
    if samples.len() < MIN_SAMPLES {
        return Err("Record at least 0.1 seconds of audio first.".into());
    }
    let max_samples = usize::try_from(settings.max_duration_secs)
        .unwrap_or(usize::MAX)
        .saturating_mul(SAMPLE_RATE as usize);
    if samples.len() > max_samples {
        return Err(format!(
            "Voice messages can be at most {} seconds.",
            settings.max_duration_secs
        ));
    }
    let duration_ms =
        (samples.len() as u64 * 1000 + u64::from(SAMPLE_RATE) / 2) / u64::from(SAMPLE_RATE);
    let waveform = waveform(samples);
    #[cfg(feature = "discord")]
    {
        let ogg = crate::ogg_mux::mux_recording(samples)
            .map_err(|_| "Dislarp could not encode the voice message.".to_string())?;
        if ogg.len() > MAX_OGG_BYTES {
            return Err("The voice message is too large to send.".into());
        }
        Ok(Prepared {
            ogg,
            duration_ms,
            waveform,
        })
    }
    #[cfg(not(feature = "discord"))]
    {
        let _ = (duration_ms, waveform);
        Err("Voice messages are not available in this build.".into())
    }
}

struct Shared {
    samples: Mutex<Vec<f32>>,
    /// 0 to 1 over the last chunk, as f32 bits.
    level: AtomicU32,
    stop: AtomicBool,
    full: AtomicBool,
    failed: AtomicBool,
}

/// A microphone capture in progress. Dropping it stops the capture without
/// keeping anything; [`Self::finish`] stops it and returns the samples.
pub struct Recording {
    shared: Arc<Shared>,
    handle: Option<JoinHandle<()>>,
}

impl Recording {
    /// Starts capturing `microphone` (a device id from [`crate::voice::State`],
    /// or the system default for `None`) at 48 kHz mono, stopping at
    /// `max_duration_secs`.
    pub fn start(microphone: Option<&str>, max_duration_secs: u64) -> Self {
        let shared = Arc::new(Shared {
            samples: Mutex::new(Vec::new()),
            level: AtomicU32::new(0),
            stop: AtomicBool::new(false),
            full: AtomicBool::new(false),
            failed: AtomicBool::new(false),
        });
        let microphone = microphone.map(str::to_owned);
        let max_samples = usize::try_from(max_duration_secs)
            .unwrap_or(usize::MAX)
            .saturating_mul(SAMPLE_RATE as usize);
        let worker = Arc::clone(&shared);
        // Opening and reading the device block, so the capture has its own
        // thread.
        let spawned = std::thread::Builder::new()
            .name("dislarp-voice-recording".into())
            .spawn(move || {
                if capture(microphone.as_deref(), max_samples, &worker).is_err() {
                    tracing::warn!("could not record from the microphone");
                    worker.failed.store(true, Ordering::Relaxed);
                }
            });
        if spawned.is_err() {
            shared.failed.store(true, Ordering::Relaxed);
        }
        Self {
            shared,
            handle: spawned.ok(),
        }
    }

    /// The current input level, 0 to 1.
    pub fn level(&self) -> f32 {
        f32::from_bits(self.shared.level.load(Ordering::Relaxed))
    }

    /// The microphone could not be opened or stopped delivering sound.
    pub fn failed(&self) -> bool {
        self.shared.failed.load(Ordering::Relaxed)
    }

    /// The recording reached its maximum length.
    pub fn full(&self) -> bool {
        self.shared.full.load(Ordering::Relaxed)
    }

    /// Stops capturing and returns the mono 48 kHz samples, or why not.
    pub fn finish(mut self) -> Result<Vec<f32>, String> {
        self.shared.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
        if self.shared.failed.load(Ordering::Relaxed) {
            return Err("Dislarp could not record from the microphone.".into());
        }
        let mut samples = self
            .shared
            .samples
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        Ok(std::mem::take(&mut *samples))
    }
}

impl Drop for Recording {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

/// 20 ms reads at 48 kHz.
const CHUNK: usize = SAMPLE_RATE as usize / 50;

fn capture(microphone: Option<&str>, max_samples: usize, shared: &Shared) -> anyhow::Result<()> {
    use anyhow::Context;
    let mut input = Input::<f32>::open(
        microphone,
        "Voice message",
        SAMPLE_RATE,
        1,
        Duration::from_millis(20),
    )
    .context("could not open the microphone")?;
    let mut chunk = [0f32; CHUNK];
    while !shared.stop.load(Ordering::Relaxed) {
        input.read(&mut chunk).context("the microphone stopped")?;
        let power = chunk.iter().map(|sample| sample * sample).sum::<f32>() / CHUNK as f32;
        let level = (power.sqrt() * 3.0).min(1.0);
        shared.level.store(level.to_bits(), Ordering::Relaxed);
        let mut samples = shared
            .samples
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let room = max_samples.saturating_sub(samples.len());
        samples.extend_from_slice(&chunk[..room.min(CHUNK)]);
        if samples.len() >= max_samples {
            shared.full.store(true, Ordering::Relaxed);
            break;
        }
    }
    Ok(())
}

/// Serializes tests that change the shared enabled/settings state.
#[cfg(test)]
pub(crate) static TEST_LOCK: Mutex<()> = Mutex::new(());

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(feature = "discord")]
    use base64::Engine;

    struct Reset {
        _guard: std::sync::MutexGuard<'static, ()>,
    }

    impl Drop for Reset {
        fn drop(&mut self) {
            set_enabled(false);
            clear_settings();
        }
    }

    fn locked() -> Reset {
        let guard = TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        set_enabled(false);
        clear_settings();
        Reset { _guard: guard }
    }

    fn tone(seconds: f32, amplitude: f32) -> Vec<f32> {
        let count = (SAMPLE_RATE as f32 * seconds) as usize;
        (0..count)
            .map(|i| {
                amplitude * (std::f32::consts::TAU * 440.0 * i as f32 / SAMPLE_RATE as f32).sin()
            })
            .collect()
    }

    #[test]
    fn disabled_refuses_and_leaves_nothing_encoded() {
        let _guard = locked();
        assert!(!enabled());
        let error = prepare(&tone(0.2, 0.5)).unwrap_err();
        assert_eq!(error, "Enable the Voice Messages plugin first.");
    }

    #[test]
    fn short_and_long_recordings_are_refused() {
        let _guard = locked();
        set_enabled(true);
        let short = tone(0.05, 0.5);
        assert!(short.len() < MIN_SAMPLES);
        assert_eq!(
            prepare(&short).unwrap_err(),
            "Record at least 0.1 seconds of audio first."
        );
        let long = tone(121.0, 0.1);
        assert_eq!(
            prepare(&long).unwrap_err(),
            "Voice messages can be at most 120 seconds."
        );
    }

    #[test]
    fn settings_validation_and_clear_all() {
        let _guard = locked();
        assert_eq!(settings(), Settings::DEFAULT);
        assert!(
            validate(&Settings {
                max_duration_secs: 4
            })
            .is_err()
        );
        assert!(
            validate(&Settings {
                max_duration_secs: 601
            })
            .is_err()
        );
        assert!(
            set(Settings {
                max_duration_secs: 0
            })
            .is_err()
        );
        assert_eq!(settings(), Settings::DEFAULT);
        set(Settings {
            max_duration_secs: 30,
        })
        .unwrap();
        assert_eq!(settings().max_duration_secs, 30);
        clear_settings();
        assert_eq!(settings(), Settings::DEFAULT);
    }

    #[test]
    fn waveform_limits_amplitude_and_down_samples() {
        let _guard = locked();
        assert!(waveform(&[]).is_empty());
        assert!(
            waveform(&[0.0; WAVEFORM_STEP])
                .iter()
                .all(|&point| point == 0)
        );
        let loud = waveform(&[0.9; WAVEFORM_STEP]);
        assert_eq!(loud.len(), 1);
        assert!(loud[0] > 250);
        let half = waveform(&[0.1; WAVEFORM_STEP * 2]);
        assert_eq!(half.len(), 2);
        assert!(half[0] > 0 && half[0] < loud[0]);
        let long = waveform(&[0.5; WAVEFORM_STEP * 300]);
        assert!(!long.is_empty() && long.len() <= MAX_WAVEFORM_POINTS);
        assert!(long.len() >= MAX_WAVEFORM_POINTS / 2);
    }

    #[cfg(feature = "discord")]
    #[test]
    fn prepare_encodes_ogg_and_base64_waveform() {
        let _guard = locked();
        set_enabled(true);
        let samples = tone(0.2, 0.5);
        let prepared = prepare(&samples).unwrap();
        assert!(prepared.ogg.starts_with(b"OggS"));
        assert!(prepared.ogg.len() > 100);
        assert!(prepared.duration_ms >= 190 && prepared.duration_ms <= 210);
        assert_eq!(prepared.waveform.len(), 2);
        assert!(prepared.waveform.iter().any(|&point| point > 0));
        let decoded = base64::engine::general_purpose::STANDARD
            .decode(prepared.waveform_base64())
            .unwrap();
        assert_eq!(decoded, prepared.waveform);
    }

    /// The encoded Ogg/Opus file opens in independent readers (opusinfo and
    /// ffprobe), not only in this crate's own muxer. Skipped only when neither
    /// tool is installed on the running machine.
    #[cfg(feature = "discord")]
    #[test]
    fn prepared_ogg_is_readable_by_an_independent_reader() {
        use std::process::Command;
        let _guard = locked();
        set_enabled(true);
        let prepared = prepare(&tone(0.3, 0.5)).unwrap();
        let path = std::env::temp_dir().join(format!(
            "dislarp-voice-reader-{}-{:?}.ogg",
            std::process::id(),
            std::thread::current().id()
        ));
        std::fs::write(&path, &prepared.ogg).unwrap();
        let mut checked = false;
        if let Ok(output) = Command::new("opusinfo").arg(&path).output() {
            checked = true;
            assert!(
                output.status.success(),
                "opusinfo failed: {}",
                String::from_utf8_lossy(&output.stderr)
            );
            let text = format!(
                "{}{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
            assert!(text.contains("Channels: 1"), "opusinfo: {text}");
            assert!(text.contains("48000"), "opusinfo: {text}");
        }
        if let Ok(output) = Command::new("ffprobe")
            .args([
                "-v",
                "error",
                "-select_streams",
                "a:0",
                "-show_entries",
                "stream=codec_name,channels,sample_rate",
                "-of",
                "default=noprint_wrappers=1",
            ])
            .arg(&path)
            .output()
        {
            checked = true;
            assert!(
                output.status.success(),
                "ffprobe failed: {}",
                String::from_utf8_lossy(&output.stderr)
            );
            let text = String::from_utf8_lossy(&output.stdout);
            assert!(text.contains("codec_name=opus"), "ffprobe: {text}");
            assert!(text.contains("channels=1"), "ffprobe: {text}");
            assert!(text.contains("sample_rate=48000"), "ffprobe: {text}");
        }
        let _ = std::fs::remove_file(&path);
        if !checked {
            eprintln!("neither opusinfo nor ffprobe is installed; reader test skipped");
        }
    }

    #[test]
    fn recording_captures_and_finishes() {
        let _guard = locked();
        crate::audio_io::silence_audio();
        let recording = Recording::start(None, 10);
        std::thread::sleep(Duration::from_millis(150));
        assert!(!recording.failed());
        assert!(!recording.full());
        let samples = recording.finish().unwrap();
        assert!(samples.len() >= CHUNK);
        // The silent stand-in gives silence.
        assert!(samples.iter().all(|&sample| sample == 0.0));
    }

    #[test]
    fn recording_stops_at_its_maximum() {
        let _guard = locked();
        crate::audio_io::silence_audio();
        let recording = Recording::start(None, 0);
        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        while !recording.full() && std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        let samples = recording.finish().unwrap();
        assert!(samples.is_empty());
    }
}
