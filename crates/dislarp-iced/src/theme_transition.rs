//! An installed theme's channel-change transition. This keeps the previous
//! timeline and fades it through the theme's chat ground. Dissolve uses the
//! same 96-block idea as the Slint renderer, with ground blocks uncovering
//! the new conversation in a stable shuffled order.

use std::{
    cell::{Cell, RefCell},
    time::{Duration, Instant},
};

use dislarp_core::better_animations::{
    self, AnimationStyle, Axis, BackdropEffect, ClipShape, ClipSize, Easing, Easing as CoreEasing,
    Phase, Resolved, Surface, Timing, Translation,
};
use dislarp_core::themes::Performance;
use dislarp_core::themes::package::art::{Transition, TransitionKind};
use iced::advanced::{Layout, Shell, Widget, layout, mouse, renderer, widget::Tree};
use iced::{Color, Element, Length, Rectangle, Size, Vector};

use crate::{
    app::{App, Message},
    timeline::{Lanes, Timeline},
    widgets::{
        Pose, RevealSpec,
        reveal::{
            BezierMode as KitBezierMode, Easing as KitEasing, EasingStyle as KitEasingStyle,
            transformation,
        },
    },
};

const FRAME: Duration = Duration::from_millis(16);
const BLOCKS_X: usize = 12;
const BLOCKS_Y: usize = 8;
const BLOCKS: usize = BLOCKS_X * BLOCKS_Y;

/// The kit's easing for a BetterAnimations easing curve, one to one so the
/// preset's timing matches upstream's shape.
pub(crate) fn reveal_easing(easing: &CoreEasing) -> KitEasing {
    match easing {
        CoreEasing::Linear => KitEasing::Linear,
        CoreEasing::Ease => KitEasing::Ease,
        CoreEasing::Back { overshoot } => KitEasing::Back {
            overshoot: *overshoot,
        },
        CoreEasing::Elastic { amplitude, period } => KitEasing::Elastic {
            amplitude: *amplitude,
            period: *period,
        },
        CoreEasing::Steps { amount } => KitEasing::Steps { amount: *amount },
        CoreEasing::Bezier { mode, style } => KitEasing::Bezier {
            mode: match mode {
                dislarp_core::better_animations::BezierMode::In => KitBezierMode::In,
                dislarp_core::better_animations::BezierMode::Out => KitBezierMode::Out,
                dislarp_core::better_animations::BezierMode::InOut => KitBezierMode::InOut,
            },
            style: match style {
                dislarp_core::better_animations::EasingStyle::Sine => KitEasingStyle::Sine,
                dislarp_core::better_animations::EasingStyle::Quad => KitEasingStyle::Quad,
                dislarp_core::better_animations::EasingStyle::Cubic => KitEasingStyle::Cubic,
                dislarp_core::better_animations::EasingStyle::Quart => KitEasingStyle::Quart,
                dislarp_core::better_animations::EasingStyle::Quint => KitEasingStyle::Quint,
                dislarp_core::better_animations::EasingStyle::Circ => KitEasingStyle::Circ,
                dislarp_core::better_animations::EasingStyle::Expo => KitEasingStyle::Expo,
                dislarp_core::better_animations::EasingStyle::Bounce => KitEasingStyle::Bounce,
            },
        },
    }
}

fn offset_for(translation: Translation, entering: bool, width: f32, height: f32) -> Vector {
    match translation {
        Translation::Pixels { axis, from, to } => {
            let value = if entering { from } else { to };
            match axis {
                Axis::X => Vector::new(value, 0.0),
                Axis::Y => Vector::new(0.0, value),
                Axis::Z => Vector::ZERO,
            }
        }
        Translation::Percent {
            axis,
            from_percent,
            to_percent,
        } => {
            let percent = if entering { from_percent } else { to_percent };
            let extent = if axis == Axis::X { width } else { height };
            let value = extent * percent / 100.0;
            match axis {
                Axis::X => Vector::new(value, 0.0),
                Axis::Y => Vector::new(0.0, value),
                Axis::Z => Vector::ZERO,
            }
        }
        Translation::Point { .. } => Vector::ZERO,
        Translation::Edge {
            axis,
            from_sign,
            to_sign,
            overshoot_px,
        } => {
            let sign = if entering { from_sign } else { to_sign };
            let extent = if axis == Axis::X { width } else { height };
            let value = sign * (extent + overshoot_px);
            match axis {
                Axis::X => Vector::new(value, 0.0),
                Axis::Y => Vector::new(0.0, value),
                Axis::Z => Vector::ZERO,
            }
        }
    }
}

fn pair_at(pair: Option<(f32, f32)>, entering: bool) -> Option<f32> {
    pair.map(|(from, to)| if entering { from } else { to })
}

/// The pose a resolved preset starts entering from, or ends exiting at.
fn preset_pose(resolved: &Resolved, entering: bool, width: f32, height: f32) -> Pose {
    let spec = &resolved.spec;
    let mut pose = Pose {
        offset: spec
            .translate
            .map(|translation| offset_for(translation, entering, width, height))
            .unwrap_or(Vector::ZERO),
        scale: pair_at(spec.scale, entering).unwrap_or(1.0),
        opacity: pair_at(spec.opacity, entering).unwrap_or(1.0),
        blur: pair_at(spec.blur_px, entering).unwrap_or(0.0),
    };
    match spec.style {
        AnimationStyle::Custom => {}
        AnimationStyle::Circle | AnimationStyle::CircleScale => {
            if let Some(ClipShape::Circle { from, to, .. }) = spec.clip {
                let wanted = if entering { from } else { to };
                if wanted == ClipSize::Collapsed {
                    // Iced has no clip-path animation; a shrink and fade is
                    // the closest visible match for the circle preset.
                    pose.scale = pose.scale.min(0.2);
                    pose.opacity = pose.opacity.min(0.0);
                }
            } else if spec.style == AnimationStyle::CircleScale {
                // CircleScale's non-circle phase fades and scales already.
            }
        }
        AnimationStyle::Drawer => {
            let position = spec.drawer.map_or(spec.position, |drawer| drawer.position);
            let (x, y) = match position {
                dislarp_core::better_animations::Position::TopLeft => (-width, -height),
                dislarp_core::better_animations::Position::Top => (0.0, -height),
                dislarp_core::better_animations::Position::TopRight => (width, -height),
                dislarp_core::better_animations::Position::Left => (-width, 0.0),
                dislarp_core::better_animations::Position::Right => (width, 0.0),
                dislarp_core::better_animations::Position::BottomLeft => (-width, height),
                dislarp_core::better_animations::Position::Bottom => (0.0, height),
                dislarp_core::better_animations::Position::BottomRight => (width, height),
                _ => (0.0, 0.0),
            };
            if x == 0.0 && y == 0.0 {
                // A centred drawer has no side to slide from; grow from a
                // little smaller while its opacity fades.
                pose.scale = pose.scale.min(0.92);
            } else {
                pose.offset = Vector::new(x, y);
            }
        }
        AnimationStyle::Flip => {
            // 3D rotation is not available in iced; keep the fade and a
            // slight scale regression so the flip still reads as motion.
            pose.scale = pose.scale.min(0.92);
        }
        AnimationStyle::Wave => {
            // The wave is a clip-path timeline; fade the surface instead so
            // the exit is still visible for its configured duration.
            pose.opacity = pose.opacity.min(0.0);
        }
        AnimationStyle::BackdropSolid => {
            if let Some(BackdropEffect::Solid {
                from_alpha,
                to_alpha,
                ..
            }) = spec.backdrop
            {
                pose.opacity = if entering { from_alpha } else { to_alpha };
            }
        }
        AnimationStyle::BackdropBlur => {
            if let Some(BackdropEffect::Blur { from_px, to_px }) = spec.backdrop {
                pose.blur = if entering { from_px } else { to_px };
                pose.opacity = if entering { 0.0 } else { 0.0 };
            }
        }
        AnimationStyle::BackdropGrayscale => {
            pose.opacity = if entering { 0.0 } else { 0.0 };
        }
        _ => {}
    }
    pose
}

/// Converts one phase's resolved animation into the kit's reveal pose,
/// duration and easing.
fn phase_spec(
    resolved: Option<&Resolved>,
    entering: bool,
    width: f32,
    height: f32,
) -> (Pose, Duration, KitEasing) {
    match resolved {
        Some(resolved) if resolved.style != AnimationStyle::Custom => (
            preset_pose(resolved, entering, width, height),
            Duration::from_millis(u64::from(resolved.config.duration)),
            reveal_easing(&resolved.config.easing),
        ),
        _ => (Pose::SHOWN, Duration::ZERO, KitEasing::Linear),
    }
}

/// The reveal spec for a BetterAnimations surface: its enter and exit
/// presets resolved separately, translated into one [`RevealSpec`]. `None`
/// while the plugin is off, the module disabled, or the preset custom (no
/// renderable pose), so callers stay instant.
pub(crate) fn surface_reveal_spec(
    surface: Surface,
    width: f32,
    height: f32,
    ground: Color,
) -> Option<RevealSpec> {
    chained_reveal_spec(&[surface], width, height, ground)
}

/// Resolves each phase from the first surface in `surfaces` that has a
/// renderable animation for it, so a disabled or exit-less module falls
/// through to the next configured surface.
fn chained_reveal_spec(
    surfaces: &[Surface],
    width: f32,
    height: f32,
    ground: Color,
) -> Option<RevealSpec> {
    if !better_animations::enabled() {
        return None;
    }
    let settings = better_animations::settings();
    let find = |phase: Phase| {
        surfaces.iter().find_map(|&surface| {
            better_animations::resolve(&settings, surface, phase)
                .filter(|resolved| resolved.style != AnimationStyle::Custom)
        })
    };
    let enter = find(Phase::Enter);
    let exit = find(Phase::Exit);
    if enter.is_none() && exit.is_none() {
        return None;
    }
    let (enter_pose, enter_duration, enter_easing) =
        phase_spec(enter.as_ref(), true, width, height);
    let (exit_pose, exit_duration, exit_easing) = phase_spec(exit.as_ref(), false, width, height);
    if enter_pose.is_shown() && exit_pose.is_shown() {
        return None;
    }
    let mut spec = RevealSpec::new();
    spec.enter = enter_pose;
    spec.exit = exit_pose;
    spec.enter_duration = enter_duration;
    spec.exit_duration = exit_duration;
    spec.enter_easing = enter_easing;
    spec.exit_easing = exit_easing;
    spec.ground = ground;
    Some(spec)
}

/// The chat/channel content reveal: Channels first, then Messages, then
/// Switch, keeping the first surface the person has enabled for each phase.
pub(crate) fn chat_reveal_spec(width: f32, height: f32, ground: Color) -> Option<RevealSpec> {
    chained_reveal_spec(
        &[Surface::Channels, Surface::Messages, Surface::Switch],
        width,
        height,
        ground,
    )
}

/// The timeline/messages container reveal, from the Messages module.
pub(crate) fn messages_reveal_spec(width: f32, height: f32, ground: Color) -> Option<RevealSpec> {
    surface_reveal_spec(Surface::Messages, width, height, ground)
}

#[derive(Default)]
pub struct State {
    active: Option<Active>,
    /// When the last room-switch transition began, in milliseconds since
    /// the epoch, for BetterAnimations' `Switch` cooldown. The switch is
    /// guarded here as well as the theme fade: a room switched again inside
    /// the cooldown goes straight to the new conversation instead of
    /// overlapping transitions.
    last_switch_ms: Option<u64>,
    /// The chat view's key and last rendered identity, used to key its
    /// reveal and snapshot the conversation being replaced.
    chat: ChatMotion,
    /// The conversation that just closed, kept drawn until its reveal_gone
    /// completes. Written only in `begin`/`finish`; the view borrows it.
    closing: Option<ClosingChat>,
    /// The old conversation while a room switch animates out under the
    /// incoming chat (when a theme transition is not already drawing it).
    outgoing: Option<ClosingChat>,
}

/// A conversation snapshot kept for its exit animation, with the reveal
/// key and the instant that both starts it and names its completion.
pub(crate) struct ClosingChat {
    pub token: Instant,
    pub key: u64,
    pub header: crate::header::Header,
    pub timeline: Timeline,
    pub in_server: bool,
    pub post_author: Option<String>,
}

struct ChatIdentity {
    room: String,
    key: u64,
    header: crate::header::Header,
    in_server: bool,
    post_author: Option<String>,
}

impl Clone for ChatIdentity {
    fn clone(&self) -> Self {
        Self {
            room: self.room.clone(),
            key: self.key,
            header: self.header.clone(),
            in_server: self.in_server,
            post_author: self.post_author.clone(),
        }
    }
}

#[derive(Default)]
struct ChatMotion {
    next_key: Cell<u64>,
    /// Whether the chat view was showing in the previous build.
    active: Cell<bool>,
    /// Whether the next room change should start a fresh reveal. Cleared
    /// when the switch cooldown or a disabled module makes the switch
    /// instant.
    animate: Cell<bool>,
    last: RefCell<Option<ChatIdentity>>,
}

impl ChatMotion {
    fn fresh_key(&self, room: &str) -> u64 {
        let next = self.next_key.get().wrapping_add(1).max(1);
        self.next_key.set(next);
        crate::app::key(room)
            .wrapping_add(next.rotate_left(32))
            .wrapping_add(next)
    }

    /// The reveal key for the chat now showing `room`: a fresh key on a new
    /// room or after being hidden, except when a blocked switch keeps the
    /// current key so the content swaps instantly.
    fn shown(
        &self,
        room: &str,
        header: &crate::header::Header,
        in_server: bool,
        post_author: Option<&str>,
    ) -> u64 {
        let mut last = self.last.borrow_mut();
        let was_active = self.active.get();
        let changed = last.as_ref().is_none_or(|identity| identity.room != room);
        let key = match (&*last, changed, was_active) {
            (_, true, true) if !self.animate.replace(true) => last
                .as_ref()
                .map_or_else(|| self.fresh_key(room), |id| id.key),
            (_, true, _) => self.fresh_key(room),
            (Some(identity), false, true) => identity.key,
            (Some(identity), false, false) => {
                let _ = identity;
                self.fresh_key(room)
            }
            (None, false, _) => self.fresh_key(room),
        };
        self.active.set(true);
        let update = last.as_ref().is_none_or(|identity| {
            identity.room != room
                || identity.key != key
                || identity.in_server != in_server
                || identity.post_author.as_deref() != post_author
                || &identity.header != header
        });
        if update {
            *last = Some(ChatIdentity {
                room: room.to_owned(),
                key,
                header: header.clone(),
                in_server,
                post_author: post_author.map(str::to_owned),
            });
        }
        key
    }

    fn hidden(&self) {
        self.active.set(false);
        self.animate.set(true);
    }

    fn identity(&self) -> Option<ChatIdentity> {
        self.last.borrow().clone()
    }
}

impl State {
    /// Records the chat view currently built and returns the key for its
    /// reveal widget.
    pub(crate) fn note_chat_shown(
        &self,
        room: &str,
        header: &crate::header::Header,
        in_server: bool,
        post_author: Option<&str>,
    ) -> u64 {
        self.chat.shown(room, header, in_server, post_author)
    }

    /// Notes that the chat branch was not built this frame.
    pub(crate) fn note_chat_hidden(&self) {
        self.chat.hidden();
    }

    /// The conversation closing after its room was left.
    pub(crate) fn closing_chat(&self) -> Option<&ClosingChat> {
        self.closing.as_ref()
    }

    /// The outgoing conversation during a room switch.
    pub(crate) fn outgoing_chat(&self) -> Option<&ClosingChat> {
        self.outgoing.as_ref()
    }
}

struct Active {
    started: Instant,
    duration: Duration,
    easing: Option<Easing>,
    kind: TransitionKind,
    timeline: Timeline,
    in_server: bool,
}

impl State {
    /// Releases the retained conversation at the end of this exact
    /// transition. A late redraw from an older overlay must not clear a newer
    /// room change.
    pub fn finish(&mut self, started: Instant) {
        if self
            .active
            .as_ref()
            .is_some_and(|active| active.started == started)
        {
            self.active = None;
        }
        if self
            .closing
            .as_ref()
            .is_some_and(|chat| chat.token == started)
        {
            self.closing = None;
        }
        if self
            .outgoing
            .as_ref()
            .is_some_and(|chat| chat.token == started)
        {
            self.outgoing = None;
        }
    }

    /// Whether a room-switch transition may start at `now_ms`; when the
    /// plugin is off [`crate::shell::switch_ready`] always allows it.
    fn switch_allowed(&self, now_ms: u64) -> bool {
        crate::shell::switch_ready(self.last_switch_ms, now_ms)
    }

    /// Notes the start of a room-switch transition for the `Switch` cooldown.
    fn note_switch(&mut self, now_ms: u64) {
        self.last_switch_ms = Some(now_ms);
    }
}

fn chat_ground(app: &App) -> Color {
    app.theme.package_colour("chat").unwrap_or(app.theme.chat)
}

fn snapshot_chat(
    app: &App,
    identity: Option<ChatIdentity>,
    old: &str,
    token: Instant,
) -> Option<ClosingChat> {
    let identity = identity?;
    if identity.room != old {
        return None;
    }
    Some(ClosingChat {
        token,
        key: identity.key,
        header: identity.header,
        timeline: timeline_copy(&app.timeline),
        in_server: identity.in_server,
        post_author: identity.post_author,
    })
}

/// The channel-change transition's pacing: BetterAnimations' Channels enter
/// duration and easing when the plugin is on, the installed theme's own
/// duration and no easing otherwise.
fn transition_timing(native: Duration) -> Timing {
    better_animations::timing_or(native, Surface::Channels, Phase::Enter)
}

/// Retains the conversation that is about to be replaced, if the installed
/// theme asks for a transition and the person's motion choices allow this
/// heavy effect. Called by the central room-switch sync while the old
/// timeline is still present.
///
/// Also snapshots the outgoing conversation for BetterAnimations' chat
/// open/close/room-switch reveals, honouring the shared switch cooldown so
/// a room changed again inside it swaps instantly instead of overlapping.
pub fn begin(app: &mut App) {
    let old = app.selected.clone();
    let new = app.client.state().selected.clone();
    if old.is_none() {
        app.theme_transition.active = None;
        app.theme_transition.closing = None;
        app.theme_transition.outgoing = None;
        app.theme_transition.chat.animate.set(true);
        return;
    }
    let now_ms = dislarp_core::clock::now_ms();
    if !app.theme_transition.switch_allowed(now_ms) {
        app.theme_transition.active = None;
        app.theme_transition.closing = None;
        app.theme_transition.outgoing = None;
        app.theme_transition.chat.animate.set(false);
        return;
    }
    app.theme_transition.chat.animate.set(true);
    let better = better_animations::enabled() && !app.layout.reduced_motion();
    let ground = chat_ground(app);
    let size = app.window;
    let switch_spec = better
        .then(|| chat_reveal_spec(size.width, size.height, ground))
        .flatten();
    let identity = app.theme_transition.chat.identity();
    if let Some(spec) = wanted(app) {
        let timing = transition_timing(Duration::from_secs_f32(spec.duration / 1000.0));
        app.theme_transition.note_switch(now_ms);
        app.theme_transition.active = Some(Active {
            started: Instant::now(),
            duration: timing.duration,
            easing: timing.easing,
            kind: spec.kind,
            timeline: timeline_copy(&app.timeline),
            in_server: crate::looks::in_server(app.selected.as_deref()),
        });
        app.theme_transition.closing = None;
        app.theme_transition.outgoing = None;
        return;
    }
    app.theme_transition.active = None;
    if !better || switch_spec.is_none() {
        app.theme_transition.closing = None;
        app.theme_transition.outgoing = None;
        app.theme_transition.chat.animate.set(false);
        return;
    }
    let token = Instant::now();
    if new.is_none() {
        app.theme_transition.closing = switch_spec
            .is_some_and(|spec| spec.exit_duration > Duration::ZERO)
            .then(|| snapshot_chat(app, identity, old.as_deref().unwrap_or(""), token))
            .flatten();
        app.theme_transition.outgoing = None;
        if app.theme_transition.closing.is_some() {
            app.theme_transition.note_switch(now_ms);
        }
    } else {
        app.theme_transition.outgoing = switch_spec
            .is_some_and(|spec| spec.exit_duration > Duration::ZERO)
            .then(|| snapshot_chat(app, identity, old.as_deref().unwrap_or(""), token))
            .flatten();
        app.theme_transition.closing = None;
        if switch_spec.is_some() {
            app.theme_transition.note_switch(now_ms);
        }
    }
}

/// The shown theme's transition, from what [`crate::themes::Themes`]
/// already resolved for it, when the person's choices allow it.
fn wanted(app: &App) -> Option<Transition> {
    if !allowed(
        app.layout.theme_transitions,
        app.layout.theme_performance,
        app.layout.reduced_motion(),
        app.win.settings.is_open(),
    ) {
        return None;
    }
    app.themes.transition(&app.theme.id)
}

fn allowed(enabled: bool, performance: Performance, reduced: bool, settings: bool) -> bool {
    enabled && performance == Performance::Full && !reduced && !settings
}

/// Draws the retained old timeline over `current` while its transition is
/// live. Its widget deliberately never forwards input to the retained tree.
pub fn chat<'a>(app: &'a App, current: Element<'a, Message>) -> Element<'a, Message> {
    let Some(active) = app.theme_transition.active.as_ref() else {
        return current;
    };
    if progress(active.started, active.duration, Instant::now()) >= 1.0 {
        return current;
    }
    let mut ctx = app.ctx();
    ctx.lanes = Lanes {
        timeline: &active.timeline,
        aside: None,
        keyed: None,
    };
    ctx.in_server = active.in_server;
    let old = crate::timeline::view::held_timeline(ctx);
    iced::widget::stack![
        current,
        Element::new(Overlay {
            old,
            started: active.started,
            duration: active.duration,
            easing: active.easing.clone(),
            kind: active.kind,
            ground: app.theme.package_colour("chat").unwrap_or(app.theme.chat),
        })
    ]
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

/// Draws the outgoing conversation `child` leaving under `spec`'s exit
/// pose, duration and easing. It ignores input, requests redraws only while
/// quitting, and publishes [`Message::ThemeTransitionDone`] with the
/// snapshot's token once done so the caller clears it.
pub(crate) fn leave<'a>(
    snapshot: &ClosingChat,
    spec: RevealSpec,
    child: Element<'a, Message>,
) -> Element<'a, Message> {
    Element::new(LeaveSurface {
        child,
        started: snapshot.token,
        token: snapshot.token,
        duration: spec.exit_duration,
        easing: spec.exit_easing,
        pose: spec.exit,
        ground: spec.ground,
        done: false,
    })
}

struct LeaveSurface<'a> {
    child: Element<'a, Message>,
    started: Instant,
    token: Instant,
    duration: Duration,
    easing: KitEasing,
    pose: Pose,
    ground: Color,
    done: bool,
}

impl Widget<Message, iced::Theme, iced::Renderer> for LeaveSurface<'_> {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.child)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.child));
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let child = self.child.as_widget_mut().layout(
            &mut tree.children[0],
            renderer,
            &limits.width(Length::Fill).height(Length::Fill),
        );
        layout::Node::with_children(limits.max(), vec![child])
    }

    fn update(
        &mut self,
        _tree: &mut Tree,
        event: &iced::Event,
        _layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _renderer: &iced::Renderer,
        _clipboard: &mut dyn iced::advanced::Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        if let iced::Event::Window(iced::window::Event::RedrawRequested(now)) = event {
            if progress(self.started, self.duration, *now) < 1.0 {
                shell.request_redraw_at(*now + FRAME);
            } else if !self.done {
                self.done = true;
                shell.publish(Message::ThemeTransitionDone(self.token));
            }
        }
    }

    fn mouse_interaction(
        &self,
        _tree: &Tree,
        _layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        mouse::Interaction::None
    }

    fn operate(
        &mut self,
        _tree: &mut Tree,
        _layout: Layout<'_>,
        _renderer: &iced::Renderer,
        _operation: &mut dyn iced::advanced::widget::Operation,
    ) {
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &iced::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        use iced::advanced::Renderer as _;

        let t = progress(self.started, self.duration, Instant::now());
        if t >= 1.0 {
            return;
        }
        let openness = 1.0 - self.easing.sample(t);
        let pose = self.pose.at(openness);
        let bounds = layout.bounds();
        let Some(child_layout) = layout.children().next() else {
            return;
        };
        renderer.with_layer(bounds, |renderer| {
            if pose.is_shown() {
                self.child.as_widget().draw(
                    &tree.children[0],
                    renderer,
                    theme,
                    style,
                    child_layout,
                    cursor,
                    viewport,
                );
                return;
            }
            let transform = transformation(child_layout.bounds(), pose);
            renderer.with_transformation(transform, |renderer| {
                self.child.as_widget().draw(
                    &tree.children[0],
                    renderer,
                    theme,
                    style,
                    child_layout,
                    cursor,
                    viewport,
                );
            });
            let veil = pose.veil();
            if veil > 0.0 && self.ground.a > 0.0 {
                let moved = child_layout.bounds() * transform;
                crate::widgets::motion::cover(renderer, moved, *viewport, self.ground, veil);
            }
        });
    }
}

fn progress(started: Instant, duration: Duration, now: Instant) -> f32 {
    if duration.is_zero() {
        return 1.0;
    }
    (now.saturating_duration_since(started).as_secs_f32() / duration.as_secs_f32()).min(1.0)
}

/// The linear progress sampled through BetterAnimations' easing when the
/// plugin is on, clamped to 0..=1 so an overshooting curve cannot draw the
/// old conversation past the whole ground.
fn eased(t: f32, easing: Option<&Easing>) -> f32 {
    match easing {
        Some(easing) => easing.sample(t).clamp(0.0, 1.0),
        None => t,
    }
}

fn ground_coverage(amount: f32) -> f32 {
    if amount < 0.5 {
        amount * 2.0
    } else {
        (1.0 - amount) * 2.0
    }
    .clamp(0.0, 1.0)
}

fn timeline_copy(timeline: &Timeline) -> Timeline {
    Timeline {
        messages: timeline.messages.clone(),
        heights: timeline.heights.clone(),
        tops: timeline.tops.clone(),
        looks: timeline.looks.clone(),
        edge: timeline.edge.clone(),
        found: timeline.found.clone(),
        revealed: timeline.revealed.clone(),
        jumped: timeline.jumped.clone(),
        unread_jumped: timeline.unread_jumped,
        jump_lit: timeline.jump_lit.clone(),
        pressed_link: None,
        marks_for: timeline.marks_for.clone(),
        edge_changed: false,
        from_end: timeline.from_end,
        height: timeline.height,
        width: timeline.width,
        at_end: timeline.at_end,
        place: Cell::new(timeline.place.get()),
        keyed_press: timeline.keyed_press,
        latest_due: false,
        left_at: timeline.left_at.clone(),
        selection: None,
        selecting: false,
        clocks: Default::default(),
    }
}

struct Overlay<'a> {
    old: Element<'a, Message>,
    started: Instant,
    duration: Duration,
    easing: Option<Easing>,
    kind: TransitionKind,
    ground: Color,
}

impl Widget<Message, iced::Theme, iced::Renderer> for Overlay<'_> {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.old)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.old));
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let child = self.old.as_widget_mut().layout(
            &mut tree.children[0],
            renderer,
            &limits.width(Length::Fill).height(Length::Fill),
        );
        layout::Node::with_children(limits.max(), vec![child])
    }

    fn update(
        &mut self,
        _tree: &mut Tree,
        event: &iced::Event,
        _layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _renderer: &iced::Renderer,
        _clipboard: &mut dyn iced::advanced::Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        if let iced::Event::Window(iced::window::Event::RedrawRequested(now)) = event {
            if progress(self.started, self.duration, *now) < 1.0 {
                shell.request_redraw_at(*now + FRAME);
            } else {
                shell.publish(Message::ThemeTransitionDone(self.started));
            }
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &iced::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        use iced::advanced::Renderer as _;

        let amount = eased(
            progress(self.started, self.duration, Instant::now()),
            self.easing.as_ref(),
        );
        if amount >= 1.0 {
            return;
        }
        let bounds = layout.bounds();
        renderer.with_layer(bounds, |renderer| {
            if amount < 0.5
                && let Some(old_layout) = layout.children().next()
            {
                self.old.as_widget().draw(
                    &tree.children[0],
                    renderer,
                    theme,
                    style,
                    old_layout,
                    cursor,
                    viewport,
                );
            }
            match self.kind {
                TransitionKind::Fade => {
                    let alpha = ground_coverage(amount);
                    fill(
                        renderer,
                        bounds,
                        Color {
                            a: self.ground.a * alpha,
                            ..self.ground
                        },
                    );
                }
                TransitionKind::Dissolve => {
                    let covered = ground_coverage(amount);
                    blocks(renderer, bounds, self.ground, covered);
                }
            }
        });
    }
}

fn fill(renderer: &mut iced::Renderer, bounds: Rectangle, colour: Color) {
    use iced::advanced::Renderer as _;
    renderer.fill_quad(
        renderer::Quad {
            bounds,
            ..Default::default()
        },
        colour,
    );
}

fn blocks(renderer: &mut iced::Renderer, bounds: Rectangle, colour: Color, covered: f32) {
    if covered <= 0.0 {
        return;
    }
    let width = bounds.width / BLOCKS_X as f32;
    let height = bounds.height / BLOCKS_Y as f32;
    for index in 0..BLOCKS {
        let order = ((index * 37) % BLOCKS) as f32 / (BLOCKS - 1) as f32;
        if order > covered {
            continue;
        }
        let x = index % BLOCKS_X;
        let y = index / BLOCKS_X;
        fill(
            renderer,
            Rectangle::new(
                iced::Point::new(bounds.x + x as f32 * width, bounds.y + y as f32 * height),
                Size::new(width.ceil(), height.ceil()),
            ),
            colour,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transitions_are_heavy_and_respect_every_personal_gate() {
        assert!(allowed(true, Performance::Full, false, false));
        assert!(!allowed(false, Performance::Full, false, false));
        assert!(!allowed(true, Performance::Balanced, false, false));
        assert!(!allowed(true, Performance::Light, false, false));
        assert!(!allowed(true, Performance::Full, true, false));
        assert!(!allowed(true, Performance::Full, false, true));
    }

    #[test]
    fn transition_progress_follows_its_resolved_duration() {
        let start = Instant::now();
        let duration = Duration::from_millis(400);
        assert_eq!(progress(start, duration, start), 0.0);
        assert!(
            (progress(start, duration, start + Duration::from_millis(100)) - 0.25).abs() < 0.001
        );
        assert_eq!(progress(start, duration, start + duration), 1.0);
        assert_eq!(
            progress(start, duration, start + Duration::from_secs(2)),
            1.0
        );
        assert_eq!(ground_coverage(0.0), 0.0);
        assert_eq!(ground_coverage(0.5), 1.0);
        assert!((ground_coverage(0.75) - 0.5).abs() < 0.001);
        assert_eq!(ground_coverage(1.0), 0.0);
    }

    #[test]
    fn retained_timeline_keeps_the_old_view_position_but_not_interaction() {
        let mut old = Timeline::new(480.0, 720.0);
        old.from_end = 64.0;
        old.at_end = false;
        old.selecting = true;
        old.place.set(Rectangle::new(
            iced::Point::new(12.0, 80.0),
            Size::new(720.0, 480.0),
        ));
        let retained = timeline_copy(&old);
        assert_eq!(retained.from_end, 64.0);
        assert!(!retained.at_end);
        assert_eq!(retained.place.get(), old.place.get());
        assert!(retained.selection.is_none());
        assert!(!retained.selecting);
    }

    #[test]
    fn dissolve_order_covers_every_block_once() {
        let mut order: Vec<_> = (0..BLOCKS).map(|index| (index * 37) % BLOCKS).collect();
        order.sort_unstable();
        assert_eq!(order, (0..BLOCKS).collect::<Vec<_>>());
    }

    #[test]
    fn only_the_matching_transition_can_release_retained_state() {
        let started = Instant::now();
        let mut state = State {
            active: Some(Active {
                started,
                duration: Duration::from_millis(250),
                easing: None,
                kind: TransitionKind::Fade,
                timeline: Timeline::new(480.0, 720.0),
                in_server: true,
            }),
            ..Default::default()
        };
        state.finish(started - Duration::from_millis(1));
        assert!(state.active.is_some());
        state.finish(started);
        assert!(state.active.is_none());
    }

    #[test]
    fn the_channels_duration_falls_back_to_the_themes_own_only_while_the_plugin_is_off() {
        let _guard = crate::tests::APP_START_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let native = Duration::from_millis(450);
        better_animations::set_enabled(false);
        let off = transition_timing(native);
        assert_eq!(off.duration, native);
        assert!(off.easing.is_none());
        assert_eq!(
            better_animations::duration_or(native, Surface::Channels, Phase::Enter),
            native
        );
        assert!(better_animations::easing_for(Surface::Channels, Phase::Enter).is_none());

        better_animations::set_enabled(true);
        let resolved = better_animations::resolve(
            &better_animations::settings(),
            Surface::Channels,
            Phase::Enter,
        )
        .expect("the default Channels module has a pack animation");
        let on = transition_timing(native);
        assert_eq!(
            on.duration,
            Duration::from_millis(u64::from(resolved.config.duration))
        );
        assert_eq!(on.easing, Some(resolved.config.easing));
        assert_eq!(
            better_animations::duration_or(native, Surface::Channels, Phase::Enter),
            Duration::from_millis(u64::from(resolved.config.duration))
        );
        assert!(better_animations::easing_for(Surface::Channels, Phase::Enter).is_some());
        better_animations::set_enabled(false);
    }

    #[test]
    fn the_switch_cooldown_guards_room_transitions_only_while_the_plugin_is_on() {
        let _guard = crate::tests::APP_START_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        better_animations::set(better_animations::Settings::default());
        better_animations::set_enabled(false);
        let mut state = State::default();
        state.note_switch(1000);
        assert!(
            state.switch_allowed(1001),
            "off, the switch is never held back"
        );

        better_animations::set_enabled(true);
        assert!(
            State::default().switch_allowed(1000),
            "no prior switch, allowed"
        );
        assert!(!state.switch_allowed(1500));
        assert!(!state.switch_allowed(1999));
        assert!(state.switch_allowed(2000));
        state.note_switch(3000);
        assert!(!state.switch_allowed(3500));
        assert!(state.switch_allowed(4000));
        better_animations::set_enabled(false);
    }

    #[test]
    fn easing_leaves_the_native_linear_progress_alone_and_stays_in_range() {
        assert_eq!(eased(0.25, None), 0.25);
        assert_eq!(eased(0.25, Some(&Easing::Linear)), 0.25);
        // A back curve overshoots past 1; the overlay clamps so the old
        // conversation never draws beyond the ground it fills.
        let back = Easing::Back { overshoot: 1.7 };
        for step in 0..=100 {
            let t = step as f32 / 100.0;
            let value = eased(t, Some(&back));
            assert!((0.0..=1.0).contains(&value), "t={t} value={value}");
        }
        assert_eq!(eased(0.0, Some(&back)), 0.0);
        assert_eq!(eased(1.0, Some(&back)), 1.0);
    }

    struct AnimationsOn;

    impl AnimationsOn {
        fn new(settings: better_animations::Settings) -> Self {
            better_animations::set(settings);
            better_animations::set_enabled(true);
            Self
        }
    }

    impl Drop for AnimationsOn {
        fn drop(&mut self) {
            better_animations::set_enabled(false);
            better_animations::set(better_animations::Settings::default());
        }
    }

    #[test]
    fn presets_translate_into_distinct_reveal_poses_and_fall_back_when_off() {
        let _guard = crate::tests::APP_START_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        better_animations::set_enabled(false);
        assert!(chat_reveal_spec(1000.0, 600.0, Color::BLACK).is_none());
        assert!(messages_reveal_spec(1000.0, 600.0, Color::BLACK).is_none());
        assert!(
            surface_reveal_spec(Surface::Channels, 1000.0, 600.0, Color::BLACK).is_none(),
            "off is instant"
        );

        let _on = AnimationsOn::new(better_animations::Settings::default());
        let settings = better_animations::settings();
        let channels_enter =
            better_animations::resolve(&settings, Surface::Channels, Phase::Enter).unwrap();
        let channels_exit =
            better_animations::resolve(&settings, Surface::Channels, Phase::Exit).unwrap();
        let chat = chat_reveal_spec(1000.0, 600.0, Color::BLACK).expect("chat reveal");
        assert_eq!(
            chat.enter_duration,
            Duration::from_millis(u64::from(channels_enter.config.duration))
        );
        assert_eq!(
            chat.exit_duration,
            Duration::from_millis(u64::from(channels_exit.config.duration))
        );
        assert_eq!(
            chat.enter_easing,
            reveal_easing(&channels_enter.config.easing)
        );
        assert!(
            !chat.enter.is_shown() && !chat.exit.is_shown(),
            "default Channels slip moves and fades both ways"
        );
        assert!(chat.enter.offset.y > 0.0);
        assert!(chat.exit.offset.y < 0.0);

        let messages = messages_reveal_spec(1000.0, 600.0, Color::BLACK).expect("messages reveal");
        assert_eq!(messages.enter_duration, Duration::from_millis(200));
        assert!(!messages.enter.is_shown());

        // Slide moves by the whole surface's height/width, not just a fade.
        let mut slide = better_animations::Settings::default();
        for surface in [Surface::Channels, Surface::Messages] {
            let module = slide.modules.get_mut(&surface).unwrap();
            module.enter = Some(better_animations::AnimationRef::preinstalled("slide"));
            module.exit = Some(better_animations::AnimationRef::preinstalled("slide"));
        }
        let _slide = AnimationsOn::new(slide);
        let slide_spec = messages_reveal_spec(1000.0, 600.0, Color::BLACK).unwrap();
        assert!(
            slide_spec.enter.offset.x.abs() > 500.0,
            "slide starts a full surface width away: {:?}",
            slide_spec.enter.offset
        );
        assert_eq!(slide_spec.enter.opacity, 1.0, "slide does not fade");

        // Point grows from nothing while fading.
        let mut point = better_animations::Settings::default();
        let module = point.modules.get_mut(&Surface::Messages).unwrap();
        module.enter = Some(better_animations::AnimationRef::preinstalled("point"));
        module.exit = Some(better_animations::AnimationRef::preinstalled("point"));
        let _point = AnimationsOn::new(point);
        let point_spec = messages_reveal_spec(1000.0, 600.0, Color::BLACK).unwrap();
        assert_eq!(point_spec.enter.scale, 0.0);
        assert_eq!(point_spec.exit.scale, 0.0);
        assert_eq!(point_spec.enter.opacity, 1.0);

        // A disabled Messages module falls back to Channels for chat, and is
        // instant for the timeline container alone.
        let mut disabled = better_animations::Settings::default();
        disabled
            .modules
            .get_mut(&Surface::Messages)
            .unwrap()
            .enabled = false;
        let _disabled = AnimationsOn::new(disabled);
        assert!(messages_reveal_spec(1000.0, 600.0, Color::BLACK).is_none());
        assert!(chat_reveal_spec(1000.0, 600.0, Color::BLACK).is_some());
    }

    fn start_preview() -> (App, tempfile::TempDir) {
        let local = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.local");
        std::fs::create_dir_all(&local).expect(".local");
        let folder = tempfile::tempdir_in(local).expect("test folder");
        (crate::tests::start_unguarded(&folder, true), folder)
    }

    #[test]
    fn chat_close_and_room_switch_snapshots_hold_until_their_done_message() {
        let _guard = crate::tests::APP_START_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let _on = AnimationsOn::new(better_animations::Settings::default());
        let (mut app, _folder) = start_preview();
        // Starting the window applies its registry, where a preview has the
        // plugin off; turn it on as Appearance does.
        better_animations::set(better_animations::Settings::default());
        better_animations::set_enabled(true);
        let old_room = app.selected.clone().expect("preview opens a room");
        let _ = app.view();
        let identity = app
            .theme_transition
            .chat
            .identity()
            .expect("the chat view recorded its identity");
        assert_eq!(identity.room, old_room);
        let old_header = identity.header.clone();

        // Switch rooms: the old conversation is retained for its exit and
        // the switch cooldown is noted.
        app.client.app.state.selected = Some("games".into());
        app.client.app.state.list_changes += 1;
        let _ = app.sync();
        let outgoing = app
            .theme_transition
            .outgoing_chat()
            .expect("outgoing conversation retained");
        assert_eq!(outgoing.header, old_header);
        assert!(!outgoing.timeline.messages.is_empty());
        let token = outgoing.token;
        assert!(app.theme_transition.last_switch_ms.is_some());

        // A second room change inside the cooldown is instant: no retained
        // conversation and no fresh reveal key.
        let key_before = app.theme_transition.chat.identity().unwrap().key;
        app.client.app.state.selected = Some("sam".into());
        app.client.app.state.list_changes += 1;
        let _ = app.sync();
        assert!(app.theme_transition.outgoing_chat().is_none());
        assert!(app.theme_transition.closing_chat().is_none());
        let _ = app.view();
        assert_eq!(
            app.theme_transition.chat.identity().unwrap().key,
            key_before,
            "a cooled switch swaps without a fresh reveal"
        );

        // The done message releases the retained conversation that started
        // it, while a late token from another transition changes nothing.
        let mut state = State {
            outgoing: Some(ClosingChat {
                token,
                key: 1,
                header: old_header.clone(),
                timeline: Timeline::new(480.0, 720.0),
                in_server: false,
                post_author: None,
            }),
            closing: Some(ClosingChat {
                token: token + Duration::from_millis(1),
                key: 2,
                header: old_header,
                timeline: Timeline::new(480.0, 720.0),
                in_server: false,
                post_author: None,
            }),
            ..Default::default()
        };
        state.finish(token);
        assert!(state.outgoing.is_none());
        assert!(state.closing.is_some(), "a different token stays");
        state.finish(token + Duration::from_millis(1));
        assert!(state.closing.is_none());
    }

    #[test]
    fn leaving_a_room_keeps_the_closing_chat_until_finished_and_plugin_off_is_instant() {
        let _guard = crate::tests::APP_START_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let _on = AnimationsOn::new(better_animations::Settings::default());
        let (mut app, _folder) = start_preview();
        better_animations::set(better_animations::Settings::default());
        better_animations::set_enabled(true);
        let old_header = app.header.clone();
        let _ = app.view();
        app.client.app.state.selected = None;
        app.client.app.state.list_changes += 1;
        let _ = app.sync();
        let closing = app
            .theme_transition
            .closing_chat()
            .expect("closing conversation held");
        assert_eq!(closing.header, old_header);
        assert!(!closing.timeline.messages.is_empty());
        let token = closing.token;
        // It is still produced by the view while the reveal runs, then the
        // done message clears it.
        let _ = app.view();
        assert!(app.theme_transition.closing_chat().is_some());
        app.theme_transition.finish(token);
        assert!(app.theme_transition.closing_chat().is_none());
        let _ = app.view();

        // With the plugin off a close is instant: nothing retained, no spec.
        better_animations::set_enabled(false);
        app.client.app.state.selected = Some(old_header_dummy_room().into());
        app.client.app.state.list_changes += 1;
        let _ = app.sync();
        app.client.app.state.selected = None;
        app.client.app.state.list_changes += 1;
        let _ = app.sync();
        assert!(app.theme_transition.closing_chat().is_none());
        assert!(app.theme_transition.outgoing_chat().is_none());
        assert!(chat_reveal_spec(1000.0, 600.0, Color::BLACK).is_none());
    }

    fn old_header_dummy_room() -> &'static str {
        "general"
    }
}
