//! Voice-recording row: a red dot, a live waveform, a timer, and
//! cancel/send/pause.
//!
//! Wired into the composer when the Voice Messages plugin is on: the
//! microphone button starts a capture (`voice_messages::Recording`), the
//! composer maps this row's messages to its events, polls the capture's
//! input level into `Msg::Level` while recording, and Send finishes the
//! recording and shows its waveform preview; the preview's Send then
//! sends it as a Discord voice message. Both rows sit flat on the
//! composer's own background, with no bubble chrome.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use iced::widget::{Space, canvas, container, row, text};
use iced::{
    Alignment, Color, Element, Length, Point, Rectangle, Renderer, Size, Subscription,
    Theme as IcedTheme, mouse,
};

use crate::{
    controls::{Kind, action},
    style,
    theme::Theme,
};

/// How many waveform bars the row's live waveform shows.
pub const BARS: usize = 36;
/// How a preview's clock reads a length in milliseconds: `m:ss`, rounded
/// to the nearest second as Vencord's timer does.
pub fn preview_clock(duration_ms: u64) -> String {
    let secs = (duration_ms + 500) / 1000;
    format!("{}:{:02}", secs / 60, secs % 60)
}
/// How often the recording's timer is asked to tick and the capture's
/// level is sampled: 20 Hz, enough for the live waveform to move smoothly.
const TICK: Duration = Duration::from_millis(50);

/// A message the recording row's update understands.
#[derive(Debug, Clone)]
pub enum Msg {
    /// A tick, for the timer and level sampling.
    Tick(Instant),
    /// A new level of the live waveform, from the mic input, 0.0..=1.0.
    Level(f32),
    /// Pause or resume the recording.
    Pause,
    /// The row's cancel button: stop the recording (or discard the
    /// preview) without sending.
    Cancel,
    /// The row's send button: finish the recording for preview, or send
    /// the message while its preview is shown.
    Send,
}

/// The recording row: its state, and the update that keeps the state.
#[derive(Debug, Clone)]
pub struct Recorder {
    started: Instant,
    now: Instant,
    levels: VecDeque<f32>, // newest at the back
    paused: bool,
    /// When the pause began, so resuming doesn't count the pause as time.
    paused_at: Option<Instant>,
}

impl Default for Recorder {
    fn default() -> Self {
        Self::new()
    }
}

impl Recorder {
    pub fn new() -> Self {
        let now = Instant::now();
        Self {
            started: now,
            now,
            levels: VecDeque::from(vec![0.0; BARS]),
            paused: false,
            paused_at: None,
        }
    }

    /// Returns Some(true) = send, Some(false) = cancel, None = keep recording.
    pub fn update(&mut self, msg: Msg) -> Option<bool> {
        match msg {
            Msg::Tick(t) => {
                // Paused keeps the clock where it stopped, as Vencord's
                // WebRecorder pauses without counting the time on.
                if !self.paused {
                    self.now = t;
                }
            }
            Msg::Level(l) => {
                self.levels.pop_front();
                self.levels.push_back(l.clamp(0.0, 1.0));
            }
            Msg::Pause => {
                if self.paused {
                    if let Some(stalled) = self.paused_at.take() {
                        let held = Instant::now().saturating_duration_since(stalled);
                        self.started += held;
                        self.now += held;
                    }
                    self.paused = false;
                } else {
                    self.paused = true;
                    self.paused_at = Some(Instant::now());
                }
            }
            Msg::Cancel => return Some(false),
            Msg::Send => return Some(true),
        }
        None
    }

    pub fn paused(&self) -> bool {
        self.paused
    }

    pub fn subscription(&self) -> Subscription<Msg> {
        iced::time::every(TICK).map(Msg::Tick)
    }

    fn elapsed(&self) -> Duration {
        self.now - self.started
    }

    /// The elapsed time, as a `m:ss` clock string.
    fn format_clock(d: Duration) -> String {
        let secs = d.as_secs();
        format!("{}:{:02}", secs / 60, secs % 60)
    }

    pub fn view(&self, theme: &Theme) -> Element<'_, Msg> {
        let clock = text(Self::format_clock(self.elapsed()))
            .size(14)
            .color(theme.text);
        let danger = theme.danger;
        let dot = container(Space::new())
            .width(Length::Fixed(8.0))
            .height(Length::Fixed(8.0))
            .style(move |_| style::rounded(danger, 4.0));
        let wave = canvas(Wave {
            levels: self.levels.iter().copied().collect(),
            color: theme.text,
        })
        .width(Length::Fill)
        .height(Length::Fixed(28.0));
        let controls = row![dot, clock, wave]
            .spacing(10)
            .align_y(Alignment::Center)
            .width(Length::Fill)
            .push(action(theme, "Cancel", Kind::Ghost, Some(Msg::Cancel)))
            .push(action(theme, "Send", Kind::Ghost, Some(Msg::Send)))
            .push(action(
                theme,
                if self.paused { "Resume" } else { "Pause" },
                Kind::Ghost,
                Some(Msg::Pause),
            ));
        controls.into()
    }
}

/// A preview of a voice message before it is sent: its waveform, its
/// length, an optional format warning, and Cancel and Send, flat on the
/// composer's background. Vencord's VoicePreview shows the recording's
/// player with these controls.
pub fn preview_view<'a>(
    preview: &'a dislarp_core::voice_messages::Preview,
    theme: &'a Theme,
) -> Element<'a, Msg> {
    let clock = text(preview_clock(preview.duration_ms))
        .size(14)
        .color(theme.text);
    let wave = canvas(PreviewWave {
        points: &preview.waveform,
        color: theme.accent,
    })
    .width(Length::Fill)
    .height(Length::Fixed(28.0));
    let mut controls = row![clock, wave]
        .spacing(10)
        .align_y(Alignment::Center)
        .width(Length::Fill);
    if let Some(warning) = &preview.warning {
        controls = controls.push(text(warning.clone()).size(11).color(theme.danger));
    }
    let controls = controls.push(action(theme, "Cancel", Kind::Ghost, Some(Msg::Cancel)));
    let controls = controls.push(action(theme, "Send", Kind::Ghost, Some(Msg::Send)));
    controls.into()
}

/// The height a waveform bar takes in a box `height` tall: the level as a
/// fraction of the box, with a small floor so silence still shows a line.
fn bar_height(level: f32, height: f32) -> f32 {
    let level = if level.is_finite() {
        level.clamp(0.0, 1.0)
    } else {
        0.0
    };
    (height * level.max(0.06)).min(height)
}

struct PreviewWave<'a> {
    points: &'a [u8],
    color: Color,
}

/// The level a preview bar takes from `points` spread across `count` bars.
fn preview_level(points: &[u8], bar: usize, count: usize) -> f32 {
    if points.is_empty() || count == 0 {
        return 0.0;
    }
    let index = bar * points.len() / count;
    points.get(index).copied().unwrap_or(0) as f32 / 255.0
}

impl<Message> canvas::Program<Message> for PreviewWave<'_> {
    type State = ();
    fn draw(
        &self,
        _: &(),
        renderer: &Renderer,
        _: &IcedTheme,
        bounds: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        if self.points.is_empty() {
            return vec![frame.into_geometry()];
        }
        let count = self.points.len().min(MAX_PREVIEW_BARS);
        let slot = bounds.width / count as f32;
        let bar_w = (slot * 0.55).max(1.5);
        for i in 0..count {
            // Spread the samples across the bars without stepping past the
            // end: a stride wider than the payload would overrun it.
            let value = preview_level(self.points, i, count);
            let h = bar_height(value, bounds.height);
            let top_left = Point::new(i as f32 * slot, bounds.height - h);
            let path = canvas::Path::rectangle(top_left, Size::new(bar_w, h));
            frame.fill(&path, self.color);
        }
        vec![frame.into_geometry()]
    }
}

/// The most bars a preview draws, however many waveform points it has.
const MAX_PREVIEW_BARS: usize = 96;

struct Wave {
    levels: Vec<f32>,
    color: Color,
}
impl<Message> canvas::Program<Message> for Wave {
    type State = ();
    fn draw(
        &self,
        _: &(),
        renderer: &Renderer,
        _: &IcedTheme,
        bounds: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        if self.levels.is_empty() {
            return vec![frame.into_geometry()];
        }
        let slot = bounds.width / self.levels.len() as f32;
        let bar_w = (slot * 0.55).max(2.0);
        for (i, l) in self.levels.iter().enumerate() {
            let h = bar_height(*l, bounds.height);
            let top_left = Point::new(i as f32 * slot, bounds.height - h);
            let size = Size::new(bar_w, h);
            let path = canvas::Path::rectangle(top_left, size);
            frame.fill(&path, self.color);
        }
        vec![frame.into_geometry()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_stay_at_bars() {
        let mut r = Recorder::new();
        for i in 0..(BARS + 5) {
            r.update(Msg::Level((i % 10) as f32 / 10.0));
        }
        assert_eq!(r.levels.len(), BARS);
    }

    #[test]
    fn levels_clamp() {
        let mut r = Recorder::new();
        r.update(Msg::Level(2.0));
        assert_eq!(*r.levels.back().unwrap(), 1.0);
        r.update(Msg::Level(-1.0));
        assert_eq!(*r.levels.back().unwrap(), 0.0);
    }

    #[test]
    fn clock_formatting() {
        assert_eq!(Recorder::format_clock(Duration::from_secs(0)), "0:00");
        assert_eq!(Recorder::format_clock(Duration::from_secs(5)), "0:05");
        assert_eq!(Recorder::format_clock(Duration::from_secs(65)), "1:05");
        assert_eq!(Recorder::format_clock(Duration::from_secs(600)), "10:00");
    }

    #[test]
    fn preview_clock_reads_like_the_timer() {
        assert_eq!(preview_clock(0), "0:00");
        assert_eq!(preview_clock(5_000), "0:05");
        assert_eq!(preview_clock(65_000), "1:05");
        assert_eq!(preview_clock(599_600), "10:00");
    }

    #[test]
    fn preview_clock_rounds_to_the_nearest_second() {
        assert_eq!(preview_clock(449), "0:00");
        assert_eq!(preview_clock(499), "0:00");
        assert_eq!(preview_clock(500), "0:01");
        assert_eq!(preview_clock(59_499), "0:59");
        assert_eq!(preview_clock(59_500), "1:00");
        assert_eq!(preview_clock(600_000), "10:00");
    }

    #[test]
    fn tick_moves_the_clock_forward() {
        let mut r = Recorder::new();
        let start = r.started;
        r.update(Msg::Tick(start + Duration::from_secs(3)));
        assert_eq!(r.elapsed(), Duration::from_secs(3));
        assert_eq!(Recorder::format_clock(r.elapsed()), "0:03");
    }

    #[test]
    fn levels_roll_newest_to_the_back() {
        let mut r = Recorder::new();
        assert_eq!(r.levels.len(), BARS);
        for i in 0..BARS {
            r.update(Msg::Level((i as f32 + 1.0) / BARS as f32));
        }
        let expected: Vec<f32> = (1..=BARS).map(|i| i as f32 / BARS as f32).collect();
        assert_eq!(r.levels.iter().copied().collect::<Vec<_>>(), expected);
    }

    #[test]
    fn a_level_message_keeps_recording() {
        let mut r = Recorder::new();
        assert_eq!(r.update(Msg::Level(0.5)), None);
        assert_eq!(*r.levels.back().unwrap(), 0.5);
        assert!(!r.paused());
    }

    #[test]
    fn waveform_bars_keep_a_baseline_and_respect_the_box() {
        assert_eq!(bar_height(0.0, 28.0), 28.0 * 0.06);
        assert_eq!(bar_height(0.5, 28.0), 14.0);
        assert_eq!(bar_height(1.0, 28.0), 28.0);
        assert_eq!(bar_height(2.0, 28.0), 28.0);
        assert_eq!(bar_height(-1.0, 28.0), 28.0 * 0.06);
        assert_eq!(bar_height(f32::NAN, 28.0), 28.0 * 0.06);
    }

    #[test]
    fn pause_stops_the_clock_and_resume_carries_on() {
        let mut r = Recorder::new();
        let start = r.started;
        r.update(Msg::Tick(start + Duration::from_secs(2)));
        assert_eq!(r.elapsed(), Duration::from_secs(2));
        r.update(Msg::Pause);
        assert!(r.paused());
        // Ticks while paused don't move the clock, as Vencord's does not.
        r.update(Msg::Tick(start + Duration::from_secs(20)));
        assert_eq!(r.elapsed(), Duration::from_secs(2));
        r.update(Msg::Pause);
        assert!(!r.paused());
        // The pause's span is taken off the start so the clock carries on.
        let held = Instant::now().saturating_duration_since(start);
        assert!(r.started > start && r.started <= start + held + Duration::from_millis(50));
    }

    #[test]
    fn cancel_and_send_results() {
        let mut r = Recorder::new();
        assert_eq!(r.update(Msg::Cancel), Some(false));
        assert_eq!(r.update(Msg::Send), Some(true));
        // A tick keeps recording.
        let t = Instant::now();
        assert_eq!(r.update(Msg::Tick(t)), None);
    }

    #[test]
    fn preview_wave_samples_long_waveforms() {
        for length in 0..300 {
            let points: Vec<u8> = (0..length).map(|i| (i % 256) as u8).collect();
            let count = length.min(MAX_PREVIEW_BARS);
            let bars: Vec<f32> = (0..count)
                .map(|i| preview_level(&points, i, count))
                .collect();
            assert_eq!(bars.len(), count);
            assert!(bars.iter().all(|v| (0.0..=1.0).contains(v)));
        }
    }
}
