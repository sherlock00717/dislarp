//! Video files, through native/video.c: MP4, MOV and WebM, with H264, VP8,
//! VP9, AV1 or HEVC (where `hevcdec` is available) pictures and AAC, Opus,
//! MP3, Vorbis or FLAC sound. Tenor and
//! Giphy GIFs reach Discord as MP4s, which Dislarp decodes into an animation as
//! it does a GIF's frames; [`crate::video_player`] plays the rest.

use std::{
    ffi::{c_int, c_uchar, c_uint, c_void},
    io::{Read, Seek, SeekFrom},
};

use anyhow::{Result, bail};

pub use crate::chat::fit;
use crate::chat::{Animation, AnimationReader, Picture, Pixels};

#[repr(C)]
struct Raw {
    _private: [u8; 0],
}

#[repr(C)]
#[derive(Default)]
struct Info {
    width: c_int,
    height: c_int,
    duration_ms: i64,
    sample_rate: c_int,
    channels: c_int,
}

type ReadFn = unsafe extern "C" fn(*mut c_void, *mut u8, c_int) -> c_int;
type SeekFn = unsafe extern "C" fn(*mut c_void, i64, c_int) -> i64;

unsafe extern "C" {
    fn dislarp_video_open(
        source: *mut c_void,
        read: ReadFn,
        seek: SeekFn,
        threads: c_uint,
        sound: c_int,
        info: *mut Info,
    ) -> *mut Raw;
    fn dislarp_video_next(video: *mut Raw, time_ms: *mut i64, pictures: c_int) -> c_int;
    fn dislarp_video_picture(
        video: *mut Raw,
        rgba: *mut c_uchar,
        width: c_int,
        height: c_int,
    ) -> c_int;
    fn dislarp_video_sound(
        video: *const Raw,
        frames: *mut c_int,
        rate: *mut c_int,
        channels: *mut c_int,
    ) -> *const f32;
    fn dislarp_video_seek(video: *mut Raw, time_ms: i64) -> c_int;
    fn dislarp_video_free(video: *mut Raw);
}

/// FFmpeg's `AVSEEK_SIZE`: asks for the file's size rather than moving.
const SEEK_SIZE: c_int = 0x10000;

/// video.c's `SOUND_ONLY`: a file's sound, without pictures.
const SOUND_ONLY: c_int = 2;

/// How much of a video becomes an animation; the rest is left out.
const ANIMATION_MS: u64 = 60_000;
/// The most pictures such an animation keeps: a minute at 60 a second.
const ANIMATION_FRAMES: usize = 3600;

/// While preparing a window background, only this much of the video is
/// decoded for exact frame timing: at most a second and 24 pictures. The
/// remaining frame delays are estimated from the file's duration, so a long
/// or large compressed video never ties up preparation decoding all of it.
pub const BACKGROUND_SCAN_MS: u64 = 1_000;
/// The most pictures a background preparation decodes.
pub const BACKGROUND_SCAN_FRAMES: usize = 24;

/// How an animation decode bounds its scan and the delays it keeps.
#[derive(Clone, Copy)]
struct Bounds {
    scan_ms: u64,
    scan_frames: usize,
    max_ms: u64,
    max_frames: usize,
}

/// A message's video animation: scans the whole minute it keeps, as before.
const ANIMATION_BOUNDS: Bounds = Bounds {
    scan_ms: ANIMATION_MS,
    scan_frames: ANIMATION_FRAMES,
    max_ms: ANIMATION_MS,
    max_frames: ANIMATION_FRAMES,
};

/// A background video: decodes a short prefix, then estimates the rest.
const BACKGROUND_BOUNDS: Bounds = Bounds {
    scan_ms: BACKGROUND_SCAN_MS,
    scan_frames: BACKGROUND_SCAN_FRAMES,
    max_ms: ANIMATION_MS,
    max_frames: ANIMATION_FRAMES,
};

/// The most bytes a single frame may take when decoded as an animation.
const MAX_FRAME_BYTES: usize = 64 * 1024 * 1024;

fn frame_bytes(width: u32, height: u32) -> Option<usize> {
    let bytes = usize::try_from(width)
        .ok()?
        .checked_mul(usize::try_from(height).ok()?)?
        .checked_mul(4)?;
    (bytes > 0 && bytes <= MAX_FRAME_BYTES).then_some(bytes)
}

/// Whether the bytes start as a video file does: an MP4 or MOV's `ftyp`
/// box, or WebM's EBML header.
pub fn is_video(data: &[u8]) -> bool {
    data.get(4..8) == Some(b"ftyp") || data.starts_with(&[0x1a, 0x45, 0xdf, 0xa3])
}

/// Where a video file is read from: memory, or a file still downloading.
pub trait Source: Read + Seek + Send {
    /// The file's whole size, once it's known.
    fn size(&mut self) -> Option<u64>;
}

impl<T: AsRef<[u8]> + Send> Source for std::io::Cursor<T> {
    fn size(&mut self) -> Option<u64> {
        Some(self.get_ref().as_ref().len() as u64)
    }
}

impl Source for AnimationReader {
    fn size(&mut self) -> Option<u64> {
        match self {
            Self::Memory(reader) => reader.size(),
            Self::Disk(reader) => reader.get_ref().metadata().ok().map(|kept| kept.len()),
            Self::Kept(reader) => reader.get_ref().length(),
        }
    }
}

unsafe extern "C" fn read_source(source: *mut c_void, buffer: *mut u8, size: c_int) -> c_int {
    // SAFETY: the source is the Video's, alive while FFmpeg reads; the
    // buffer holds `size` bytes.
    let (source, buffer) = unsafe {
        (
            &mut *source.cast::<Box<dyn Source + '_>>(),
            std::slice::from_raw_parts_mut(buffer, size.max(0) as usize),
        )
    };
    match source.read(buffer) {
        Ok(read) => read as c_int,
        Err(error) => {
            tracing::debug!(%error, "stopped reading a video");
            -1
        }
    }
}

unsafe extern "C" fn seek_source(source: *mut c_void, offset: i64, whence: c_int) -> i64 {
    // SAFETY: as in read_source.
    let source = unsafe { &mut *source.cast::<Box<dyn Source + '_>>() };
    let to = match whence {
        SEEK_SIZE => return source.size().map_or(-1, |size| size as i64),
        0 => SeekFrom::Start(offset.max(0) as u64),
        1 => SeekFrom::Current(offset),
        2 => match source.size() {
            Some(size) => SeekFrom::Start((size as i64 + offset).max(0) as u64),
            None => return -1,
        },
        _ => return -1,
    };
    source.seek(to).map_or(-1, |at| at as i64)
}

/// Decoded sound: interleaved samples, one a channel.
pub struct Sound<'a> {
    pub rate: u32,
    pub channels: usize,
    pub samples: &'a [f32],
}

/// What [`Video::decode`] decoded.
#[derive(Debug, PartialEq, Eq)]
pub enum Next {
    /// A picture, which [`Video::picture`] writes out, showing at this time
    /// in milliseconds, when the file says.
    Picture(Option<u64>),
    /// Sound, which [`Video::sound`] gives, starting at this time.
    Sound(Option<u64>),
    End,
}

/// A video file being decoded.
pub struct Video<'a> {
    raw: *mut Raw,
    /// Boxed twice so FFmpeg holds a thin pointer that stays put.
    _source: Box<Box<dyn Source + 'a>>,
    pub width: u32,
    pub height: u32,
    /// How long it plays, when the file says.
    pub duration_ms: Option<u64>,
    /// Its sound's sample rate and channels, when it has sound and Dislarp was
    /// asked for it.
    pub sound: Option<(u32, usize)>,
}

// SAFETY: the decoders keep no thread-local state; one thread uses a video at
// a time, and its source is Send.
unsafe impl Send for Video<'_> {}

impl<'a> Video<'a> {
    /// Opens the file's first video, when it has one Dislarp can decode, and
    /// with `sound`, its sound.
    pub fn open(source: impl Source + 'a, sound: bool) -> Option<Self> {
        let threads = std::thread::available_parallelism().map_or(1, |cores| cores.get().min(4));
        Self::open_with(source, sound, threads)
    }

    /// Opens only the sound of a file, which needn't have pictures, such as
    /// an MP3 or an Ogg file; [`Self::decode_sound`] decodes it.
    pub fn open_sound(source: impl Source + 'a) -> Option<Self> {
        Self::open_as(source, SOUND_ONLY, 1)
    }

    /// As [`Self::open`], decoding on up to `threads` threads.
    fn open_with(source: impl Source + 'a, sound: bool, threads: usize) -> Option<Self> {
        Self::open_as(source, c_int::from(sound), threads)
    }

    /// Opens what `sound` asks for, as video.c's `dislarp_video_open` takes it.
    fn open_as(source: impl Source + 'a, sound: c_int, threads: usize) -> Option<Self> {
        let mut source: Box<Box<dyn Source + 'a>> = Box::new(Box::new(source));
        let mut info = Info::default();
        // SAFETY: the source stays boxed in the video for as long as FFmpeg reads it.
        let raw = unsafe {
            dislarp_video_open(
                (&mut *source as *mut Box<dyn Source + 'a>).cast(),
                read_source,
                seek_source,
                threads as c_uint,
                sound,
                &mut info,
            )
        };
        if raw.is_null() {
            return None;
        }
        Some(Self {
            raw,
            _source: source,
            width: u32::try_from(info.width).unwrap_or(0),
            height: u32::try_from(info.height).unwrap_or(0),
            duration_ms: u64::try_from(info.duration_ms).ok(),
            sound: (info.sample_rate > 0 && info.channels > 0)
                .then_some((info.sample_rate as u32, info.channels as usize)),
        })
    }

    /// Decodes up to the next picture or sound, in the order the file has them.
    pub fn decode(&mut self) -> Result<Next> {
        self.next(true)?
            .ok_or_else(|| anyhow::anyhow!("the video is still reading its sound"))
    }

    /// Decodes up to the next sound, reading past pictures and keeping them
    /// for [`Self::decode`]: in a file, sound can trail the pictures it plays
    /// with by a second. None at the end of the sound, or when no more
    /// pictures can be kept.
    pub fn decode_sound(&mut self) -> Result<Option<Option<u64>>> {
        Ok(self.next(false)?.map(|next| match next {
            Next::Sound(time) => time,
            _ => unreachable!("only sound comes"),
        }))
    }

    fn next(&mut self, pictures: bool) -> Result<Option<Next>> {
        let mut time_ms = -1;
        // SAFETY: raw is a live video.
        let got = unsafe { dislarp_video_next(self.raw, &mut time_ms, c_int::from(pictures)) };
        let time = u64::try_from(time_ms).ok();
        match got {
            1 => Ok(Some(Next::Picture(time))),
            2 => Ok(Some(Next::Sound(time))),
            0 => Ok(Some(Next::End)),
            3 => Ok(None),
            -2 => bail!("the video's pictures are in a format Dislarp doesn't show"),
            _ => bail!("could not decode the video ({got})"),
        }
    }

    /// Writes the picture [`Self::decode`] gave last into `rgba` at `width` by
    /// `height`.
    pub fn picture(&mut self, rgba: &mut [u8], width: u32, height: u32) -> Result<()> {
        if rgba.len() < width as usize * height as usize * 4 || width == 0 || height == 0 {
            bail!(
                "a {width}×{height} picture doesn't fit {} bytes",
                rgba.len()
            );
        }
        // SAFETY: rgba holds `height` rows of `width * 4` bytes.
        let done = unsafe {
            dislarp_video_picture(self.raw, rgba.as_mut_ptr(), width as c_int, height as c_int)
        };
        if done < 0 {
            bail!("could not convert the video's picture");
        }
        Ok(())
    }

    /// The sound [`Self::decode`] gave last. Its rate and channels can
    /// differ from what the file said when it opened.
    pub fn sound(&self) -> Sound<'_> {
        let (mut frames, mut rate, mut channels) = (0, 0, 0);
        // SAFETY: the samples stay in the video until the next call on it,
        // which borrowing self forbids meanwhile, and hold `frames` of
        // `channels` each.
        unsafe {
            let samples = dislarp_video_sound(self.raw, &mut frames, &mut rate, &mut channels);
            if samples.is_null() || frames <= 0 || rate <= 0 || channels <= 0 {
                return Sound {
                    rate: 0,
                    channels: 0,
                    samples: &[],
                };
            }
            Sound {
                rate: rate as u32,
                channels: channels as usize,
                samples: std::slice::from_raw_parts(samples, frames as usize * channels as usize),
            }
        }
    }

    /// Moves to the last keyframe at or before `time_ms`; what comes before
    /// that time is for the caller to skip.
    pub fn seek(&mut self, time_ms: u64) -> Result<()> {
        // SAFETY: raw is a live video.
        if unsafe { dislarp_video_seek(self.raw, time_ms as i64) } < 0 {
            bail!("could not move to {time_ms} ms in the video");
        }
        Ok(())
    }
}

impl Drop for Video<'_> {
    fn drop(&mut self) {
        // SAFETY: raw came from dislarp_video_open and is freed once, before its source.
        unsafe { dislarp_video_free(self.raw) };
    }
}

/// A video as an animation that fits `width` by `height`, as a GIF is:
/// silent, looping, at most a minute of it. Each picture shows until the
/// next one's time, and the last until the video's end, as a GIF's often
/// lingers; any without a time, and a last the file gives no end, as long as
/// the one before. A video that fails partway shows what came before.
pub fn decode_animation(data: &[u8], width: u32, height: u32) -> Option<Picture> {
    decode_kept_animation(data, width, height, None)
}

/// [`decode_animation`], reading the frames from `kept` when it's `data`'s
/// file, rather than from a copy of `data`.
pub(crate) fn decode_kept_animation(
    data: &[u8],
    width: u32,
    height: u32,
    kept: Option<&std::path::Path>,
) -> Option<Picture> {
    decode_with(data, width, height, kept, ANIMATION_BOUNDS)
}

/// Prepares the background video in `file` for a `width` by `height`
/// window: the same picture as [`decode_animation`] for short clips, but its
/// preparation work is bounded. Only a short prefix ([`BACKGROUND_SCAN_MS`]
/// and [`BACKGROUND_SCAN_FRAMES`]) is decoded for exact timing; the rest of
/// the delays are estimated from the file's duration, so a long or large
/// compressed video cannot hang or exhaust memory while being prepared.
/// Missing, empty, invalid and zero-sized inputs return `None`.
pub fn decode_background_at(file: &std::path::Path, width: u32, height: u32) -> Option<Picture> {
    if width == 0 || height == 0 {
        return None;
    }
    let opened = std::fs::File::open(file).ok()?;
    if opened.metadata().ok()?.len() == 0 {
        return None;
    }
    // SAFETY: Dislarp's own background files, which nothing changes while read.
    let data = unsafe { memmap2::Mmap::map(&opened) }.ok()?;
    decode_with(&data, width, height, Some(file), BACKGROUND_BOUNDS)
}

fn decode_with(
    data: &[u8],
    width: u32,
    height: u32,
    kept: Option<&std::path::Path>,
    bounds: Bounds,
) -> Option<Picture> {
    if width == 0 || height == 0 {
        return None;
    }
    let mut video = Video::open(std::io::Cursor::new(data), false)?;
    if video.width == 0 || video.height == 0 {
        return None;
    }
    let (width, height) = fit(video.width, video.height, width, height);
    if width == 0 || height == 0 {
        return None;
    }
    let first_len = frame_bytes(width, height)?;
    let mut first = None;
    let mut delays: Vec<u32> = Vec::new();
    let (mut start, mut delay) = (None::<u64>, 100);
    let mut first_time = None;
    let mut decoded = 0usize;
    let mut ended = false;
    let mut truncated = false;
    loop {
        let time = match video.decode() {
            Ok(Next::Picture(time)) => time,
            Ok(Next::Sound(_)) => continue,
            Ok(Next::End) => {
                ended = true;
                break;
            }
            Err(error) => {
                tracing::debug!(%error, "could not decode a video's picture");
                break;
            }
        };
        decoded += 1;
        if first.is_none() {
            let mut rgba = vec![0; first_len];
            if video.picture(&mut rgba, width, height).is_err() {
                return None;
            }
            first = Some(rgba);
        }
        let shows = match start {
            None => time.unwrap_or(0),
            Some(before) => {
                let time = time.unwrap_or_else(|| before.saturating_add(u64::from(delay)));
                if time > before {
                    delay = (time - before).min(10_000) as u32;
                }
                delays.push(delay);
                time.max(before)
            }
        };
        first_time.get_or_insert(shows);
        start = Some(shows);
        // Pictures whose times don't move on would otherwise run to the end
        // of the file.
        let elapsed = shows.saturating_sub(first_time.unwrap_or(shows));
        let bounded_scan = bounds.scan_frames < bounds.max_frames || bounds.scan_ms < bounds.max_ms;
        let over_limit = shows >= bounds.max_ms || delays.len() >= bounds.max_frames;
        let scan_done =
            bounded_scan && (decoded >= bounds.scan_frames || elapsed >= bounds.scan_ms);
        if over_limit {
            break;
        }
        if scan_done {
            truncated = true;
            break;
        }
    }
    let last = start?;
    let mut final_delay = match video.duration_ms {
        Some(end) if ended && end > last => (end - last).min(10_000) as u32,
        _ => delay,
    };
    if truncated
        && let Some(end) = video.duration_ms
        && end > last
    {
        // Estimate the rest of the clip's frame cadence from the scanned
        // prefix so playback timing stays right without decoding it all.
        let step = if delays.is_empty() {
            delay.max(1)
        } else {
            let total: u64 = delays.iter().map(|&delay| u64::from(delay)).sum();
            (total / delays.len() as u64).max(1) as u32
        };
        let remaining = (end - last) / u64::from(step);
        let room = bounds
            .max_frames
            .saturating_sub(delays.len().saturating_add(1));
        let count = usize::try_from(remaining).unwrap_or(room).min(room);
        delays.extend(std::iter::repeat(step).take(count));
        final_delay = step;
    }
    if delays.len() >= bounds.max_frames {
        delays.truncate(bounds.max_frames.saturating_sub(1));
    }
    delays.push(final_delay);
    let rgba = first?;
    let animation = (delays.len() > 1).then(|| Animation::video(data, kept, delays));
    Some(Picture {
        width,
        height,
        rgba: Pixels::new(width, height, rgba),
        animation,
    })
}

/// A video animation's pictures from the first, at `width` by `height`, each
/// decoded as it's taken. One thread decodes them: they're small, and come
/// one at a time.
pub(crate) fn frames(
    file: AnimationReader,
    width: u32,
    height: u32,
) -> Box<dyn Iterator<Item = Vec<u8>>> {
    let Some(len) = frame_bytes(width, height) else {
        return Box::new(std::iter::empty());
    };
    let Some(mut video) = Video::open_with(file, false, 1) else {
        return Box::new(std::iter::empty());
    };
    Box::new(std::iter::from_fn(move || {
        loop {
            match video.decode().ok()? {
                Next::Picture(_) => {
                    let mut rgba = vec![0; len];
                    video.picture(&mut rgba, width, height).ok()?;
                    return Some(rgba);
                }
                Next::Sound(_) => {}
                Next::End => return None,
            }
        }
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture_path(name: &str) -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../testing/fixtures")
            .join(name)
    }

    fn fixture(name: &str) -> Vec<u8> {
        std::fs::read(fixture_path(name)).unwrap()
    }

    #[test]
    fn recognises_video_files() {
        assert!(is_video(b"\0\0\0\x20ftypisom"));
        assert!(is_video(&[0x1a, 0x45, 0xdf, 0xa3, 1]));
        assert!(!is_video(b"GIF89a"));
        assert!(!is_video(b"\x89PNG\r\n\x1a\n"));
    }

    #[test]
    fn fits_without_enlarging() {
        assert_eq!(fit(498, 280, 360, 270), (360, 202));
        assert_eq!(fit(100, 50, 360, 270), (100, 50));
    }

    #[test]
    fn decodes_videos_into_animations() {
        // An animated AVIF, as vxtwitter makes of a GIF, is an AV1 video too.
        for name in [
            "gif-h264.mp4",
            "gif-vp9.webm",
            "gif-av1.mp4",
            "gif-animated.avif",
            #[cfg(hevcdec)]
            "gif-hevc-10bit.mp4",
        ] {
            let data = fixture(name);
            let picture =
                crate::chat::decode_picture(&data, 32, 32).unwrap_or_else(|| panic!("{name}"));
            assert_eq!((picture.width, picture.height), (32, 18), "{name}");
            assert_eq!(
                picture.animation.as_ref().unwrap().delays,
                [100; 10],
                "{name}"
            );
            let frames: Vec<_> = picture.frames().collect();
            assert_eq!(frames.len(), 10, "{name}");
            assert_eq!(frames[0], *picture.rgba, "{name}");
            // The test pattern moves, so the pictures differ.
            assert_ne!(frames[0], frames[5], "{name}");
            assert!(
                picture
                    .rgba
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .all(|pixel| pixel[3] == 255)
            );
        }
        assert!(decode_animation(b"\0\0\0\x20ftypisom not really", 32, 32).is_none());
    }

    #[test]
    fn keeps_a_webms_transparency() {
        // The left half of each picture is see-through, the right half solid.
        let data = fixture("gif-vp9-alpha.webm");
        let picture = crate::chat::decode_picture(&data, 32, 18).unwrap();
        for frame in picture.frames() {
            let alpha = |x: usize, y: usize| frame[(y * 32 + x) * 4 + 3];
            assert!(alpha(4, 9) < 8, "left {}", alpha(4, 9));
            assert!(alpha(28, 9) > 247, "right {}", alpha(28, 9));
        }
    }

    #[test]
    fn applies_video_display_rotation() {
        fn first(video: &mut Video<'_>, width: u32, height: u32) -> Vec<u8> {
            loop {
                if matches!(video.decode().unwrap(), Next::Picture(_)) {
                    let mut rgba = vec![0; (width * height * 4) as usize];
                    video.picture(&mut rgba, width, height).unwrap();
                    return rgba;
                }
            }
        }
        let data = fixture("video-aac.mp4");
        for (width, height) in [(160, 90), (32, 18)] {
            let mut original = Video::open(std::io::Cursor::new(&data), false).unwrap();
            let pixels = first(&mut original, width, height);
            for degrees in [90, 180, 270] {
                let data = fixture(&format!("video-rotate-{degrees}.mp4"));
                let mut video = Video::open(std::io::Cursor::new(&data), true).unwrap();
                let (out_width, out_height) = if degrees == 180 {
                    assert_eq!((video.width, video.height), (160, 90));
                    (width, height)
                } else {
                    assert_eq!((video.width, video.height), (90, 160));
                    (height, width)
                };
                assert_eq!(video.sound, Some((44_100, 2)));
                let rotated = first(&mut video, out_width, out_height);
                for y in 0..height {
                    for x in 0..width {
                        // The metadata angle is counterclockwise.
                        let (rx, ry) = match degrees {
                            90 => (y, width - 1 - x),
                            180 => (width - 1 - x, height - 1 - y),
                            270 => (height - 1 - y, x),
                            _ => unreachable!(),
                        };
                        let from = ((y * width + x) * 4) as usize;
                        let to = ((ry * out_width + rx) * 4) as usize;
                        assert_eq!(&rotated[to..to + 4], &pixels[from..from + 4]);
                    }
                }
                video.seek(0).unwrap();
                assert_eq!(first(&mut video, out_width, out_height), rotated);
            }
        }
    }

    #[test]
    fn shows_deeper_and_less_subsampled_pictures() {
        let frames = |name: &str| -> Vec<Vec<u8>> {
            let data = fixture(name);
            let picture =
                crate::chat::decode_picture(&data, 32, 32).unwrap_or_else(|| panic!("{name}"));
            assert_eq!((picture.width, picture.height), (32, 18), "{name}");
            picture.frames().collect()
        };
        // At its own size, a picture isn't scaled first.
        let first = |name: &str| -> Vec<u8> {
            let data = fixture(name);
            let mut video = Video::open(std::io::Cursor::new(&data[..]), false).unwrap();
            assert!(
                matches!(video.decode().unwrap(), Next::Picture(_)),
                "{name}"
            );
            let mut rgba = vec![0; 64 * 36 * 4];
            video.picture(&mut rgba, 64, 36).unwrap();
            rgba
        };
        let mean_difference = |a: &[u8], b: &[u8]| -> f64 {
            let sum: u64 = a
                .iter()
                .zip(b)
                .map(|(a, b)| u64::from(a.abs_diff(*b)))
                .sum();
            sum as f64 / a.len() as f64
        };
        // Each made from gif-h264.mp4, so it should look the same as the
        // first file named with it, within the difference named. Made 4:2:2
        // or 4:4:4, its colours spread a little, so it's checked against the
        // H264 of its layout, which is checked loosely against the original.
        for (name, like, within) in [
            ("gif-av1-10bit.mp4", "gif-h264.mp4", 3.0),
            ("gif-av1-12bit.mp4", "gif-h264.mp4", 3.0),
            ("gif-vp9-10bit.webm", "gif-h264.mp4", 3.0),
            ("gif-h264-10bit.mp4", "gif-h264.mp4", 3.0),
            #[cfg(hevcdec)]
            ("gif-hevc-10bit.mp4", "gif-h264.mp4", 3.0),
            ("gif-h264-422.mp4", "gif-h264.mp4", 8.0),
            ("gif-h264-444.mp4", "gif-h264.mp4", 12.0),
            ("gif-vp9-422.webm", "gif-h264-422.mp4", 3.0),
            ("gif-av1-422-10bit.mp4", "gif-h264-422.mp4", 3.0),
            ("gif-vp9-444-10bit.webm", "gif-h264-444.mp4", 3.0),
            ("gif-av1-444.mp4", "gif-h264-444.mp4", 3.0),
        ] {
            let (pictures, expected) = (frames(name), frames(like));
            assert_eq!(pictures.len(), expected.len(), "{name}");
            for (picture, expected) in pictures.iter().zip(&expected) {
                let mean = mean_difference(picture, expected);
                assert!(mean < within, "{name}: off by {mean} a channel");
            }
            let mean = mean_difference(&first(name), &first(like));
            assert!(
                mean < within,
                "{name} at its own size: off by {mean} a channel"
            );
        }
    }

    /// Each picture's and sound's time, to the end, and how many samples
    /// of each channel the sound held.
    fn timeline(video: &mut Video<'_>) -> (Vec<u64>, Vec<u64>, usize) {
        let (mut pictures, mut sounds, mut samples) = (vec![], vec![], 0);
        let channels = video.sound.map_or(1, |(_, channels)| channels);
        loop {
            match video.decode().unwrap() {
                Next::Picture(time) => {
                    let mut rgba = vec![0; 16 * 9 * 4];
                    video.picture(&mut rgba, 16, 9).unwrap();
                    pictures.push(time.unwrap());
                }
                Next::Sound(time) => {
                    sounds.push(time.unwrap());
                    samples += video.sound().samples.len() / channels;
                }
                Next::End => return (pictures, sounds, samples),
            }
        }
    }

    #[test]
    fn plays_pictures_and_sound_and_moves_back() {
        for (name, rate, channels) in [
            ("video-aac.mp4", 44_100, 2),
            ("video-opus.webm", 48_000, 1),
            #[cfg(hevcdec)]
            ("video-hevc-opus.mp4", 48_000, 8),
        ] {
            let data = fixture(name);
            let mut video = Video::open(std::io::Cursor::new(&data[..]), true).unwrap();
            assert_eq!((video.width, video.height), (160, 90), "{name}");
            assert_eq!(video.sound, Some((rate, channels)), "{name}");
            assert!(
                video
                    .duration_ms
                    .is_some_and(|ms| (1900..=2100).contains(&ms)),
                "{name}"
            );
            let (pictures, sounds, samples) = timeline(&mut video);
            assert_eq!(pictures.len(), 50, "{name}: 2 s at 25 fps");
            assert!(
                pictures.windows(2).all(|pair| pair[1] - pair[0] == 40),
                "{name}: in order"
            );
            assert!(sounds.windows(2).all(|pair| pair[0] < pair[1]), "{name}");
            let seconds = samples as f64 / f64::from(rate);
            assert!(
                (1.9..2.2).contains(&seconds),
                "{name}: {seconds} s of sound"
            );
            // Back to a second in, from its keyframe, the first.
            video.seek(1000).unwrap();
            let (again, _, _) = timeline(&mut video);
            assert_eq!(again.first(), Some(&0), "{name}: from the keyframe before");
            assert_eq!(again.last(), pictures.last(), "{name}");
        }
        // Without sound asked for, there's none.
        let data = fixture("video-aac.mp4");
        let mut silent = Video::open(std::io::Cursor::new(&data[..]), false).unwrap();
        assert_eq!(silent.sound, None);
        assert_eq!(timeline(&mut silent).1, Vec::<u64>::new());
    }

    #[test]
    fn reads_on_to_sound_keeping_the_pictures() {
        // A second of pictures, then the second's sound.
        let data = fixture("video-fragmented.mp4");
        let mut video = Video::open(std::io::Cursor::new(&data[..]), true).unwrap();
        let (mut sounds, mut samples) = (vec![], 0);
        while let Some(time) = video.decode_sound().unwrap() {
            sounds.push(time.unwrap());
            samples += video.sound().samples.len() / 2;
        }
        assert!(sounds.windows(2).all(|pair| pair[0] < pair[1]));
        let seconds = samples as f64 / 44_100.0;
        assert!((1.9..2.2).contains(&seconds), "{seconds} s of sound");
        // The pictures kept come after, every one, in order.
        let (pictures, later, _) = timeline(&mut video);
        assert_eq!(pictures.len(), 50);
        assert!(pictures.windows(2).all(|pair| pair[1] - pair[0] == 40));
        assert_eq!(later, Vec::<u64>::new());
        // A move lets go of what was kept.
        video.seek(0).unwrap();
        for _ in 0..5 {
            video.decode_sound().unwrap().unwrap();
        }
        video.seek(0).unwrap();
        let (again, _, _) = timeline(&mut video);
        assert_eq!(again, pictures);
        // Without sound, there's none to read on to.
        let mut silent = Video::open(std::io::Cursor::new(&data[..]), false).unwrap();
        assert_eq!(silent.decode_sound().unwrap(), None);
        assert_eq!(timeline(&mut silent).0, pictures);
    }

    #[test]
    fn background_preparation_matches_short_clips() {
        let path = fixture_path("gif-h264.mp4");
        let normal = decode_animation(&fixture("gif-h264.mp4"), 32, 32).expect("normal decode");
        let background = decode_background_at(&path, 32, 32).expect("background decode");
        assert_eq!((background.width, background.height), (32, 18));
        let normal_animation = normal.animation.as_ref().expect("normal animation");
        let background_animation = background.animation.as_ref().expect("background animation");
        assert_eq!(background_animation.delays, normal_animation.delays);
        assert_eq!(background_animation.plays, normal_animation.plays);
        assert_eq!(background.rgba, normal.rgba);
    }

    #[test]
    fn background_preparation_scan_is_bounded_and_estimates_the_rest() {
        let data = fixture("video-aac.mp4");
        // Only five pictures are decoded, but the 2 second clip still gets
        // roughly all fifty frame delays.
        let small = Bounds {
            scan_ms: 10_000,
            scan_frames: 5,
            max_ms: ANIMATION_MS,
            max_frames: ANIMATION_FRAMES,
        };
        let picture = decode_with(&data, 64, 36, None, small).expect("bounded decode");
        let delays = picture.animation.expect("still an animation").delays;
        assert!(delays.len() > 5, "estimated the remaining frames");
        assert!(
            delays.len() <= 55,
            "but not more than the clip: {}",
            delays.len()
        );
        assert!(delays.iter().all(|&delay| (20..=100).contains(&delay)));

        // The hard frame cap bounds even a pathological duration.
        let capped = Bounds {
            scan_ms: 10_000,
            scan_frames: 10,
            max_ms: ANIMATION_MS,
            max_frames: 8,
        };
        let picture = decode_with(&data, 64, 36, None, capped).expect("capped decode");
        assert!(picture.animation.expect("animation").delays.len() <= 8);
    }

    #[test]
    fn background_real_4k_prep_is_bounded_and_estimates_frames() {
        // The 4K, 60 fps clip in Downloads/Video is the worst realistic
        // case: prepare must scan a bounded prefix and estimate the rest,
        // not decode the whole clip.
        let path = std::path::PathBuf::from(
            "/home/sherlock/Downloads/Video/femme-soule-gun-drunken-goddess-reflux-wallpaperwaifu-com.mp4",
        );
        if !path.is_file() {
            eprintln!("skipping: real background clip not present");
            return;
        }
        let started = std::time::Instant::now();
        let picture = decode_background_at(&path, 1920, 1080)
            .expect("the real 4K clip decodes as a background");
        let elapsed = started.elapsed();
        assert_eq!((picture.width, picture.height), (1920, 1080));
        let delays = picture.animation.expect("is an animation").delays;
        assert!(
            elapsed < std::time::Duration::from_secs(10),
            "prep took {elapsed:?}"
        );
        assert!(
            delays.len() > 100,
            "estimated the 480-frame clip, got {} delays",
            delays.len()
        );
        assert!(delays.iter().all(|&delay| delay > 0 && delay <= 10_000));
    }

    #[test]
    fn background_preparation_refuses_bad_empty_and_zero_sized_inputs() {
        assert!(decode_background_at(std::path::Path::new("/no/such/bg.mp4"), 64, 36).is_none());
        assert!(decode_background_at(&fixture_path("gif-h264.mp4"), 0, 36).is_none());
        assert!(decode_background_at(&fixture_path("gif-h264.mp4"), 64, 0).is_none());

        let dir =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/bg-prepare-tests");
        let _ = std::fs::create_dir_all(&dir);
        let empty = dir.join(format!("empty-{}.mp4", std::process::id()));
        std::fs::write(&empty, b"").unwrap();
        let bad = dir.join(format!("bad-{}.mp4", std::process::id()));
        std::fs::write(&bad, b"\0\0\0\x18ftypisom not really a video").unwrap();
        assert!(decode_background_at(&empty, 64, 36).is_none());
        assert!(decode_background_at(&bad, 64, 36).is_none());
        let _ = std::fs::remove_file(&empty);
        let _ = std::fs::remove_file(&bad);
    }
}
