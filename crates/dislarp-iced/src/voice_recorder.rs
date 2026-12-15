//! Voice-recording bubble: pulsing red dot, live waveform, timer, cancel/send.
//!
//! Wired into the composer when the Voice Messages plugin is on: the
//! microphone button starts a capture (`voice_messages::Recording`), the
//! composer maps this bubble's messages to its events, and Send finishes
//! the recording and sends it as a Discord voice message.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use iced::widget::{canvas, container, row, text};
use iced::{
    Alignment, Color, Element, Length, Point, Rectangle, Renderer, Size, Subscription,
    Theme as IcedTheme, mouse,
};

use crate::{
    controls::{Kind, action},
    style,
    theme::Theme,
};

/// How many waveform bars the bubble's live waveform shows.
pub const BARS: usize = 36;
/// How often the recording's timer is asked to tick.
const TICK: Duration = Duration::from_millis(50);

/// A message the recording bubble's update understands.
#[derive(Debug, Clone)]
pub enum Msg {
    /// A tick, for the timer.
    Tick(Instant),
    /// A new level of the live waveform, from the mic input, 0.0..=1.0.
    Level(f32),
    /// The bubble's cancel button: stop recording without sending.
    Cancel,
    /// The bubble's send button: finish the recording.
    Send,
}

/// The recording bubble: its state, and the update that keeps the state.
#[derive(Debug, Clone)]
pub struct Recorder {
    started: Instant,
    now: Instant,
    levels: VecDeque<f32>, // newest at the back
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
        }
    }

    /// Returns Some(true) = send, Some(false) = cancel, None = keep recording.
    pub fn update(&mut self, msg: Msg) -> Option<bool> {
        match msg {
            Msg::Tick(t) => self.now = t,
            Msg::Level(l) => {
                self.levels.pop_front();
                self.levels.push_back(l.clamp(0.0, 1.0));
            }
            Msg::Cancel => return Some(false),
            Msg::Send => return Some(true),
        }
        None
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
        let elapsed = self.elapsed();
        let clock = text(Self::format_clock(elapsed)).size(14).color(theme.text);
        let dot = canvas(Dot {
            t: elapsed.as_secs_f32(),
            color: theme.danger,
        })
        .width(Length::Fixed(14.0))
        .height(Length::Fixed(14.0));
        let levels: Vec<f32> = self.levels.iter().copied().collect();
        let wave = canvas(Wave {
            levels,
            color: theme.text,
        })
        .width(Length::Fill)
        .height(Length::Fixed(28.0));
        let bubble = row![clock, dot, wave]
            .spacing(10)
            .align_y(Alignment::Center);
        let bubble = bubble.push(action(theme, "Cancel", Kind::Ghost, Some(Msg::Cancel)));
        let bubble = bubble.push(action(theme, "Send", Kind::Ghost, Some(Msg::Send)));
        let bubble_style = style::rounded(theme.chat, 22.0);
        container(bubble)
            .width(Length::Fill)
            .style(move |_| bubble_style)
            .into()
    }
}

struct Dot {
    t: f32,
    color: Color,
}
impl<Message> canvas::Program<Message> for Dot {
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
        let pulse = 0.5 + 0.5 * ((self.t * std::f32::consts::TAU * 0.9).sin());
        let c = frame.center();
        let radius: f32 = 7.0 * (0.8 + 0.2 * pulse);
        let path = canvas::Path::circle(c, radius);
        frame.fill(&path, self.color.scale_alpha(0.55 + 0.45 * pulse));
        vec![frame.into_geometry()]
    }
}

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
        let slot = bounds.width / self.levels.len() as f32;
        let bar_w = (slot * 0.55).max(2.0);
        for (i, l) in self.levels.iter().enumerate() {
            let h = (bounds.height * l.max(0.06)).min(bounds.height);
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
    fn cancel_and_send_results() {
        let mut r = Recorder::new();
        assert_eq!(r.update(Msg::Cancel), Some(false));
        assert_eq!(r.update(Msg::Send), Some(true));
        // A tick keeps recording.
        let t = Instant::now();
        assert_eq!(r.update(Msg::Tick(t)), None);
    }
}
