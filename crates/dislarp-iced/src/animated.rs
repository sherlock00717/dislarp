//! A moving picture drawn one to one ([`Animated`]): on each of the
//! window's redraws while it's in view, the frame of the core's picture
//! that has fallen due, decoded by its [`Player`].

use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    fs::File,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc::{Receiver, Sender, TryRecvError},
    },
    thread,
    time::{Duration, Instant},
};

use dislarp_core::chat::Picture as CorePicture;
use dislarp_core::video::{Next, Video};
use iced::{
    Element, Length, Point, Rectangle, Size, Theme, Vector,
    advanced::{
        Clipboard, Layout, Shell, Widget, image::Handle, layout, mouse, renderer, widget::Tree,
    },
    window,
};

use crate::{
    paint,
    pictures::{BackgroundFit, MediaLook, Player, fitted_pixels},
    widgets::{Renderer, draw_picture},
};

/// The most milliseconds between background frames when the decoder can keep
/// up: 30 fps, so a 60 fps wallpaper costs one core's worth of decode and not
/// two redraws' worth of UI work. Slower decoders run at their own pace.
const MIN_BACKGROUND_FRAME_MS: u64 = 33;

/// What a background video is keyed by in `Pictures`: its source, the
/// prepared clip, the window's pixel size and the fit, so a resize or a fit
/// change starts a new worker instead of showing the wrong aspect.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct BackgroundKey {
    pub source: String,
    pub picture: usize,
    pub prepared: (u32, u32),
    pub display: (u32, u32),
    pub fit: BackgroundFit,
}

/// The most memory one moving picture's cached frames may take, at the
/// window's pixels: 16 MiB.
const MAX_FRAME_CACHE_BYTES: usize = 16 * 1024 * 1024;

/// The most memory the cached frames of every moving picture playing may
/// take together, in every window and picker: 32 MiB. One that doesn't fit
/// in what is left decodes each frame as it falls due.
const SHARED_FRAME_CACHE_BYTES: usize = 32 * 1024 * 1024;

/// Bytes of [`SHARED_FRAME_CACHE_BYTES`] held by players' caches.
#[cfg(not(test))]
fn frame_cache_held() -> &'static AtomicUsize {
    static HELD: AtomicUsize = AtomicUsize::new(0);
    &HELD
}

/// Tests run side by side in one process, so each thread counts its own.
#[cfg(test)]
fn frame_cache_held() -> &'static AtomicUsize {
    thread_local! {
        static HELD: &'static AtomicUsize = Box::leak(Box::new(AtomicUsize::new(0)));
    }
    HELD.with(|held| *held)
}

/// A player's share of the frame cache, given back when it drops.
struct Reserved {
    held: &'static AtomicUsize,
    bytes: usize,
}

impl Reserved {
    /// `bytes` of the shared frame cache, when that many are left.
    fn take(bytes: usize) -> Option<Self> {
        Self::take_from(frame_cache_held(), bytes, SHARED_FRAME_CACHE_BYTES)
    }

    /// `bytes` added to `held` when the sum stays within `limit`.
    fn take_from(held: &'static AtomicUsize, bytes: usize, limit: usize) -> Option<Self> {
        held.try_update(Ordering::Relaxed, Ordering::Relaxed, |now| {
            now.checked_add(bytes).filter(|&sum| sum <= limit)
        })
        .ok()
        .map(|_| Self { held, bytes })
    }
}

impl Drop for Reserved {
    fn drop(&mut self) {
        self.held.fetch_sub(self.bytes, Ordering::Relaxed);
    }
}

/// A moving picture on screen: its decoder and the frame showing, with
/// frames cached once decoded when they fit in its own memory limit and in
/// what is left of the shared one.
pub struct Playing {
    player: Player,
    frame: Option<Handle>,
    cached_frames: Vec<Handle>,
    cached_all: bool,
    /// Its share of the shared cache, while it may cache.
    reserved: Option<Reserved>,
    /// The look and window pixels its frames are made for, which cached
    /// frames keep.
    made_for: (MediaLook, u32, u32),
}

/// A moving picture by its core picture and the size it's drawn at.
pub type PlayKey = (usize, u32, u32);

/// Moving pictures playing, one player for each picture and size however
/// many places show it, and those the view being built shows: the others'
/// players go as each view ends.
#[derive(Default)]
pub struct Players {
    playing: RefCell<HashMap<PlayKey, Playing>>,
    shown: RefCell<HashSet<PlayKey>>,
}

impl Players {
    /// A view begins: what it shows is noted afresh.
    pub fn begin(&self) {
        self.shown.borrow_mut().clear();
    }

    /// `picture` playing in the view being built, drawn at `at` within a
    /// layout of `size`. Its player starts on the first redraw that finds
    /// it in view.
    pub fn animated(
        &self,
        picture: &Arc<CorePicture>,
        size: Size,
        at: Rectangle,
        cover: bool,
        media: MediaLook,
    ) -> Animated<'_> {
        let animated = Animated::new(picture.clone(), size, at, cover, media, &self.playing);
        self.shown.borrow_mut().insert(animated.key());
        animated
    }

    /// A view was built: the players of what it didn't show go.
    pub fn end(&self) {
        let shown = self.shown.borrow();
        self.playing
            .borrow_mut()
            .retain(|key, _| shown.contains(key));
    }

    /// Every player goes.
    pub fn clear(&self) {
        self.playing.borrow_mut().clear();
        self.shown.borrow_mut().clear();
    }

    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.playing.borrow().is_empty()
    }

    /// The pictures and sizes playing.
    #[cfg(test)]
    pub fn keys(&self) -> Vec<PlayKey> {
        self.playing.borrow().keys().copied().collect()
    }

    /// Whether all frames are cached for `key`.
    #[cfg(test)]
    pub fn is_cached(&self, key: &PlayKey) -> bool {
        self.playing.borrow().get(key).is_some_and(|p| p.cached_all)
    }
}

/// A moving picture: on each of the window's redraws while it's in view, it
/// shows the frame that has fallen due (fitted to the size it's drawn at)
/// and asks for a redraw when the next will. Every moving picture asks the
/// same window, so frames due together cost one repaint.
pub struct Animated<'a> {
    picture: Arc<CorePicture>,
    size: Size,
    at: Rectangle,
    cover: bool,
    stretch: bool,
    radius: [f32; 4],
    opacity: f32,
    /// What shows until the first frame.
    still: Option<Handle>,
    media: MediaLook,
    playing: &'a RefCell<HashMap<PlayKey, Playing>>,
}

impl<'a> Animated<'a> {
    pub fn new(
        picture: Arc<CorePicture>,
        size: Size,
        at: Rectangle,
        cover: bool,
        media: MediaLook,
        playing: &'a RefCell<HashMap<PlayKey, Playing>>,
    ) -> Self {
        Self {
            picture,
            size,
            at,
            cover,
            stretch: false,
            radius: [0.0; 4],
            opacity: 1.0,
            still: None,
            media,
            playing,
        }
    }

    pub fn key(&self) -> PlayKey {
        (
            Arc::as_ptr(&self.picture) as usize,
            self.at.width as u32,
            self.at.height as u32,
        )
    }

    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = [radius; 4];
        self
    }

    pub fn radius_each(mut self, radius: [f32; 4]) -> Self {
        self.radius = radius;
        self
    }

    pub fn opacity(mut self, opacity: f32) -> Self {
        self.opacity = opacity;
        self
    }

    /// Stretches the frames to the drawn box instead of keeping their shape.
    pub fn stretch(mut self, stretch: bool) -> Self {
        self.stretch = stretch;
        self
    }

    pub fn still(mut self, still: Option<Handle>) -> Self {
        self.still = still;
        self
    }
}

impl<M> Widget<M, Theme, Renderer> for Animated<'_> {
    fn size(&self) -> Size<Length> {
        Size::new(
            Length::Fixed(self.size.width),
            Length::Fixed(self.size.height),
        )
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &Renderer,
        _limits: &layout::Limits,
    ) -> layout::Node {
        layout::Node::new(self.size)
    }

    fn update(
        &mut self,
        _tree: &mut Tree,
        event: &iced::Event,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _renderer: &Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        let iced::Event::Window(window::Event::RedrawRequested(now)) = event else {
            return;
        };
        if self.step(layout.position(), viewport, *now).is_some() {
            // Paint the next refresh; the frame due is picked up on the
            // first refresh at or after it.
            shell.request_redraw();
        }
    }

    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut Renderer,
        _theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        self.paint(renderer, layout.position());
    }
}

/// In a piece of text, over a custom emoji's span.
impl crate::piece::Moving for Animated<'_> {
    fn redraw(&self, at: Point, viewport: &Rectangle, now: Instant) -> Option<Instant> {
        self.step(at, viewport, now)
    }

    fn draw(&self, renderer: &mut Renderer, at: Point) {
        self.paint(renderer, at);
    }
}

impl Animated<'_> {
    /// A redraw at `now`, laid out at `origin`: the frame that fell due is
    /// made, and when the next falls due is said. One out of `viewport`
    /// makes nothing and asks for nothing.
    fn step(&self, origin: Point, viewport: &Rectangle, now: Instant) -> Option<Instant> {
        // Rows built in the margin around the viewport don't play.
        let bounds = self.at + Vector::new(origin.x, origin.y);
        if !bounds.intersects(viewport) {
            return None;
        }
        let key = self.key();
        // At the window's pixels, so the renderer copies it in unstretched.
        let scale = crate::widgets::pixel_scale();
        let (to_width, to_height) = (
            crate::pictures::window_pixels(self.at.width as u32, scale),
            crate::pictures::window_pixels(self.at.height as u32, scale),
        );
        let made_for = (self.media, to_width, to_height);
        let total_frames = self
            .picture
            .animation
            .as_ref()
            .map_or(0, |animation| animation.delays.len());
        let mut playing = self.playing.borrow_mut();
        // Cached frames have the look and scale they were made at: a theme
        // or scale changed since starts the picture again.
        if playing
            .get(&key)
            .is_some_and(|entry| entry.reserved.is_some() && entry.made_for != made_for)
        {
            playing.remove(&key);
        }
        let entry = match playing.entry(key) {
            std::collections::hash_map::Entry::Occupied(entry) => entry.into_mut(),
            std::collections::hash_map::Entry::Vacant(entry) => {
                let player = Player::new(&self.picture)?;
                let frame_bytes = (to_width as usize) * (to_height as usize) * 4;
                let total_bytes = total_frames.saturating_mul(frame_bytes);
                let reserved = (total_frames > 1 && total_bytes <= MAX_FRAME_CACHE_BYTES)
                    .then(|| Reserved::take(total_bytes))
                    .flatten();
                entry.insert(Playing {
                    player,
                    frame: None,
                    cached_frames: Vec::new(),
                    cached_all: false,
                    reserved,
                    made_for,
                })
            }
        };
        if let Some(due) = entry.player.due()
            && due <= now + Duration::from_millis(4)
        {
            if entry.cached_all {
                if let Some(idx) = entry.player.advance(due.max(now))
                    && let Some(cached) = entry.cached_frames.get(idx)
                {
                    entry.frame = Some(cached.clone());
                }
            } else if let Some(mut rgba) = entry.player.next(due.max(now)) {
                crate::pictures::apply_frame_media(
                    self.media,
                    &mut rgba,
                    self.picture.width,
                    self.picture.height,
                );
                paint::to_native(&mut rgba);
                let (width, height) = (self.picture.width, self.picture.height);
                let handle = if (width, height) == (to_width, to_height) {
                    Handle::from_rgba(width, height, rgba)
                } else {
                    // Fitted to the size drawn, so it's copied in one to one.
                    let fitted = if self.stretch {
                        paint::stretched(&rgba, (width, height), (to_width, to_height))
                    } else {
                        paint::fitted(&rgba, (width, height), (to_width, to_height), self.cover)
                    };
                    Handle::from_rgba(to_width, to_height, fitted)
                };
                if entry.reserved.is_some() {
                    entry.cached_frames.push(handle.clone());
                    // A file with fewer frames than delays started over
                    // before the cache was full: its frames wouldn't line up.
                    if entry.player.index() != entry.cached_frames.len() {
                        entry.reserved = None;
                        entry.cached_frames = Vec::new();
                    } else if entry.cached_frames.len() >= total_frames {
                        entry.cached_all = true;
                        entry.player.drop_frames();
                    }
                }
                entry.frame = Some(handle);
            }
        }
        entry.player.due()
    }

    /// The frame showing, or the still until there is one, laid out at
    /// `origin`.
    fn paint(&self, renderer: &mut Renderer, origin: Point) {
        let bounds = self.at + Vector::new(origin.x, origin.y);
        let playing = self.playing.borrow();
        let frame = playing
            .get(&self.key())
            .and_then(|entry| entry.frame.as_ref())
            .or(self.still.as_ref());
        if let Some(frame) = frame {
            draw_picture(renderer, frame, bounds, self.radius, self.opacity);
        }
    }
}

impl<'a, M: 'a> From<Animated<'a>> for Element<'a, M> {
    fn from(animated: Animated<'a>) -> Self {
        Element::new(animated)
    }
}

/// A background video's decoder on its own thread.
///
/// The UI thread never decodes: it polls this for the newest frame, which the
/// worker made at the window's pixel size and fitted in the chosen mode. The
/// worker keeps only the newest frame (the UI drains it), runs at 30 fps when
/// it can keep up, and stops as soon as it's dropped, paused or the file ends.
pub struct BackgroundPlayback {
    rx: Receiver<Arc<Handle>>,
    stored: RefCell<Option<Arc<Handle>>>,
    stop: Arc<AtomicBool>,
    finished: Arc<AtomicBool>,
    pub(crate) media: MediaLook,
    pub(crate) delays: Vec<u32>,
    pub(crate) plays: u32,
}

impl BackgroundPlayback {
    pub fn new(
        source: &str,
        prepared: (u32, u32),
        delays: Vec<u32>,
        plays: u32,
        display: (u32, u32),
        fit: BackgroundFit,
        media: MediaLook,
    ) -> Arc<Self> {
        let (tx, rx) = std::sync::mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let finished = Arc::new(AtomicBool::new(false));
        #[allow(
            clippy::arc_with_non_send_sync,
            reason = "the playback stays on the window thread; only its stop flags cross to the worker"
        )]
        let playback = Arc::new(Self {
            rx,
            stored: RefCell::new(None),
            stop: stop.clone(),
            finished: finished.clone(),
            media,
            delays: if delays.is_empty() { vec![100] } else { delays },
            plays,
        });
        let delays_for_worker = playback.delays.clone();
        let source = PathBuf::from(source);
        thread::spawn(move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                run_background(
                    source,
                    prepared,
                    delays_for_worker,
                    plays,
                    display,
                    fit,
                    media,
                    tx,
                    stop,
                    finished.clone(),
                );
            }));
            if result.is_err() {
                tracing::error!("background video worker panicked");
            }
            finished.store(true, Ordering::Relaxed);
        });
        playback
    }

    /// Takes every frame the worker has made and keeps the newest. Returns
    /// whether a new frame arrived, for the redraw clock.
    pub fn poll(&self) -> bool {
        let mut got = false;
        loop {
            match self.rx.try_recv() {
                Ok(handle) => {
                    *self.stored.borrow_mut() = Some(handle);
                    got = true;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.finished.store(true, Ordering::Relaxed);
                    break;
                }
            }
        }
        got
    }

    /// The newest frame, or the still the caller prepared while the first
    /// worker frame is on its way.
    pub fn frame(&self) -> Option<Arc<Handle>> {
        self.poll();
        self.stored.borrow().clone()
    }

    pub fn is_finished(&self) -> bool {
        self.finished.load(Ordering::Relaxed)
    }

    /// Stops the worker and lets a still (or nothing) be drawn.
    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl Drop for BackgroundPlayback {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// The file behind a background video, read and seeked by FFmpeg.
struct FileSource(File);

impl std::io::Read for FileSource {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        self.0.read(buffer)
    }
}

impl std::io::Seek for FileSource {
    fn seek(&mut self, to: std::io::SeekFrom) -> std::io::Result<u64> {
        self.0.seek(to)
    }
}

impl dislarp_core::video::Source for FileSource {
    fn size(&mut self) -> Option<u64> {
        self.0.metadata().ok().map(|metadata| metadata.len())
    }
}

#[allow(clippy::too_many_arguments, reason = "every background frame's inputs")]
fn run_background(
    source: PathBuf,
    prepared: (u32, u32),
    delays: Vec<u32>,
    plays: u32,
    display: (u32, u32),
    fit: BackgroundFit,
    media: MediaLook,
    tx: Sender<Arc<Handle>>,
    stop: Arc<AtomicBool>,
    finished: Arc<AtomicBool>,
) {
    let result = (|| -> Result<(), String> {
        let file = File::open(&source).map_err(|error| error.to_string())?;
        let mut video = Video::open(FileSource(file), false)
            .ok_or_else(|| "the video could not be opened".to_string())?;
        let frame_len = (prepared.0 as usize)
            .checked_mul(prepared.1 as usize)
            .and_then(|pixels| pixels.checked_mul(4))
            .ok_or_else(|| "the prepared size is too big".to_string())?;
        let mut index = 0usize;
        let mut shown = 0u32;
        let mut due = Instant::now();
        loop {
            if stop.load(Ordering::Relaxed) {
                return Ok(());
            }
            let rgba = match video.decode() {
                Ok(Next::Picture(_)) => {
                    let mut rgba = vec![0u8; frame_len];
                    video
                        .picture(&mut rgba, prepared.0, prepared.1)
                        .map_err(|error| error.to_string())?;
                    rgba
                }
                Ok(Next::Sound(_)) => continue,
                Ok(Next::End) => {
                    if plays != 0 && shown >= plays {
                        return Ok(());
                    }
                    video.seek(0).map_err(|error| error.to_string())?;
                    continue;
                }
                Err(error) => return Err(error.to_string()),
            };
            let fitted = fitted_pixels(&rgba, prepared, display, fit, media);
            let handle = Arc::new(Handle::from_rgba(display.0, display.1, fitted));
            // Unbounded on purpose: the UI polls every redraw, so this only
            // ever holds a frame or two, and a stop can't deadlock on a full
            // channel.
            if tx.send(handle).is_err() {
                return Ok(());
            }
            shown += 1;
            index += 1;
            let delay = delays
                .get((index - 1) % delays.len())
                .copied()
                .unwrap_or(100)
                .max(20);
            due += Duration::from_millis(delay as u64);
            let now = Instant::now();
            if due > now {
                let wait = (due - now).max(Duration::from_millis(MIN_BACKGROUND_FRAME_MS));
                thread::sleep(wait);
            } else {
                // Behind the clip: decode on, no burst, no sleeps to catch up.
                due = now;
            }
        }
    })();
    if let Err(error) = &result {
        tracing::debug!(%error, "background video worker stopped");
    }
    finished.store(true, Ordering::Relaxed);
}

/// The background layer: draws the worker's newest frame, or the prepared
/// still until one arrives. It asks for a redraw while the worker is alive;
/// when the worker is finished (file gone, or a single pass ended) it stops.
pub struct BackgroundVideo {
    playback: Arc<BackgroundPlayback>,
    still: Option<Handle>,
    size: Size,
    at: Rectangle,
    opacity: f32,
    radius: [f32; 4],
}

impl BackgroundVideo {
    pub fn new(
        playback: Arc<BackgroundPlayback>,
        still: Option<Handle>,
        size: Size,
        at: Rectangle,
        opacity: f32,
    ) -> Self {
        Self {
            playback,
            still,
            size,
            at,
            opacity,
            radius: [0.0; 4],
        }
    }

    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = [radius; 4];
        self
    }
}

impl<M> Widget<M, Theme, Renderer> for BackgroundVideo {
    fn size(&self) -> Size<Length> {
        Size::new(
            Length::Fixed(self.size.width),
            Length::Fixed(self.size.height),
        )
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &Renderer,
        _limits: &layout::Limits,
    ) -> layout::Node {
        layout::Node::new(self.size)
    }

    fn update(
        &mut self,
        _tree: &mut Tree,
        event: &iced::Event,
        _layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _renderer: &Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        let iced::Event::Window(window::Event::RedrawRequested(_now)) = event else {
            return;
        };
        // Offscreen layers don't play and finish cells stop asking.
        if !self.at.intersects(viewport) || self.playback.is_finished() {
            return;
        }
        // Poll every refresh: a new frame is drawn on the first refresh
        // after the worker puts it on the channel, at the display's pace.
        self.playback.poll();
        shell.request_redraw();
    }

    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut Renderer,
        _theme: &Theme,
        _style: &renderer::Style,
        _layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        if let Some(frame) = self.playback.frame() {
            draw_picture(renderer, &frame, self.at, self.radius, self.opacity);
        } else if let Some(still) = &self.still {
            draw_picture(renderer, still, self.at, self.radius, self.opacity);
        }
    }
}

impl<'a, M> From<BackgroundVideo> for Element<'a, M> {
    fn from(video: BackgroundVideo) -> Self {
        Element::new(video)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn animation_caches_frames_after_first_loop() {
        let gif = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../testing/fixtures/gifs/hello.gif"
        );
        let picture = Arc::new(
            dislarp_core::chat::decode_picture_at(std::path::Path::new(gif), 64, 64)
                .expect("decoded"),
        );
        let total = picture.animation.as_ref().unwrap().delays.len();
        let players = Players::default();
        let size = Size::new(64.0, 64.0);
        let at = Rectangle::with_size(size);
        let animated = players.animated(&picture, size, at, false, MediaLook::default());
        let key = animated.key();
        let viewport = Rectangle::new(Point::ORIGIN, Size::new(500.0, 500.0));
        let mut now = Instant::now();

        // During the first loop, frames are being decoded and cached
        for _ in 0..total {
            assert!(!players.is_cached(&key));
            let due = animated.step(Point::ORIGIN, &viewport, now).expect("due");
            now = now.max(due);
        }

        // After completing the first loop, all frames are cached
        assert!(players.is_cached(&key));

        // Subsequent steps succeed using cached frames with dropped iterator
        let _due = animated.step(Point::ORIGIN, &viewport, now).expect("due");
        assert!(players.is_cached(&key));
    }

    #[test]
    fn the_shared_limit_holds_across_players() {
        static HELD: AtomicUsize = AtomicUsize::new(0);
        let first = Reserved::take_from(&HELD, 20, 32).expect("fits");
        assert!(
            Reserved::take_from(&HELD, 20, 32).is_none(),
            "over the limit"
        );
        let second = Reserved::take_from(&HELD, 12, 32).expect("what is left fits");
        assert_eq!(HELD.load(Ordering::Relaxed), 32);
        drop(first);
        assert_eq!(HELD.load(Ordering::Relaxed), 12, "given back as it goes");
        assert!(
            Reserved::take_from(&HELD, usize::MAX, usize::MAX).is_none(),
            "a sum past usize doesn't fit"
        );
        drop(second);
        assert_eq!(HELD.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn a_player_past_the_shared_limit_plays_without_caching() {
        let gif = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../testing/fixtures/gifs/hello.gif"
        );
        let picture = Arc::new(
            dislarp_core::chat::decode_picture_at(std::path::Path::new(gif), 64, 64)
                .expect("decoded"),
        );
        let total = picture.animation.as_ref().unwrap().delays.len();
        let players = Players::default();
        let size = Size::new(64.0, 64.0);
        let at = Rectangle::with_size(size);
        let viewport = Rectangle::new(Point::ORIGIN, Size::new(500.0, 500.0));
        // Other pictures hold all but a little of the shared limit.
        let others = Reserved::take(SHARED_FRAME_CACHE_BYTES - 1024).expect("free");
        let animated = players.animated(&picture, size, at, false, MediaLook::default());
        let key = animated.key();
        let mut now = Instant::now();
        for _ in 0..=total {
            now = now.max(animated.step(Point::ORIGIN, &viewport, now).expect("due"));
        }
        assert!(!players.is_cached(&key), "it decodes each frame as on main");
        assert_eq!(
            frame_cache_held().load(Ordering::Relaxed),
            SHARED_FRAME_CACHE_BYTES - 1024
        );

        // Once they go, a picture starting now caches.
        drop(others);
        players.clear();
        let animated = players.animated(&picture, size, at, false, MediaLook::default());
        for _ in 0..total {
            now = now.max(animated.step(Point::ORIGIN, &viewport, now).expect("due"));
        }
        assert!(players.is_cached(&key));
        players.clear();
        assert_eq!(frame_cache_held().load(Ordering::Relaxed), 0, "given back");
    }

    #[test]
    fn a_new_look_starts_cached_frames_again() {
        let gif = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../testing/fixtures/gifs/hello.gif"
        );
        let picture = Arc::new(
            dislarp_core::chat::decode_picture_at(std::path::Path::new(gif), 64, 64)
                .expect("decoded"),
        );
        let total = picture.animation.as_ref().unwrap().delays.len();
        let players = Players::default();
        let size = Size::new(64.0, 64.0);
        let at = Rectangle::with_size(size);
        let viewport = Rectangle::new(Point::ORIGIN, Size::new(500.0, 500.0));
        let animated = players.animated(&picture, size, at, false, MediaLook::default());
        let key = animated.key();
        let mut now = Instant::now();
        for _ in 0..total {
            now = now.max(animated.step(Point::ORIGIN, &viewport, now).expect("due"));
        }
        assert!(players.is_cached(&key));

        // The theme's look changed: the frames kept had the old one.
        let look = MediaLook {
            patterned: false,
            ..MediaLook::default()
        };
        let animated = players.animated(&picture, size, at, false, look);
        animated.step(Point::ORIGIN, &viewport, now).expect("due");
        assert!(!players.is_cached(&key));
    }

    #[test]
    fn background_worker_decodes_off_thread_paces_and_stops() {
        let gif = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../testing/fixtures/gif-h264.mp4"
        );
        let picture = Arc::new(
            dislarp_core::chat::decode_picture_at(std::path::Path::new(gif), 64, 36)
                .expect("the fixture decodes"),
        );
        let animation = picture.animation.as_ref().expect("the fixture is animated");
        let playback = BackgroundPlayback::new(
            gif,
            (64, 36),
            animation.delays.clone(),
            animation.plays,
            (64, 36),
            BackgroundFit::Cover,
            MediaLook::default(),
        );
        let started = Instant::now();
        let mut frames = 0;
        while frames < 3 && started.elapsed() < Duration::from_secs(5) {
            if playback.poll() && playback.frame().is_some() {
                frames += 1;
            } else {
                std::thread::sleep(Duration::from_millis(2));
            }
        }
        assert_eq!(frames, 3, "the worker produced frames");
        // The 100 ms fixture delays are honoured, not a busy loop.
        assert!(
            started.elapsed() >= Duration::from_millis(150),
            "three frames arrived too fast: {:?}",
            started.elapsed()
        );
        playback.stop();
        let deadline = Instant::now() + Duration::from_secs(2);
        while !playback.is_finished() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(playback.is_finished(), "stop ends the worker");
    }

    #[test]
    fn a_finished_background_playback_stops_redrawing() {
        let gif = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../testing/fixtures/gif-h264.mp4"
        );
        let picture = Arc::new(
            dislarp_core::chat::decode_picture_at(std::path::Path::new(gif), 64, 36)
                .expect("the fixture decodes"),
        );
        let animation = picture.animation.as_ref().expect("the fixture is animated");
        let playback = BackgroundPlayback::new(
            gif,
            (64, 36),
            animation.delays.clone(),
            1, // one pass: ends at the file's end
            (64, 36),
            BackgroundFit::Cover,
            MediaLook::default(),
        );
        let deadline = Instant::now() + Duration::from_secs(5);
        while !playback.is_finished() && Instant::now() < deadline {
            playback.poll();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(playback.is_finished(), "a non-looping background ends");
        assert!(playback.frame().is_some(), "the last frame is kept");
    }
}
