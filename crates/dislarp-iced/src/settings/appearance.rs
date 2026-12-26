//! Appearance's theme shortcuts and profile switches, and the dedicated
//! Themes page: installed packages, the person's own themes, their options
//! and performance. The editor's changes show at once; Save keeps them and
//! Cancel puts the theme from before back. Appearance's Import menu accepts
//! a theme file or clipboard text. See docs/themes.md.

use std::path::{Path, PathBuf};

use dislarp_core::{
    application::Action,
    better_animations::{
        self, Accordion, AnimationConfig, AnimationRef, BezierMode, Easing, EasingStyle, Phase,
        Settings as BetterAnimationsSettings, Surface,
    },
    theme::{self as palette, Custom},
    themes::Performance,
};
use iced::{
    Alignment, Border, Color, Element, Length, Task,
    widget::{Id, Space, button, column, container, operation, row, stack, text},
};

use super::{
    BackgroundKind, Drop, Event as SettingsEvent, Page, Section, Settings, theme_marketplace,
};
use crate::{
    app::Message,
    controls::{self, Item, Kind, Light, action, choices, lights, placed},
    ctx::{Cx, Pref as Shown, Request},
    elide::elide,
    fonts::{BOLD, MEDIUM},
    form::{self, switch},
    pictures::Icon,
    popover::{Popover, Side, Width},
    themes::color,
    widgets::{ColourPad, Hsv, hsv_rgb, rgb_hsv},
};

/// A theme's tile: at least this wide, this tall, this far apart.
const TILE: f32 = 150.0;
const TILE_HEIGHT: f32 = 118.0;
const TILE_GAP: f32 = 12.0;
/// The default-duration choices offered for BetterAnimations, up to
/// upstream's 5000 ms cap.
const BETTER_ANIMATION_DURATIONS: [u16; 14] = [
    100, 150, 200, 250, 300, 400, 500, 600, 800, 1000, 1500, 2000, 3000, 5000,
];
const BETTER_ANIMATION_DURATION_LABELS: [&str; 14] = [
    "100 ms", "150 ms", "200 ms", "250 ms", "300 ms", "400 ms", "500 ms", "600 ms", "800 ms",
    "1000 ms", "1500 ms", "2000 ms", "3000 ms", "5000 ms",
];
/// Per-surface and accordion easing choices; `Default` keeps the preset's
/// own easing (or the accordion's in-out quad default).
const BETTER_ANIMATION_EASINGS: [&str; 8] = [
    "Default",
    "Linear",
    "Ease out",
    "Ease in",
    "Ease in-out",
    "Back",
    "Elastic",
    "Steps",
];
/// Shown under BetterAnimations general controls that exist only for
/// upstream BetterAnimations/Discord UI parity: they persist but are inert.
const BETTER_ANIMATIONS_COMPAT: &str = "Upstream/Discord UI compatibility only: saved with the plugin settings, but it does not change Dislarp's motion.";
/// Shown under an animated surface switch that reaches a native Dislarp
/// transition; every surface has one.
const BETTER_ANIMATIONS_SURFACE: &str = "Applies this surface's BetterAnimations pacing to Dislarp's own transitions while the plugin is enabled.";
/// The open colour picker's code field.
pub(crate) const COLOUR_CODE: &str = "theme-colour-code";

/// The theme editor while it's open: the theme as edited, each colour's
/// text and whether it's wrong, its name, and what it started from.
pub struct Editor {
    /// The custom theme edited, by id; none for a new one.
    pub editing: Option<String>,
    pub base: &'static str,
    pub theme: palette::Theme,
    /// The parts it colours on its own. One not set follows its colour, so
    /// a new chat or text colour moves it too until it's given its own.
    pub parts: palette::Parts,
    pub name: String,
    /// Each colour's field, in `Theme::NAMES`' order and then the parts' in
    /// `Parts::TOKENS`': its name as `layout.json` has it, its text and
    /// whether it's a colour.
    pub fields: Vec<(String, String, bool)>,
    /// The theme a new one started as, among `palette::starts`.
    pub start: usize,
    /// Delete was pressed once; the next press deletes.
    pub confirming: bool,
    /// Which colour's picker is open (by index in `fields`), and its HSV
    /// while open so hue isn't lost on grey or black.
    pub picker: Option<usize>,
    pub hsv: Hsv,
}

impl Editor {
    fn new(
        editing: Option<String>,
        base: &'static str,
        theme: palette::Theme,
        parts: palette::Parts,
        name: String,
    ) -> Self {
        let mut editor = Self {
            editing,
            base,
            theme,
            parts,
            name,
            fields: Vec::new(),
            start: 0,
            confirming: false,
            picker: None,
            hsv: [0.0; 3],
        };
        editor.fill();
        editor
    }

    /// Every field's text from the theme's colours.
    fn fill(&mut self) {
        self.fields = palette::Theme::NAMES
            .iter()
            .map(|name| palette::token(name))
            .chain(palette::Parts::TOKENS.iter().map(|&part| part.to_owned()))
            .enumerate()
            .filter_map(|(index, token)| Some((token, palette::hex(self.colour(index)?), false)))
            .collect();
    }

    /// Field `index`'s colour as the window shows it: a part not set shows
    /// the colour it follows.
    fn colour(&self, index: usize) -> Option<palette::Colour> {
        match index.checked_sub(palette::Theme::NAMES.len()) {
            None => self.theme.colour(index),
            Some(part) => self.parts.shown(part, &self.theme),
        }
    }

    /// Gives field `index` `colour`; a part takes it as its own. Returns
    /// whether the window's colours changed.
    fn set(&mut self, index: usize, colour: palette::Colour) -> bool {
        if self.colour(index) == Some(colour) {
            return false;
        }
        match index.checked_sub(palette::Theme::NAMES.len()) {
            None => {
                let Some(slot) = self.theme.colour_mut(index) else {
                    return false;
                };
                *slot = colour;
                self.follow();
            }
            Some(part) => {
                let Some(slot) = self.parts.own_mut(part) else {
                    return false;
                };
                *slot = Some(colour);
            }
        }
        true
    }

    /// The fields of the parts not set show the colours they follow.
    fn follow(&mut self) {
        let first = palette::Theme::NAMES.len();
        for part in 0..palette::Parts::TOKENS.len() {
            if self.parts.own(part) == Some(None)
                && let Some(colour) = self.parts.shown(part, &self.theme)
                && let Some(field) = self.fields.get_mut(first + part)
            {
                (field.1, field.2) = (palette::hex(colour), false);
            }
        }
    }

    /// Takes a colour's text as typed: the theme takes it if it's a colour.
    /// Returns whether the theme changed.
    fn edit(&mut self, index: usize, text: String) -> bool {
        let parsed = palette::parse(&text);
        let Some(field) = self.fields.get_mut(index) else {
            return false;
        };
        (field.1, field.2) = (text, parsed.is_none());
        if self.picker == Some(index)
            && let Some(colour) = parsed
        {
            let rgb = colour.rgb_part();
            if rgb != hsv_rgb(self.hsv) {
                self.hsv = rgb_hsv(rgb);
            }
        }
        parsed.is_some_and(|colour| self.set(index, colour))
    }

    /// Takes a colour chosen on the picker's pad, preserving the token's
    /// existing alpha channel (e.g. `#rrggbbaa` tokens like `accent-soft`).
    /// Returns whether the theme changed.
    fn pick_hsv(&mut self, index: usize, hsv: Hsv) -> bool {
        let Some(alpha) = self.colour(index).map(palette::Colour::alpha) else {
            return false;
        };
        let colour = palette::Colour::from_argb((u32::from(alpha) << 24) | hsv_rgb(hsv));
        let changed = self.set(index, colour);
        if let Some(field) = self.fields.get_mut(index) {
            (field.1, field.2) = (palette::hex(colour), false);
        }
        changed
    }

    fn valid(&self) -> bool {
        self.fields.iter().all(|(_, _, wrong)| !wrong)
    }

    /// The name in the field, or "My theme" if it holds none.
    fn kept_name(&self) -> String {
        match self.name.trim() {
            "" => "My theme".to_owned(),
            name => name.to_owned(),
        }
    }
}

#[derive(Clone, Debug)]
pub enum Event {
    Choose(String),
    Filter(ThemeFilter),
    /// A tab of the page: leaving the creator or the editor cancels it.
    Tab(theme_marketplace::Tab),
    TurnOff,
    Revert,
    Performance(i32),
    AnimationSpeed(i32),
    ReduceMotion(bool),
    /// BetterAnimations' general switches and controls.
    BetterAnimationsQuickPreview(bool),
    BetterAnimationsHints(bool),
    BetterAnimationsSmoothness(bool),
    BetterAnimationsPreload(bool),
    BetterAnimationsSuppress(usize),
    BetterAnimationsCooldown(i32),
    BetterAnimationsDuration(i32),
    BetterAnimationsSurface(usize, bool),
    /// A surface phase's preinstalled animation choice (0 = None, 1..=15
    /// index `PREINSTALLED`).
    BetterAnimationsAnimation(usize, Phase, usize),
    /// A surface phase's duration slider (`0` is the 100 ms minimum).
    BetterAnimationsPhaseDuration(usize, Phase, i32),
    /// A surface phase's easing choice, by index in `BETTER_ANIMATION_EASINGS`.
    BetterAnimationsPhaseEasing(usize, Phase, usize),
    /// An accordion's duration slider (`0` is the 100 ms minimum).
    BetterAnimationsAccordionDuration(usize, i32),
    /// An accordion's easing choice, by index in `BETTER_ANIMATION_EASINGS`.
    BetterAnimationsAccordionEasing(usize, usize),
    ReadableText(bool),
    ThemeOption(String, String, serde_json::Value),
    ThemeContent(String, bool),
    ThemeNotificationSounds(String, bool),
    ThemeInterfaceSounds(String, bool),
    ThemeInterfaceVolume(String, u8),
    ThemeTransitions(bool),
    Creator(super::theme_creator::Event),
    New,
    Edit(String),
    Start(usize),
    Colour(usize, String),
    /// Opens or closes a colour's picker (`Some(index)` toggles it, `None` closes).
    Picker(Option<usize>),
    /// A colour chosen on the open picker's pad.
    Hsv(Hsv),
    Dark(bool),
    Name(String),
    Save,
    Cancel,
    Delete,
    /// Opens the system's file dialog for a theme file to import.
    Import,
    /// The file it gave, by its path.
    Imported(PathBuf),
    /// Opens the system's file dialog to save the theme in the editor.
    Export,
    /// The name the file was saved under, or why it couldn't be.
    Exported(String, Result<(), String>),
    /// Puts the theme in the editor on the clipboard as a theme file's text.
    Copy,
    /// Reads the clipboard for a theme file's text to import.
    Paste,
    /// The clipboard's text, if it held any.
    Pasted(Option<String>),
    Profile(Cosmetic, bool),
    /// Draws a theme's text glow, or leaves it out.
    TextGlow(bool),
    /// Background image (Phase 6).
    BackgroundImageChoose,
    BackgroundImageChosen(std::path::PathBuf),
    BackgroundImageClear,
    BackgroundImageEnabled(bool),
    BackgroundImageOpacity(f32),
    /// Background video (Phase 9).
    BackgroundVideoChoose,
    BackgroundVideoChosen(std::path::PathBuf),
    BackgroundVideoClear,
    BackgroundVideoEnabled(bool),
    BackgroundVideoOpacity(f32),
    BackgroundVideoVolume(f32),
    BackgroundVideoMuted(bool),
    BackgroundVideoLooping(bool),
    /// The background fit mode changed.
    BackgroundImageFitChanged(dislarp_core::background_image::BackgroundImageFit),
    BackgroundVideoFitChanged(dislarp_core::background_video::BackgroundVideoFit),
    /// The single background source chosen: none, image or video.
    BackgroundType(dislarp_core::background_image::BackgroundType),
    /// A background file finished decoding off the UI thread.
    BackgroundImagePrepared {
        generation: u64,
        source: String,
        width: u32,
        height: u32,
        picture: Option<std::sync::Arc<dislarp_core::chat::Picture>>,
    },
    BackgroundVideoPrepared {
        generation: u64,
        source: String,
        width: u32,
        height: u32,
        loops: bool,
        picture: Option<std::sync::Arc<dislarp_core::chat::Picture>>,
    },
    /// The short wait before the progress popup shows has passed.
    BackgroundProgress(u64),
    /// Lists people's connections on the floating profile card, or leaves
    /// them to the full profile.
    CardConnections(bool),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThemeFilter {
    #[default]
    All,
    Dark,
    Light,
}

impl ThemeFilter {
    fn includes(self, theme: &palette::Theme) -> bool {
        match self {
            Self::All => true,
            Self::Dark => theme.dark,
            Self::Light => !theme.dark,
        }
    }
}

/// Appearance's profile switches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cosmetic {
    Effects,
    Decorations,
    Nameplates,
    Moving,
    NameStyles,
    /// Role colour gradients, which are drawing rather than fetching.
    NameColours,
    ServerTags,
    Badges,
    Frames,
    Background,
    /// The member list's activity cards, which keep their own pref,
    /// `activity_cards_hidden`, the panel's eye also writes.
    MemberActivity,
}

pub(super) fn theme_message(event: Event) -> Message {
    crate::app::settings(SettingsEvent::Theme(event))
}

/// Keeps both background keys in `layout.json` whenever one changes, so a
/// cleared image or video is persisted too.
fn persist_background(cx: &mut Cx<'_>) {
    cx.keep("background_image", &cx.layout.prefs.background_image);
    cx.keep("background_video", &cx.layout.prefs.background_video);
}

/// Cancels a background preparation in flight by advancing its generation.
fn cancel_background_prep(settings: &mut Settings) {
    settings.background_prep_gen = settings.background_prep_gen.wrapping_add(1);
    settings.background_prep = None;
    settings.background_progress = None;
}

/// The window's pixel size, capped to the safe preparation budget for a
/// background video.
fn background_video_pixels(cx: &Cx<'_>) -> (u32, u32) {
    let px_w = crate::pictures::window_pixels(cx.window.width.max(1.0).round() as u32, cx.scale);
    let px_h = crate::pictures::window_pixels(cx.window.height.max(1.0).round() as u32, cx.scale);
    dislarp_core::background_video::prepare_size(px_w, px_h)
}

/// Applies a BetterAnimations settings change, keeps it in `layout.json`
/// (`better_animations`) and redraws.
fn better_animations_update(cx: &mut Cx<'_>, change: impl FnOnce(&mut BetterAnimationsSettings)) {
    let mut settings = better_animations::settings();
    change(&mut settings);
    better_animations::set(settings.clone());
    cx.layout.better_animations = Some(settings.clone());
    cx.keep("better_animations", &settings);
    cx.touch();
}

/// The animation picker's options: `None`, then the 15 preinstalled presets
/// in upstream order.
fn better_animation_choices() -> Vec<&'static str> {
    std::iter::once("None")
        .chain(
            better_animations::PREINSTALLED
                .iter()
                .map(|animation| animation.name),
        )
        .collect()
}

/// The picker index of a module phase's animation reference; `usize::MAX`
/// when it points at a custom pack animation.
fn better_animation_choice(reference: Option<&AnimationRef>) -> usize {
    let Some(reference) = reference else {
        return 0;
    };
    if reference.pack_slug != better_animations::PREINSTALLED_SLUG {
        return usize::MAX;
    }
    better_animations::PREINSTALLED
        .iter()
        .position(|animation| animation.key == reference.animation_key)
        .map_or(usize::MAX, |index| index + 1)
}

/// Picks a preinstalled preset (or none) for a surface phase and clears that
/// phase's override so the chosen preset's defaults apply.
fn set_better_animation_choice(
    settings: &mut BetterAnimationsSettings,
    surface: Surface,
    phase: Phase,
    choice: usize,
) {
    let reference = choice
        .checked_sub(1)
        .and_then(|index| better_animations::PREINSTALLED.get(index))
        .map(|animation| AnimationRef::preinstalled(animation.key));
    let module = settings
        .modules
        .entry(surface)
        .or_insert_with(|| better_animations::default_module(surface));
    match phase {
        Phase::Enter => module.enter = reference,
        Phase::Exit => module.exit = reference,
    }
    settings
        .configs
        .remove(&BetterAnimationsSettings::config_key(surface, phase));
}

/// The resolved config for a surface phase with its module forced on, so
/// the controls show what the resolver uses even while the module is off.
fn better_animation_config(
    settings: &BetterAnimationsSettings,
    surface: Surface,
    phase: Phase,
) -> Option<AnimationConfig> {
    let mut probe = settings.clone();
    probe
        .modules
        .entry(surface)
        .or_insert_with(|| better_animations::default_module(surface))
        .enabled = true;
    better_animations::resolve(&probe, surface, phase).map(|resolved| resolved.config)
}

fn set_better_animation_duration(
    settings: &mut BetterAnimationsSettings,
    surface: Surface,
    phase: Phase,
    duration: u16,
) {
    let mut config = better_animation_config(settings, surface, phase)
        .unwrap_or_else(|| AnimationConfig::with_default_duration(settings.default_duration()));
    config.duration = duration.clamp(
        better_animations::MIN_ANIMATION_DURATION,
        better_animations::MAX_ANIMATION_DURATION,
    );
    settings.set_config(surface, phase, config);
}

fn better_animation_easing(choice: usize) -> Easing {
    match choice {
        1 => Easing::Linear,
        2 => Easing::Bezier {
            mode: BezierMode::Out,
            style: EasingStyle::Quart,
        },
        3 => Easing::Bezier {
            mode: BezierMode::In,
            style: EasingStyle::Quart,
        },
        4 => Easing::Bezier {
            mode: BezierMode::InOut,
            style: EasingStyle::Quart,
        },
        5 => Easing::Back { overshoot: 1.7 },
        6 => Easing::Elastic {
            amplitude: 1.0,
            period: 0.5,
        },
        7 => Easing::Steps { amount: 10 },
        _ => Easing::Ease,
    }
}

fn better_animation_easing_choice(easing: &Easing) -> usize {
    match easing {
        Easing::Linear => 1,
        Easing::Bezier {
            mode: BezierMode::Out,
            style: EasingStyle::Quart,
        } => 2,
        Easing::Bezier {
            mode: BezierMode::In,
            style: EasingStyle::Quart,
        } => 3,
        Easing::Bezier {
            mode: BezierMode::InOut,
            style: EasingStyle::Quart,
        } => 4,
        Easing::Back { .. } => 5,
        Easing::Elastic { .. } => 6,
        Easing::Steps { .. } => 7,
        _ => 0,
    }
}

fn set_better_animation_easing(
    settings: &mut BetterAnimationsSettings,
    surface: Surface,
    phase: Phase,
    choice: usize,
) {
    let mut config = better_animation_config(settings, surface, phase)
        .unwrap_or_else(|| AnimationConfig::with_default_duration(settings.default_duration()));
    config.easing = better_animation_easing(choice);
    settings.set_config(surface, phase, config);
}

fn better_accordion_easing(choice: usize) -> Easing {
    match choice {
        0 => Accordion::default().easing,
        other => better_animation_easing(other),
    }
}

fn better_accordion_easing_choice(easing: &Easing) -> usize {
    match easing {
        Easing::Bezier {
            mode: BezierMode::InOut,
            style: EasingStyle::Quad,
        } => 0,
        other => better_animation_easing_choice(other),
    }
}

fn set_better_accordion_duration(
    settings: &mut BetterAnimationsSettings,
    surface: Surface,
    duration: u16,
) {
    let duration = duration.clamp(
        better_animations::MIN_ANIMATION_DURATION,
        better_animations::MAX_ACCORDION_DURATION,
    );
    let module = settings
        .modules
        .entry(surface)
        .or_insert_with(|| better_animations::default_module(surface));
    if let Some(accordion) = module.accordion.as_mut() {
        accordion.duration = duration;
        *accordion = accordion.clone().clamped();
    }
}

fn set_better_accordion_easing(
    settings: &mut BetterAnimationsSettings,
    surface: Surface,
    choice: usize,
) {
    let module = settings
        .modules
        .entry(surface)
        .or_insert_with(|| better_animations::default_module(surface));
    if let Some(accordion) = module.accordion.as_mut() {
        accordion.easing = better_accordion_easing(choice);
    }
}

/// What a surface's switch says about its native effect.
fn better_animations_surface_note(surface: Surface) -> &'static str {
    match surface {
        Surface::Tooltips => {
            "Applies this surface's enter duration to Dislarp's tooltip show delay while the plugin is enabled; its easing and exit are saved only."
        }
        Surface::Switch => {
            "Dislarp enforces BetterAnimations' switch cooldown on room and theme switches and uses this surface's fade pacing as the fallback chat reveal while the plugin is enabled."
        }
        _ => BETTER_ANIMATIONS_SURFACE,
    }
}

pub(super) fn marketplace_message(event: theme_marketplace::Event) -> Message {
    crate::app::settings(SettingsEvent::Marketplace(event))
}

impl Settings {
    pub(super) fn theme_event(&mut self, event: Event, cx: &mut Cx<'_>) -> iced::Task<Message> {
        match event {
            Event::Creator(event) => return self.creator_event(event, cx),
            Event::Choose(id) => {
                self.theme_note = None;
                choose(cx, &id);
            }
            Event::Filter(filter) => self.theme_filter = filter,
            Event::Tab(tab) => {
                self.cancel_theme(cx);
                return self.update(
                    SettingsEvent::Marketplace(theme_marketplace::Event::Tab(tab)),
                    cx,
                );
            }
            Event::TurnOff => {
                // Off stays off: no theme is kept in layout.json, so the
                // default shows at the next start too, and the theme that
                // was showing is the one Back returns to.
                cx.themes.turn_off(cx.client.root());
                // A trial ends with it: what it was given goes.
                cx.layout.theme_sounds.remove("trial");
                cx.layout.theme_content.remove("trial");
                cx.layout.theme = None;
                cx.layout.previous_theme = cx.themes.previous().map(|(id, _)| id.to_owned());
                cx.request(Request::Changed(Shown::Theme));
            }
            Event::Revert => {
                if cx.themes.revert(cx.client.root()) {
                    cx.request(Request::Changed(Shown::Theme));
                }
            }
            Event::Performance(index) => {
                let performance = Performance::from_index(index);
                cx.layout.theme_performance = performance;
                cx.keep("theme_performance", performance);
                cx.themes
                    .motion_changed(performance, cx.layout.reduced_motion());
                cx.request(Request::Changed(Shown::Theme));
            }
            Event::AnimationSpeed(index) => {
                let speed = crate::layout::AnimationSpeed::from_index(index);
                cx.layout.animation_speed = speed;
                cx.keep("animation_speed", speed);
                let performance = speed.performance();
                cx.layout.theme_performance = performance;
                cx.keep("theme_performance", performance);
                let reduced = cx.layout.reduced_motion();
                if cx.layout.animate_stilled != reduced {
                    cx.layout.animate_stilled = reduced;
                    cx.keep("animate_stilled", reduced);
                }
                cx.themes.motion_changed(performance, reduced);
                cx.request(Request::Changed(Shown::Theme));
                cx.touch();
            }
            Event::ReduceMotion(on) => super::pages::choose_reduced_motion(cx, on),
            Event::BetterAnimationsQuickPreview(on) => {
                better_animations_update(cx, |settings| settings.general.quick_preview = on);
            }
            Event::BetterAnimationsHints(on) => {
                better_animations_update(cx, |settings| settings.general.disable_hints = on);
            }
            Event::BetterAnimationsSmoothness(on) => {
                better_animations_update(cx, |settings| {
                    settings.general.prioritize_animation_smoothness = on
                });
            }
            Event::BetterAnimationsPreload(on) => {
                better_animations_update(cx, |settings| settings.general.preload_layers = on);
            }
            Event::BetterAnimationsSuppress(index) => {
                if let Some(suppress) = dislarp_core::better_animations::SuppressErrors::ALL
                    .get(index)
                    .copied()
                {
                    better_animations_update(cx, |settings| {
                        settings.general.suppress_errors = suppress
                    });
                }
            }
            Event::BetterAnimationsCooldown(value) => {
                let ms = value.clamp(100, 2000) as u16;
                better_animations_update(cx, |settings| {
                    settings.general.switch_cooldown_duration = ms
                });
            }
            Event::BetterAnimationsDuration(index) => {
                let ms = BETTER_ANIMATION_DURATIONS
                    .get(index.max(0) as usize)
                    .copied()
                    .unwrap_or(200);
                better_animations_update(cx, |settings| settings.general.default_duration = ms);
            }
            Event::BetterAnimationsSurface(index, on) => {
                if let Some(surface) = better_animations::Surface::ALL.get(index).copied() {
                    better_animations_update(cx, |settings| {
                        settings
                            .modules
                            .entry(surface)
                            .or_insert_with(|| better_animations::default_module(surface))
                            .enabled = on;
                    });
                }
            }
            Event::BetterAnimationsAnimation(index, phase, choice) => {
                if let Some(surface) = better_animations::Surface::ALL.get(index).copied() {
                    better_animations_update(cx, |settings| {
                        set_better_animation_choice(settings, surface, phase, choice);
                    });
                }
            }
            Event::BetterAnimationsPhaseDuration(index, phase, value) => {
                if let Some(surface) = better_animations::Surface::ALL.get(index).copied() {
                    let duration = value.clamp(
                        i32::from(better_animations::MIN_ANIMATION_DURATION),
                        i32::from(better_animations::MAX_ANIMATION_DURATION),
                    ) as u16;
                    better_animations_update(cx, |settings| {
                        set_better_animation_duration(settings, surface, phase, duration);
                    });
                }
            }
            Event::BetterAnimationsPhaseEasing(index, phase, choice) => {
                if let Some(surface) = better_animations::Surface::ALL.get(index).copied() {
                    better_animations_update(cx, |settings| {
                        set_better_animation_easing(settings, surface, phase, choice);
                    });
                }
            }
            Event::BetterAnimationsAccordionDuration(index, value) => {
                if let Some(surface) = better_animations::Surface::ALL.get(index).copied() {
                    let duration = value.clamp(
                        i32::from(better_animations::MIN_ANIMATION_DURATION),
                        i32::from(better_animations::MAX_ACCORDION_DURATION),
                    ) as u16;
                    better_animations_update(cx, |settings| {
                        set_better_accordion_duration(settings, surface, duration);
                    });
                }
            }
            Event::BetterAnimationsAccordionEasing(index, choice) => {
                if let Some(surface) = better_animations::Surface::ALL.get(index).copied() {
                    better_animations_update(cx, |settings| {
                        set_better_accordion_easing(settings, surface, choice);
                    });
                }
            }
            Event::ReadableText(on) => {
                cx.layout.readable_text = on;
                cx.keep("readable_text", on);
                cx.themes.readable_changed(on);
                cx.request(Request::Changed(Shown::Theme));
            }
            // Drawing, not data: the window draws it again and the core is
            // told nothing.
            Event::TextGlow(on) => {
                cx.layout.prefs.text_glow = Some(on);
                cx.keep("text_glow", on);
                cx.request(Request::Changed(Shown::Theme));
            }
            Event::BackgroundImageChoose => {
                self.open = None;
                return iced::Task::perform(
                    async {
                        rfd::AsyncFileDialog::new()
                            .set_title("Choose background image")
                            .add_filter("Image", &["png", "jpg", "jpeg", "webp"])
                            .pick_file()
                            .await
                            .map(|file| file.path().to_owned())
                    },
                    |path| match path {
                        Some(path) => theme_message(Event::BackgroundImageChosen(path)),
                        None => Message::Nothing,
                    },
                );
            }
            Event::BackgroundImageChosen(path) => {
                let source = path.to_string_lossy().to_string();
                // Refuse what the window can't draw now, rather than storing
                // a path that silently paints nothing at the next start.
                match dislarp_core::background_image::check_source(&source) {
                    Ok(()) => {
                        let px_w = crate::pictures::window_pixels(
                            cx.window.width.max(1.0).round() as u32,
                            cx.scale,
                        );
                        let px_h = crate::pictures::window_pixels(
                            cx.window.height.max(1.0).round() as u32,
                            cx.scale,
                        );
                        self.background_prep_gen = self.background_prep_gen.wrapping_add(1);
                        let generation = self.background_prep_gen;
                        self.background_prep = Some(BackgroundKind::Image);
                        self.background_progress = None;
                        self.background_error = None;
                        let async_source = source.clone();
                        let task = iced::Task::perform(
                            async move {
                                tokio::task::spawn_blocking(move || {
                                    dislarp_core::chat::decode_picture_at(
                                        std::path::Path::new(&async_source),
                                        px_w,
                                        px_h,
                                    )
                                    .map(std::sync::Arc::new)
                                })
                                .await
                                .ok()
                                .flatten()
                            },
                            move |picture| {
                                crate::app::settings(SettingsEvent::Theme(
                                    Event::BackgroundImagePrepared {
                                        generation,
                                        source: source.clone(),
                                        width: px_w,
                                        height: px_h,
                                        picture,
                                    },
                                ))
                            },
                        );
                        let show = crate::after(
                            std::time::Duration::from_millis(350),
                            crate::app::settings(SettingsEvent::Theme(Event::BackgroundProgress(
                                generation,
                            ))),
                        );
                        cx.touch();
                        return iced::Task::batch([task, show]);
                    }
                    Err(e) => {
                        tracing::warn!(%e, "background image refused");
                        self.background_error = Some(e);
                        cx.touch();
                    }
                }
            }
            Event::BackgroundImageClear => {
                let cleared = self.background_prep == Some(BackgroundKind::Image);
                cx.layout.prefs.set_background_image(None);
                persist_background(cx);
                self.background_error = None;
                if cleared {
                    cancel_background_prep(self);
                }
                cx.request(Request::Changed(Shown::Theme));
            }
            Event::BackgroundImageFitChanged(fit) => {
                if let Some(img) = &mut cx.layout.prefs.background_image {
                    img.fit = fit;
                    img.normalize();
                }
                cx.layout.prefs.normalize_background();
                persist_background(cx);
                cx.request(Request::Changed(Shown::Theme));
                cx.touch();
            }
            Event::BackgroundVideoFitChanged(fit) => {
                if let Some(video) = &mut cx.layout.prefs.background_video {
                    video.fit = fit;
                    video.normalize();
                }
                cx.layout.prefs.normalize_background();
                persist_background(cx);
                cx.request(Request::Changed(Shown::Theme));
                cx.touch();
            }
            Event::BackgroundProgress(generation) => {
                if self.background_prep.is_some()
                    && generation == self.background_prep_gen
                    && self.background_progress.is_none()
                {
                    self.background_progress = self.background_prep;
                    cx.request(Request::Changed(Shown::Theme));
                    cx.touch();
                }
            }
            Event::BackgroundImagePrepared {
                generation,
                source,
                picture,
                ..
            } => {
                if generation == self.background_prep_gen
                    && self.background_prep == Some(BackgroundKind::Image)
                {
                    self.background_prep = None;
                    self.background_progress = None;
                    if picture.is_some() {
                        let mut img = dislarp_core::background_image::BackgroundImage::new(source);
                        img.normalize();
                        cx.layout.prefs.set_background_image(Some(img));
                        persist_background(cx);
                        self.background_error = None;
                        cx.request(Request::Changed(Shown::Theme));
                    } else {
                        self.background_error =
                            Some(format!("Could not decode {source} as an image."));
                    }
                    cx.touch();
                }
            }
            Event::BackgroundVideoPrepared {
                generation,
                source,
                loops,
                picture,
                ..
            } => {
                if generation == self.background_prep_gen
                    && self.background_prep == Some(BackgroundKind::Video)
                {
                    self.background_prep = None;
                    self.background_progress = None;
                    if picture.is_some() {
                        let mut video =
                            dislarp_core::background_video::BackgroundVideo::new(source);
                        video.looping = loops;
                        video.normalize();
                        cx.layout.prefs.set_background_video(Some(video));
                        persist_background(cx);
                        self.background_video_error = None;
                        cx.request(Request::Changed(Shown::Theme));
                    } else {
                        self.background_video_error =
                            Some(format!("Could not decode {source} as a video."));
                    }
                    cx.touch();
                }
            }
            Event::BackgroundImageEnabled(on) => {
                let usable = if let Some(img) = &mut cx.layout.prefs.background_image {
                    img.enabled = on;
                    img.normalize();
                    img.is_usable()
                } else {
                    false
                };
                if usable {
                    cx.layout.prefs.background_video = None;
                    if self.background_prep == Some(BackgroundKind::Video) {
                        cancel_background_prep(self);
                    }
                }
                cx.layout.prefs.normalize_background();
                persist_background(cx);
                cx.request(Request::Changed(Shown::Theme));
            }
            Event::BackgroundImageOpacity(value) => {
                if let Some(img) = &mut cx.layout.prefs.background_image {
                    img.opacity = value;
                    img.normalize();
                }
                cx.layout.prefs.normalize_background();
                persist_background(cx);
                cx.request(Request::Changed(Shown::Theme));
            }
            Event::BackgroundVideoChoose => {
                self.open = None;
                return iced::Task::perform(
                    async {
                        rfd::AsyncFileDialog::new()
                            .set_title("Choose background video")
                            .add_filter("Video", &["mp4", "webm", "mov", "mkv", "avi"])
                            .pick_file()
                            .await
                            .map(|file| file.path().to_owned())
                    },
                    |path| match path {
                        Some(path) => theme_message(Event::BackgroundVideoChosen(path)),
                        None => Message::Nothing,
                    },
                );
            }
            Event::BackgroundVideoChosen(path) => {
                let source = path.to_string_lossy().to_string();
                // Refuse what the window can't decode now, rather than
                // storing a path that silently plays nothing at the next
                // start.
                match dislarp_core::background_video::check_source(&source) {
                    Ok(()) => {
                        let mut video =
                            dislarp_core::background_video::BackgroundVideo::new(source.clone());
                        video.normalize();
                        let loops = video.looping;
                        let (px_w, px_h) = background_video_pixels(cx);
                        self.background_prep_gen = self.background_prep_gen.wrapping_add(1);
                        let generation = self.background_prep_gen;
                        self.background_prep = Some(BackgroundKind::Video);
                        self.background_progress = None;
                        self.background_video_error = None;
                        let async_source = source.clone();
                        let task = iced::Task::perform(
                            async move {
                                tokio::task::spawn_blocking(move || {
                                    dislarp_core::video::decode_background_at(
                                        std::path::Path::new(&async_source),
                                        px_w,
                                        px_h,
                                    )
                                    .map(|mut picture| {
                                        if let Some(animation) = picture.animation.as_mut() {
                                            animation.plays = if loops { 0 } else { 1 };
                                        }
                                        std::sync::Arc::new(picture)
                                    })
                                })
                                .await
                                .ok()
                                .flatten()
                            },
                            move |picture| {
                                crate::app::settings(SettingsEvent::Theme(
                                    Event::BackgroundVideoPrepared {
                                        generation,
                                        source: source.clone(),
                                        width: px_w,
                                        height: px_h,
                                        loops,
                                        picture,
                                    },
                                ))
                            },
                        );
                        let show = crate::after(
                            std::time::Duration::from_millis(350),
                            crate::app::settings(SettingsEvent::Theme(Event::BackgroundProgress(
                                generation,
                            ))),
                        );
                        cx.touch();
                        return iced::Task::batch([task, show]);
                    }
                    Err(e) => {
                        tracing::warn!(%e, "background video refused");
                        self.background_video_error = Some(e);
                        cx.touch();
                    }
                }
            }
            Event::BackgroundVideoClear => {
                let cleared = self.background_prep == Some(BackgroundKind::Video);
                cx.layout.prefs.set_background_video(None);
                persist_background(cx);
                self.background_video_error = None;
                if cleared {
                    cancel_background_prep(self);
                }
                cx.request(Request::Changed(Shown::Theme));
            }
            Event::BackgroundVideoEnabled(on) => {
                let usable = if let Some(video) = &mut cx.layout.prefs.background_video {
                    video.enabled = on;
                    video.normalize();
                    video.is_usable()
                } else {
                    false
                };
                if usable {
                    cx.layout.prefs.background_image = None;
                    if self.background_prep == Some(BackgroundKind::Image) {
                        cancel_background_prep(self);
                    }
                }
                cx.layout.prefs.normalize_background();
                persist_background(cx);
                cx.request(Request::Changed(Shown::Theme));
            }
            Event::BackgroundVideoOpacity(value) => {
                if let Some(video) = &mut cx.layout.prefs.background_video {
                    video.opacity = value;
                    video.normalize();
                }
                cx.layout.prefs.normalize_background();
                persist_background(cx);
                cx.request(Request::Changed(Shown::Theme));
            }
            Event::BackgroundVideoVolume(value) => {
                if let Some(video) = &mut cx.layout.prefs.background_video {
                    video.volume = value;
                    video.normalize();
                }
                cx.layout.prefs.normalize_background();
                persist_background(cx);
                cx.request(Request::Changed(Shown::Theme));
            }
            Event::BackgroundVideoMuted(muted) => {
                if let Some(video) = &mut cx.layout.prefs.background_video {
                    video.muted = muted;
                    video.normalize();
                }
                cx.layout.prefs.normalize_background();
                persist_background(cx);
                cx.request(Request::Changed(Shown::Theme));
            }
            Event::BackgroundVideoLooping(looping) => {
                if let Some(video) = &mut cx.layout.prefs.background_video {
                    video.looping = looping;
                    video.normalize();
                }
                cx.layout.prefs.normalize_background();
                persist_background(cx);
                cx.request(Request::Changed(Shown::Theme));
            }
            Event::BackgroundType(background_type) => match background_type {
                dislarp_core::background_image::BackgroundType::None => {
                    cx.layout.prefs.set_background_image(None);
                    cx.layout.prefs.set_background_video(None);
                    persist_background(cx);
                    self.background_error = None;
                    self.background_video_error = None;
                    cancel_background_prep(self);
                    cx.request(Request::Changed(Shown::Theme));
                }
                dislarp_core::background_image::BackgroundType::Image => {
                    if cx.layout.prefs.background_image.is_none() {
                        return self.theme_event(Event::BackgroundImageChoose, cx);
                    }
                    let usable = {
                        if let Some(img) = &mut cx.layout.prefs.background_image {
                            img.enabled = true;
                            img.normalize();
                            img.is_usable()
                        } else {
                            false
                        }
                    };
                    if usable {
                        cx.layout.prefs.background_video = None;
                        if self.background_prep == Some(BackgroundKind::Video) {
                            cancel_background_prep(self);
                        }
                    }
                    cx.layout.prefs.normalize_background();
                    persist_background(cx);
                    self.background_error = None;
                    cx.request(Request::Changed(Shown::Theme));
                }
                dislarp_core::background_image::BackgroundType::Video => {
                    if cx.layout.prefs.background_video.is_none() {
                        return self.theme_event(Event::BackgroundVideoChoose, cx);
                    }
                    let usable = {
                        if let Some(video) = &mut cx.layout.prefs.background_video {
                            video.enabled = true;
                            video.normalize();
                            video.is_usable()
                        } else {
                            false
                        }
                    };
                    if usable {
                        cx.layout.prefs.background_image = None;
                        if self.background_prep == Some(BackgroundKind::Image) {
                            cancel_background_prep(self);
                        }
                    }
                    cx.layout.prefs.normalize_background();
                    persist_background(cx);
                    self.background_video_error = None;
                    cx.request(Request::Changed(Shown::Theme));
                }
            },
            // The window's alone: the card reads it as it's drawn, and the
            // core is told nothing.
            Event::CardConnections(on) => {
                cx.layout.prefs.card_connections = on;
                cx.keep("card_connections", on);
                cx.touch();
            }
            Event::ThemeOption(id, option, value) => {
                let Some(choices) = cx.themes.set_option(
                    &id,
                    &option,
                    value,
                    cx.layout.theme_performance,
                    cx.layout.reduced_motion(),
                ) else {
                    return iced::Task::none();
                };
                if choices.is_empty() {
                    cx.layout.theme_options.remove(&id);
                } else {
                    cx.layout.theme_options.insert(id, choices);
                }
                cx.keep("theme_options", &cx.layout.theme_options);
                cx.request(Request::Changed(Shown::Theme));
            }
            Event::ThemeContent(id, on) => {
                if on {
                    cx.layout.theme_content.insert(id);
                } else {
                    cx.layout.theme_content.remove(&id);
                }
                cx.keep("theme_content", &cx.layout.theme_content);
                cx.request(Request::Changed(Shown::Theme));
            }
            Event::ThemeNotificationSounds(id, on) => {
                change_sound_prefs(cx, &id, |prefs| prefs.on = on);
            }
            Event::ThemeInterfaceSounds(id, on) => {
                change_sound_prefs(cx, &id, |prefs| prefs.interface = on);
            }
            Event::ThemeInterfaceVolume(id, volume) => {
                change_sound_prefs(cx, &id, |prefs| prefs.volume = volume.min(100));
            }
            Event::ThemeTransitions(on) => {
                cx.layout.theme_transitions = on;
                cx.keep("theme_transitions", on);
            }
            Event::New => {
                self.theme_note = None;
                self.new_theme(cx);
            }
            Event::Edit(id) => {
                if self.edit_creator(&id, cx) {
                    return iced::Task::none();
                }
                let Some(custom) = cx.themes.custom.iter().find(|custom| custom.id == id) else {
                    return iced::Task::none();
                };
                let editor = Editor::new(
                    Some(custom.id.clone()),
                    custom.base,
                    custom.theme,
                    custom.parts,
                    custom.name.clone(),
                );
                self.open_editor(editor, cx);
            }
            Event::Start(index) => {
                let starts: Vec<_> = palette::starts(&cx.themes.custom)
                    .map(|start| (start.base, start.theme, start.parts, copy_name(start.name)))
                    .collect();
                let Some(editor) = self.editor.as_mut() else {
                    return iced::Task::none();
                };
                let Some((base, theme, parts, name)) = starts.get(index).cloned() else {
                    return iced::Task::none();
                };
                // It takes the new start's name too, unless the person
                // named it.
                if starts
                    .get(editor.start)
                    .is_some_and(|before| before.3 == editor.name)
                {
                    editor.name = name;
                }
                editor.base = base;
                editor.theme = theme;
                editor.parts = parts;
                editor.start = index;
                editor.picker = None;
                editor.fill();
                self.open = None;
                self.show_edited(cx);
            }
            Event::Colour(index, text) => {
                let changed = self
                    .editor
                    .as_mut()
                    .is_some_and(|editor| editor.edit(index, text));
                if changed {
                    self.show_edited(cx);
                }
            }
            Event::Picker(which) => {
                let Some(editor) = self.editor.as_mut() else {
                    return Task::none();
                };
                self.open = None;
                match which {
                    Some(index) if editor.picker != Some(index) => {
                        if let Some(colour) = editor.colour(index) {
                            editor.picker = Some(index);
                            editor.hsv = rgb_hsv(colour.rgb_part());
                            return operation::focus(Id::new(COLOUR_CODE));
                        }
                    }
                    _ => editor.picker = None,
                }
            }
            Event::Hsv(hsv) => {
                let Some(editor) = self.editor.as_mut() else {
                    return Task::none();
                };
                let Some(index) = editor.picker else {
                    return Task::none();
                };
                editor.hsv = hsv;
                if editor.pick_hsv(index, hsv) {
                    self.show_edited(cx);
                }
            }
            Event::Dark(dark) => {
                if let Some(editor) = self.editor.as_mut() {
                    editor.theme.dark = dark;
                }
                self.show_edited(cx);
            }
            Event::Name(name) => {
                if let Some(editor) = self.editor.as_mut() {
                    editor.name = name;
                }
            }
            Event::Save => self.save_theme(cx),
            Event::Cancel => self.cancel_theme(cx),
            Event::Delete => self.delete_theme(cx),
            Event::Import => {
                self.open = None;
                return import_dialog();
            }
            Event::Imported(path) => self.import_theme(&path, cx),
            Event::Export => return self.export_dialog(),
            Event::Exported(name, result) => self.exported(&name, result),
            Event::Copy => return self.copy_theme(),
            Event::Paste => {
                self.open = None;
                return iced::clipboard::read().map(|text| theme_message(Event::Pasted(text)));
            }
            Event::Pasted(text) => self.paste_theme(text.as_deref(), cx),
            Event::Profile(cosmetic, on) => self::cosmetic(cx, cosmetic, on),
        }
        iced::Task::none()
    }

    /// Opens the editor on a copy of the theme shown, which can start from
    /// any other.
    fn new_theme(&mut self, cx: &mut Cx<'_>) {
        let current = &cx.theme.id;
        let starts: Vec<_> = palette::starts(&cx.themes.custom)
            .map(|start| {
                (
                    start.id.to_owned(),
                    start.base,
                    start.theme,
                    start.parts,
                    copy_name(start.name),
                )
            })
            .collect();
        let start = starts
            .iter()
            .position(|(id, ..)| id == current)
            .unwrap_or(0);
        let (_, base, theme, parts, name) = starts[start].clone();
        let mut editor = Editor::new(None, base, theme, parts, name);
        editor.start = start;
        self.open_editor(editor, cx);
    }

    fn open_editor(&mut self, editor: Editor, cx: &mut Cx<'_>) {
        // As in the Slint build, New theme and Edit in Appearance lead to the
        // creator inside Settings → Themes rather than turning Appearance
        // into a second theme-management page.
        self.section = Some(Section::Themes);
        self.editor = Some(editor);
        self.show_edited(cx);
    }

    /// The window in the theme as edited, without keeping it.
    fn show_edited(&mut self, cx: &mut Cx<'_>) {
        let Some(editor) = &self.editor else {
            return;
        };
        let id = editor.editing.as_deref().unwrap_or("editing");
        self.preview = Some(crate::themes::custom_theme(id, &editor.theme, editor.parts));
        cx.request(Request::Changed(Shown::Theme));
    }

    /// Closes the editor: the window shows the theme chosen again.
    pub(super) fn close_editor(&mut self, cx: &mut Cx<'_>) -> Option<Editor> {
        let editor = self.editor.take()?;
        if self.preview.take().is_some() {
            cx.request(Request::Changed(Shown::Theme));
        }
        Some(editor)
    }

    /// Keeps the theme as edited among the person's own, and chooses it.
    fn save_theme(&mut self, cx: &mut Cx<'_>) {
        if !self.editor.as_ref().is_some_and(Editor::valid) {
            return;
        }
        let Some(editor) = self.close_editor(cx) else {
            return;
        };
        self.theme_note = None;
        let name = editor.kept_name();
        let custom = &mut cx.themes.custom;
        let saved = editor
            .editing
            .as_ref()
            .and_then(|id| custom.iter_mut().find(|custom| custom.id == *id));
        let id = match saved {
            Some(saved) => {
                saved.name = name;
                saved.theme = editor.theme;
                saved.parts = editor.parts;
                saved.id.clone()
            }
            None => {
                let id = palette::new_id(custom);
                custom.push(Custom {
                    id: id.clone(),
                    name,
                    base: editor.base,
                    theme: editor.theme,
                    parts: editor.parts,
                    creator: None,
                    folder: None,
                });
                id
            }
        };
        cx.keep("custom_themes", &cx.themes.custom);
        choose(cx, &id);
    }

    /// The theme in the editor as a file to share, and the name to suggest
    /// for it: nothing while a colour's field holds no colour, or the
    /// editor is closed.
    pub(crate) fn theme_file(&self) -> Option<(String, String)> {
        let editor = self.editor.as_ref().filter(|editor| editor.valid())?;
        let name = editor.kept_name();
        let text = palette::export(&name, editor.base, &editor.theme, &editor.parts);
        Some((palette::file_name(&name), text))
    }

    /// Asks where to save the theme in the editor.
    fn export_dialog(&self) -> iced::Task<Message> {
        let Some((file_name, text)) = self.theme_file() else {
            return iced::Task::none();
        };
        iced::Task::perform(
            async move {
                let file = rfd::AsyncFileDialog::new()
                    .set_title("Export theme")
                    .set_file_name(file_name)
                    .add_filter("Dislarp theme", &["json"])
                    .save_file()
                    .await?;
                let result = std::fs::write(file.path(), text).map_err(|error| error.to_string());
                Some((file.file_name(), result))
            },
            |saved| match saved {
                Some((name, result)) => theme_message(Event::Exported(name, result)),
                None => Message::Nothing,
            },
        )
    }

    /// Says how writing the theme file went.
    fn exported(&mut self, name: &str, result: Result<(), String>) {
        self.theme_note = Some(match result {
            Ok(()) => (format!("Exported to {name}."), false),
            Err(error) => {
                tracing::warn!(%error, "could not write a theme file");
                (format!("Couldn't save the theme file: {error}"), true)
            }
        });
    }

    /// Puts the theme in the editor on the clipboard, as the text Export
    /// would write to a file.
    fn copy_theme(&mut self) -> iced::Task<Message> {
        let Some((_, text)) = self.theme_file() else {
            return iced::Task::none();
        };
        self.theme_note = Some(("Copied the theme to the clipboard.".to_owned(), false));
        iced::clipboard::write(text)
    }

    /// Keeps the theme in the clipboard's text among the person's own, as
    /// Import does a file's.
    fn paste_theme(&mut self, text: Option<&str>, cx: &mut Cx<'_>) {
        if self.editing_theme() {
            return;
        }
        match text {
            Some(text) if !text.trim().is_empty() => self.keep_theme_file(text.as_bytes(), cx),
            _ => self.theme_note = Some(("The clipboard holds no text.".to_owned(), true)),
        }
    }

    /// Whether a theme is being edited, saying so: nothing is imported
    /// meanwhile, as the colours the window shows are the edit's.
    fn editing_theme(&mut self) -> bool {
        let editing = self.editor.is_some() || self.creator.is_some();
        if editing {
            self.theme_note = Some((
                "Save or cancel the theme being edited first.".to_owned(),
                true,
            ));
        }
        editing
    }

    /// Keeps the theme in a file among the person's own, and chooses it, or
    /// says why it can't. Nothing changes while the editor is open: the
    /// colours the window shows are the edit's.
    fn import_theme(&mut self, path: &Path, cx: &mut Cx<'_>) {
        use std::io::Read;
        if self.editing_theme() {
            return;
        }
        let mut bytes = Vec::new();
        let read = std::fs::File::open(path)
            .and_then(|file| file.take(palette::FILE_LIMIT + 1).read_to_end(&mut bytes));
        if let Err(error) = read {
            tracing::warn!(%error, "could not read a theme file");
            self.theme_note = Some((format!("Couldn't read the file: {error}"), true));
            return;
        }
        self.keep_theme_file(&bytes, cx);
    }

    /// Keeps the theme in a theme file's bytes among the person's own, and
    /// chooses it, or says why it can't.
    fn keep_theme_file(&mut self, bytes: &[u8], cx: &mut Cx<'_>) {
        let imported = match palette::import(bytes) {
            Ok(imported) => imported,
            Err(error) => {
                self.theme_note = Some((error.to_string(), true));
                return;
            }
        };
        let custom = &mut cx.themes.custom;
        let id = palette::new_id(custom);
        custom.push(Custom {
            id: id.clone(),
            name: imported.name.clone(),
            base: imported.base,
            theme: imported.theme,
            parts: imported.parts,
            creator: None,
            folder: None,
        });
        cx.keep("custom_themes", &cx.themes.custom);
        choose(cx, &id);
        let skipped = match imported.skipped {
            0 => String::new(),
            1 => " 1 colour in the file isn't a colour, so it uses the base theme's.".to_owned(),
            skipped => format!(
                " {skipped} colours in the file aren't colours, so it uses the base theme's."
            ),
        };
        let note = format!("Imported {}.{skipped}", imported.name);
        self.theme_note = Some((note, false));
    }

    /// Closes the editor and shows the theme from before it opened.
    pub(super) fn cancel_theme(&mut self, cx: &mut Cx<'_>) {
        if self.close_editor(cx).is_some() {
            self.theme_note = None;
        }
        self.close_creator(cx);
    }

    /// Deletes the theme edited; if it was the chosen one, Yap shows.
    fn delete_theme(&mut self, cx: &mut Cx<'_>) {
        let Some(editor) = self.editor.as_mut() else {
            return;
        };
        if !editor.confirming {
            editor.confirming = true;
            return;
        }
        let Some(editor) = self.close_editor(cx) else {
            return;
        };
        self.theme_note = None;
        if let Some(id) = editor.editing {
            let changed = cx.themes.forget_custom(cx.client.root(), &id);
            cx.layout.custom_themes.clone_from(&cx.themes.custom);
            cx.keep("custom_themes", &cx.themes.custom);
            if changed {
                cx.request(Request::Changed(Shown::Theme));
            }
        }
    }
}

/// The system's file dialog for a theme file: `Event::Imported` with it, or
/// nothing if it's closed.
fn import_dialog() -> iced::Task<Message> {
    iced::Task::perform(
        async {
            rfd::AsyncFileDialog::new()
                .set_title("Import theme")
                .add_filter("Dislarp theme", &["json"])
                .pick_file()
                .await
                .map(|file| file.path().to_owned())
        },
        |path| match path {
            Some(path) => theme_message(Event::Imported(path)),
            None => Message::Nothing,
        },
    )
}

/// Chooses the theme `id` and keeps the choice, if there's such a theme:
/// the window shows it.
fn choose(cx: &mut Cx<'_>, id: &str) {
    let Some(theme) = cx.themes.find(id) else {
        return;
    };
    cx.themes.choose(cx.client.root(), &theme.id);
    cx.request(Request::ThemeApplied);
}

/// Changes one applied package's sound choices, omitting the map entry when
/// every value is the Slint build's default. Notification replacements are
/// reapplied immediately when this is the active theme.
fn change_sound_prefs(
    cx: &mut Cx<'_>,
    id: &str,
    change: impl FnOnce(&mut crate::themes::SoundPrefs),
) {
    let Some(mut prefs) = cx.themes.sound_prefs(id) else {
        return;
    };
    change(&mut prefs);
    if !cx.themes.set_sound_prefs(id, prefs) {
        return;
    }
    if prefs == crate::themes::SoundPrefs::default() {
        cx.layout.theme_sounds.remove(id);
    } else {
        cx.layout.theme_sounds.insert(id.to_owned(), prefs);
    }
    cx.keep("theme_sounds", &cx.layout.theme_sounds);
    let active = cx.themes.chosen_id().to_owned();
    if active == id {
        cx.themes.apply_sounds(&active);
    }
}

/// A profile switch: kept, and the core told what may now show.
fn cosmetic(cx: &mut Cx<'_>, cosmetic: Cosmetic, on: bool) {
    // The member list's activity cards aren't a profile's cosmetic: the
    // core holds whether they show, as the panel's eye leaves it, and the
    // layout keeps it under the eye's key.
    if cosmetic == Cosmetic::MemberActivity {
        cx.keep("activity_cards_hidden", !on);
        cx.dispatch(Action::ActivityCardsHidden(!on));
        cx.request(Request::Changed(Shown::Roster));
        return;
    }
    let prefs = &mut cx.layout.prefs;
    let (slot, key) = match cosmetic {
        Cosmetic::Effects => (&mut prefs.profile_effects, "profile_effects"),
        Cosmetic::Decorations => (&mut prefs.decorations, "decorations"),
        Cosmetic::Nameplates => (&mut prefs.nameplates, "nameplates"),
        Cosmetic::Moving => (&mut prefs.moving_cosmetics, "moving_cosmetics"),
        Cosmetic::NameStyles => (&mut prefs.name_styles, "name_styles"),
        Cosmetic::NameColours => (&mut prefs.name_colours, "name_colours"),
        Cosmetic::ServerTags => (&mut prefs.server_tags, "server_tags"),
        Cosmetic::Badges => (&mut prefs.badges, "badges"),
        Cosmetic::Frames => (&mut prefs.profile_frames, "profile_frames"),
        Cosmetic::Background => (&mut prefs.profile_backgrounds, "profile_backgrounds"),
        Cosmetic::MemberActivity => return,
    };
    *slot = Some(on);
    cx.keep(key, on);
    if cosmetic == Cosmetic::Nameplates {
        cx.dispatch(Action::HideNameplates(!on));
    } else {
        let cosmetics = cx.layout.prefs.cosmetics();
        cx.dispatch(Action::SetCosmetics(cosmetics));
    }
    cx.request(Request::Changed(Shown::Roster));
}

impl<'a> Page<'a> {
    pub(super) fn appearance_page(self) -> Element<'a, Message> {
        let theme = self.cx.look.theme;
        let tiles = self.theme_tiles(true);
        let prefs = &self.cx.layout.prefs;
        let cosmetics = prefs.cosmetics();
        let profile = |label, description, on: bool, which| {
            switch(label, on, Some(theme_message(Event::Profile(which, !on))))
                .description(description)
                .view(self.cx.look)
        };
        let theme_options = self
            .cx
            .themes
            .installed
            .iter()
            .find(|installed| self.cx.themes.chosen_id() == installed.id)
            .and_then(|installed| self.theme_options(installed))
            .unwrap_or_else(|| Space::new().height(0).into());
        let installed_name = self
            .cx
            .themes
            .installed
            .iter()
            .find(|installed| self.cx.themes.chosen_id() == installed.id)
            .map(|installed| installed.name.clone());
        let toggle_import = crate::app::settings(SettingsEvent::Drop(Drop::ThemeImport));
        let import_menu = (self.s.open == Some(Drop::ThemeImport)).then(|| {
            let items = [
                ("From file", Icon::Folder, Event::Import),
                ("From clipboard", Icon::Paste, Event::Paste),
            ];
            let mut choices = column![].padding(4);
            for (label, icon, event) in items {
                choices = choices.push(self.cx.look.menu_item(
                    Item {
                        label: label.into(),
                        icon: Some(icon),
                        danger: false,
                        slot: true,
                        disabled: false,
                        subtitle: None,
                        check: Default::default(),
                    },
                    Light::Pointer,
                    theme_message(event),
                ));
            }
            container(choices).style(controls::menu_panel(theme)).into()
        });
        let import: Element<'a, Message> = Popover::new(
            action(theme, "Import", Kind::Plain, Some(toggle_import.clone()))
                .small()
                .icon(
                    self.cx
                        .look
                        .icon(Icon::ChevronDown, 14, crate::theme::rgb(theme.text)),
                ),
            import_menu,
            Side::Below,
        )
        .width(Width::Own(180.0))
        .right()
        .gap(6.0)
        .outside(toggle_import)
        .into();
        let actions = row![
            action(
                theme,
                "Browse themes",
                Kind::Plain,
                Some(crate::app::settings(SettingsEvent::Open(Section::Themes))),
            )
            .small()
            .icon(
                self.cx
                    .look
                    .icon(Icon::Brush, 16, crate::theme::rgb(theme.text))
            ),
            import,
            action(
                theme,
                "New theme",
                Kind::Plain,
                Some(theme_message(Event::New))
            )
            .small()
            .icon(
                self.cx
                    .look
                    .icon(Icon::Plus, 16, crate::theme::rgb(theme.text))
            ),
        ]
        .spacing(8);
        let filters = dislarp_iced_kit::theme_page::tabs(
            theme,
            [
                ("All", ThemeFilter::All),
                ("Dark", ThemeFilter::Dark),
                ("Light", ThemeFilter::Light),
            ]
            .map(|(label, filter)| {
                (
                    label,
                    self.s.theme_filter == filter,
                    theme_message(Event::Filter(filter)),
                )
            }),
        );
        let filter_bar = if let Some(name) = self.cx.themes.chosen_name() {
            let line = theme.line;
            let rule = container(Space::new())
                .width(Length::Fill)
                .height(1)
                .style(move |_| crate::style::fill(line));
            let bar = form::beside(
                filters,
                container(
                    text(format!("Current: {name}"))
                        .size(13)
                        .color(theme.muted)
                        .align_x(Alignment::End),
                )
                .max_width(244),
            );
            stack![
                container(rule)
                    .height(dislarp_iced_kit::theme_page::TABS)
                    .align_y(Alignment::End),
                bar,
            ]
            .into()
        } else {
            filters
        };
        let installed_note: Element<'a, Message> = installed_name.map_or_else(
            || Space::new().height(0).into(),
            |name| {
                form::note(
                    theme,
                    format!(
                        "Showing {name}, an installed theme. Choose one above, or manage it in Themes."
                    ),
                )
            },
        );
        let speed = crate::layout::AnimationSpeed::ALL
            .iter()
            .position(|s| *s == self.cx.layout.animation_speed)
            .unwrap_or(2);
        let reduced = self.cx.layout.reduced_motion();
        let speed_names =
            crate::layout::AnimationSpeed::ALL.map(crate::layout::AnimationSpeed::name);
        let animations = form::group([
            form::heading(theme, "ANIMATIONS"),
            choices(
                theme,
                &speed_names,
                speed,
                |index| theme_message(Event::AnimationSpeed(index as i32)),
            ),
            switch(
                "Enable Reduced Motion",
                reduced,
                Some(theme_message(Event::ReduceMotion(!reduced))),
            )
            .description(
                "Default on when your desktop reports reduced motion. On, theme animations, GIFs, emoji and stickers hold still.",
            )
            .view(self.cx.look),
        ]);
        let mut head = vec![form::title(theme, "Appearance")];
        head.extend(self.theme_note());
        head.extend(self.better_animations_section());
        head.extend([
            animations,
            form::group([
                form::beside(form::heading(theme, "THEME"), actions),
                filter_bar,
                tiles,
            ]),
            self.font_section(),
            installed_note,
            theme_options,
            switch(
                "Readable text",
                self.cx.layout.readable_text,
                Some(theme_message(Event::ReadableText(
                    !self.cx.layout.readable_text,
                ))),
            )
            .description(
                "Messages, names, channels and what you type use Dislarp's own font in every theme. The theme's art, colours and layout stay.",
            )
            .view(self.cx.look),
            switch(
                "Draw text glow",
                self.cx.layout.prefs.text_glow.unwrap_or(true),
                Some(theme_message(Event::TextGlow(
                    !self.cx.layout.prefs.text_glow.unwrap_or(true),
                ))),
            )
            .description(
                "The soft edge a theme puts round text. Off, text keeps its shadow and outline and takes less drawing.",
            )
            .view(self.cx.look),
            self.desktop_icons(),
            self.title_bar_switch(),
            self.menus(),
            self.see_through_section(),
            column![
                form::heading(theme, "PROFILES"),
                profile(
                    "Play profile effects",
                    "The animations some people put over their profile cards.",
                    cosmetics.effects,
                    Cosmetic::Effects,
                ),
                profile(
                    "Show avatar decorations",
                    "The pictures around people's avatars.",
                    cosmetics.decorations,
                    Cosmetic::Decorations,
                ),
                profile(
                    "Show nameplates",
                    "The pictures Discord members equip behind their rows in the member list and on your account card.",
                    prefs.nameplates.unwrap_or(true),
                    Cosmetic::Nameplates,
                ),
                profile(
                    "Animate decorations and nameplates",
                    "They play when pointed at, as in Discord. Off, they hold still.",
                    cosmetics.moving,
                    Cosmetic::Moving,
                ),
                profile(
                    "Show name styles",
                    "The fonts and colours people give their display names.",
                    cosmetics.name_styles,
                    Cosmetic::NameStyles,
                ),
                profile(
                    "Draw role colour gradients",
                    "The colours that run across a name with a gradient or holographic role colour. Off, the name keeps the role's first colour.",
                    cosmetics.name_colours,
                    Cosmetic::NameColours,
                ),
                profile(
                    "Show server tags",
                    "The tag and its badge beside people's names.",
                    cosmetics.server_tags,
                    Cosmetic::ServerTags,
                ),
                profile(
                    "Show profile frames",
                    "The frames some people put around their profile cards.",
                    cosmetics.frames,
                    Cosmetic::Frames,
                ),
                profile(
                    "Show badges",
                    "The badges Discord lists on a profile, and the levels its tooltips show. Off, neither their pictures nor their levels are asked for.",
                    cosmetics.badges,
                    Cosmetic::Badges,
                ),
                profile(
                    "Show profile backgrounds",
                    "The banner picture at the top of a profile card, and its colour. Off, the top keeps the card's own colour and no banner is asked for.",
                    cosmetics.background,
                    Cosmetic::Background,
                ),
                switch(
                    "Show connections on profile cards",
                    prefs.card_connections,
                    Some(theme_message(Event::CardConnections(
                        !prefs.card_connections,
                    ))),
                )
                .description(
                    "The accounts people link, such as Steam or GitHub, on the card as on the full profile.",
                )
                .view(self.cx.look),
                form::heading(theme, "MEMBER LIST"),
                profile(
                    "Show activity cards",
                    "What people in the server are playing, above its member list. Off, only the Activity heading stays, and its eye shows them again.",
                    !self.cx.state.activity_cards_hidden,
                    Cosmetic::MemberActivity,
                ),
            ]
            .spacing(12)
            .into(),
        ]);
        form::page(head)
    }

    /// BetterAnimations' controls, shown only while the plugin is enabled
    /// in the Plugins registry.
    fn better_animations_section(self) -> Option<Element<'a, Message>> {
        if !self.cx.plugins.is_enabled(better_animations::PLUGIN_ID) {
            return None;
        }
        let theme = self.cx.look.theme;
        let settings = better_animations::settings();
        let general = &settings.general;
        let suppress = better_animations::SuppressErrors::ALL
            .iter()
            .position(|&value| value == general.suppress_errors)
            .unwrap_or(0);
        let duration = BETTER_ANIMATION_DURATIONS
            .iter()
            .position(|&value| value == general.default_duration)
            .unwrap_or(2);
        let duration_labels: &[&str] = &BETTER_ANIMATION_DURATION_LABELS;
        let suppress_names: Vec<&str> = better_animations::SuppressErrors::ALL
            .iter()
            .map(|value| value.name())
            .collect();
        let cooldown = general.switch_cooldown_duration;
        let cooldown_min = better_animations::MIN_SWITCH_COOLDOWN_MS;
        let cooldown_value = u32::from(cooldown.saturating_sub(cooldown_min));
        let cooldown_max = u32::from(better_animations::MAX_SWITCH_COOLDOWN_MS - cooldown_min);
        let switch =
            |label: String, description: String, on: bool, event: Event| -> Element<'a, Message> {
                form::switch(label, on, Some(theme_message(event)))
                    .description(description)
                    .view(self.cx.look)
            };
        let general_rows: Vec<Element<'a, Message>> = vec![
            form::heading(theme, "BETTER ANIMATIONS"),
            form::note(
                theme,
                "BetterAnimations by arg0NNY (MIT), re-implemented natively: general controls and per-surface presets, durations and easing resolve through Dislarp's own transitions while the plugin is enabled. With the plugin off, Dislarp keeps its native pacing and these saved values wait.",
            ),
            switch(
                "Quick preview on hover".to_owned(),
                BETTER_ANIMATIONS_COMPAT.to_owned(),
                general.quick_preview,
                Event::BetterAnimationsQuickPreview(!general.quick_preview),
            ),
            switch(
                "Hide hint links".to_owned(),
                BETTER_ANIMATIONS_COMPAT.to_owned(),
                general.disable_hints,
                Event::BetterAnimationsHints(!general.disable_hints),
            ),
            switch(
                "Prioritise animation smoothness".to_owned(),
                "The core switch controller uses this to delay heavy work until a switch animation finishes; Dislarp's iced transitions do not defer work for it yet.".to_owned(),
                general.prioritize_animation_smoothness,
                Event::BetterAnimationsSmoothness(!general.prioritize_animation_smoothness),
            ),
            switch(
                "Preload layers".to_owned(),
                BETTER_ANIMATIONS_COMPAT.to_owned(),
                general.preload_layers,
                Event::BetterAnimationsPreload(!general.preload_layers),
            ),
            form::heading(theme, "SUPPRESS ERRORS"),
            form::note(
                theme,
                "Upstream/Discord UI compatibility only: saved with the plugin settings, but Dislarp has no BetterAnimations runtime errors to suppress.",
            ),
            choices(theme, &suppress_names, suppress, |index| {
                theme_message(Event::BetterAnimationsSuppress(index))
            }),
            form::heading(theme, "DEFAULT DURATION"),
            form::note(
                theme,
                "Starting duration for animations without a preset duration (custom or unknown keys). The 15 preinstalled presets keep their own starting durations; override any surface's duration below.",
            ),
            choices(theme, duration_labels, duration, |index| {
                theme_message(Event::BetterAnimationsDuration(index as i32))
            }),
            controls::slider("Switch cooldown", cooldown_value, cooldown_max, |value| {
                theme_message(Event::BetterAnimationsCooldown(
                    (value + u32::from(better_animations::MIN_SWITCH_COOLDOWN_MS)) as i32,
                ))
            })
            .step(50)
            .shown(format!("{cooldown} ms"))
            .view(theme),
            form::note(
                theme,
                "Applied to Dislarp's own switch transitions while the plugin is enabled.",
            ),
        ];
        let mut groups: Vec<Element<'a, Message>> = vec![form::group(general_rows)];
        let mut surface_rows: Vec<Element<'a, Message>> = vec![
            form::heading(theme, "ANIMATED SURFACES"),
            form::note(
                theme,
                "Turn a surface off to keep Dislarp's native pacing there. Enter and Exit choose from the 15 preinstalled BetterAnimations presets; a chosen preset's duration and easing can be overridden per surface (Default keeps the preset's curve). Only surfaces wired to a native Dislarp transition apply their pacing; the rest save for parity until their transition is wired.",
            ),
        ];
        let animation_labels = better_animation_choices();
        let easing_labels: &[&str] = &BETTER_ANIMATION_EASINGS;
        for (index, &surface) in better_animations::Surface::ALL.iter().enumerate() {
            let module = settings.module(surface);
            let mut parts: Vec<Element<'a, Message>> = vec![
                form::heading(theme, surface.label().to_uppercase()),
                switch(
                    surface.label().to_owned(),
                    better_animations_surface_note(surface).to_owned(),
                    module.enabled,
                    Event::BetterAnimationsSurface(index, !module.enabled),
                ),
            ];
            for phase in [Phase::Enter, Phase::Exit] {
                let phase_label = match phase {
                    Phase::Enter => "Enter",
                    Phase::Exit => "Exit",
                };
                let reference = match phase {
                    Phase::Enter => module.enter.as_ref(),
                    Phase::Exit => module.exit.as_ref(),
                };
                let current = better_animation_choice(reference);
                parts.push(form::heading(
                    theme,
                    format!("{} ANIMATION", phase_label.to_uppercase()),
                ));
                parts.push(controls::choices_within(
                    theme,
                    &animation_labels,
                    current,
                    640.0,
                    move |choice| {
                        theme_message(Event::BetterAnimationsAnimation(index, phase, choice))
                    },
                ));
                if current == usize::MAX
                    && let Some(reference) = reference
                {
                    parts.push(form::note(
                        theme,
                        format!(
                            "Uses custom animation \"{}\" from pack \"{}\"; choose a preinstalled preset to replace it.",
                            reference.animation_key, reference.pack_slug
                        ),
                    ));
                }
                if let Some(config) = better_animation_config(&settings, surface, phase) {
                    let duration = config
                        .duration
                        .max(better_animations::MIN_ANIMATION_DURATION);
                    let value = u32::from(
                        duration.saturating_sub(better_animations::MIN_ANIMATION_DURATION),
                    );
                    let maximum = u32::from(
                        better_animations::MAX_ANIMATION_DURATION
                            - better_animations::MIN_ANIMATION_DURATION,
                    );
                    parts.push(
                        controls::slider(
                            format!("{phase_label} duration"),
                            value,
                            maximum,
                            move |value| {
                                theme_message(Event::BetterAnimationsPhaseDuration(
                                    index,
                                    phase,
                                    (value + u32::from(better_animations::MIN_ANIMATION_DURATION))
                                        as i32,
                                ))
                            },
                        )
                        .step(25)
                        .shown(format!("{duration} ms"))
                        .view(theme),
                    );
                    parts.push(form::heading(
                        theme,
                        format!("{} EASING", phase_label.to_uppercase()),
                    ));
                    parts.push(controls::choices_within(
                        theme,
                        easing_labels,
                        better_animation_easing_choice(&config.easing),
                        640.0,
                        move |choice| {
                            theme_message(Event::BetterAnimationsPhaseEasing(index, phase, choice))
                        },
                    ));
                }
            }
            if let Some(accordion) = module.accordion.clone().map(Accordion::clamped) {
                parts.push(form::heading(theme, "ACCORDION"));
                parts.push(form::note(
                    theme,
                    "Messages and Channel List fold this accordion into their reveals, and both sidebars reveal with it; presets that opt out skip it on enter.",
                ));
                let duration = accordion.duration;
                let value =
                    u32::from(duration.saturating_sub(better_animations::MIN_ANIMATION_DURATION));
                let maximum = u32::from(
                    better_animations::MAX_ACCORDION_DURATION
                        - better_animations::MIN_ANIMATION_DURATION,
                );
                parts.push(
                    controls::slider("Accordion duration", value, maximum, move |value| {
                        theme_message(Event::BetterAnimationsAccordionDuration(
                            index,
                            (value + u32::from(better_animations::MIN_ANIMATION_DURATION)) as i32,
                        ))
                    })
                    .step(25)
                    .shown(format!("{duration} ms"))
                    .view(theme),
                );
                parts.push(form::heading(theme, "ACCORDION EASING"));
                parts.push(controls::choices_within(
                    theme,
                    easing_labels,
                    better_accordion_easing_choice(&accordion.easing),
                    640.0,
                    move |choice| {
                        theme_message(Event::BetterAnimationsAccordionEasing(index, choice))
                    },
                ));
            }
            surface_rows.push(form::group(parts));
        }
        groups.push(form::group(surface_rows));
        Some(column(groups).spacing(form::GAP).into())
    }

    /// How the last theme import or export went, under the title, in the
    /// danger's ink if it failed.
    pub(super) fn theme_note(self) -> Option<Element<'a, Message>> {
        let (note, wrong) = self.s.theme_note.as_ref()?;
        let theme = self.cx.look.theme;
        Some(form::note_in(
            note.as_str(),
            if *wrong {
                theme.danger_text
            } else {
                theme.muted
            },
        ))
    }

    /// Theme tiles grouped by family in Appearance and shown as a single
    /// custom grid in Themes.
    pub(super) fn theme_tiles(self, grouped: bool) -> Element<'a, Message> {
        iced::widget::responsive(move |size| {
            let columns = ((size.width + TILE_GAP) / (TILE + TILE_GAP))
                .floor()
                .max(1.0) as usize;
            let width = (size.width - (columns - 1) as f32 * TILE_GAP) / columns as f32;
            let card = |custom: &Custom| {
                self.theme_tile(&custom.id, &custom.name, true, &custom.theme, width)
            };
            let custom = self.cx.themes.custom.iter();
            if !grouped {
                return Self::tile_rows(custom.map(card), columns)
                    .unwrap_or_else(|| Space::new().height(0).into());
            }
            let mut custom: Vec<_> = custom
                .filter(|custom| self.s.theme_filter.includes(&custom.theme))
                .collect();
            custom.sort_by_cached_key(|custom| custom.name.to_lowercase());
            let custom = Self::tile_rows(custom.into_iter().map(card), columns);

            let theme = self.cx.look.theme;
            let mut groups = column![].spacing(18);
            for family in palette::BUILT_IN.chunk_by(|a, b| a.family == b.family) {
                let heading = family[0].family;
                let cards = family
                    .iter()
                    .filter(|built_in| self.s.theme_filter.includes(&built_in.theme))
                    .map(|built_in| {
                        let label = built_in
                            .name
                            .strip_prefix(heading)
                            .and_then(|suffix| suffix.strip_prefix(' '))
                            .unwrap_or(built_in.name);
                        self.theme_tile(built_in.id, label, false, &built_in.theme, width)
                    });
                if let Some(grid) = Self::tile_rows(cards, columns) {
                    groups = groups.push(form::group([form::heading(theme, heading), grid]));
                }
            }
            if let Some(grid) = custom {
                groups = groups.push(form::group([form::heading(theme, "Custom themes"), grid]));
            }
            groups.into()
        })
        .height(Length::Shrink)
        .into()
    }

    fn tile_rows(
        cards: impl Iterator<Item = Element<'a, Message>>,
        columns: usize,
    ) -> Option<Element<'a, Message>> {
        let mut cards = cards.peekable();
        cards.peek()?;
        let mut rows = column![].spacing(TILE_GAP);
        while cards.peek().is_some() {
            let line = row(cards.by_ref().take(columns)).spacing(TILE_GAP);
            rows = rows.push(line);
        }
        Some(rows.into())
    }

    /// A theme to choose: a small window in its colours, its name under it,
    /// an accent ring and a tick on the one shown, and a pencil on the
    /// person's own.
    fn theme_tile(
        self,
        id: &str,
        name: &str,
        custom: bool,
        palette: &palette::Theme,
        width: f32,
    ) -> Element<'a, Message> {
        let theme = self.cx.look.theme;
        let current = self.cx.themes.chosen_id() == id;
        let preview_width = width - 16.0;
        let preview = preview(palette, preview_width);
        let preview = if current {
            let accent = theme.accent;
            let check = container(self.cx.look.glyph(Icon::Check, 14, theme.on_accent))
                .center_x(22)
                .center_y(22)
                .style(move |_| crate::style::rounded(accent, 11));
            stack![preview, placed(check, preview_width - 28.0, 6.0)].into()
        } else {
            preview
        };
        let label = container(
            elide(name.to_owned())
                .size(14)
                .font(if current { BOLD } else { MEDIUM })
                .color(if current { theme.text } else { theme.secondary }),
        )
        .width(preview_width - if custom { 26.0 } else { 0.0 })
        .padding([0, 2])
        .align_y(Alignment::Center)
        .height(24);
        let (accent, faint, line, hover) = (theme.accent, theme.faint, theme.line, theme.hover);
        let face = button(column![preview, label].spacing(4).padding(iced::Padding {
            bottom: 4.0,
            ..iced::Padding::from(8)
        }))
        .padding(0)
        .width(width)
        .height(TILE_HEIGHT)
        .on_press(theme_message(Event::Choose(id.to_owned())))
        .style(move |_, status| {
            let lit = lights(status);
            button::Style {
                background: lit.then(|| hover.into()),
                border: Border {
                    color: if current {
                        accent
                    } else if lit {
                        faint
                    } else {
                        line
                    },
                    width: if current { 2.0 } else { 1.0 },
                    radius: 10.0.into(),
                },
                ..Default::default()
            }
        });
        if !custom {
            return face.into();
        }
        let pencil = self
            .cx
            .look
            .icon_button(
                Icon::Pencil,
                "Edit",
                theme_message(Event::Edit(id.to_owned())),
            )
            .size(24.0, 14);
        stack![face, placed(pencil, width - 8.0 - 24.0, 90.0)].into()
    }

    /// The colour editor, for one of the person's themes made of colours
    /// alone: the creator's bar, then every colour beside Delete.
    pub(super) fn editor_view(self, editor: &'a Editor) -> Element<'a, Message> {
        let theme = self.cx.look.theme;
        let starts_open = self.s.open == Some(Drop::Start);
        let bar = self.editor_bar(
            &editor.name,
            |name| theme_message(Event::Name(name)),
            None,
            editor.editing.is_some(),
            editor.valid().then(|| theme_message(Event::Save)),
            theme_message(Event::Cancel),
        );
        let controls = move |_: f32| -> Element<'a, Message> {
            let mut parts = Vec::new();
            parts.extend(self.theme_note());
            if editor.editing.is_none() {
                let names: Vec<String> = palette::starts(&self.cx.themes.custom)
                    .map(|start| start.name.to_owned())
                    .collect();
                parts.push(form::group([
                    form::heading(theme, "START FROM"),
                    form::dropdown(
                        names,
                        Some(editor.start),
                        starts_open,
                        crate::app::settings(SettingsEvent::Drop(Drop::Start)),
                        |index| theme_message(Event::Start(index)),
                    )
                    .view(self.cx.look),
                ]));
            }
            parts.push(
                switch(
                    "Dark",
                    editor.theme.dark,
                    Some(theme_message(Event::Dark(!editor.theme.dark))),
                )
                .description("Drop-down lists and scroll bars draw dark to match.")
                .view(self.cx.look),
            );
            parts.push(form::group([
                form::heading(theme, "EVERY COLOUR"),
                form::note(
                    theme,
                    "Each as #rgb, #rrggbb or #rrggbbaa, or picked from its swatch. The window shows a change as you make it.",
                ),
                picker_colour_rows(theme, editor),
            ]));
            column(parts).spacing(24).into()
        };
        let aside = move |_: f32| -> Element<'a, Message> {
            // Greyed with the label while a field holds no colour.
            let ink = crate::theme::rgb(if editor.valid() {
                theme.text
            } else {
                theme.faint
            });
            let share = |label, event: fn() -> Event, icon| {
                action(
                    theme,
                    label,
                    Kind::Plain,
                    editor.valid().then(|| theme_message(event())),
                )
                .small()
                .icon(self.cx.look.icon(icon, 16, ink))
            };
            let copy = share("Copy", || Event::Copy, Icon::Copy);
            let export = share("Export", || Event::Export, Icon::Download);
            if editor.editing.is_none() {
                return row![copy, export].spacing(8).into();
            }
            row![
                copy,
                export,
                action(
                    theme,
                    if editor.confirming {
                        "Delete it for good"
                    } else {
                        "Delete theme"
                    },
                    Kind::Danger,
                    Some(theme_message(Event::Delete)),
                )
                .small()
                .icon(self.cx.look.icon(
                    Icon::Trash,
                    16,
                    crate::theme::rgb(theme.on_danger)
                ),)
            ]
            .spacing(8)
            .into()
        };
        self.editor_frame(bar, None, controls, aside)
    }
}

/// What a theme copied from another is called until it's named.
fn copy_name(name: &str) -> String {
    format!("{name} copy")
}

/// A theme's small window, 78 px tall: the rail with three servers, the
/// sidebar's channels, two messages and the composer, in its colours.
fn preview<'a>(palette: &palette::Theme, width: f32) -> Element<'a, Message> {
    let c = |colour| color(colour);
    let (rail, sidebar, chat, raised, accent, ink, muted) = (
        c(palette.rail),
        c(palette.sidebar),
        c(palette.chat),
        c(palette.raised),
        c(palette.accent),
        c(palette.text),
        c(palette.muted),
    );
    let blob = |w: f32, h: f32, colour: Color, radius: f32| -> Element<'a, Message> {
        container(Space::new())
            .width(w)
            .height(h)
            .style(move |_| crate::style::rounded(colour, radius))
            .into()
    };
    let mut layers = stack![blob(width, 78.0, chat, 6.0)];
    layers = layers.push(blob(16.0, 78.0, rail, 0.0));
    for index in 0..3 {
        let (colour, radius) = if index == 0 {
            (accent, 3.0)
        } else {
            (raised, 5.0)
        };
        layers = layers.push(placed(
            blob(10.0, 10.0, colour, radius),
            3.0,
            6.0 + index as f32 * 13.0,
        ));
    }
    layers = layers.push(placed(blob(38.0, 78.0, sidebar, 0.0), 16.0, 0.0));
    for index in 0..4 {
        let w = if index == 1 {
            24.0
        } else {
            18.0 + (index % 2) as f32 * 4.0
        };
        let colour = if index == 1 { ink } else { muted };
        layers = layers.push(placed(
            blob(w, 4.0, colour, 2.0),
            22.0,
            8.0 + index as f32 * 11.0,
        ));
    }
    let room = width - 66.0;
    for index in 0..2 {
        let y = 8.0 + index as f32 * 22.0;
        let first = index == 0;
        layers = layers
            .push(placed(
                blob(10.0, 10.0, if first { accent } else { muted }, 5.0),
                60.0,
                y,
            ))
            .push(placed(
                blob(if first { 22.0 } else { 16.0 }, 4.0, ink, 2.0),
                74.0,
                y + 1.0,
            ))
            .push(placed(
                blob(
                    (room - 14.0).min(if first { 52.0 } else { 40.0 }),
                    3.0,
                    muted,
                    1.5,
                ),
                74.0,
                y + 8.0,
            ));
    }
    layers = layers
        .push(placed(blob(room, 12.0, raised, 4.0), 60.0, 78.0 - 18.0))
        .push(placed(
            blob(6.0, 6.0, accent, 3.0),
            60.0 + room - 10.0,
            78.0 - 18.0,
        ));
    container(layers.width(width).height(78))
        .clip(true)
        .style(|_| iced::widget::container::Style {
            border: crate::style::round(6),
            ..Default::default()
        })
        .into()
}

impl<'a> Page<'a> {
    /// Appearance's Submenus: a row's submenu opens beside the menu (the
    /// default) or folds down inside it, and whether folding slides.
    fn menus(self) -> Element<'a, Message> {
        let theme = self.cx.look.theme;
        let layout = self.cx.layout;
        let set = |pref: super::pages::Pref| Message::Settings(Box::new(SettingsEvent::Pref(pref)));
        let mut group = vec![
            form::heading(theme, "SUBMENUS"),
            crate::controls::choices(
                theme,
                &["Open beside", "Fold down"],
                usize::from(crate::menus::folds(layout)),
                move |index| set(super::pages::Pref::SubmenusBeside(index == 0)),
            ),
        ];
        if crate::menus::folds(layout) {
            let on = layout.submenus_slide.unwrap_or(true);
            group.push(
                switch(
                    "Slide submenus open",
                    on,
                    Some(set(super::pages::Pref::SubmenusSlide(!on))),
                )
                .description("Off, a menu's lists open and fold at once.")
                .view(self.cx.look),
            );
        }
        form::group(group)
    }

    /// Appearance's "Use the system title bar", where Dislarp can draw its
    /// own: the desktop's way until it's chosen; then "Show Discord's bar
    /// under it" under the desktop's, or "Show Discord's bar in it" in
    /// Dislarp's own.
    pub(super) fn title_bar_switch(self) -> Element<'a, Message> {
        if !crate::window_bar::offered() {
            return Space::new().into();
        }
        let system = !self.cx.own_title_bar;
        let title_bar = switch(
            "Use the system title bar",
            system,
            Some(crate::app::settings(SettingsEvent::Pref(
                super::pages::Pref::SystemTitleBar(!system),
            ))),
        )
        .description("Your desktop draws the window's title bar and buttons, as on its other windows. Off, Dislarp draws its own.")
        .view(self.cx.look);
        // Discord's own bar may go in either, for the room it takes or the
        // two bars it makes; its Inbox and Help move to the channel's
        // header.
        let discord_bar = self.cx.layout.discord_bar.unwrap_or(true);
        let (label, off) = if system {
            (
                "Show Discord's bar under it",
                "Off, the desktop's title bar alone, and the Inbox and Help in the channel's header.",
            )
        } else {
            (
                "Show Discord's bar in it",
                "Off, a slim bar keeps only the window's buttons, and the Inbox and Help go to the channel's header.",
            )
        };
        let under = switch(
            label,
            discord_bar,
            Some(crate::app::settings(SettingsEvent::Pref(
                super::pages::Pref::DiscordBar(!discord_bar),
            ))),
        )
        .description(format!(
            "Back and Forward, where you are, the Inbox and Help, as Discord's app always shows them. {off}"
        ))
        .view(self.cx.look);
        iced::widget::column![title_bar, under]
            .spacing(form::GAP)
            .into()
    }
}

impl<'a> Page<'a> {
    /// SEE-THROUGH WINDOW: how much of the desktop shows through, and
    /// whether it's blurred or frosted.
    fn see_through_section(self) -> Element<'a, Message> {
        use super::pages::{Pref, See};
        use crate::see_through::{Backdrop, Look};
        let theme = self.cx.look.theme;
        let see = self.cx.layout.see_through;
        let message =
            |change: See| crate::app::settings(SettingsEvent::Pref(Pref::SeeThrough(change)));
        let mut rows: Vec<Element<'a, Message>> = vec![form::heading(theme, "SEE-THROUGH WINDOW")];
        if !crate::see_through::AVAILABLE {
            rows.push(form::note(
                theme,
                "The window can't be see-through on Windows yet.",
            ));
            return form::group(rows);
        }
        if !crate::renderer::gpu() {
            rows.push(form::note(
                theme,
                "The window can be see-through only while the GPU draws it. Turn on GPU rendering in Advanced.",
            ));
            return form::group(rows);
        }
        // The theme's look, or the person's own on every theme.
        rows.push(controls::choices(
            theme,
            &["Follow the theme", "My own"],
            usize::from(!see.follow_theme),
            move |index| message(See::Follow(index == 0)),
        ));
        let themed = self
            .cx
            .themes
            .window(&theme.id)
            .filter(|_| see.follow_theme);
        if let Some(window) = themed {
            let look = match window.look {
                Look::Clear => "clear",
                Look::Blurred => "blurred",
                Look::Frosted => "frosted glass",
            };
            rows.push(form::note(
                theme,
                if window.amount == 0 {
                    "This theme keeps the window solid. Choose My own to set your own.".to_owned()
                } else {
                    format!(
                        "This theme makes the window {}% see-through, {look}. Choose My own to set your own.",
                        window.amount
                    )
                },
            ));
            return form::group(rows);
        }
        if see.follow_theme {
            rows.push(form::note(
                theme,
                "This theme doesn't set a window look, so yours shows.",
            ));
        }
        rows.push(
            controls::slider("See-through", u32::from(see.amount), 100, move |at| {
                message(See::Amount(at as u8))
            })
            .shown(format!("{}%", see.amount))
            .on_release(message(See::Let))
            .view(theme),
        );
        rows.push(form::note(
            theme,
            "How much of your desktop shows through the window's background. Text, menus and popouts stay solid. 0% is the solid window.",
        ));
        if see.amount == 0 {
            return form::group(rows);
        }
        let look = Look::ALL.iter().position(|&at| at == see.look).unwrap_or(0);
        rows.push(controls::choices(
            theme,
            &["Clear", "Blurred", "Frosted glass"],
            look,
            move |index| message(See::Look(index)),
        ));
        if see.look.blurs() {
            match crate::see_through::blur_supported() {
                Some(false) => rows.push(form::note(
                    theme,
                    "Your system doesn't support blur behind windows, so this is tint only.",
                )),
                Some(true) | None => rows.push(form::note(
                    theme,
                    "Your system blurs what's behind the window, as strongly as it blurs its own.",
                )),
            }
        }
        if cfg!(windows) && see.look.blurs() {
            let backdrop = Backdrop::ALL
                .iter()
                .position(|&at| at == see.backdrop)
                .unwrap_or(0);
            rows.push(form::heading(theme, "BLUR"));
            rows.push(controls::choices(
                theme,
                &["Acrylic (strong)", "Mica (light)", "Mica Alt"],
                backdrop,
                move |index| message(See::Backdrop(index)),
            ));
        }
        if see.look == Look::Frosted {
            rows.push(
                controls::slider("Frost", u32::from(see.tint), 100, move |at| {
                    message(See::Tint(at as u8))
                })
                .shown(format!("{}%", see.tint))
                .on_release(message(See::Let))
                .view(theme),
            );
            rows.push(form::note(theme, "The frost's light wash over the blur."));
            rows.push(
                switch(
                    "Glass edges",
                    see.edges,
                    Some(message(See::Edges(!see.edges))),
                )
                .description("A light line along the top and left, and a soft shadow inside the edges, as themes' glass has.")
                .view(self.cx.look),
            );
            rows.push(
                switch("Grain", see.grain, Some(message(See::Grain(!see.grain))))
                    .description("Fine noise in the frost, as on frosted glass.")
                    .view(self.cx.look),
            );
            rows.push(
                switch(
                    "Frost each pane",
                    see.each_pane,
                    Some(message(See::EachPane(!see.each_pane))),
                )
                .description("The server list and channels, and the conversation, are each their own sheet of glass. Off, the whole window is one.")
                .view(self.cx.look),
            );
        }
        form::group(rows)
    }

    pub(super) fn background_page(self) -> Element<'a, Message> {
        use dislarp_core::background_image::{BackgroundImageFit, BackgroundType};
        use dislarp_core::background_video::BackgroundVideoFit;

        let theme = self.cx.look.theme;
        let active = self.cx.layout.prefs.background_type();
        let active_index = match active {
            BackgroundType::None => 0,
            BackgroundType::Image => 1,
            BackgroundType::Video => 2,
        };
        let mut rows: Vec<Element<'a, Message>> = vec![
            form::heading(theme, "WINDOW BACKGROUND"),
            form::note(
                theme,
                "One background source at a time. Choosing an image or a video replaces the other.",
            ),
            choices(theme, &["None", "Image", "Video"], active_index, |index| {
                theme_message(Event::BackgroundType(match index {
                    1 => BackgroundType::Image,
                    2 => BackgroundType::Video,
                    _ => BackgroundType::None,
                }))
            }),
        ];
        match active {
            BackgroundType::Image => {
                let img = self.cx.layout.prefs.background_image.clone();
                if let Some(img) = &img {
                    rows.push(form::note(
                        theme,
                        if img.is_usable() {
                            format!("Using: {}", img.source)
                        } else {
                            "No image chosen, or disabled.".to_string()
                        },
                    ));
                    rows.push(
                        switch(
                            "Enable",
                            img.enabled,
                            Some(theme_message(Event::BackgroundImageEnabled(!img.enabled))),
                        )
                        .description("Draw the chosen image behind the chat.")
                        .view(self.cx.look),
                    );
                    let fit_index = match img.fit {
                        BackgroundImageFit::Cover => 0,
                        BackgroundImageFit::Contain => 1,
                        BackgroundImageFit::Stretch => 2,
                        BackgroundImageFit::Tile => 3,
                        BackgroundImageFit::Center => 4,
                    };
                    rows.push(form::note(
                        theme,
                        "Fill screen crops the picture to cover the window. Fit inside shows all of it. Stretch fills the window even if it distorts. Tile repeats it. Center shows it at its own size.",
                    ));
                    rows.push(choices(
                        theme,
                        &["Fill screen", "Fit inside", "Stretch", "Tile", "Center"],
                        fit_index,
                        |index| {
                            theme_message(Event::BackgroundImageFitChanged(match index {
                                1 => BackgroundImageFit::Contain,
                                2 => BackgroundImageFit::Stretch,
                                3 => BackgroundImageFit::Tile,
                                4 => BackgroundImageFit::Center,
                                _ => BackgroundImageFit::Cover,
                            }))
                        },
                    ));
                    rows.push(
                        controls::slider("Opacity", (img.opacity * 100.0) as u32, 100, |at| {
                            theme_message(Event::BackgroundImageOpacity(at as f32 / 100.0))
                        })
                        .shown(format!("{}%", (img.opacity * 100.0) as u32))
                        .view(theme),
                    );
                    rows.push(
                        action(
                            theme,
                            "Clear",
                            Kind::Danger,
                            Some(theme_message(Event::BackgroundImageClear)),
                        )
                        .into(),
                    );
                } else {
                    rows.push(form::note(theme, "No background image chosen."));
                }
                if let Some(error) = &self.s.background_error {
                    rows.push(form::note_in(error.clone(), theme.danger_text));
                }
                rows.push(
                    action(
                        theme,
                        "Choose image…",
                        Kind::Plain,
                        Some(theme_message(Event::BackgroundImageChoose)),
                    )
                    .into(),
                );
            }
            BackgroundType::Video => {
                let video = self.cx.layout.prefs.background_video.clone();
                if let Some(video) = &video {
                    rows.push(form::note(
                        theme,
                        if video.is_usable() {
                            format!("Using: {}", video.source)
                        } else {
                            "No video chosen, or disabled.".to_string()
                        },
                    ));
                    rows.push(
                        switch(
                            "Enable",
                            video.enabled,
                            Some(theme_message(Event::BackgroundVideoEnabled(!video.enabled))),
                        )
                        .description(
                            "Play the chosen video behind the chat while the window is focused.",
                        )
                        .view(self.cx.look),
                    );
                    let fit_index = match video.fit {
                        BackgroundVideoFit::Cover => 0,
                        BackgroundVideoFit::Contain => 1,
                        BackgroundVideoFit::Stretch => 2,
                    };
                    rows.push(form::note(
                        theme,
                        "Fill screen crops the video to cover the window. Fit inside shows all of it. Stretch fills the window even if it distorts.",
                    ));
                    rows.push(choices(
                        theme,
                        &["Fill screen", "Fit inside", "Stretch"],
                        fit_index,
                        |index| {
                            theme_message(Event::BackgroundVideoFitChanged(match index {
                                1 => BackgroundVideoFit::Contain,
                                2 => BackgroundVideoFit::Stretch,
                                _ => BackgroundVideoFit::Cover,
                            }))
                        },
                    ));
                    rows.push(
                        controls::slider("Opacity", (video.opacity * 100.0) as u32, 100, |at| {
                            theme_message(Event::BackgroundVideoOpacity(at as f32 / 100.0))
                        })
                        .shown(format!("{}%", (video.opacity * 100.0) as u32))
                        .view(theme),
                    );
                    rows.push(
                        switch(
                            "Mute",
                            video.muted,
                            Some(theme_message(Event::BackgroundVideoMuted(!video.muted))),
                        )
                        .view(self.cx.look),
                    );
                    let volume = if video.muted { 0.0 } else { video.volume };
                    rows.push(
                        controls::slider("Volume", (volume * 100.0) as u32, 100, |at| {
                            theme_message(Event::BackgroundVideoVolume(at as f32 / 100.0))
                        })
                        .shown(format!("{}%", (volume * 100.0) as u32))
                        .view(theme),
                    );
                    rows.push(
                        switch(
                            "Loop",
                            video.looping,
                            Some(theme_message(Event::BackgroundVideoLooping(!video.looping))),
                        )
                        .view(self.cx.look),
                    );
                    rows.push(
                        action(
                            theme,
                            "Clear",
                            Kind::Danger,
                            Some(theme_message(Event::BackgroundVideoClear)),
                        )
                        .into(),
                    );
                } else {
                    rows.push(form::note(theme, "No background video chosen."));
                }
                if let Some(error) = &self.s.background_video_error {
                    rows.push(form::note_in(error.clone(), theme.danger_text));
                }
                rows.push(
                    action(
                        theme,
                        "Choose video…",
                        Kind::Plain,
                        Some(theme_message(Event::BackgroundVideoChoose)),
                    )
                    .into(),
                );
            }
            BackgroundType::None => {
                rows.push(form::note(
                    theme,
                    "No background chosen. Choose an image or a video below.",
                ));
                if let Some(error) = &self.s.background_error {
                    rows.push(form::note_in(error.clone(), theme.danger_text));
                }
                if let Some(error) = &self.s.background_video_error {
                    rows.push(form::note_in(error.clone(), theme.danger_text));
                }
                let actions: Vec<Element<'a, Message>> = vec![
                    action(
                        theme,
                        "Choose image…",
                        Kind::Plain,
                        Some(theme_message(Event::BackgroundImageChoose)),
                    )
                    .into(),
                    action(
                        theme,
                        "Choose video…",
                        Kind::Plain,
                        Some(theme_message(Event::BackgroundVideoChoose)),
                    )
                    .into(),
                ];
                rows.push(form::buttons(actions));
            }
        }
        form::group(rows)
    }
}

/// The editor's colour rows: `colour_rows` with each swatch opening a colour
/// picker under it.
fn picker_colour_rows<'a>(
    theme: &'a crate::theme::Theme,
    editor: &'a Editor,
) -> Element<'a, Message> {
    iced::widget::responsive(move |size| {
        let columns = if size.width >= super::theme_creator::TWO_COLUMNS {
            2
        } else {
            1
        };
        let per = editor.fields.len().div_ceil(columns);
        let mut line = row![].spacing(super::theme_creator::COLOUR_GAP);
        for column_index in 0..columns {
            let mut cells = column![];
            for index in column_index * per..((column_index + 1) * per).min(editor.fields.len()) {
                let (name, hex, wrong) = &editor.fields[index];
                let shown = editor.colour(index).map_or(Color::TRANSPARENT, color);
                let open = editor.picker == Some(index);
                let card = open.then(|| {
                    let mut code = form::field(theme, COLOUR_CODE, "#rrggbb", hex)
                        .on_input(move |text| theme_message(Event::Colour(index, text)))
                        .on_submit(theme_message(Event::Picker(None)));
                    if *wrong {
                        code = code.style(controls::field_style(
                            theme,
                            Color {
                                a: 0.16,
                                ..theme.danger
                            },
                            true,
                        ));
                    }
                    form::colour_card(
                        theme,
                        ColourPad::new(editor.hsv, |hsv| theme_message(Event::Hsv(hsv))),
                        code,
                    )
                });
                cells = cells.push(
                    form::colour_row(theme, name, shown, hex, *wrong, move |text| {
                        theme_message(Event::Colour(index, text))
                    })
                    .picker(
                        open,
                        theme_message(Event::Picker(Some(index))),
                        card,
                        theme_message(Event::Picker(None)),
                    ),
                );
            }
            line = line.push(container(cells).width(Length::FillPortion(1)));
        }
        line.into()
    })
    .height(Length::Shrink)
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use dislarp_core::better_animations::{
        self, AnimationRef, AnimationStyle, BezierMode, Easing, EasingStyle, Phase, Settings,
        Surface,
    };

    #[test]
    fn better_animations_ui_selects_presets_and_resets_overrides() {
        let mut settings = Settings::default();
        for (index, animation) in better_animations::PREINSTALLED.iter().enumerate() {
            let choice = index + 1;
            set_better_animation_choice(&mut settings, Surface::Servers, Phase::Enter, choice);
            let module = settings.module(Surface::Servers);
            assert_eq!(
                module.enter,
                Some(AnimationRef::preinstalled(animation.key))
            );
            assert_eq!(better_animation_choice(module.enter.as_ref()), choice);
            let resolved = better_animations::resolve(&settings, Surface::Servers, Phase::Enter)
                .expect("every preinstalled preset resolves");
            assert_eq!(resolved.animation_key, animation.key);
            assert_eq!(
                resolved.style,
                AnimationStyle::from_key(animation.key).expect("known preset")
            );
        }

        // Duration and easing overrides reach the resolved config.
        set_better_animation_choice(&mut settings, Surface::Servers, Phase::Enter, 1);
        set_better_animation_duration(&mut settings, Surface::Servers, Phase::Enter, 750);
        set_better_animation_easing(&mut settings, Surface::Servers, Phase::Enter, 2);
        let resolved = better_animations::resolve(&settings, Surface::Servers, Phase::Enter)
            .expect("fade resolves");
        assert_eq!(resolved.config.duration, 750);
        assert_eq!(
            resolved.config.easing,
            Easing::Bezier {
                mode: BezierMode::Out,
                style: EasingStyle::Quart
            }
        );
        assert_eq!(better_animation_easing_choice(&resolved.config.easing), 2);
        assert_eq!(
            better_animation_config(&settings, Surface::Servers, Phase::Enter)
                .expect("config")
                .duration,
            750
        );

        // Choosing another preset drops the old preset's override.
        set_better_animation_choice(&mut settings, Surface::Servers, Phase::Enter, 2);
        assert!(settings.config(Surface::Servers, Phase::Enter).is_none());
        let resolved = better_animations::resolve(&settings, Surface::Servers, Phase::Enter)
            .expect("slip resolves");
        assert_eq!(resolved.animation_key, "slip");
        assert_eq!(
            resolved.config.duration,
            better_animations::base_config(Surface::Servers, Phase::Enter, "slip").duration
        );

        // None clears the phase animation.
        set_better_animation_choice(&mut settings, Surface::Servers, Phase::Enter, 0);
        assert_eq!(settings.module(Surface::Servers).enter, None);
        assert!(better_animations::resolve(&settings, Surface::Servers, Phase::Enter).is_none());

        // Duration overrides clamp to upstream's 100..=5000 ms range.
        set_better_animation_duration(&mut settings, Surface::Servers, Phase::Exit, 10);
        assert_eq!(
            settings
                .config(Surface::Servers, Phase::Exit)
                .expect("exit override")
                .duration,
            100
        );
        set_better_animation_duration(&mut settings, Surface::Servers, Phase::Exit, 9999);
        assert_eq!(
            settings
                .config(Surface::Servers, Phase::Exit)
                .expect("exit override")
                .duration,
            better_animations::MAX_ANIMATION_DURATION
        );

        // Accordion pacing round-trips and clamps at 2000 ms.
        set_better_accordion_duration(&mut settings, Surface::Messages, 900);
        set_better_accordion_easing(&mut settings, Surface::Messages, 2);
        let accordion =
            better_animations::accordion(&settings, Surface::Messages).expect("messages accordion");
        assert_eq!(accordion.duration, 900);
        assert_eq!(
            accordion.easing,
            Easing::Bezier {
                mode: BezierMode::Out,
                style: EasingStyle::Quart
            }
        );
        assert_eq!(better_accordion_easing_choice(&accordion.easing), 2);
        set_better_accordion_duration(&mut settings, Surface::Messages, 9999);
        assert_eq!(
            better_animations::accordion(&settings, Surface::Messages)
                .expect("messages accordion")
                .duration,
            better_animations::MAX_ACCORDION_DURATION
        );

        // The whole settings document survives the layout.json round-trip.
        let json = serde_json::to_string(&settings).expect("serialize settings");
        let restored: Settings = serde_json::from_str(&json).expect("deserialize settings");
        assert_eq!(restored, settings);
        let restored_resolved =
            better_animations::resolve(&restored, Surface::Servers, Phase::Exit).expect("resolves");
        assert_eq!(
            restored_resolved.config.duration,
            better_animations::MAX_ANIMATION_DURATION
        );
        assert_eq!(
            better_animations::accordion(&restored, Surface::Messages)
                .expect("accordion")
                .duration,
            better_animations::MAX_ACCORDION_DURATION
        );
    }

    #[test]
    fn better_animations_ui_choices_and_surface_notes_are_honest() {
        let labels = better_animation_choices();
        assert_eq!(labels.len(), 16);
        assert_eq!(labels[0], "None");
        for (label, animation) in labels
            .iter()
            .skip(1)
            .zip(better_animations::PREINSTALLED.iter())
        {
            assert_eq!(*label, animation.name);
        }
        let custom = AnimationRef {
            pack_slug: "custom".to_owned(),
            animation_key: "fade".to_owned(),
        };
        assert_eq!(better_animation_choice(Some(&custom)), usize::MAX);
        for choice in 0..BETTER_ANIMATION_EASINGS.len() {
            assert_eq!(
                better_animation_easing_choice(&better_animation_easing(choice)),
                choice
            );
            assert_eq!(
                better_accordion_easing_choice(&better_accordion_easing(choice)),
                choice
            );
        }
        assert!(BETTER_ANIMATION_DURATIONS.contains(&better_animations::MAX_ANIMATION_DURATION));
        assert_eq!(
            better_animations_surface_note(Surface::Layers),
            BETTER_ANIMATIONS_SURFACE
        );
        assert_eq!(
            better_animations_surface_note(Surface::Servers),
            BETTER_ANIMATIONS_SURFACE
        );
        for surface in Surface::ALL {
            assert!(
                !better_animations_surface_note(surface).is_empty(),
                "{surface:?}"
            );
        }
        assert!(better_animations_surface_note(Surface::Tooltips).contains("tooltip"));
        assert!(better_animations_surface_note(Surface::Switch).contains("cooldown"));
    }
}
