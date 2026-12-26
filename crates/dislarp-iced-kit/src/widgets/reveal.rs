//! A surface that opens and closes with a pose: it slides, scales, fades
//! and softens as it appears or leaves, paced by a caller's duration and
//! easing. Nothing here reads a theme or the app's settings: the caller
//! hands in a [`RevealSpec`], so a surface's motion can follow
//! BetterAnimations, the built-in theme, or a reduced-motion fallback
//! without this crate knowing which.
//!
//! A wrapper is a [`Wrap`] with [`Hooks`]: it leaves the child's layout,
//! size and hit target alone and only changes how the child is drawn while
//! a phase runs. Opening and resting, the child gets events, pointer looks,
//! focus operations and overlays as usual; closing, it gets none of them
//! and is not drawn once its exit completes. A closing wrapper with a
//! completion message ([`reveal_gone`]) publishes it exactly once, when
//! the exit has finished.
//!
//! Iced has no group opacity or backdrop blur, so [`Pose::opacity`] and
//! [`Pose::blur`] are approximated by veiling the surface in `ground`, the
//! colour behind it ([`Pose::veil`], [`blur_opacity`]). A spec with a
//! transparent `ground` still slides and scales, but its fades are
//! invisible.

use std::time::{Duration, Instant};

use iced::{
    Color, Element, Rectangle, Transformation, Vector,
    advanced::{Renderer as _, Shell, widget::Operation},
    mouse, window,
};

use super::{At, Hooks, Inner, Renderer, Wrap, motion::cover};

/// How long a reveal takes when the caller does not say.
pub const DEFAULT_DURATION: Duration = Duration::from_millis(180);

/// A blur radius at or above which [`blur_opacity`] reaches its floor.
pub const BLUR_FULL: f32 = 24.0;

/// How opaque a fully blurred surface is still drawn.
pub const BLUR_FLOOR: f32 = 0.5;

/// Where a surface starts from, or moves toward, on its way in or out.
///
/// `Top` places the surface above its resting place (it slides down into
/// place); `Bottom` places it below (it slides up). `Left` and `Right` are
/// the horizontal edges. `Center` has no offset.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Origin {
    Top,
    Bottom,
    Left,
    Right,
    #[default]
    Center,
}

impl Origin {
    /// The translation of a surface `distance` pixels from its resting
    /// place in this direction, at progress 0.
    pub fn offset(self, distance: f32) -> Vector {
        match self {
            Origin::Top => Vector::new(0.0, -distance),
            Origin::Bottom => Vector::new(0.0, distance),
            Origin::Left => Vector::new(-distance, 0.0),
            Origin::Right => Vector::new(distance, 0.0),
            Origin::Center => Vector::ZERO,
        }
    }
}

/// A bezier easing's direction.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BezierMode {
    In,
    #[default]
    Out,
    InOut,
}

/// A bezier easing's curve family.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum EasingStyle {
    Sine,
    #[default]
    Quad,
    Cubic,
    Quart,
    Quint,
    Circ,
    Expo,
    Bounce,
}

/// A pure easing curve, matching BetterAnimations' shapes so the app can
/// map its resolved easing one to one without this crate depending on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Easing {
    Linear,
    Ease,
    Back {
        overshoot: f32,
    },
    Elastic {
        amplitude: f32,
        period: f32,
    },
    Steps {
        amount: u32,
    },
    Bezier {
        mode: BezierMode,
        style: EasingStyle,
    },
}

impl Default for Easing {
    fn default() -> Self {
        Self::Ease
    }
}

impl Easing {
    /// A quadratic ease-out: fast to start, settling gently.
    pub const EASE_OUT: Self = Self::Bezier {
        mode: BezierMode::Out,
        style: EasingStyle::Quad,
    };

    /// A quadratic ease-in: slow to start, arriving quickly.
    pub const EASE_IN: Self = Self::Bezier {
        mode: BezierMode::In,
        style: EasingStyle::Quad,
    };

    /// A quadratic ease-in-out.
    pub const EASE_IN_OUT: Self = Self::Bezier {
        mode: BezierMode::InOut,
        style: EasingStyle::Quad,
    };

    /// The eased progress for `t` in 0..=1. Every curve returns 0 at 0 and
    /// 1 at 1; `Back` and `Elastic` overshoot in between.
    pub fn sample(&self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        match *self {
            Easing::Linear => t,
            Easing::Ease => t * t * (3.0 - 2.0 * t),
            Easing::Back { overshoot } => {
                let c1 = overshoot.clamp(1.0, 10.0);
                let c3 = c1 + 1.0;
                let p = t - 1.0;
                1.0 + c3 * p * p * p + c1 * p * p
            }
            Easing::Elastic { amplitude, period } => {
                if t == 0.0 || t == 1.0 {
                    return t;
                }
                let amplitude = amplitude.clamp(1.0, 10.0);
                let period = period.clamp(0.1, 2.0);
                let s = period / 4.0;
                amplitude
                    * 2.0_f32.powf(-10.0 * t)
                    * ((t - s) * std::f32::consts::TAU / period).sin()
                    + 1.0
            }
            Easing::Steps { amount } => {
                let amount = amount.clamp(1, 100) as f32;
                if t >= 1.0 {
                    1.0
                } else {
                    (t * amount).floor() / amount
                }
            }
            Easing::Bezier { mode, style } => match mode {
                BezierMode::In => ease_style(style, t),
                BezierMode::Out => 1.0 - ease_style(style, 1.0 - t),
                BezierMode::InOut => {
                    if t < 0.5 {
                        ease_style(style, t * 2.0) / 2.0
                    } else {
                        1.0 - ease_style(style, (1.0 - t) * 2.0) / 2.0
                    }
                }
            },
        }
    }
}

fn ease_style(style: EasingStyle, t: f32) -> f32 {
    match style {
        EasingStyle::Sine => 1.0 - (t * std::f32::consts::FRAC_PI_2).cos(),
        EasingStyle::Quad => t * t,
        EasingStyle::Cubic => t * t * t,
        EasingStyle::Quart => t * t * t * t,
        EasingStyle::Quint => t * t * t * t * t,
        EasingStyle::Circ => 1.0 - (1.0 - t * t).max(0.0).sqrt(),
        EasingStyle::Expo => {
            if t == 0.0 {
                0.0
            } else {
                2.0_f32.powf(10.0 * t - 10.0)
            }
        }
        EasingStyle::Bounce => {
            let n1 = 7.5625;
            let d1 = 2.75;
            let mut x = t;
            if x < 1.0 / d1 {
                n1 * x * x
            } else if x < 2.0 / d1 {
                x -= 1.5 / d1;
                n1 * x * x + 0.75
            } else if x < 2.5 / d1 {
                x -= 2.25 / d1;
                n1 * x * x + 0.9375
            } else {
                x -= 2.625 / d1;
                n1 * x * x + 0.984_375
            }
        }
    }
}

/// A surface's visual pose relative to its resting place: how far it is
/// translated, how much it is scaled about its centre, its opacity and its
/// blur radius.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub offset: Vector,
    pub scale: f32,
    pub opacity: f32,
    pub blur: f32,
}

impl Default for Pose {
    fn default() -> Self {
        Self::SHOWN
    }
}

impl Pose {
    /// The resting pose: no offset, full scale, opaque and sharp.
    pub const SHOWN: Self = Self {
        offset: Vector::ZERO,
        scale: 1.0,
        opacity: 1.0,
        blur: 0.0,
    };

    /// A surface that is fully transparent at progress 0.
    pub fn fade() -> Self {
        Self {
            opacity: 0.0,
            ..Self::SHOWN
        }
    }

    /// A surface that starts `distance` pixels toward `origin`.
    pub fn slide(origin: Origin, distance: f32) -> Self {
        Self {
            offset: origin.offset(distance),
            ..Self::SHOWN
        }
    }

    /// A surface translated by `(x, y)` at progress 0.
    pub fn translated(x: f32, y: f32) -> Self {
        Self {
            offset: Vector::new(x, y),
            ..Self::SHOWN
        }
    }

    /// This pose at `openness`: 0 is this pose, 1 is [`Pose::SHOWN`].
    /// Overshoot from a springy easing is kept for offset and scale while
    /// opacity and blur are clamped to sensible ranges.
    pub fn at(self, openness: f32) -> Self {
        let p = openness;
        Self {
            offset: self.offset * (1.0 - p),
            scale: self.scale + (1.0 - self.scale) * p,
            opacity: (self.opacity + (1.0 - self.opacity) * p).clamp(0.0, 1.0),
            blur: (self.blur * (1.0 - p)).max(0.0),
        }
    }

    /// How much of `ground` covers the surface to approximate its opacity
    /// and blur: 0 at rest, 1 fully veiled.
    pub fn veil(self) -> f32 {
        let alpha = self.opacity.clamp(0.0, 1.0) * blur_opacity(self.blur);
        (1.0 - alpha).clamp(0.0, 1.0)
    }

    /// Whether this pose can be drawn without a transformation or a veil.
    pub fn is_shown(self) -> bool {
        self.offset.x.abs() < 1e-4
            && self.offset.y.abs() < 1e-4
            && (self.scale - 1.0).abs() < 1e-4
            && (self.opacity - 1.0).abs() < 1e-4
            && self.blur.abs() < 1e-4
    }
}

/// Opacity at `progress` from 0 (hidden) to 1 (shown).
pub fn fade(progress: f32) -> f32 {
    progress.clamp(0.0, 1.0)
}

/// Translation at `progress` for a surface that starts `distance` pixels
/// toward `origin`: zero at 1.
pub fn slide(origin: Origin, distance: f32, progress: f32) -> Vector {
    origin.offset(distance) * (1.0 - progress)
}

/// Scale at `progress` for a surface that starts at `from`: 1 at 1.
pub fn scale(from: f32, progress: f32) -> f32 {
    from + (1.0 - from) * progress
}

/// Remaining blur radius at `progress` for a surface that starts blurred
/// by `max_blur`: zero at 1.
pub fn blur(max_blur: f32, progress: f32) -> f32 {
    (max_blur * (1.0 - progress)).max(0.0)
}

/// Opacity used to approximate a backdrop blur of `blur` pixels: 1 when
/// sharp, falling linearly to [`BLUR_FLOOR`] at [`BLUR_FULL`] and beyond.
/// Iced has no group blur, so a blurred surface lets its ground show
/// through instead of blurring it.
pub fn blur_opacity(blur: f32) -> f32 {
    if blur <= 0.0 {
        return 1.0;
    }
    1.0 - (1.0 - BLUR_FLOOR) * (blur / BLUR_FULL).min(1.0)
}

/// How open a surface is `elapsed` into a `duration` move from `from` to
/// `to` with `easing`. A zero duration is instant.
pub fn progress(from: f32, to: f32, duration: Duration, easing: Easing, elapsed: Duration) -> f32 {
    if duration.is_zero() {
        return to;
    }
    let t = (elapsed.as_secs_f32() / duration.as_secs_f32()).clamp(0.0, 1.0);
    if t >= 1.0 {
        return to;
    }
    from + (to - from) * easing.sample(t)
}

/// The wait before `order`'s animation starts: `base` plus `order` times
/// `stagger`, saturating rather than overflowing.
pub fn stagger_delay(base: Duration, stagger: Duration, order: u32) -> Duration {
    base.saturating_add(stagger.saturating_mul(order))
}

/// The renderer transformation that draws `bounds` in `pose`: scaled about
/// the bounds' centre, then translated by the pose's offset.
pub fn transformation(bounds: Rectangle, pose: Pose) -> Transformation {
    let centre = bounds.center();
    Transformation::translate(pose.offset.x, pose.offset.y)
        * Transformation::translate(centre.x, centre.y)
        * Transformation::scale(pose.scale)
        * Transformation::translate(-centre.x, -centre.y)
}

/// How a surface reveals: its enter and exit poses, how long each takes
/// and how they are eased, an optional stagger, and the ground colour its
/// opacity and blur veils are painted in.
///
/// By default a surface fades in over [`DEFAULT_DURATION`] with an
/// ease-out and fades out the same way. The builders that set a pose or a
/// pace ([`RevealSpec::slide`], [`RevealSpec::scale`],
/// [`RevealSpec::opacity`], [`RevealSpec::blur`],
/// [`RevealSpec::duration`], [`RevealSpec::easing`]) apply to both phases
/// so enter and exit mirror each other; use the `enter_*`/`exit_*` methods
/// to set them apart.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RevealSpec {
    /// The pose at the start of entering; the surface settles to
    /// [`Pose::SHOWN`].
    pub enter: Pose,
    /// The pose reached at the end of leaving; the surface starts from
    /// [`Pose::SHOWN`].
    pub exit: Pose,
    pub enter_duration: Duration,
    pub exit_duration: Duration,
    pub enter_easing: Easing,
    pub exit_easing: Easing,
    /// Wait before a phase starts.
    pub delay: Duration,
    /// Extra wait per [`RevealSpec::order`], for staggered lists.
    pub stagger: Duration,
    /// This surface's place in a stagger, starting at 0.
    pub order: u32,
    /// The colour behind the surface, used to veil its opacity and blur.
    pub ground: Color,
}

impl Default for RevealSpec {
    fn default() -> Self {
        Self {
            enter: Pose::fade(),
            exit: Pose::fade(),
            enter_duration: DEFAULT_DURATION,
            exit_duration: DEFAULT_DURATION,
            enter_easing: Easing::EASE_OUT,
            exit_easing: Easing::EASE_OUT,
            delay: Duration::ZERO,
            stagger: Duration::ZERO,
            order: 0,
            ground: Color::TRANSPARENT,
        }
    }
}

impl RevealSpec {
    /// Defaults: fade in and out over [`DEFAULT_DURATION`], eased out.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets both phases' duration.
    pub fn duration(mut self, duration: Duration) -> Self {
        self.enter_duration = duration;
        self.exit_duration = duration;
        self
    }

    pub fn enter_duration(mut self, duration: Duration) -> Self {
        self.enter_duration = duration;
        self
    }

    pub fn exit_duration(mut self, duration: Duration) -> Self {
        self.exit_duration = duration;
        self
    }

    /// Sets both phases' easing.
    pub fn easing(mut self, easing: Easing) -> Self {
        self.enter_easing = easing;
        self.exit_easing = easing;
        self
    }

    pub fn enter_easing(mut self, easing: Easing) -> Self {
        self.enter_easing = easing;
        self
    }

    pub fn exit_easing(mut self, easing: Easing) -> Self {
        self.exit_easing = easing;
        self
    }

    /// Sets both phases' pose.
    pub fn pose(mut self, pose: Pose) -> Self {
        self.enter = pose;
        self.exit = pose;
        self
    }

    pub fn enter_pose(mut self, pose: Pose) -> Self {
        self.enter = pose;
        self
    }

    pub fn exit_pose(mut self, pose: Pose) -> Self {
        self.exit = pose;
        self
    }

    /// Sets both phases' translation from `origin` by `distance` pixels at
    /// progress 0.
    pub fn slide(mut self, origin: Origin, distance: f32) -> Self {
        let offset = origin.offset(distance);
        self.enter.offset = offset;
        self.exit.offset = offset;
        self
    }

    /// Sets both phases' translation offset at progress 0.
    pub fn offset(mut self, x: f32, y: f32) -> Self {
        let offset = Vector::new(x, y);
        self.enter.offset = offset;
        self.exit.offset = offset;
        self
    }

    /// Sets both phases' scale at progress 0.
    pub fn scale(mut self, from: f32) -> Self {
        self.enter.scale = from;
        self.exit.scale = from;
        self
    }

    /// Sets both phases' opacity at progress 0.
    pub fn opacity(mut self, from: f32) -> Self {
        self.enter.opacity = from;
        self.exit.opacity = from;
        self
    }

    /// Sets both phases' blur radius at progress 0.
    pub fn blur(mut self, radius: f32) -> Self {
        self.enter.blur = radius;
        self.exit.blur = radius;
        self
    }

    /// Sets the wait before either phase starts.
    pub fn delay(mut self, delay: Duration) -> Self {
        self.delay = delay;
        self
    }

    /// Sets the per-order wait and this surface's place in it.
    pub fn stagger(mut self, stagger: Duration, order: u32) -> Self {
        self.stagger = stagger;
        self.order = order;
        self
    }

    /// Sets this surface's place in a stagger.
    pub fn order(mut self, order: u32) -> Self {
        self.order = order;
        self
    }

    /// Sets the colour behind the surface, used to veil opacity and blur.
    pub fn ground(mut self, ground: Color) -> Self {
        self.ground = ground;
        self
    }

    /// How long to wait before this surface's phase starts.
    pub fn delay_for(&self) -> Duration {
        stagger_delay(self.delay, self.stagger, self.order)
    }

    /// How long the phase for `showing` takes.
    pub fn duration_for(&self, showing: bool) -> Duration {
        if showing {
            self.enter_duration
        } else {
            self.exit_duration
        }
    }

    /// The easing of the phase for `showing`.
    pub fn easing_for(&self, showing: bool) -> Easing {
        if showing {
            self.enter_easing
        } else {
            self.exit_easing
        }
    }

    /// The pose at openness 0 of the phase for `showing`.
    pub fn starting_pose(&self, showing: bool) -> Pose {
        if showing { self.enter } else { self.exit }
    }
}

#[derive(Default)]
struct RevealState {
    /// Whether a build has reconciled this state with its spec yet.
    initialized: bool,
    /// The target last seen: true open, false closed.
    target: bool,
    /// Openness at the start of the current phase and where it is going.
    from: f32,
    to: f32,
    /// Openness at the last update or settle, for draws between updates.
    progress: f32,
    /// When the current phase started; empty once settled or instant.
    start: Option<Instant>,
    /// The current phase's wait and motion, captured when it started.
    delay: Duration,
    duration: Duration,
    easing: Easing,
    /// Whether a closing has already announced itself, or there is nothing
    /// to announce (it is opening or was never open).
    gone: bool,
}

struct Reveal<M> {
    shown: bool,
    spec: RevealSpec,
    /// What to publish once an exit has finished, taken once.
    gone: Option<M>,
}

impl<M> Reveal<M> {
    /// Reconciles the target with `state` at `now`, starting a phase when
    /// the target changed. A phase that starts mid-flight keeps the
    /// openness it already had, so reopening while closing does not jump.
    fn reconcile(&self, state: &mut RevealState, now: Instant) {
        if !state.initialized {
            state.initialized = true;
            state.target = self.shown;
            if self.shown {
                state.from = 0.0;
                state.progress = 0.0;
                self.begin(state, now);
            } else {
                state.from = 0.0;
                state.to = 0.0;
                state.progress = 0.0;
                state.start = None;
                state.gone = true;
            }
            return;
        }
        if state.target == self.shown {
            return;
        }
        let current = self.openness(state, now).clamp(0.0, 1.0);
        state.target = self.shown;
        state.from = current;
        state.progress = current;
        self.begin(state, now);
    }

    fn begin(&self, state: &mut RevealState, now: Instant) {
        let showing = self.shown;
        state.to = f32::from(showing);
        state.duration = self.spec.duration_for(showing);
        state.easing = self.spec.easing_for(showing);
        state.delay = self.spec.delay_for();
        state.start = Some(now);
        state.gone = showing;
    }

    /// How open the surface is at `now`, from 0 (leaving pose) to 1
    /// (resting pose); overshoot from the easing can leave 0..=1.
    fn openness(&self, state: &RevealState, now: Instant) -> f32 {
        if !state.initialized {
            return f32::from(self.shown);
        }
        let Some(start) = state.start else {
            return state.progress;
        };
        let elapsed = now.saturating_duration_since(start);
        if elapsed < state.delay {
            return state.from;
        }
        progress(
            state.from,
            state.to,
            state.duration,
            state.easing,
            elapsed - state.delay,
        )
    }

    /// Settles the current phase at `now` if its wait and duration have
    /// run out, returning whether it did.
    fn settle(&self, state: &mut RevealState, now: Instant) -> bool {
        let Some(start) = state.start else {
            return false;
        };
        if now.saturating_duration_since(start) < state.delay.saturating_add(state.duration) {
            return false;
        }
        state.progress = state.to;
        state.start = None;
        true
    }

    /// The completion message once a closing phase has finished, taken
    /// once; nothing while opening, animating or already announced.
    fn finish(&mut self, state: &mut RevealState, now: Instant) -> Option<M> {
        let settled = self.settle(state, now);
        if !state.initialized || state.target {
            return None;
        }
        if !settled && state.start.is_some() {
            return None;
        }
        if state.gone {
            return None;
        }
        state.gone = true;
        self.gone.take()
    }
}

/// `child` revealed according to `spec`: it enters when `shown` is true
/// and leaves when it becomes false. While leaving it takes no input and
/// is not drawn once its exit completes; it says nothing then (see
/// [`reveal_gone`]).
pub fn reveal<'a, M: 'a>(
    child: impl Into<Element<'a, M>>,
    shown: bool,
    spec: RevealSpec,
) -> Element<'a, M> {
    Wrap::new(
        child,
        Reveal {
            shown,
            spec,
            gone: None,
        },
    )
    .into()
}

/// Like [`reveal`], and once a closing has finished drawing it publishes
/// `gone` once, for the app to remove the surface.
pub fn reveal_gone<'a, M: 'a>(
    child: impl Into<Element<'a, M>>,
    shown: bool,
    spec: RevealSpec,
    gone: M,
) -> Element<'a, M> {
    Wrap::new(
        child,
        Reveal {
            shown,
            spec,
            gone: Some(gone),
        },
    )
    .into()
}

fn redraw_time(event: &iced::Event) -> Option<Instant> {
    match event {
        iced::Event::Window(window::Event::RedrawRequested(now)) => Some(*now),
        _ => None,
    }
}

impl<M> Hooks<M> for Reveal<M> {
    type State = RevealState;

    fn diff(&self, state: &mut RevealState) {
        self.reconcile(state, Instant::now());
    }

    fn update(
        &mut self,
        state: &mut RevealState,
        event: &iced::Event,
        _at: At,
        shell: &mut Shell<'_, M>,
        child: &mut Inner<'_, '_, M>,
    ) {
        let now = redraw_time(event).unwrap_or_else(Instant::now);
        self.reconcile(state, now);
        state.progress = self.openness(state, now);
        if let Some(gone) = self.finish(state, now) {
            shell.publish(gone);
        }
        // Redraws only while a phase is still running.
        if state.start.is_some() {
            shell.request_redraw();
        }
        // Closing or hidden, the child gets no pointer or key input.
        if state.target {
            child.update(shell);
        }
    }

    fn interaction(
        &self,
        state: &RevealState,
        _at: At,
        child: mouse::Interaction,
    ) -> mouse::Interaction {
        let showing = if state.initialized {
            state.target
        } else {
            self.shown
        };
        if showing {
            child
        } else {
            mouse::Interaction::None
        }
    }

    fn overlays(&self) -> bool {
        // The child's tooltips are not offered while it is leaving or gone.
        self.shown
    }

    fn operate(
        &mut self,
        state: &mut RevealState,
        operation: &mut dyn Operation,
        child: &mut dyn FnMut(&mut dyn Operation),
    ) {
        let showing = if state.initialized {
            state.target
        } else {
            self.shown
        };
        if showing {
            child(operation);
        }
    }

    fn draw(
        &self,
        state: &RevealState,
        renderer: &mut Renderer,
        at: At,
        child: &mut dyn FnMut(&mut Renderer),
    ) {
        let now = Instant::now();
        let openness = self.openness(state, now);
        if openness <= 0.0 {
            return;
        }
        let showing = if state.initialized {
            state.target
        } else {
            self.shown
        };
        let pose = self.spec.starting_pose(showing).at(openness);
        if pose.is_shown() {
            child(renderer);
            return;
        }
        let transform = transformation(at.child, pose);
        renderer.with_transformation(transform, |renderer| child(renderer));
        let veil = pose.veil();
        if veil > 0.0 && self.spec.ground.a > 0.0 {
            let moved = at.child * transform;
            cover(renderer, moved, at.viewport, self.spec.ground, veil);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced::{Point, Size};

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn fade_is_clamped_opacity() {
        assert_eq!(fade(0.0), 0.0);
        assert_eq!(fade(0.5), 0.5);
        assert_eq!(fade(1.0), 1.0);
        assert_eq!(fade(-1.0), 0.0);
        assert_eq!(fade(2.0), 1.0);
    }

    #[test]
    fn slide_translates_from_the_origin_toward_rest() {
        assert_eq!(
            slide(Origin::Bottom, 20.0, 0.0),
            Vector::new(0.0, 20.0),
            "below at the start"
        );
        assert_eq!(slide(Origin::Bottom, 20.0, 0.5), Vector::new(0.0, 10.0));
        assert_eq!(slide(Origin::Bottom, 20.0, 1.0), Vector::ZERO);
        assert_eq!(slide(Origin::Top, 12.0, 0.0), Vector::new(0.0, -12.0));
        assert_eq!(slide(Origin::Left, 12.0, 0.0), Vector::new(-12.0, 0.0));
        assert_eq!(slide(Origin::Right, 12.0, 0.0), Vector::new(12.0, 0.0));
        assert_eq!(slide(Origin::Center, 12.0, 0.0), Vector::ZERO);
        assert_eq!(Origin::Bottom.offset(8.0), Vector::new(0.0, 8.0));
        assert_eq!(
            Pose::slide(Origin::Right, 10.0).offset,
            Vector::new(10.0, 0.0)
        );
    }

    #[test]
    fn scale_grows_from_its_start_to_rest() {
        assert_eq!(scale(0.8, 0.0), 0.8);
        assert!(close(scale(0.8, 0.5), 0.9));
        assert_eq!(scale(0.8, 1.0), 1.0);
        assert_eq!(scale(1.0, 0.5), 1.0);
        assert_eq!(scale(1.2, 0.0), 1.2);
    }

    #[test]
    fn blur_fades_to_zero_and_opacity_approximates_it() {
        assert_eq!(blur(12.0, 0.0), 12.0);
        assert_eq!(blur(12.0, 0.5), 6.0);
        assert_eq!(blur(12.0, 1.0), 0.0);
        assert_eq!(blur(12.0, 2.0), 0.0);
        assert_eq!(blur_opacity(0.0), 1.0);
        let soft = blur_opacity(12.0);
        assert!(soft < 1.0 && soft > BLUR_FLOOR, "{soft}");
        assert_eq!(blur_opacity(BLUR_FULL * 2.0), BLUR_FLOOR);
        assert!(blur_opacity(6.0) > blur_opacity(12.0));
        assert_eq!(Pose::SHOWN.veil(), 0.0);
        let faded = Pose {
            opacity: 0.5,
            ..Pose::SHOWN
        };
        assert_eq!(faded.veil(), 0.5);
        let hidden = Pose {
            opacity: 0.0,
            ..Pose::SHOWN
        };
        assert_eq!(hidden.veil(), 1.0);
        let blurred = Pose {
            blur: BLUR_FULL,
            ..Pose::SHOWN
        };
        assert_eq!(blurred.veil(), 1.0 - BLUR_FLOOR);
    }

    #[test]
    fn pose_interpolates_toward_the_resting_pose_and_clamps_opacity() {
        let start = Pose {
            offset: Vector::new(0.0, 16.0),
            scale: 0.9,
            opacity: 0.0,
            blur: 8.0,
        };
        assert_eq!(start.at(0.0), start);
        let mid = start.at(0.5);
        assert!(close(mid.offset.y, 8.0));
        assert!(close(mid.scale, 0.95));
        assert!(close(mid.opacity, 0.5));
        assert!(close(mid.blur, 4.0));
        assert!(start.at(1.0).is_shown());
        assert_eq!(Pose::fade().at(1.2).opacity, 1.0);
        assert_eq!(Pose::fade().at(-0.2).opacity, 0.0);
        assert_eq!(Pose::fade().at(-0.2).blur, 0.0);
    }

    #[test]
    fn easing_curves_hit_their_ends_and_overshoot_where_named() {
        let curves = [
            Easing::Linear,
            Easing::Ease,
            Easing::EASE_IN,
            Easing::EASE_OUT,
            Easing::EASE_IN_OUT,
            Easing::Back { overshoot: 1.7 },
            Easing::Elastic {
                amplitude: 1.0,
                period: 0.5,
            },
            Easing::Steps { amount: 4 },
            Easing::Bezier {
                mode: BezierMode::Out,
                style: EasingStyle::Bounce,
            },
        ];
        for easing in curves {
            assert_eq!(easing.sample(0.0), 0.0, "{easing:?}");
            assert_eq!(easing.sample(1.0), 1.0, "{easing:?}");
        }
        assert_eq!(Easing::Linear.sample(0.25), 0.25);
        assert_eq!(Easing::Linear.sample(-1.0), 0.0);
        assert_eq!(Easing::Linear.sample(2.0), 1.0);
        assert!(close(Easing::Ease.sample(0.5), 0.5));
        assert!(Easing::EASE_OUT.sample(0.5) > 0.5);
        assert!(Easing::EASE_IN.sample(0.5) < 0.5);
        assert_eq!(Easing::Back { overshoot: 1.7 }.sample(0.8), 1.0464);
        assert_eq!(Easing::Steps { amount: 4 }.sample(0.6), 0.5);
        assert_eq!(Easing::Steps { amount: 4 }.sample(1.0), 1.0);
        // Convenience constants use the quadratic family.
        assert!(close(Easing::EASE_OUT.sample(0.5), 0.75));
        assert!(close(Easing::EASE_IN.sample(0.5), 0.25));
        assert!(close(Easing::EASE_IN_OUT.sample(0.5), 0.5));
    }

    #[test]
    fn progress_runs_from_start_to_end_over_its_duration() {
        let d = Duration::from_millis(100);
        assert_eq!(progress(0.0, 1.0, d, Easing::Linear, Duration::ZERO), 0.0);
        assert_eq!(
            progress(0.0, 1.0, d, Easing::Linear, Duration::from_millis(50)),
            0.5
        );
        assert_eq!(progress(0.0, 1.0, d, Easing::Linear, d), 1.0);
        assert_eq!(progress(0.0, 1.0, d, Easing::Linear, d * 3), 1.0);
        // Zero duration is instant, even at zero elapsed.
        assert_eq!(
            progress(0.2, 0.0, Duration::ZERO, Easing::Ease, Duration::ZERO),
            0.0
        );
        assert_eq!(
            progress(0.0, 1.0, Duration::ZERO, Easing::Ease, Duration::ZERO),
            1.0
        );
        // A reversal partway through keeps the openness continuous.
        assert_eq!(
            progress(1.0, 0.0, d, Easing::Linear, Duration::from_millis(25)),
            0.75
        );
    }

    #[test]
    fn stagger_delays_later_items_and_saturates() {
        let base = Duration::from_millis(20);
        let gap = Duration::from_millis(30);
        assert_eq!(stagger_delay(base, gap, 0), Duration::from_millis(20));
        assert_eq!(stagger_delay(base, gap, 2), Duration::from_millis(80));
        assert_eq!(
            stagger_delay(Duration::MAX, gap, u32::MAX),
            Duration::MAX,
            "overflowing waits saturate rather than wrap"
        );
        let spec = RevealSpec::new()
            .delay(Duration::from_millis(10))
            .stagger(gap, 3);
        assert_eq!(spec.delay_for(), Duration::from_millis(100));
        assert_eq!(spec.order(1).delay_for(), Duration::from_millis(40));
    }

    #[test]
    fn transformation_scales_about_the_centre_then_translates() {
        let bounds = Rectangle::new(Point::new(100.0, 200.0), Size::new(200.0, 100.0));
        let pose = Pose {
            offset: Vector::new(10.0, -4.0),
            scale: 0.5,
            ..Pose::SHOWN
        };
        let t = transformation(bounds, pose);
        let centre = bounds.center();
        let mapped_centre = centre * t;
        assert!(close(mapped_centre.x, 210.0));
        assert!(close(mapped_centre.y, 246.0));
        let mapped_corner = bounds.position() * t;
        assert!(close(mapped_corner.x, 160.0));
        assert!(close(mapped_corner.y, 221.0));
        let resting = bounds.position() * transformation(bounds, Pose::SHOWN);
        assert!(close(resting.x, bounds.x));
        assert!(close(resting.y, bounds.y));
    }

    #[test]
    fn spec_builders_apply_to_both_phases_until_overridden() {
        let spec = RevealSpec::new()
            .duration(Duration::from_millis(120))
            .easing(Easing::Linear)
            .slide(Origin::Bottom, 16.0)
            .scale(0.95)
            .opacity(0.0)
            .blur(6.0)
            .ground(Color::from_rgb(0.1, 0.1, 0.1));
        assert_eq!(spec.enter, spec.exit);
        assert_eq!(spec.enter.offset, Vector::new(0.0, 16.0));
        assert!(close(spec.enter.scale, 0.95));
        assert_eq!(spec.enter.opacity, 0.0);
        assert_eq!(spec.enter.blur, 6.0);
        assert_eq!(spec.duration_for(true), Duration::from_millis(120));
        assert_eq!(spec.duration_for(false), Duration::from_millis(120));
        assert_eq!(spec.easing_for(true), Easing::Linear);
        let custom = spec
            .exit_pose(Pose::slide(Origin::Top, 4.0))
            .enter_duration(Duration::from_millis(80))
            .exit_duration(Duration::from_millis(160))
            .exit_easing(Easing::EASE_IN);
        assert_eq!(custom.starting_pose(true).offset, Vector::new(0.0, 16.0));
        assert_eq!(custom.starting_pose(false).offset, Vector::new(0.0, -4.0));
        assert_eq!(custom.duration_for(true), Duration::from_millis(80));
        assert_eq!(custom.duration_for(false), Duration::from_millis(160));
        assert_eq!(custom.easing_for(false), Easing::EASE_IN);
    }

    #[test]
    fn a_reveal_opens_eases_and_settles_at_rest() {
        let spec = RevealSpec::new()
            .duration(Duration::from_millis(100))
            .easing(Easing::Linear)
            .slide(Origin::Bottom, 20.0);
        let hook: Reveal<()> = Reveal {
            shown: true,
            spec,
            gone: None,
        };
        let mut state = RevealState::default();
        let t0 = Instant::now();
        hook.reconcile(&mut state, t0);
        assert_eq!(hook.openness(&state, t0), 0.0);
        let half = hook.openness(&state, t0 + Duration::from_millis(50));
        assert!(close(half, 0.5), "{half}");
        let pose = spec.enter.at(half);
        assert!(close(pose.offset.y, 10.0));
        assert!(close(pose.opacity, 0.5));
        assert_eq!(hook.openness(&state, t0 + spec.enter_duration), 1.0);
        assert!(!hook.settle(&mut state, t0 + Duration::from_millis(50)));
        assert!(hook.settle(&mut state, t0 + spec.enter_duration));
        assert_eq!(state.start, None);
        assert_eq!(state.progress, 1.0);
        assert!(state.gone, "nothing to announce after an opening");
    }

    #[test]
    fn delay_and_stagger_hold_the_start_pose_until_they_elapse() {
        let spec = RevealSpec::new()
            .duration(Duration::from_millis(100))
            .easing(Easing::Linear)
            .delay(Duration::from_millis(20))
            .stagger(Duration::from_millis(30), 2)
            .slide(Origin::Left, 10.0);
        let hook: Reveal<()> = Reveal {
            shown: true,
            spec,
            gone: None,
        };
        let mut state = RevealState::default();
        let t0 = Instant::now();
        hook.reconcile(&mut state, t0);
        assert_eq!(hook.openness(&state, t0 + Duration::from_millis(79)), 0.0);
        assert!(close(
            hook.openness(&state, t0 + Duration::from_millis(80)),
            0.0
        ));
        assert!(close(
            hook.openness(&state, t0 + Duration::from_millis(130)),
            0.5
        ));
        assert_eq!(hook.openness(&state, t0 + Duration::from_millis(180)), 1.0);
        assert!(!hook.settle(&mut state, t0 + Duration::from_millis(179)));
        assert!(hook.settle(&mut state, t0 + Duration::from_millis(180)));
    }

    #[test]
    fn a_closing_reveal_settles_hidden_and_announces_once() {
        let spec = RevealSpec::new()
            .duration(Duration::from_millis(100))
            .easing(Easing::Linear)
            .slide(Origin::Right, 20.0);
        let mut state = RevealState::default();
        let t0 = Instant::now();
        let open: Reveal<()> = Reveal {
            shown: true,
            spec,
            gone: None,
        };
        open.reconcile(&mut state, t0);
        assert!(open.settle(&mut state, t0 + Duration::from_millis(100)));
        assert_eq!(state.progress, 1.0);

        let close_at = t0 + Duration::from_millis(200);
        let mut leave: Reveal<u8> = Reveal {
            shown: false,
            spec,
            gone: Some(7u8),
        };
        leave.reconcile(&mut state, close_at);
        assert!(!state.target, "closing drops the input target");
        assert!(!state.gone);
        assert!(close(
            leave.openness(&state, close_at + Duration::from_millis(50)),
            0.5
        ));
        assert_eq!(
            leave.finish(&mut state, close_at + Duration::from_millis(50)),
            None
        );
        assert_eq!(
            leave.openness(&state, close_at + Duration::from_millis(100)),
            0.0
        );
        assert_eq!(
            leave.finish(&mut state, close_at + Duration::from_millis(100)),
            Some(7)
        );
        assert_eq!(
            leave.finish(&mut state, close_at + Duration::from_millis(500)),
            None,
            "the completion message is published only once"
        );
        assert_eq!(state.progress, 0.0);
        assert_eq!(state.start, None);
    }

    #[test]
    fn closing_and_hidden_reveals_do_not_take_the_pointer() {
        let spec = RevealSpec::new();
        let at = At {
            bounds: Rectangle::new(Point::ORIGIN, Size::new(100.0, 100.0)),
            child: Rectangle::new(Point::ORIGIN, Size::new(100.0, 100.0)),
            cursor: mouse::Cursor::Unavailable,
            viewport: Rectangle::new(Point::ORIGIN, Size::new(100.0, 100.0)),
        };
        let mut state = RevealState {
            initialized: true,
            target: true,
            progress: 1.0,
            ..Default::default()
        };
        let open: Reveal<()> = Reveal {
            shown: true,
            spec,
            gone: None,
        };
        assert_eq!(
            open.interaction(&state, at, mouse::Interaction::Pointer),
            mouse::Interaction::Pointer
        );
        assert!(open.overlays());

        let leave: Reveal<u8> = Reveal {
            shown: false,
            spec,
            gone: Some(1),
        };
        leave.reconcile(&mut state, Instant::now());
        assert!(!state.target);
        assert_eq!(
            leave.interaction(&state, at, mouse::Interaction::Pointer),
            mouse::Interaction::None
        );
        assert!(!leave.overlays());
    }

    #[test]
    fn a_surface_never_opened_stays_hidden_and_says_nothing() {
        let spec = RevealSpec::new().slide(Origin::Bottom, 12.0);
        let mut hook: Reveal<u8> = Reveal {
            shown: false,
            spec,
            gone: Some(3u8),
        };
        let mut state = RevealState::default();
        let t0 = Instant::now();
        hook.reconcile(&mut state, t0);
        assert_eq!(hook.openness(&state, t0), 0.0);
        assert_eq!(hook.openness(&state, t0 + Duration::from_secs(1)), 0.0);
        assert_eq!(hook.finish(&mut state, t0), None);
        assert!(state.gone);
    }

    #[test]
    fn zero_duration_is_instant_for_enter_and_exit() {
        let spec = RevealSpec::new()
            .duration(Duration::ZERO)
            .easing(Easing::Linear);
        let mut state = RevealState::default();
        let t0 = Instant::now();
        let open: Reveal<()> = Reveal {
            shown: true,
            spec,
            gone: None,
        };
        open.reconcile(&mut state, t0);
        assert_eq!(open.openness(&state, t0), 1.0);
        assert!(open.settle(&mut state, t0));

        let close_at = t0 + Duration::from_millis(1);
        let mut leave: Reveal<u8> = Reveal {
            shown: false,
            spec,
            gone: Some(1u8),
        };
        leave.reconcile(&mut state, close_at);
        assert_eq!(leave.openness(&state, close_at), 0.0);
        assert_eq!(leave.finish(&mut state, close_at), Some(1));
    }

    #[test]
    fn reopening_mid_close_continues_from_the_current_pose() {
        let spec = RevealSpec::new()
            .duration(Duration::from_millis(100))
            .easing(Easing::Linear)
            .slide(Origin::Bottom, 20.0);
        let mut state = RevealState::default();
        let t0 = Instant::now();
        let mut open: Reveal<()> = Reveal {
            shown: true,
            spec,
            gone: None,
        };
        open.reconcile(&mut state, t0);
        assert!(open.settle(&mut state, t0 + Duration::from_millis(100)));

        let close_at = t0 + Duration::from_millis(200);
        let leave: Reveal<u8> = Reveal {
            shown: false,
            spec,
            gone: Some(9u8),
        };
        leave.reconcile(&mut state, close_at);
        let mid = close_at + Duration::from_millis(40);
        assert!(close(leave.openness(&state, mid), 0.6));

        open.reconcile(&mut state, mid);
        assert!(
            close(open.openness(&state, mid), 0.6),
            "reopening does not jump"
        );
        assert!(state.gone, "an opening cancels the pending announcement");
        assert!(close(
            open.openness(&state, mid + Duration::from_millis(20)),
            0.68
        ));
        assert_eq!(open.openness(&state, mid + Duration::from_millis(100)), 1.0);
        assert_eq!(
            open.finish(&mut state, mid + Duration::from_millis(100)),
            None
        );
    }
}
