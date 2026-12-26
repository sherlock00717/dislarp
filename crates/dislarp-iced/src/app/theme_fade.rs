//! Crossfade from one captured frame while the new theme draws normally.

use std::time::{Duration, Instant};

use crate::widgets::{
    Pose,
    reveal::{Easing as KitEasing, transformation},
};
use dislarp_core::better_animations::{self, Easing, Phase, Surface, Timing};
use iced::{
    Color, Element, Length, Size, Task,
    advanced::{
        Renderer as _,
        image::{self, Renderer as _},
    },
    window,
};

use super::{App, Message};
use crate::ctx::Pref;

/// How long the old frame takes to go: BetterAnimations' Layers exit pacing
/// when the plugin is on, this otherwise.
const DURATION: Duration = Duration::from_millis(220);
const CAPTURE_TIMEOUT: Duration = Duration::from_millis(120);
// A retained frame is at most 16 MB of RGBA pixels before renderer upload.
const MAX_PIXELS: usize = 4_000_000;

#[derive(Default)]
pub(super) struct Transition {
    pending: Option<Capture>,
    fade: Option<Fade>,
    /// When the last theme fade started, in milliseconds since the epoch,
    /// for BetterAnimations' switch cooldown.
    last_switch_ms: Option<u64>,
}

#[derive(Clone, Copy)]
struct Capture {
    token: Instant,
    window: window::Id,
    frame: Size,
    scale: f32,
}

struct Fade {
    image: image::Handle,
    started: Instant,
    duration: Duration,
    easing: Option<Easing>,
    /// Layers' resolved exit pose (scale/slide) when the plugin's preset
    /// has one; the old frame fades with it over the new theme.
    pose: Option<(Pose, KitEasing)>,
    frame: Size,
    scale: f32,
}

/// The old frame's fade pacing: BetterAnimations' Layers exit duration and
/// easing when the plugin is on, [`DURATION`] and no easing otherwise. Both
/// values come from one resolver snapshot so a settings change between the
/// two lookups cannot pair one config's duration with another's curve.
fn fade_timing() -> Timing {
    better_animations::timing_or(DURATION, Surface::Layers, Phase::Exit)
}

/// How long the old frame takes to fade: BetterAnimations' Layers exit
/// pacing when the plugin is on, [`DURATION`] otherwise.
#[cfg(test)]
fn fade_duration() -> Duration {
    fade_timing().duration
}

/// The old frame's opacity at `elapsed` into a `duration` fade: sampled with
/// BetterAnimations' Layers exit easing when the plugin is on, the native
/// ease-out square otherwise.
fn fade_opacity(elapsed: Duration, duration: Duration, easing: Option<&Easing>) -> f32 {
    if duration.is_zero() {
        return 0.0;
    }
    let t = (elapsed.as_secs_f32() / duration.as_secs_f32()).clamp(0.0, 1.0);
    match easing {
        Some(easing) => (1.0 - easing.sample(t)).clamp(0.0, 1.0),
        None => (1.0 - t) * (1.0 - t),
    }
}

impl Transition {
    pub(super) fn finish_fade(&mut self, started: Instant) {
        if self
            .fade
            .as_ref()
            .is_some_and(|fade| fade.started == started)
        {
            self.fade = None;
        }
    }

    pub(super) fn view(&self) -> Option<Element<'_, Message>> {
        let fade = self.fade.as_ref()?;
        Some(
            crate::widgets::gauge(Duration::from_millis(16), move |renderer, bounds| {
                let elapsed = fade.started.elapsed();
                let (opacity, pose) = match fade.pose {
                    Some((pose, easing)) => {
                        let t = if fade.duration.is_zero() {
                            1.0
                        } else {
                            (elapsed.as_secs_f32() / fade.duration.as_secs_f32()).clamp(0.0, 1.0)
                        };
                        let openness = 1.0 - easing.sample(t);
                        let pose = pose.at(openness);
                        (pose.opacity, Some(pose))
                    }
                    None => (
                        fade_opacity(elapsed, fade.duration, fade.easing.as_ref()),
                        None,
                    ),
                };
                if opacity > 0.0 {
                    let draw = |renderer: &mut iced::Renderer| {
                        renderer.draw_image(
                            image::Image::from(&fade.image).opacity(opacity),
                            bounds,
                            bounds,
                        );
                    };
                    match pose.filter(|pose| !pose.is_shown()) {
                        Some(pose) => {
                            let transform = transformation(bounds, pose);
                            renderer.with_transformation(transform, draw);
                        }
                        None => draw(renderer),
                    }
                }
            })
            .height(Length::Fill)
            .into(),
        )
    }
}

impl App {
    #[cfg(test)]
    pub(crate) fn finish_headless_theme_capture(&mut self) {
        if let Some(capture) = &self.theme_fade.pending {
            let _ = self.update(Message::ThemeCaptured(capture.token, None));
        }
    }

    fn transition_window(&self) -> Option<window::Id> {
        let frame = self.shell.frame;
        let scale = self.device_scale();
        self.shell.window.filter(|_| {
            frame.width > 0.0
                && frame.height > 0.0
                && frame.width * frame.height * scale * scale <= MAX_PIXELS as f32
                && !self.shell.minimized
                && !self.layout.reduced_motion()
                && !self.protected()
        })
    }

    pub(super) fn capture_theme_transition(&mut self) -> Option<Task<Message>> {
        let window = self.transition_window()?;
        if self.wanted_theme().id == self.theme.id {
            return None;
        }
        if self.theme_fade.pending.is_some() {
            return Some(Task::none());
        }
        // BetterAnimations' switch cooldown: a theme switched again inside
        // it goes straight to the new look rather than overlap fades.
        if !crate::shell::switch_ready(
            self.theme_fade.last_switch_ms,
            dislarp_core::clock::now_ms(),
        ) {
            return None;
        }

        // Keep the old palette until iced captures its rendered frame. The
        // timeout still applies the choice if the window cannot be captured.
        let token = Instant::now();
        self.theme_fade.pending = Some(Capture {
            token,
            window,
            frame: self.shell.frame,
            scale: self.device_scale(),
        });
        Some(Task::batch([
            window::screenshot(window).map(move |shot| Message::ThemeCaptured(token, Some(shot))),
            crate::after(CAPTURE_TIMEOUT, Message::ThemeCaptured(token, None)),
        ]))
    }

    pub(super) fn finish_theme_transition(
        &mut self,
        token: Instant,
        screenshot: Option<window::Screenshot>,
    ) -> Task<Message> {
        let Some(capture) = self
            .theme_fade
            .pending
            .filter(|capture| capture.token == token)
        else {
            return Task::none();
        };

        let task = self.changed(Pref::Theme);
        self.theme_applied();
        if let Some(shot) = screenshot
            && self.transition_window() == Some(capture.window)
            && self.shell.frame == capture.frame
            && self.device_scale() == capture.scale
            && shot.size.width > 0
            && shot.size.height > 0
            && u64::from(shot.size.width) * u64::from(shot.size.height) <= MAX_PIXELS as u64
            && shot.rgba.len() == shot.size.width as usize * shot.size.height as usize * 4
        {
            let started = Instant::now();
            let timing = fade_timing();
            let spec = better_animations::enabled()
                .then(|| {
                    crate::theme_transition::surface_reveal_spec(
                        Surface::Layers,
                        capture.frame.width,
                        capture.frame.height,
                        Color::TRANSPARENT,
                    )
                })
                .flatten();
            let duration = spec.map_or(timing.duration, |spec| spec.exit_duration);
            self.theme_fade.last_switch_ms = Some(dislarp_core::clock::now_ms());
            self.theme_fade.fade = Some(Fade {
                image: image::Handle::from_rgba(
                    shot.size.width,
                    shot.size.height,
                    native(shot.rgba),
                ),
                started,
                duration,
                easing: timing.easing,
                pose: spec.map(|spec| (spec.exit, spec.exit_easing)),
                frame: self.shell.frame,
                scale: self.device_scale(),
            });
            return Task::batch([
                task,
                crate::after(duration, Message::ThemeFadeFinished(started)),
            ]);
        }
        task
    }

    pub(super) fn check_theme_transition(&mut self) {
        if let Some(fade) = &self.theme_fade.fade
            && (fade.frame != self.shell.frame
                || fade.scale != self.device_scale()
                || self.transition_window().is_none())
        {
            self.theme_fade.fade = None;
        }
    }
}

/// A screenshot's pixels as the renderer takes an `Rgba` handle's: wgpu
/// takes RGBA, but tiny-skia takes its own premultiplied BGRA, which its
/// screenshot gave with red and blue swapped.
fn native(rgba: bytes::Bytes) -> bytes::Bytes {
    if crate::renderer::gpu() {
        return rgba;
    }
    let mut pixels = Vec::from(rgba);
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    pixels.into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{Section, ThemeEvent, appearance_event};

    #[test]
    fn settings_theme_switch_keeps_the_old_frame_until_capture_and_releases_it() {
        let (mut app, _folder) = crate::tests::preview();
        let _ = app.open_settings(Section::Appearance);
        let old_id = app.theme.id.clone();
        let _ = app.update(appearance_event(ThemeEvent::Choose("nord".into())));
        assert_eq!(app.theme.id, old_id);

        let token = app
            .theme_fade
            .pending
            .as_ref()
            .expect("capture requested")
            .token;
        // Red, as tiny-skia's screenshot gives it.
        let screenshot = window::Screenshot::new(vec![255, 0, 0, 255], Size::new(1, 1), 1.0);
        let _ = app.update(Message::ThemeCaptured(token, Some(screenshot)));
        assert_eq!(app.theme.id, "nord");
        let started = app
            .theme_fade
            .fade
            .as_ref()
            .expect("frame retained")
            .started;
        let image::Handle::Rgba { pixels, .. } = &app.theme_fade.fade.as_ref().unwrap().image
        else {
            panic!("the frame's own pixels");
        };
        assert_eq!(&pixels[..], [0, 0, 255, 255], "tiny-skia's BGRA, still red");
        let _ = app.update(Message::ThemeCaptured(token, None));
        assert!(app.theme_fade.fade.is_some(), "late timeout ignored");

        let _ = app.update(Message::ThemeFadeFinished(started));
        assert!(app.theme_fade.fade.is_none());
    }

    #[test]
    fn the_fade_is_the_plugins_layers_exit_pacing_only_while_the_plugin_is_on() {
        let _guard = crate::tests::APP_START_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        better_animations::set_enabled(false);
        assert_eq!(fade_duration(), DURATION);
        assert!(better_animations::easing_for(Surface::Layers, Phase::Exit).is_none());

        better_animations::set_enabled(true);
        let resolved = better_animations::resolve(
            &better_animations::settings(),
            Surface::Layers,
            Phase::Exit,
        )
        .expect("the default Layers module has a pack animation");
        assert_eq!(
            fade_duration(),
            Duration::from_millis(u64::from(resolved.config.duration))
        );
        assert_eq!(fade_timing().easing, Some(resolved.config.easing));
        assert!(better_animations::easing_for(Surface::Layers, Phase::Exit).is_some());
        better_animations::set_enabled(false);
    }

    #[test]
    fn the_fade_opacity_keeps_the_native_ease_out_square_when_the_plugin_is_off() {
        let half = Duration::from_millis(110);
        let full = Duration::from_millis(220);
        assert!((fade_opacity(Duration::ZERO, full, None) - 1.0).abs() < 1e-6);
        assert!((fade_opacity(half, full, None) - 0.25).abs() < 1e-6);
        assert_eq!(fade_opacity(full, full, None), 0.0);
        assert_eq!(fade_opacity(full * 2, full, None), 0.0);
        assert_eq!(fade_opacity(half, Duration::ZERO, None), 0.0);
        // With an easing the curve is the plugin's, sampled on the same t.
        let linear = Easing::Linear;
        assert!((fade_opacity(half, full, Some(&linear)) - 0.5).abs() < 1e-6);
    }

    #[test]
    fn the_theme_fade_takes_the_layers_preset_pose_when_the_plugin_is_on() {
        let _guard = crate::tests::APP_START_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        better_animations::set_enabled(false);
        assert!(
            crate::theme_transition::surface_reveal_spec(
                Surface::Layers,
                800.0,
                600.0,
                Color::TRANSPARENT,
            )
            .is_none()
        );

        better_animations::set(better_animations::Settings::default());
        better_animations::set_enabled(true);
        let spec = crate::theme_transition::surface_reveal_spec(
            Surface::Layers,
            800.0,
            600.0,
            Color::TRANSPARENT,
        )
        .expect("Layers preset");
        assert_eq!(spec.exit_duration, fade_duration());
        assert!(
            !spec.exit.is_shown(),
            "the default Layers scale preset gives the old frame a pose"
        );
        assert_ne!(spec.exit.scale, 1.0);
        better_animations::set_enabled(false);
    }
}
