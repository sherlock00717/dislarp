//! What's open over the window, in one list: the window's keys, its Escape
//! and the subscription that hands a field's Escape on all read it, so a
//! new dialog is one [`Layer`] and one line in [`LAYERS`].

use std::{
    cell::Cell,
    time::{Duration, Instant},
};

use dislarp_core::{
    application::Action,
    better_animations::{
        self, Axis, Easing as BetterEasing, Phase as BetterPhase, PresetSpec, Resolved, Surface,
        Translation,
    },
};
use iced::{
    Color, Element, Rectangle, Task, Transformation, Vector,
    advanced::{Renderer as _, Shell, widget::Operation},
    keyboard::{self, key},
    mouse,
    widget::operation,
    window,
};

use crate::{
    app::{App, Message},
    field, mfa, picker,
    widgets::{
        At, Hooks, Inner, Renderer, Stateless, Wrap, motion,
        reveal::{Easing as RevealEasing, Pose, RevealSpec, progress},
    },
};

/// Something open over the window. [`LAYERS`] holds them in the order they
/// take keys and Escape, topmost first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    Inbox,
    Mfa,
    /// Manage Accounts, with Add Account's linking in it.
    ManageAccounts,
    ConfirmDelete,
    /// A bot's select menu, over the app's form it may be on.
    SelectMenu,
    /// An app's form, unless its select menu is open over it.
    Modal,
    /// The Message Logger's edit-history modal.
    History,
    Viewer,
    Switcher,
    NewDm,
    Poll,
    LinkDialog,
    /// A server's Server Boosts dialog.
    Boosts,
    ServerDialog,
    /// A search's Filters dialog.
    SearchFilters,
    StatusEditor,
    AccountPopover,
    HeaderPopover,
    ProfileEditor,
    Settings,
    ServerSettings,
    ChannelSettings,
    Forwarding,
    SwitchVoice,
    PersonDialog,
    Reactions,
    AddFriend,
    Leaving,
    Menu,
    CallPopup,
    ClipFull,
    FullCall,
    Picker,
    ServerCard,
    ExpressionCard,
    TagCard,
    Card,
    RoleCard,
    Selection,
    TagsMenu,
    /// Then in Discord's order: the search, an edit, a reply.
    Search,
    Editing,
    Compose,
    /// The thread beside's New Thread form, then its reply.
    AsideForm,
    AsideReply,
}

/// Every layer, in the order they take keys and Escape.
const LAYERS: [Layer; 45] = [
    Layer::Inbox,
    Layer::Mfa,
    Layer::ManageAccounts,
    Layer::ConfirmDelete,
    Layer::SelectMenu,
    Layer::Modal,
    Layer::History,
    Layer::Viewer,
    Layer::Switcher,
    Layer::NewDm,
    Layer::Poll,
    Layer::LinkDialog,
    Layer::Boosts,
    Layer::ServerDialog,
    Layer::SearchFilters,
    Layer::StatusEditor,
    Layer::AccountPopover,
    Layer::HeaderPopover,
    Layer::ProfileEditor,
    Layer::Settings,
    Layer::ServerSettings,
    Layer::ChannelSettings,
    Layer::Forwarding,
    Layer::SwitchVoice,
    Layer::PersonDialog,
    Layer::Reactions,
    Layer::AddFriend,
    Layer::Leaving,
    Layer::Menu,
    Layer::CallPopup,
    Layer::ClipFull,
    Layer::FullCall,
    Layer::Picker,
    Layer::ServerCard,
    Layer::ExpressionCard,
    Layer::TagCard,
    Layer::Card,
    Layer::RoleCard,
    Layer::Selection,
    Layer::TagsMenu,
    Layer::Search,
    Layer::Editing,
    Layer::Compose,
    Layer::AsideForm,
    Layer::AsideReply,
];

/// The popups that open and close in motion (`widgets::motion`), layer by
/// layer. A profile's full view opens on its own, as
/// [`Popup::FullProfile`], over the card it may open from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Popup {
    Layer(Layer),
    FullProfile,
}

impl Popup {
    /// Its bit in [`Opening`]'s mask: a layer's place in [`LAYERS`], the
    /// full profile's past them.
    fn bit(self) -> u32 {
        match self {
            Popup::Layer(layer) => LAYERS
                .iter()
                .position(|each| *each == layer)
                .expect("every layer is in LAYERS") as u32,
            Popup::FullProfile => LAYERS.len() as u32,
        }
    }
}

/// The popups moving: each open one, and each closed one still drawn
/// going ([`crate::slot::Slot::leaving`]). Kept here rather than in the
/// widget tree, whose state goes with the layers' places as one under
/// them opens or closes.
#[derive(Default)]
pub struct Opening {
    open: u64,
    leaving: u64,
    moving: Vec<Moving>,
}

/// A popup opening or closing: its bit, when it was first drawn so (empty
/// until then), which its `Motion` reads.
struct Moving {
    bit: u32,
    start: Cell<Option<Instant>>,
    closing: bool,
}

impl Layer {
    /// Whether it opens as a popup, growing and its dim fading in
    /// ([`Popup`]).
    fn moves(self) -> bool {
        matches!(
            self,
            Layer::Mfa
                | Layer::ManageAccounts
                | Layer::Switcher
                | Layer::NewDm
                | Layer::Poll
                | Layer::LinkDialog
                | Layer::Boosts
                | Layer::ServerDialog
                | Layer::SearchFilters
                | Layer::StatusEditor
                | Layer::HeaderPopover
                | Layer::ProfileEditor
                | Layer::Settings
                | Layer::ServerSettings
                | Layer::ChannelSettings
                | Layer::Forwarding
                | Layer::SwitchVoice
                | Layer::PersonDialog
                | Layer::Reactions
                | Layer::AddFriend
                | Layer::Leaving
                | Layer::ServerCard
                | Layer::ExpressionCard
                | Layer::TagCard
                | Layer::Card
                | Layer::RoleCard
        )
    }

    /// Whether opening and closing this layer uses a theme's popup cue.
    pub(super) fn cued_popup(self) -> bool {
        self.moves()
    }

    /// Whether it takes every key no field took while it's open; the
    /// others take only Escape, the rest of the keys going on to the
    /// timeline and the composer.
    fn takes_keys(self) -> bool {
        !matches!(
            self,
            Layer::Inbox
                | Layer::SelectMenu
                | Layer::Forwarding
                | Layer::CallPopup
                | Layer::FullCall
                | Layer::Picker
                | Layer::ServerCard
                | Layer::ExpressionCard
                | Layer::TagCard
                | Layer::Card
                | Layer::RoleCard
                | Layer::Selection
                | Layer::TagsMenu
                | Layer::Search
                | Layer::Editing
                | Layer::Compose
                | Layer::AsideForm
                | Layer::AsideReply
        )
    }

    /// Whether an Escape a field passed on ([`App::escape`]) closes it:
    /// those that take only Escape, the menu, and the switch-voice prompt,
    /// which no field is in.
    fn closes_on_escape(self) -> bool {
        !self.takes_keys() || matches!(self, Layer::Menu | Layer::SwitchVoice)
    }

    /// Whether a field in it keeps Escape to itself, only letting go of the
    /// keys: while one is open, a captured Escape closes it all the same.
    fn field_keeps_escape(self) -> bool {
        matches!(
            self,
            Layer::AddFriend
                | Layer::ManageAccounts
                | Layer::PersonDialog
                | Layer::Forwarding
                | Layer::Settings
                | Layer::ServerSettings
                | Layer::ChannelSettings
                | Layer::ProfileEditor
                | Layer::StatusEditor
                | Layer::NewDm
                | Layer::Poll
                | Layer::Switcher
                | Layer::ServerDialog
                | Layer::LinkDialog
                | Layer::SearchFilters
                | Layer::HeaderPopover
                | Layer::Search
                | Layer::TagsMenu
                | Layer::Modal
                | Layer::Card
        )
    }
}

/// The preinstalled BetterAnimations easing in the kit's reveal curves.
fn reveal_easing(easing: &BetterEasing) -> RevealEasing {
    use crate::widgets::reveal::{BezierMode, EasingStyle};
    use dislarp_core::better_animations::{BezierMode as BetterMode, EasingStyle as BetterStyle};
    match easing {
        BetterEasing::Linear => RevealEasing::Linear,
        BetterEasing::Ease => RevealEasing::Ease,
        BetterEasing::Back { overshoot } => RevealEasing::Back {
            overshoot: *overshoot,
        },
        BetterEasing::Elastic { amplitude, period } => RevealEasing::Elastic {
            amplitude: *amplitude,
            period: *period,
        },
        BetterEasing::Steps { amount } => RevealEasing::Steps { amount: *amount },
        BetterEasing::Bezier { mode, style } => RevealEasing::Bezier {
            mode: match mode {
                BetterMode::In => BezierMode::In,
                BetterMode::Out => BezierMode::Out,
                BetterMode::InOut => BezierMode::InOut,
            },
            style: match style {
                BetterStyle::Sine => EasingStyle::Sine,
                BetterStyle::Quad => EasingStyle::Quad,
                BetterStyle::Cubic => EasingStyle::Cubic,
                BetterStyle::Quart => EasingStyle::Quart,
                BetterStyle::Quint => EasingStyle::Quint,
                BetterStyle::Circ => EasingStyle::Circ,
                BetterStyle::Expo => EasingStyle::Expo,
                BetterStyle::Bounce => EasingStyle::Bounce,
            },
        },
    }
}

fn translation_offset(translation: Translation, enter: bool) -> Vector {
    let pick = |from: f32, to: f32| if enter { from } else { to };
    match translation {
        Translation::Pixels { axis, from, to } => {
            let value = pick(from, to);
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
            let value = pick(from_percent, to_percent) / 100.0 * 80.0;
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
            let sign = pick(from_sign, to_sign);
            let value = sign * (overshoot_px.max(0.0) + 28.0);
            match axis {
                Axis::X => Vector::new(value, 0.0),
                Axis::Y => Vector::new(0.0, value),
                Axis::Z => Vector::ZERO,
            }
        }
    }
}

/// The start (enter) or end (exit) reveal pose for one resolved preset.
fn preset_pose(spec: &PresetSpec, phase: BetterPhase) -> Pose {
    use dislarp_core::better_animations::BackdropEffect;
    let enter = phase == BetterPhase::Enter;
    let pick = |pair: Option<(f32, f32)>, fallback: f32| match pair {
        Some((from, to)) => {
            if enter {
                from
            } else {
                to
            }
        }
        None => fallback,
    };
    let mut pose = Pose {
        offset: spec.translate.map_or(Vector::ZERO, |translation| {
            translation_offset(translation, enter)
        }),
        scale: pick(spec.scale, 1.0),
        opacity: pick(spec.opacity, 1.0),
        blur: pick(spec.blur_px, 0.0),
    };
    if let Some(backdrop) = spec.backdrop {
        match backdrop {
            BackdropEffect::Solid {
                from_alpha,
                to_alpha,
                ..
            } => {
                let alpha = if enter { from_alpha } else { to_alpha };
                pose.opacity *= (alpha / 0.7).clamp(0.0, 1.0);
            }
            BackdropEffect::Blur { from_px, to_px } => {
                pose.blur = pose.blur.max(if enter { from_px } else { to_px });
            }
            BackdropEffect::Grayscale { from, to } => {
                let amount = if enter { from } else { to };
                pose.opacity *= (1.0 - amount).clamp(0.0, 1.0);
            }
        }
    }
    if spec.clip.is_some() && spec.opacity.is_none() && spec.scale.is_none() {
        pose.opacity = 0.0;
    }
    if spec.rotation.is_some() && spec.scale.is_none() {
        pose.scale *= 0.96;
    }
    pose
}

fn reveal_from_resolved(
    enter: Option<&Resolved>,
    exit: Option<&Resolved>,
    fallback: RevealSpec,
) -> RevealSpec {
    let mut spec = fallback;
    if let Some(resolved) = enter {
        spec.enter = preset_pose(&resolved.spec, BetterPhase::Enter);
        spec.enter_duration = Duration::from_millis(u64::from(resolved.config.duration));
        spec.enter_easing = reveal_easing(&resolved.config.easing);
    }
    if let Some(resolved) = exit {
        spec.exit = preset_pose(&resolved.spec, BetterPhase::Exit);
        spec.exit_duration = Duration::from_millis(u64::from(resolved.config.duration));
        spec.exit_easing = reveal_easing(&resolved.config.easing);
    }
    spec.delay = Duration::ZERO;
    spec.stagger = Duration::ZERO;
    spec.order = 0;
    spec
}

/// The reveal spec for one BetterAnimations surface, when the plugin is
/// on, the surface's module is enabled, and motion is allowed.
pub(crate) fn surface_spec(surface: Surface, reduced: bool, ground: Color) -> Option<RevealSpec> {
    if reduced || !better_animations::enabled() {
        return None;
    }
    let settings = better_animations::settings();
    let enter = better_animations::resolve(&settings, surface, BetterPhase::Enter);
    let exit = better_animations::resolve(&settings, surface, BetterPhase::Exit);
    if enter.is_none() && exit.is_none() {
        return None;
    }
    let mut spec = reveal_from_resolved(
        enter.as_ref(),
        exit.as_ref(),
        RevealSpec::new().ground(ground),
    );
    spec.ground = ground;
    Some(spec)
}

/// A modal dialog's reveal: the Modals preset drives its transform and
/// pacing, while the Backdrop preset contributes the scrim's fade/blur.
pub(crate) fn dialog_spec(reduced: bool, ground: Color) -> Option<RevealSpec> {
    let content = surface_spec(Surface::Modals, reduced, ground);
    let backdrop = surface_spec(Surface::Backdrop, reduced, ground);
    match (content, backdrop) {
        (None, None) => None,
        (Some(spec), None) => Some(spec),
        (None, Some(spec)) => Some(spec),
        (Some(mut spec), Some(backdrop)) => {
            spec.enter.opacity = backdrop.enter.opacity;
            spec.exit.opacity = backdrop.exit.opacity;
            spec.enter.blur = spec.enter.blur.max(backdrop.enter.blur);
            spec.exit.blur = spec.exit.blur.max(backdrop.exit.blur);
            Some(spec)
        }
    }
}

/// The local reveal a popup's layer uses: its clock is kept by [`Opening`]
/// rather than the widget tree, so its place in the stack can change.
struct LayerReveal<'a, M> {
    start: &'a Cell<Option<Instant>>,
    closing: bool,
    spec: RevealSpec,
    gone: Option<M>,
}

impl<M> LayerReveal<'_, M> {
    fn pose_at(&self, now: Instant) -> (f32, Pose) {
        let start = *self.start.get().get_or_insert(now);
        self.start.set(Some(start));
        let elapsed = now.saturating_duration_since(start);
        let delay = self.spec.delay_for();
        let (from, to, duration, easing, pose) = if self.closing {
            (
                1.0,
                0.0,
                self.spec.exit_duration,
                self.spec.exit_easing,
                self.spec.exit,
            )
        } else {
            (
                0.0,
                1.0,
                self.spec.enter_duration,
                self.spec.enter_easing,
                self.spec.enter,
            )
        };
        let openness = if elapsed < delay {
            from
        } else {
            progress(from, to, duration, easing, elapsed - delay)
        };
        (openness, pose.at(openness))
    }
}

fn layer_transformation(bounds: Rectangle, pose: Pose) -> Transformation {
    let centre = bounds.center();
    Transformation::translate(pose.offset.x, pose.offset.y)
        * Transformation::translate(centre.x, centre.y)
        * Transformation::scale(pose.scale)
        * Transformation::translate(-centre.x, -centre.y)
}

fn layer_reveal<'a, M: Clone + 'a>(
    layer: impl Into<Element<'a, M>>,
    start: &'a Cell<Option<Instant>>,
    closing: bool,
    spec: RevealSpec,
    gone: Option<M>,
) -> Element<'a, M> {
    Wrap::new(
        layer,
        LayerReveal {
            start,
            closing,
            spec,
            gone,
        },
    )
    .into()
}

impl<M: Clone> Hooks<M> for LayerReveal<'_, M> {
    type State = Stateless;

    fn update(
        &mut self,
        _state: &mut Stateless,
        event: &iced::Event,
        _at: At,
        shell: &mut Shell<'_, M>,
        child: &mut Inner<'_, '_, M>,
    ) {
        let now = match event {
            iced::Event::Window(window::Event::RedrawRequested(now)) => *now,
            _ => Instant::now(),
        };
        let start = *self.start.get().get_or_insert(now);
        self.start.set(Some(start));
        let elapsed = now.saturating_duration_since(start);
        let total = self
            .spec
            .delay_for()
            .saturating_add(self.spec.duration_for(!self.closing));
        if elapsed < total {
            shell.request_redraw();
        } else if self.closing
            && let Some(gone) = &self.gone
        {
            shell.publish(gone.clone());
        }
        if !self.closing {
            child.update(shell);
        }
    }

    fn interaction(
        &self,
        _state: &Stateless,
        _at: At,
        child: mouse::Interaction,
    ) -> mouse::Interaction {
        if self.closing {
            mouse::Interaction::None
        } else {
            child
        }
    }

    fn overlays(&self) -> bool {
        !self.closing
    }

    fn operate(
        &mut self,
        _state: &mut Stateless,
        operation: &mut dyn Operation,
        child: &mut dyn FnMut(&mut dyn Operation),
    ) {
        if !self.closing {
            child(operation);
        }
    }

    fn draw(
        &self,
        _state: &Stateless,
        renderer: &mut Renderer,
        at: At,
        child: &mut dyn FnMut(&mut Renderer),
    ) {
        let (openness, pose) = self.pose_at(Instant::now());
        if openness <= 0.0 {
            return;
        }
        if pose.is_shown() {
            child(renderer);
            return;
        }
        let transform = layer_transformation(at.child, pose);
        renderer.with_transformation(transform, |renderer| child(renderer));
        let veil = pose.veil();
        if veil > 0.0 && self.spec.ground.a > 0.0 {
            let moved = at.child * transform;
            motion::cover(renderer, moved, at.viewport, self.spec.ground, veil);
        }
    }
}

/// Which BetterAnimations surface a popup's layer follows.
impl Popup {
    fn surface(self) -> Surface {
        match self {
            Popup::FullProfile => Surface::Layers,
            Popup::Layer(layer) => match layer {
                Layer::Settings | Layer::ServerSettings | Layer::ChannelSettings => {
                    Surface::Settings
                }
                Layer::HeaderPopover
                | Layer::ProfileEditor
                | Layer::ServerCard
                | Layer::ExpressionCard
                | Layer::TagCard
                | Layer::Card
                | Layer::RoleCard => Surface::Popouts,
                _ => Surface::Modals,
            },
        }
    }
}

fn popup_spec(popup: Popup, reduced: bool, ground: Color) -> Option<RevealSpec> {
    match popup.surface() {
        Surface::Modals => dialog_spec(reduced, ground),
        surface => surface_spec(surface, reduced, ground),
    }
}

impl App {
    /// Whether `layer` is open now.
    fn is_open(&self, layer: Layer) -> bool {
        let state = self.client.state();
        match layer {
            Layer::Inbox => self.inbox.is_some(),
            Layer::Mfa => self.client.app.mfa_prompt().is_some(),
            Layer::ManageAccounts => state.manage_accounts.is_some(),
            Layer::ConfirmDelete => state
                .confirm_delete
                .as_deref()
                .is_some_and(|item| !crate::dialogs::delete_closing_for(Some(item))),
            Layer::SelectMenu => state.select_menu.is_some(),
            Layer::Modal => state.interaction_modal.is_some() && state.select_menu.is_none(),
            Layer::History => self.history.is_open(),
            Layer::Viewer => self.viewer.is_open(state) && self.win.menu.is_none(),
            Layer::Switcher => state.switcher.is_some(),
            Layer::NewDm => state.new_dm.is_some(),
            Layer::Poll => state.poll_draft.is_some(),
            Layer::LinkDialog => crate::link_dialogs::is_open(state),
            Layer::Boosts => self.sidebar.boosts_open,
            Layer::SearchFilters => crate::search_filters::is_open(self),
            Layer::ServerDialog => crate::server_dialogs::is_open(state),
            Layer::StatusEditor => state.status_editor.is_some(),
            Layer::AccountPopover => self.status.popover.is_some(),
            Layer::HeaderPopover => crate::header_popovers::popover_open(self),
            Layer::ProfileEditor => self.editor_open(),
            Layer::Settings => self.win.settings.is_open(),
            Layer::ServerSettings => self.server_screen.is_open(),
            Layer::ChannelSettings => self.channel_screen.is_open(),
            Layer::Forwarding => state.forwarding.is_some(),
            Layer::SwitchVoice => state.switch_voice.is_some(),
            Layer::PersonDialog => state.person_dialog.is_some() && self.person.closing.is_none(),
            Layer::Reactions => state.reactions.is_some(),
            Layer::AddFriend => state.add_friend.is_some(),
            Layer::Leaving => self
                .leaving
                .as_deref()
                .is_some_and(|link| !crate::dialogs::leaving_closing_for(Some(link))),
            Layer::Menu => self
                .win
                .menu
                .as_ref()
                .is_some_and(|menu| menu.leaving.is_none()),
            Layer::CallPopup => self.call.popup.is_some() || self.call.share_listing.is_some(),
            Layer::ClipFull => self.playback.clip_full,
            Layer::FullCall => crate::call::stage::full_shown(self),
            Layer::Picker => self.win.picker.is_open(),
            Layer::ServerCard => self.cards.server.is_some(),
            Layer::ExpressionCard => self.cards.expression.is_some(),
            Layer::TagCard => self.win.tag_card.is_open(),
            Layer::Card => self.profiles.card.is_some() || self.profiles.shown.is_some(),
            Layer::RoleCard => state.role.is_some(),
            Layer::Selection => self.timeline.selection.is_some(),
            Layer::TagsMenu => self.forum_post.tags_menu,
            Layer::Search => crate::search::search_shown(self),
            Layer::Editing => self.composer.editing.is_some(),
            Layer::Compose => state.compose().is_some(),
            Layer::AsideForm => crate::thread::aside_shown(self) && state.new_thread().is_some(),
            Layer::AsideReply => {
                crate::thread::aside_shown(self) && state.aside_compose().is_some()
            }
        }
    }

    /// Notes the popups that opened and closed since the last message: one
    /// that opened starts its motion as it's first drawn, one closed that's
    /// drawn going starts closing, and the rest forget theirs. Nothing
    /// changes while the same popups stay open and the same go.
    pub(super) fn follow_popups(&mut self) {
        let popup_motion = self.theme.motion();
        let mut open = 0u64;
        for (at, layer) in LAYERS.iter().enumerate() {
            if layer.moves() && self.is_open(*layer) {
                open |= 1 << at;
            }
        }
        if self
            .profiles
            .shown
            .as_ref()
            .is_some_and(|shown| shown.look.view.large)
        {
            open |= 1 << Popup::FullProfile.bit();
        }
        let leaving = self.popups_leaving();
        let opening = &mut self.opening;
        if open == opening.open && leaving == opening.leaving {
            return;
        }
        opening.moving.retain_mut(|moving| {
            let bit = 1 << moving.bit;
            if open & bit != 0 || moving.closing {
                return open & bit != 0 || leaving & bit != 0;
            }
            if leaving & bit == 0 {
                return false;
            }
            // Just closed, and drawn going.
            moving.start = Cell::new(None);
            moving.closing = true;
            true
        });
        let now = Instant::now();
        for bit in 0..u64::BITS {
            if open & !opening.open & (1 << bit) == 0 {
                continue;
            }
            // One opened again as it closes grows on from there.
            let start = match opening.moving.iter().position(|each| each.bit == bit) {
                Some(at) => match opening.moving.remove(at).start.get() {
                    Some(closing) => Some(motion::reopened(popup_motion, closing, now)),
                    None => now.checked_sub(popup_motion.duration(false)),
                },
                None => None,
            };
            opening.moving.push(Moving {
                bit,
                start: Cell::new(start),
                closing: false,
            });
        }
        opening.open = open;
        opening.leaving = leaving;
    }

    /// The popups closed and still drawn going, by their bits: the
    /// screens the window keeps closed ([`crate::slot::Closes::LEAVES`]).
    fn popups_leaving(&self) -> u64 {
        let mut leaving = 0;
        if self.win.settings.leaving().is_some() {
            leaving |= 1 << Popup::Layer(Layer::Settings).bit();
        }
        if self.win.tag_card.leaving().is_some() {
            leaving |= 1 << Popup::Layer(Layer::TagCard).bit();
        }
        leaving
    }

    /// `popup` closed has been drawn going: what it showed goes.
    pub(super) fn popup_gone(&mut self, popup: Popup) {
        match popup {
            Popup::Layer(Layer::Settings) => self.win.settings.gone(),
            Popup::Layer(Layer::TagCard) => self.win.tag_card.gone(),
            _ => {}
        }
        let bit = popup.bit();
        self.opening
            .moving
            .retain(|moving| !(moving.closing && moving.bit == bit));
    }

    /// The popups moving, by their bits and whether each is closing, for
    /// the tests.
    #[cfg(test)]
    pub(crate) fn popups_moving(&self) -> Vec<(u32, bool)> {
        self.opening
            .moving
            .iter()
            .map(|moving| (moving.bit, moving.closing))
            .collect()
    }

    /// The call's switch prompt, opening as a popup.
    pub fn switch_popup<'a>(
        &'a self,
        layer: iced::Element<'a, Message>,
    ) -> iced::Element<'a, Message> {
        self.popup(Popup::Layer(Layer::SwitchVoice), layer)
    }

    /// `layer`, opening or closing as `popup` does ([`Popup`]).
    pub(super) fn popup<'a>(
        &'a self,
        popup: Popup,
        layer: iced::Element<'a, Message>,
    ) -> iced::Element<'a, Message> {
        let bit = popup.bit();
        let style = self.theme.motion();
        let reduced = self.layout.reduced_motion();
        let better = popup_spec(popup, reduced, self.theme.chat);
        // These two reveal and finish closing in their own views, so an
        // outer reveal would animate them twice.
        if matches!(popup, Popup::Layer(Layer::PersonDialog | Layer::Leaving)) && better.is_some() {
            return layer;
        }
        match self.opening.moving.iter().find(|each| each.bit == bit) {
            Some(moving) if moving.closing => match better {
                Some(spec) => layer_reveal(
                    layer,
                    &moving.start,
                    true,
                    spec,
                    Some(Message::PopupGone(popup)),
                ),
                None => motion::leave(layer, &moving.start, Message::PopupGone(popup), style),
            },
            Some(moving) => match better {
                Some(spec) => layer_reveal(layer, &moving.start, false, spec, None),
                None => motion::motion(layer, &moving.start, style),
            },
            None => layer,
        }
    }

    /// What's open, in the order they take keys and Escape.
    pub fn layers(&self) -> impl Iterator<Item = Layer> + '_ {
        LAYERS.into_iter().filter(|layer| self.is_open(*layer))
    }

    /// Whether a layer that takes every key is open: a dialog, a menu, the
    /// settings.
    pub fn keys_held(&self) -> bool {
        self.layers().any(Layer::takes_keys)
    }

    /// Whether an open layer's field keeps Escape, which the window then
    /// takes as captured (`App::subscription`).
    pub fn field_keeps_escape(&self) -> bool {
        self.layers().any(Layer::field_keeps_escape)
    }

    /// Keys no field took: the first open layer that takes every key has
    /// them; else a voice message's volume open has its own, then the
    /// keyboard's steps through messages, Ctrl+C for the
    /// timeline's selection, Escape for the first thing it closes, and
    /// typing and Ctrl+V for the composer.
    pub fn key(
        &mut self,
        key: keyboard::Key,
        modifiers: keyboard::Modifiers,
        typed: Option<dislarp_iced_kit::field::Typed>,
    ) -> Task<Message> {
        let named = match &key {
            keyboard::Key::Named(named) => Some(*named),
            _ => None,
        };
        // The Slint build's emergency way back from a theme that made the window
        // difficult to use. This runs before any overlay takes keys, and
        // `Message::Pressed` has already mapped the physical T to Latin for
        // keyboard layouts without Latin letters.
        if modifiers.control()
            && modifiers.shift()
            && !modifiers.alt()
            && key.as_ref() == keyboard::Key::Character("t")
        {
            self.turn_package_off();
            return Task::none();
        }
        // The inbox's Unreads tab's list keys, while it shows; its other
        // keys go on to the composer as before.
        if let Some(task) = crate::window_bar::inbox_key(self, &key, modifiers) {
            return task;
        }
        let taker = self.layers().find(|layer| layer.takes_keys());
        if let Some(layer) = taker {
            return self.layer_key(layer, &key, named, modifiers);
        }
        if let Some(task) = crate::picker::gifs_key(self, &key, modifiers) {
            return task;
        }
        if let Some(task) = crate::playback::voice_key(self, named) {
            return task;
        }
        if self.keyed.is_some()
            && let Some(task) = crate::timeline::keys::browse_key(self, &key, modifiers)
        {
            return task;
        }
        if let Some(task) = crate::sidebar::tree::pressed(self, &key, modifiers) {
            return task;
        }
        if modifiers.command()
            && key.as_ref() == keyboard::Key::Character("c")
            && let Some(copied) = crate::timeline::selection::copied_selection(self)
        {
            return iced::clipboard::write(copied);
        }
        if named == Some(key::Named::Escape) {
            return self.escape();
        }
        crate::composer::type_anywhere(self, &key, modifiers, typed)
    }

    /// A key for a layer that takes them all: those with keys of their own
    /// have their handler, the rest close on Escape, and the switch-voice
    /// prompt and the leave dialog say yes on Enter.
    fn layer_key(
        &mut self,
        layer: Layer,
        key: &keyboard::Key,
        named: Option<key::Named>,
        modifiers: keyboard::Modifiers,
    ) -> Task<Message> {
        match (layer, named) {
            (Layer::ConfirmDelete, _) => crate::dialogs::confirm_key(self, named),
            (Layer::Viewer, _) => {
                let mut cx = crate::ctx::cx!(self);
                self.viewer.key(named, &mut cx)
            }
            (Layer::Switcher, _) => {
                let mut cx = crate::ctx::cx!(self);
                self.quick.key(named, modifiers.shift(), &mut cx)
            }
            (Layer::LinkDialog, _) => {
                let mut cx = crate::ctx::cx!(self);
                self.link_dialogs.key(named, &mut cx)
            }
            (Layer::ServerDialog, _) => {
                let mut cx = crate::ctx::cx!(self);
                self.server_dialogs.key(named, &mut cx)
            }
            (Layer::PersonDialog, _) => {
                let mut cx = crate::ctx::cx!(self);
                self.person.key(named, &mut cx)
            }
            (Layer::Menu, _) => crate::menus::menu_key(self, key, named),
            (Layer::ClipFull, _) => crate::playback::clip_key(self, named),
            (Layer::SwitchVoice, Some(key::Named::Enter)) => {
                crate::call::update(self, crate::call::Event::Switch(true))
            }
            (Layer::Leaving, Some(key::Named::Enter)) => crate::dialogs::leave(self, true),
            // Settings → Themes from the keyboard.
            (
                Layer::Settings,
                Some(named @ (key::Named::Tab | key::Named::Enter | key::Named::Space)),
            ) if self
                .win
                .settings
                .get()
                .is_some_and(|settings| settings.section() == crate::settings::Section::Themes) =>
            {
                let key = match named {
                    key::Named::Tab if modifiers.shift() => crate::settings::ThemeKey::Previous,
                    key::Named::Tab => crate::settings::ThemeKey::Next,
                    _ => crate::settings::ThemeKey::Activate,
                };
                self.settings_event(crate::settings::Event::ThemeKey(key))
            }
            (_, Some(key::Named::Escape)) => self.shut(layer),
            _ => Task::none(),
        }
    }

    /// Escape where nothing else took it: the first open thing it closes.
    pub fn escape(&mut self) -> Task<Message> {
        let first = self.layers().find(|layer| layer.closes_on_escape());
        match first {
            Some(layer) => self.shut(layer),
            None => Task::none(),
        }
    }

    /// Closes `layer` as Escape does.
    fn shut(&mut self, layer: Layer) -> Task<Message> {
        match layer {
            Layer::Inbox => {
                self.inbox = None;
                Task::none()
            }
            Layer::Mfa => {
                let mut cx = crate::ctx::cx!(self);
                self.mfa.update(mfa::Event::Cancel, &mut cx)
            }
            Layer::ManageAccounts => crate::accounts::escape(self),
            Layer::SelectMenu => {
                let mut cx = crate::ctx::cx!(self);
                crate::bot_select::update(crate::bot_select::Event::Close, &mut cx)
            }
            Layer::Modal => {
                let mut cx = crate::ctx::cx!(self);
                self.modal.update(crate::bot_modal::Event::Close, &mut cx)
            }
            Layer::History => {
                self.history.item = None;
                Task::none()
            }
            Layer::NewDm => self.switcher_event(crate::switcher::Event::CloseNewDm),
            // The picker over a poll or the status editor goes first.
            Layer::Poll | Layer::StatusEditor if self.win.picker.is_open() => {
                crate::picker::close_picker(self)
            }
            Layer::Poll => self.switcher_event(crate::switcher::Event::ClosePoll),
            Layer::StatusEditor => self.status_event(crate::status::Event::Cancel),
            Layer::AccountPopover => self.status_event(crate::status::Event::Close),
            Layer::HeaderPopover => {
                crate::header_popovers::popover_event(self, crate::header_popovers::Event::Close)
            }
            Layer::ProfileEditor => self.editor_escape(),
            Layer::Settings => self.settings_escape(),
            Layer::ServerSettings => self.server_settings_escape(),
            Layer::ChannelSettings => self.channel_settings_escape(),
            Layer::Forwarding => {
                let mut cx = crate::ctx::cx!(self);
                self.forward.update(crate::forward::Event::Close, &mut cx)
            }
            Layer::SwitchVoice => crate::call::update(self, crate::call::Event::Switch(false)),
            Layer::Reactions => {
                let mut cx = crate::ctx::cx!(self);
                self.reactions
                    .update(crate::reactions::Event::Close, &mut cx)
            }
            Layer::AddFriend => crate::friends::update(self, crate::friends::Event::CloseAdd),
            Layer::SearchFilters => {
                crate::search_filters::update(self, crate::search_filters::FiltersEvent::Close)
            }
            Layer::Leaving => crate::dialogs::leave(self, false),
            Layer::Boosts => crate::sidebar::update(self, crate::sidebar::Event::Boosts(false)),
            Layer::Menu => crate::menus::update(self, crate::menus::Event::Close),
            // A setting's choices beside the share menu go first, as a
            // menu's submenu does.
            Layer::CallPopup if crate::call::popups::share::close_side(self) => Task::none(),
            Layer::CallPopup => {
                crate::call::popups::close_popup(self);
                crate::composer::refocus(self)
            }
            Layer::ClipFull => {
                crate::playback::clip_event(self, crate::playback::Clip::Full(false))
            }
            Layer::FullCall => crate::call::update(self, crate::call::Event::Full(false)),
            Layer::Picker => {
                crate::picker::picker_event(self, picker::Event::Field(field::Event::Escape))
            }
            Layer::ServerCard => self.info_event(crate::info_cards::Event::CloseServer),
            Layer::ExpressionCard => self.info_event(crate::info_cards::Event::CloseExpression),
            Layer::TagCard => self.tag_card_event(crate::tag_card::Event::Close),
            Layer::Card => {
                self.profiles.revert_note();
                self.update(Message::Profile(crate::profile::Event::Close))
            }
            Layer::RoleCard => self.info_event(crate::info_cards::Event::CloseRole),
            Layer::Selection => {
                self.timeline.selection = None;
                Task::none()
            }
            Layer::TagsMenu => crate::forum::update(self, crate::forum::Event::TagsMenu(false)),
            Layer::Search => {
                let mut cx = crate::ctx::cx!(self);
                self.searching.update(crate::search::Event::Clear, &mut cx)
            }
            Layer::Editing => {
                self.client.dispatch(Action::CancelEdit);
                Task::batch([self.sync(), operation::focus(crate::composer::COMPOSER)])
            }
            Layer::Compose => {
                self.client.dispatch(Action::CancelCompose);
                self.sync()
            }
            Layer::AsideForm => crate::thread::update(self, crate::thread::Event::CloseForm),
            Layer::AsideReply => crate::thread::update(self, crate::thread::Event::CancelReply),
            // These take Escape in their own key handlers (`layer_key`).
            Layer::ConfirmDelete
            | Layer::Viewer
            | Layer::Switcher
            | Layer::LinkDialog
            | Layer::ServerDialog
            | Layer::PersonDialog => Task::none(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dislarp_core::better_animations::{AnimationConfig, Settings};
    use iced::{Point, Size};

    struct Saved {
        _lock: std::sync::MutexGuard<'static, ()>,
        enabled: bool,
        settings: Settings,
    }

    fn save() -> Saved {
        let lock = crate::tests::APP_START_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let enabled = better_animations::enabled();
        let settings = better_animations::settings();
        better_animations::set_enabled(false);
        better_animations::set(Settings::default());
        Saved {
            _lock: lock,
            enabled,
            settings,
        }
    }

    impl Drop for Saved {
        fn drop(&mut self) {
            better_animations::set_enabled(self.enabled);
            better_animations::set(self.settings.clone());
        }
    }

    #[test]
    fn every_layer_is_listed_once() {
        for (at, layer) in LAYERS.iter().enumerate() {
            assert!(!LAYERS[at + 1..].contains(layer), "{layer:?} twice");
        }
    }

    #[test]
    fn better_animations_wires_menu_and_dialog_reveals_and_falls_back() {
        let _saved = save();
        assert!(
            surface_spec(Surface::ContextMenu, false, Color::BLACK).is_none(),
            "plugin off has no BetterAnimations reveal"
        );
        assert!(dialog_spec(false, Color::BLACK).is_none());

        better_animations::set_enabled(true);
        let mut settings = Settings::default();
        settings.set_config(
            Surface::ContextMenu,
            BetterPhase::Enter,
            AnimationConfig {
                duration: 137,
                easing: BetterEasing::Linear,
                ..Default::default()
            },
        );
        settings.set_config(
            Surface::ContextMenu,
            BetterPhase::Exit,
            AnimationConfig {
                duration: 246,
                easing: BetterEasing::Back { overshoot: 2.0 },
                ..Default::default()
            },
        );
        settings.set_config(
            Surface::Modals,
            BetterPhase::Enter,
            AnimationConfig {
                duration: 321,
                easing: BetterEasing::Linear,
                ..Default::default()
            },
        );
        settings.set_config(
            Surface::Modals,
            BetterPhase::Exit,
            AnimationConfig {
                duration: 432,
                easing: BetterEasing::Linear,
                ..Default::default()
            },
        );
        better_animations::set(settings);

        let menu = surface_spec(Surface::ContextMenu, false, Color::BLACK).expect("menu reveal");
        assert_eq!(menu.enter_duration, Duration::from_millis(137));
        assert_eq!(menu.exit_duration, Duration::from_millis(246));
        assert_eq!(menu.enter_easing, RevealEasing::Linear);
        assert_eq!(menu.exit_easing, RevealEasing::Back { overshoot: 2.0 });
        assert_eq!(menu.enter.opacity, 0.0);
        assert!(menu.enter.scale < 1.0, "scale preset enters smaller");
        assert!(menu.exit.scale < 1.0, "scale preset leaves smaller");
        assert!(menu.exit.opacity == 0.0);
        assert_eq!(menu.ground, Color::BLACK);

        let dialog = dialog_spec(false, Color::BLACK).expect("dialog reveal");
        assert_eq!(dialog.enter_duration, Duration::from_millis(321));
        assert_eq!(dialog.exit_duration, Duration::from_millis(432));
        assert_eq!(dialog.enter_easing, RevealEasing::Linear);
        assert!(dialog.enter.opacity == 0.0, "backdrop starts clear");
        assert!(dialog.exit.opacity == 0.0, "backdrop leaves clear");

        assert!(
            surface_spec(Surface::ContextMenu, true, Color::BLACK).is_none(),
            "reduced motion is instant"
        );
        assert!(dialog_spec(true, Color::BLACK).is_none());

        let mut disabled = better_animations::settings();
        disabled
            .modules
            .get_mut(&Surface::ContextMenu)
            .expect("menu module")
            .enabled = false;
        better_animations::set(disabled);
        assert!(
            surface_spec(Surface::ContextMenu, false, Color::BLACK).is_none(),
            "a disabled module falls back"
        );
        assert!(
            dialog_spec(false, Color::BLACK).is_some(),
            "other surfaces stay wired"
        );
    }

    #[test]
    fn layer_reveal_closing_takes_no_input_and_eases_to_its_exit_pose() {
        let spec = RevealSpec::new()
            .duration(Duration::from_millis(100))
            .easing(RevealEasing::Linear)
            .pose(Pose::translated(10.0, 0.0));
        let at = At {
            bounds: Rectangle::new(Point::ORIGIN, Size::new(100.0, 100.0)),
            child: Rectangle::new(Point::ORIGIN, Size::new(100.0, 100.0)),
            cursor: mouse::Cursor::Unavailable,
            viewport: Rectangle::new(Point::ORIGIN, Size::new(100.0, 100.0)),
        };
        let start = Cell::new(None);
        let t0 = Instant::now();
        {
            let opening: LayerReveal<'_, ()> = LayerReveal {
                start: &start,
                closing: false,
                spec,
                gone: None,
            };
            assert_eq!(
                opening.interaction(&Stateless, at, mouse::Interaction::Pointer),
                mouse::Interaction::Pointer
            );
            assert!(opening.overlays());
            let (open, pose) = opening.pose_at(t0);
            assert_eq!(open, 0.0);
            assert_eq!(pose.offset.x, 10.0);
            let (open, pose) = opening.pose_at(t0 + Duration::from_millis(50));
            assert!((open - 0.5).abs() < 1e-4);
            assert!((pose.offset.x - 5.0).abs() < 1e-4);
        }
        start.set(None);
        let closing: LayerReveal<'_, u8> = LayerReveal {
            start: &start,
            closing: true,
            spec,
            gone: Some(1),
        };
        assert_eq!(
            closing.interaction(&Stateless, at, mouse::Interaction::Pointer),
            mouse::Interaction::None
        );
        assert!(!closing.overlays());
        let (open, pose) = closing.pose_at(t0);
        assert_eq!(open, 1.0);
        assert_eq!(pose.offset.x, 0.0);
        let (open, pose) = closing.pose_at(t0 + Duration::from_millis(50));
        assert!((open - 0.5).abs() < 1e-4);
        assert!((pose.offset.x - 5.0).abs() < 1e-4);
        let (open, pose) = closing.pose_at(t0 + Duration::from_millis(100));
        assert_eq!(open, 0.0);
        assert_eq!(pose.offset.x, 10.0);
    }
}
