//! Voice Messages (Privacy plugin): record a voice message from the chosen
//! microphone and send it as a Discord voice message (1 channel, 48 kHz,
//! 32 kbit/s Opus in Ogg; see `docs/discord-voice-message.md`).
//!
//! The plugin is opt-in and off by default. Nothing leaves the machine until
//! the person records or chooses a message and confirms Send at its preview.
//! Recordings are never kept on disk or after the send; settings hold only
//! the maximum length and capture preferences (noise suppression and the
//! echo-cancellation preference, which is left to the OS or driver).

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
/// Limits for the saved maximum duration, in seconds. Zero means no limit,
/// as Vencord's VoiceMessages plugin enforces none; the range is kept for
/// the settings page that still offers the field.
pub const MIN_MAX_DURATION_SECS: u64 = 5;
pub const MAX_MAX_DURATION_SECS: u64 = 600;
pub const DEFAULT_MAX_DURATION_SECS: u64 = 0;
/// Kept for old callers; Discord's upload limit applies instead of a hard
/// cap of Dislarp's own.
pub const MAX_OGG_BYTES: usize = 8 * 1024 * 1024;

static ENABLED: AtomicBool = AtomicBool::new(false);
static SETTINGS: Mutex<Settings> = Mutex::new(Settings::DEFAULT);

/// Settings kept in layout.json on this device, under Vencord's
/// `noiseSuppression` and `echoCancellation` names. The old snake_case keys
/// are still accepted when loading an older layout.json.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// The longest recording accepted, in seconds; 0 means no limit.
    #[serde(alias = "max_duration_secs")]
    pub max_duration_secs: u64,
    /// Noise suppression while capturing, as Vencord's `noiseSuppression`;
    /// applied locally as a deterministic gate at a fixed threshold.
    #[serde(alias = "noise_suppression")]
    pub noise_suppression: bool,
    /// Echo cancellation preference, as Vencord's `echoCancellation`. Kept
    /// in layout.json, but the capture itself has no playback reference, so
    /// it passes samples through unchanged and leaves AEC to the OS/driver.
    #[serde(alias = "echo_cancellation")]
    pub echo_cancellation: bool,
}

impl Settings {
    pub const DEFAULT: Self = Self {
        max_duration_secs: DEFAULT_MAX_DURATION_SECS,
        noise_suppression: true,
        echo_cancellation: true,
    };
}

impl Default for Settings {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Why `settings` can't be used, if it can't.
pub fn validate(settings: &Settings) -> Result<(), String> {
    if settings.max_duration_secs != 0
        && !(MIN_MAX_DURATION_SECS..=MAX_MAX_DURATION_SECS).contains(&settings.max_duration_secs)
    {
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

/// The waveform preview, ported from Vencord's VoiceMessages plugin: takes
/// channel 0, makes `clamp(floor(duration * 10), min(32, len), 256)` bins,
/// computes each bin's RMS, maps it to 0..=255 and normalizes with the
/// easing factor `1 + (255/max - 1) * min(1, 100*(max/255)^3)` so quiet
/// audio is boosted. Silence is all zeros.
pub fn waveform(samples: &[f32]) -> Vec<u8> {
    let duration = samples.len() as f32 / SAMPLE_RATE as f32;
    waveform_at(samples, duration)
}

/// [`waveform`] for decoded sound at any rate, with its duration in
/// seconds, as Vencord's Web Audio metadata parser works it out.
pub fn waveform_at(channel: &[f32], duration_secs: f32) -> Vec<u8> {
    if channel.is_empty() {
        return Vec::new();
    }
    let wanted = (duration_secs * 10.0).floor() as usize;
    let bins = wanted.clamp(32.min(channel.len()), MAX_WAVEFORM_POINTS);
    let samples_per_bin = (channel.len() / bins).max(1);
    let mut points = Vec::with_capacity(bins);
    for bin in 0..bins {
        let start = bin * samples_per_bin;
        let end = (start + samples_per_bin).min(channel.len());
        let squares: f32 = channel[start..end]
            .iter()
            .map(|sample| {
                let sample = sample.clamp(-1.0, 1.0);
                sample * sample
            })
            .sum();
        let rms = (squares / samples_per_bin as f32).sqrt();
        points.push((rms * 255.0) as u8);
    }
    let max_bin = points.iter().copied().max().unwrap_or(0);
    if max_bin == 0 {
        return points;
    }
    let max = f32::from(max_bin);
    let ratio = 1.0 + (255.0 / max - 1.0) * (100.0 * (max / 255.0).powi(3)).min(1.0);
    for point in &mut points {
        *point = ((f32::from(*point) * ratio).trunc() as u32).min(255) as u8;
    }
    points
}

/// A recording's or uploaded file's metadata before sending.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preview {
    /// Its length, in milliseconds.
    pub duration_ms: u64,
    /// Its waveform preview, one byte per point.
    pub waveform: Vec<u8>,
    /// A warning when the file isn't Ogg/Opus and iOS can't play it.
    pub warning: Option<String>,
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
    /// A warning when the file isn't Ogg/Opus and iOS can't play it.
    pub warning: Option<String>,
}

impl Prepared {
    /// The waveform as Discord's attachment expects it: base64 of the bytes.
    #[cfg(feature = "discord")]
    pub fn waveform_base64(&self) -> String {
        use base64::Engine;
        base64::engine::general_purpose::STANDARD.encode(&self.waveform)
    }
}

/// Checks and encodes `samples` (mono 48 kHz f32) as a Discord voice
/// message. The plugin must be enabled, the length at least 0.1 s, and
/// within the saved maximum when one is set (zero means none, as upstream).
pub fn prepare(samples: &[f32]) -> Result<Prepared, String> {
    if !enabled() {
        return Err("Enable the Voice Messages plugin first.".into());
    }
    let settings = settings();
    validate(&settings)?;
    if samples.len() < MIN_SAMPLES {
        return Err("Record at least 0.1 seconds of audio first.".into());
    }
    if settings.max_duration_secs > 0 {
        let max_samples = usize::try_from(settings.max_duration_secs)
            .unwrap_or(usize::MAX)
            .saturating_mul(SAMPLE_RATE as usize);
        if samples.len() > max_samples {
            return Err(format!(
                "Voice messages can be at most {} seconds.",
                settings.max_duration_secs
            ));
        }
    }
    let duration_ms =
        (samples.len() as u64 * 1000 + u64::from(SAMPLE_RATE) / 2) / u64::from(SAMPLE_RATE);
    let waveform = waveform(samples);
    #[cfg(feature = "discord")]
    {
        let ogg = crate::ogg_mux::mux_recording(samples)
            .map_err(|_| "Dislarp could not encode the voice message.".to_string())?;
        Ok(Prepared {
            ogg,
            duration_ms,
            waveform,
            warning: None,
        })
    }
    #[cfg(not(feature = "discord"))]
    {
        let _ = (duration_ms, waveform);
        Err("Voice messages are not available in this build.".into())
    }
}

/// The preview metadata of a recording before it is sent: duration and
/// waveform, without encoding it yet.
pub fn preview_samples(samples: &[f32]) -> Result<Preview, String> {
    if !enabled() {
        return Err("Enable the Voice Messages plugin first.".into());
    }
    let settings = settings();
    validate(&settings)?;
    if samples.len() < MIN_SAMPLES {
        return Err("Record at least 0.1 seconds of audio first.".into());
    }
    if settings.max_duration_secs > 0 {
        let max_samples = usize::try_from(settings.max_duration_secs)
            .unwrap_or(usize::MAX)
            .saturating_mul(SAMPLE_RATE as usize);
        if samples.len() > max_samples {
            return Err(format!(
                "Voice messages can be at most {} seconds.",
                settings.max_duration_secs
            ));
        }
    }
    let duration_ms =
        (samples.len() as u64 * 1000 + u64::from(SAMPLE_RATE) / 2) / u64::from(SAMPLE_RATE);
    Ok(Preview {
        duration_ms,
        waveform: waveform(samples),
        warning: None,
    })
}

/// The preview metadata of an audio file chosen to send as a voice message.
pub fn preview_upload(path: &std::path::Path) -> Result<Preview, String> {
    let prepared = prepare_upload(path)?;
    Ok(Preview {
        duration_ms: prepared.duration_ms,
        waveform: prepared.waveform,
        warning: prepared.warning,
    })
}

/// Reads an audio file and prepares it as a voice message: Ogg/Opus is
/// used as it is, WebM Opus is remuxed to Ogg/Opus as Vencord's
/// `webmToOgg.ts` does, other audio is kept with a warning that iOS won't
/// play it. Its waveform and length come from decoding it.
pub fn prepare_upload(path: &std::path::Path) -> Result<Prepared, String> {
    if !enabled() {
        return Err("Enable the Voice Messages plugin first.".into());
    }
    let settings = settings();
    validate(&settings)?;
    let data = std::fs::read(path).map_err(|_| "Dislarp could not read that file.".to_string())?;
    if data.is_empty() {
        return Err("That file is empty.".into());
    }
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let is_ogg = data.starts_with(b"OggS");
    let is_webm = data.starts_with(&[0x1a, 0x45, 0xdf, 0xa3]);
    let (ogg, warning) = if is_webm {
        match crate::ogg_mux::webm_to_ogg(&data) {
            Ok(ogg) => (ogg, None),
            Err(_) => {
                tracing::warn!("Failed to remux WebM to Ogg, falling back to WebM");
                (
                    data.clone(),
                    Some(unsupported_warning("audio/webm; codecs=opus")),
                )
            }
        }
    } else if is_ogg && contains(&data, b"OpusHead") {
        (data.clone(), None)
    } else {
        let mime = mime_of(&name);
        (data.clone(), Some(unsupported_warning(mime)))
    };
    let (channel, duration_ms, duration_secs) =
        decode_sound(&ogg).ok_or_else(|| "Failed to parse selected audio file.".to_string())?;
    if duration_ms == 0 || duration_ms < 100 {
        return Err("The audio file is too short for a voice message.".into());
    }
    if settings.max_duration_secs > 0 && duration_ms > settings.max_duration_secs * 1000 {
        return Err(format!(
            "Voice messages can be at most {} seconds.",
            settings.max_duration_secs
        ));
    }
    let waveform = waveform_at(&channel, duration_secs);
    Ok(Prepared {
        ogg,
        duration_ms,
        waveform,
        warning,
    })
}

/// Vencord's warning shown for a file that isn't Ogg/Opus and so won't play
/// on iOS.
fn unsupported_warning(mime: &str) -> String {
    format!(
        "Voice Messages have to be OggOpus to be playable on iOS. This file is {mime} so it will not be playable on iOS."
    )
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

fn mime_of(name: &str) -> &'static str {
    let extension = name.rsplit_once('.').map_or("", |(_, extension)| extension);
    match extension {
        "mp3" => "audio/mpeg",
        "m4a" | "aac" => "audio/mp4",
        "wav" => "audio/wav",
        "ogg" | "oga" | "opus" => "audio/ogg",
        "webm" => "audio/webm",
        "flac" => "audio/flac",
        _ => "audio/unknown",
    }
}

/// Decodes an audio file through FFmpeg and returns its first channel and
/// its duration in milliseconds and seconds, as Vencord's `decodeAudioData`
/// gives `getChannelData(0)` and `duration`.
fn decode_sound(data: &[u8]) -> Option<(Vec<f32>, u64, f32)> {
    let mut video = crate::video::Video::open_sound(std::io::Cursor::new(data.to_vec()))?;
    let mut channel: Vec<f32> = Vec::new();
    let mut rate: u32 = 0;
    let mut frames: u64 = 0;
    while let Ok(Some(_)) = video.decode_sound() {
        let sound = video.sound();
        if sound.rate == 0 || sound.channels == 0 || sound.samples.is_empty() {
            continue;
        }
        rate = sound.rate;
        let channels = sound.channels;
        let count = sound.samples.len() / channels;
        frames += count as u64;
        channel.reserve(count);
        // Channel 0 alone, as the original's getChannelData(0) takes it.
        for frame in sound.samples.chunks_exact(channels) {
            channel.push(frame[0]);
        }
    }
    if rate == 0 || frames == 0 {
        return None;
    }
    let duration_secs = frames as f32 / rate as f32;
    let duration_ms = (frames * 1000 + u64::from(rate) / 2) / u64::from(rate);
    Some((channel, duration_ms, duration_secs))
}

struct Shared {
    samples: Mutex<Vec<f32>>,
    /// 0 to 1 over the last chunk, as f32 bits.
    level: AtomicU32,
    stop: AtomicBool,
    /// Paused: reading continues but nothing is appended.
    paused: AtomicBool,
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
    /// `max_duration_secs` when it is nonzero (zero means no limit). The
    /// saved noise-suppression choice is applied as a deterministic gate;
    /// echo cancellation is recorded but not applied locally, because AEC
    /// needs a reference of what the speakers played and this capture sees
    /// only the microphone (platform or driver effects may still apply it).
    pub fn start(microphone: Option<&str>, max_duration_secs: u64) -> Self {
        let settings = settings();
        let shared = Arc::new(Shared {
            samples: Mutex::new(Vec::new()),
            level: AtomicU32::new(0),
            stop: AtomicBool::new(false),
            paused: AtomicBool::new(false),
            full: AtomicBool::new(false),
            failed: AtomicBool::new(false),
        });
        let microphone = microphone.map(str::to_owned);
        let max_samples = if max_duration_secs == 0 {
            usize::MAX
        } else {
            usize::try_from(max_duration_secs)
                .unwrap_or(usize::MAX)
                .saturating_mul(SAMPLE_RATE as usize)
        };
        let noise = settings.noise_suppression;
        let echo = settings.echo_cancellation;
        let worker = Arc::clone(&shared);
        // Opening and reading the device block, so the capture has its own
        // thread.
        let spawned = std::thread::Builder::new()
            .name("dislarp-voice-recording".into())
            .spawn(move || {
                if capture(microphone.as_deref(), max_samples, noise, echo, &worker).is_err() {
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

    /// Pauses the capture, as Vencord's WebRecorder Pause does: sound is
    /// read so the device doesn't back up, but none is kept.
    pub fn pause(&self) {
        self.shared.paused.store(true, Ordering::Relaxed);
    }

    /// Resumes a paused capture.
    pub fn resume(&self) {
        self.shared.paused.store(false, Ordering::Relaxed);
    }

    pub fn paused(&self) -> bool {
        self.shared.paused.load(Ordering::Relaxed)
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

/// Below this RMS the microphone is treated as silent when noise
/// suppression is on, so a quiet room doesn't raise the live level or the
/// recording. A fixed threshold is deterministic and needs no DSP graph.
const NOISE_GATE: f32 = 0.003;

/// Applies the capture modes to one chunk, returning the samples to keep and
/// the level shown for them.
///
/// Noise suppression zeroes the chunk below `NOISE_GATE`. Echo cancellation
/// is a no-op here: it needs the playback signal as a reference, and a
/// microphone-only capture has none, so the samples pass through untouched
/// (a platform or driver effect can still apply AEC below this crate).
fn process_chunk(
    mut chunk: [f32; CHUNK],
    noise_suppression: bool,
    echo_cancellation: bool,
) -> ([f32; CHUNK], f32) {
    let power = chunk.iter().map(|sample| sample * sample).sum::<f32>() / CHUNK as f32;
    let mut level = (power.sqrt() * 3.0).min(1.0);
    if noise_suppression && power.sqrt() < NOISE_GATE {
        chunk.fill(0.0);
        level = 0.0;
    }
    // Echo cancellation has no reference signal in this capture; see the docs.
    let _ = echo_cancellation;
    (chunk, level)
}

fn capture(
    microphone: Option<&str>,
    max_samples: usize,
    noise_suppression: bool,
    echo_cancellation: bool,
    shared: &Shared,
) -> anyhow::Result<()> {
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
        if shared.paused.load(Ordering::Relaxed) {
            shared.level.store(0.0f32.to_bits(), Ordering::Relaxed);
            continue;
        }
        let (chunk, level) = process_chunk(chunk, noise_suppression, echo_cancellation);
        shared.level.store(level.to_bits(), Ordering::Relaxed);
        let mut samples = shared
            .samples
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let room = max_samples.saturating_sub(samples.len());
        samples.extend_from_slice(&chunk[..room.min(CHUNK)]);
        if max_samples != usize::MAX && samples.len() >= max_samples {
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
        // No length limit by default, as upstream: a long recording encodes.
        assert!(prepare(&tone(121.0, 0.1)).is_ok());
        // A saved maximum, when set, is still enforced.
        set(Settings {
            max_duration_secs: 5,
            ..Settings::DEFAULT
        })
        .unwrap();
        assert_eq!(
            prepare(&tone(6.0, 0.1)).unwrap_err(),
            "Voice messages can be at most 5 seconds."
        );
    }

    #[test]
    fn preprocessing_defaults_are_on() {
        let _guard = locked();
        let settings = settings();
        assert!(settings.noise_suppression);
        assert!(settings.echo_cancellation);
        assert_eq!(settings.max_duration_secs, 0, "no length limit by default");
        assert_eq!(Settings::default(), Settings::DEFAULT);
    }

    #[test]
    fn settings_validation_and_clear_all() {
        let _guard = locked();
        assert_eq!(settings(), Settings::DEFAULT);
        assert!(
            validate(&Settings {
                max_duration_secs: 4,
                ..Settings::DEFAULT
            })
            .is_err()
        );
        assert!(
            validate(&Settings {
                max_duration_secs: 601,
                ..Settings::DEFAULT
            })
            .is_err()
        );
        // Zero means no limit and is valid.
        assert!(
            validate(&Settings {
                max_duration_secs: 0,
                ..Settings::DEFAULT
            })
            .is_ok()
        );
        let saved = Settings {
            max_duration_secs: 30,
            ..Settings::DEFAULT
        };
        set(saved).unwrap();
        assert_eq!(settings().max_duration_secs, 30);
        clear_settings();
        assert_eq!(settings(), Settings::DEFAULT);
    }

    #[test]
    fn settings_validation_accepts_zero_unlimited_and_the_5_to_600_range() {
        let _guard = locked();
        for secs in [0, MIN_MAX_DURATION_SECS, 30, MAX_MAX_DURATION_SECS] {
            assert!(
                validate(&Settings {
                    max_duration_secs: secs,
                    ..Settings::DEFAULT
                })
                .is_ok(),
                "{secs} should be valid"
            );
        }
        for secs in [
            1,
            MIN_MAX_DURATION_SECS - 1,
            MAX_MAX_DURATION_SECS + 1,
            u64::MAX,
        ] {
            assert_eq!(
                validate(&Settings {
                    max_duration_secs: secs,
                    ..Settings::DEFAULT
                })
                .unwrap_err(),
                format!(
                    "Maximum voice message length must be between {MIN_MAX_DURATION_SECS} and {MAX_MAX_DURATION_SECS} seconds."
                ),
                "{secs} should be refused"
            );
        }
        // A refused set leaves the previously saved settings in place.
        set(Settings {
            max_duration_secs: 30,
            ..Settings::DEFAULT
        })
        .unwrap();
        assert!(
            set(Settings {
                max_duration_secs: 4,
                ..Settings::DEFAULT
            })
            .is_err()
        );
        assert!(
            set(Settings {
                max_duration_secs: 601,
                ..Settings::DEFAULT
            })
            .is_err()
        );
        assert_eq!(settings().max_duration_secs, 30);
        // Both ends of the saved range are accepted and retained.
        set(Settings {
            max_duration_secs: MIN_MAX_DURATION_SECS,
            ..Settings::DEFAULT
        })
        .unwrap();
        assert_eq!(settings().max_duration_secs, MIN_MAX_DURATION_SECS);
        set(Settings {
            max_duration_secs: MAX_MAX_DURATION_SECS,
            ..Settings::DEFAULT
        })
        .unwrap();
        assert_eq!(settings().max_duration_secs, MAX_MAX_DURATION_SECS);
    }

    #[test]
    fn settings_serde_uses_vencord_names_and_accepts_old_snake_case() {
        let _guard = locked();
        let json = serde_json::to_value(Settings::DEFAULT).unwrap();
        assert_eq!(json["noiseSuppression"], true);
        assert_eq!(json["echoCancellation"], true);
        assert!(json.get("noise_suppression").is_none());
        assert!(json.get("echo_cancellation").is_none());
        let vencord: Settings = serde_json::from_str(
            r#"{"noiseSuppression":false,"echoCancellation":false,"maxDurationSecs":30}"#,
        )
        .unwrap();
        assert_eq!(
            vencord,
            Settings {
                max_duration_secs: 30,
                noise_suppression: false,
                echo_cancellation: false,
            }
        );
        let old: Settings = serde_json::from_str(
            r#"{"noise_suppression":false,"echo_cancellation":false,"max_duration_secs":30}"#,
        )
        .unwrap();
        assert_eq!(old, vencord);
        let empty: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(empty, Settings::DEFAULT);
    }

    #[test]
    fn exactly_one_tenth_of_a_second_is_the_shortest_accepted_recording() {
        let _guard = locked();
        set_enabled(true);
        let shortest = tone(0.1, 0.5);
        assert_eq!(shortest.len(), MIN_SAMPLES);
        let preview = preview_samples(&shortest).expect("0.1 s is long enough");
        assert_eq!(preview.duration_ms, 100);
        #[cfg(feature = "discord")]
        assert!(prepare(&shortest).is_ok(), "0.1 s encodes");
        let mut shorter = shortest;
        shorter.pop();
        assert_eq!(
            preview_samples(&shorter).unwrap_err(),
            "Record at least 0.1 seconds of audio first."
        );
        #[cfg(feature = "discord")]
        assert_eq!(
            prepare(&shorter).unwrap_err(),
            "Record at least 0.1 seconds of audio first."
        );
    }

    #[test]
    fn waveform_limits_amplitude_and_down_samples() {
        let _guard = locked();
        assert!(waveform(&[]).is_empty());
        // Short recordings still get Vencord's minimum of 32 bins.
        assert_eq!(waveform(&[0.0; WAVEFORM_STEP]).len(), 32);
        assert!(
            waveform(&[0.0; WAVEFORM_STEP])
                .iter()
                .all(|&point| point == 0)
        );
        let loud = waveform(&[0.9; WAVEFORM_STEP]);
        assert_eq!(loud.len(), 32);
        assert!(loud[0] > 240);
        // Quiet audio is boosted by the easing factor, but stays below loud.
        let half = waveform(&[0.1; WAVEFORM_STEP * 2]);
        assert_eq!(half.len(), 32);
        assert!(half[0] > 25 && half[0] < loud[0]);
        let long = waveform(&[0.5; WAVEFORM_STEP * 300]);
        assert_eq!(long.len(), MAX_WAVEFORM_POINTS);
    }

    #[test]
    fn capture_modes_gate_quiet_audio_and_pass_echo_through() {
        let mut quiet = [0.0f32; CHUNK];
        for (index, sample) in quiet.iter_mut().enumerate() {
            *sample =
                0.001 * (std::f32::consts::TAU * 440.0 * index as f32 / SAMPLE_RATE as f32).sin();
        }
        let mut loud = [0.0f32; CHUNK];
        for (index, sample) in loud.iter_mut().enumerate() {
            *sample =
                0.5 * (std::f32::consts::TAU * 440.0 * index as f32 / SAMPLE_RATE as f32).sin();
        }
        // With noise suppression off, quiet audio is kept and shows a level.
        let (kept, level) = process_chunk(quiet, false, false);
        assert_eq!(kept, quiet);
        assert!(level > 0.0);
        // With it on, the quiet chunk is gated to silence and the level drops.
        let (kept, level) = process_chunk(quiet, true, false);
        assert!(kept.iter().all(|&sample| sample == 0.0));
        assert_eq!(level, 0.0);
        // Loud audio survives, and echo cancellation (no reference here)
        // leaves the samples exactly as they were.
        for echo in [false, true] {
            let (kept, level) = process_chunk(loud, true, echo);
            assert_eq!(kept, loud);
            assert!(level > 0.9);
        }
    }

    #[test]
    fn preview_samples_reports_length_and_waveform_without_sending() {
        let _guard = locked();
        set_enabled(true);
        let preview = preview_samples(&tone(0.2, 0.5)).unwrap();
        assert!(preview.duration_ms >= 190 && preview.duration_ms <= 210);
        assert_eq!(preview.waveform.len(), 32);
        assert!(preview.warning.is_none());
        assert_eq!(
            preview_samples(&tone(0.02, 0.5)).unwrap_err(),
            "Record at least 0.1 seconds of audio first."
        );
    }

    #[test]
    fn uploading_an_ogg_file_reads_its_length_and_waveform() {
        let _guard = locked();
        set_enabled(true);
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../testing/fixtures/voice-tone.ogg");
        let preview = preview_upload(&fixture).expect("the Ogg fixture previews");
        assert!(preview.duration_ms > 100);
        assert!(!preview.waveform.is_empty() && preview.waveform.len() <= 256);
        assert!(preview.warning.is_none());
        let prepared = prepare_upload(&fixture).expect("the Ogg fixture prepares");
        assert!(prepared.ogg.starts_with(b"OggS"));
        assert_eq!(prepared.duration_ms, preview.duration_ms);
    }

    /// A 48 kHz 16-bit stereo WAV of two channels.
    fn stereo_wav(left: &[f32], right: &[f32]) -> Vec<u8> {
        let data_len = (left.len() * 4) as u32;
        let mut out = Vec::with_capacity(44 + data_len as usize);
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&(36 + data_len).to_le_bytes());
        out.extend_from_slice(b"WAVEfmt ");
        out.extend_from_slice(&16u32.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes()); // PCM
        out.extend_from_slice(&2u16.to_le_bytes()); // channels
        out.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
        out.extend_from_slice(&(SAMPLE_RATE * 4).to_le_bytes());
        out.extend_from_slice(&4u16.to_le_bytes());
        out.extend_from_slice(&16u16.to_le_bytes());
        out.extend_from_slice(b"data");
        out.extend_from_slice(&data_len.to_le_bytes());
        for (l, r) in left.iter().zip(right) {
            out.extend_from_slice(&((l.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
            out.extend_from_slice(&((r.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
        }
        out
    }

    #[test]
    fn an_upload_uses_the_first_channel_warns_for_non_ogg_and_drops_bare_names() {
        let _guard = locked();
        set_enabled(true);
        // Left is loud for the first half and silent for the second; right is
        // the opposite. Vencord takes getChannelData(0), so the second half
        // of the waveform is zero (a mono downmix would light up both halves).
        let half = (SAMPLE_RATE as f32 * 0.3) as usize;
        let tone: Vec<f32> = (0..half)
            .map(|i| 0.8 * (std::f32::consts::TAU * 440.0 * i as f32 / SAMPLE_RATE as f32).sin())
            .collect();
        let silent = vec![0.0f32; half];
        let mut left = tone.clone();
        left.extend_from_slice(&silent);
        let mut right = silent;
        right.extend_from_slice(&tone);
        let wav = stereo_wav(&left, &right);
        let path = std::env::temp_dir().join(format!(
            "dislarp-voice-stereo-{}-{:?}.wav",
            std::process::id(),
            std::thread::current().id()
        ));
        std::fs::write(&path, wav).unwrap();
        let preview = preview_upload(&path).expect("the WAV previews");
        let _ = std::fs::remove_file(&path);
        assert!((590..=610).contains(&preview.duration_ms));
        assert_eq!(preview.waveform.len(), 32);
        assert!(
            preview.waveform[..16].iter().any(|&point| point > 0),
            "channel 0 is audible in the first half"
        );
        assert!(
            preview.waveform[16..].iter().all(|&point| point == 0),
            "channel 0 is silent in the second half: {:?}",
            preview.waveform
        );
        assert_eq!(
            preview.warning.as_deref(),
            Some(
                "Voice Messages have to be OggOpus to be playable on iOS. This file is audio/wav so it will not be playable on iOS."
            )
        );
        assert_eq!(mime_of("voice.mp3"), "audio/mpeg");
        assert_eq!(mime_of("mp3"), "audio/unknown");
    }

    #[cfg(feature = "discord")]
    #[test]
    fn an_upload_longer_than_the_maximum_is_refused() {
        let _guard = locked();
        set_enabled(true);
        set(Settings {
            max_duration_secs: 5,
            ..Settings::DEFAULT
        })
        .unwrap();
        let ogg = crate::ogg_mux::mux_recording(&tone(6.0, 0.3)).expect("encode a six-second clip");
        let path = std::env::temp_dir().join(format!(
            "dislarp-voice-upload-{}-{:?}.ogg",
            std::process::id(),
            std::thread::current().id()
        ));
        std::fs::write(&path, ogg).unwrap();
        let error = prepare_upload(&path).unwrap_err();
        assert_eq!(error, "Voice messages can be at most 5 seconds.");
        let _ = std::fs::remove_file(path);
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
        assert_eq!(prepared.waveform.len(), 32);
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
        let recording = Recording::start(None, 1);
        let deadline = std::time::Instant::now() + Duration::from_secs(3);
        while !recording.full() && std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(recording.full(), "a one-second maximum stops the capture");
        let samples = recording.finish().unwrap();
        assert_eq!(samples.len(), SAMPLE_RATE as usize);
    }

    #[test]
    fn recording_pause_stops_keeping_samples_until_resumed() {
        let _guard = locked();
        crate::audio_io::silence_audio();
        let recording = Recording::start(None, 1);
        recording.pause();
        assert!(recording.paused());
        std::thread::sleep(Duration::from_millis(1200));
        assert!(
            !recording.full(),
            "a paused capture does not reach its maximum"
        );
        recording.resume();
        assert!(!recording.paused());
        let deadline = std::time::Instant::now() + Duration::from_secs(3);
        while !recording.full() && std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(
            recording.full(),
            "resuming lets the capture reach its maximum"
        );
        let samples = recording.finish().unwrap();
        assert_eq!(samples.len(), SAMPLE_RATE as usize);
    }

    #[test]
    fn recording_with_no_maximum_does_not_stop_itself() {
        let _guard = locked();
        crate::audio_io::silence_audio();
        let recording = Recording::start(None, 0);
        std::thread::sleep(Duration::from_millis(150));
        assert!(!recording.full());
        let samples = recording.finish().unwrap();
        assert!(samples.len() >= CHUNK);
        // Noise suppression gates the silence of the stand-in to zero.
        assert!(samples.iter().all(|&sample| sample == 0.0));
    }
}
