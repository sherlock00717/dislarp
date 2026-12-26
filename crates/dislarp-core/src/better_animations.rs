//! BetterAnimations: a clean re-implementation of the configuration model
//! and defaults of BetterAnimations by arg0NNY / okdevme (MIT).
//!
//! Upstream is a v2 animation framework driven by declarative animation
//! packs. Dislarp has no DOM to inject into, so this module reproduces the
//! data model faithfully - the 14 surfaces, module aliases, the 15
//! preinstalled animations with their default durations and overrides,
//! per-animation duration/easing/direction/position/variant/overflow
//! settings, general settings, and easing curves - plus a runtime resolver
//! that Dislarp's own iced transitions can consult when the plugin is on.
//! With the plugin off every resolver returns the caller's native fallback,
//! leaving Dislarp's existing AnimationSpeed behaviour untouched.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// The plugin id in the registry and `plugins.json`.
pub const PLUGIN_ID: &str = "better-animations";
/// Upstream's cap on any one animation's duration.
pub const MAX_ANIMATION_DURATION: u16 = 5000;
/// Upstream's minimum per-animation duration in the duration slider.
pub const MIN_ANIMATION_DURATION: u16 = 100;
/// Upstream's cap on an accordion reveal's duration.
pub const MAX_ACCORDION_DURATION: u16 = 2000;
/// The general default duration.
pub const DEFAULT_DURATION: u16 = 200;
/// The default switch cooldown.
pub const DEFAULT_SWITCH_COOLDOWN_MS: u16 = 1000;
/// The smallest and largest switch cooldown offered.
pub const MIN_SWITCH_COOLDOWN_MS: u16 = 100;
pub const MAX_SWITCH_COOLDOWN_MS: u16 = 2000;
/// The pack slug the preinstalled animations belong to.
pub const PREINSTALLED_SLUG: &str = "preinstalled";

/// The 14 animated surfaces (upstream's modules).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Surface {
    Servers,
    Channels,
    Messages,
    Tooltips,
    Popouts,
    ContextMenu,
    ChannelList,
    Layers,
    Settings,
    Modals,
    #[serde(rename = "modalsBackdrop", alias = "backdrop")]
    Backdrop,
    MembersSidebar,
    ThreadSidebar,
    #[serde(rename = "threadSidebarSwitch", alias = "switch")]
    Switch,
}

impl Surface {
    /// All 14 surfaces in upstream's module order.
    pub const ALL: [Surface; 14] = [
        Surface::Servers,
        Surface::Channels,
        Surface::Messages,
        Surface::Tooltips,
        Surface::Popouts,
        Surface::ContextMenu,
        Surface::ChannelList,
        Surface::Layers,
        Surface::Settings,
        Surface::Modals,
        Surface::Backdrop,
        Surface::MembersSidebar,
        Surface::ThreadSidebar,
        Surface::Switch,
    ];

    /// The module key used in packs and settings.
    pub fn key(self) -> &'static str {
        match self {
            Surface::Servers => "servers",
            Surface::Channels => "channels",
            Surface::Messages => "messages",
            Surface::Tooltips => "tooltips",
            Surface::Popouts => "popouts",
            Surface::ContextMenu => "contextMenu",
            Surface::ChannelList => "channelList",
            Surface::Layers => "layers",
            Surface::Settings => "settings",
            Surface::Modals => "modals",
            Surface::Backdrop => "modalsBackdrop",
            Surface::MembersSidebar => "membersSidebar",
            Surface::ThreadSidebar => "threadSidebar",
            Surface::Switch => "threadSidebarSwitch",
        }
    }

    /// The surface's upstream module key. Older Dislarp configs used
    /// `"switch"` for [`Surface::Switch`]; [`Surface::from_key`] still
    /// accepts that spelling.
    pub fn legacy_key(self) -> &'static str {
        match self {
            Surface::Switch => "switch",
            other => other.key(),
        }
    }

    /// Upstream's `meta.type`: Servers, Channels, Settings, Layers and the
    /// Thread Sidebar Switch are switch-type modules; the rest are reveals.
    pub fn is_switch(self) -> bool {
        matches!(
            self,
            Surface::Servers
                | Surface::Channels
                | Surface::Settings
                | Surface::Layers
                | Surface::Switch
        )
    }

    /// The parent module for nested surfaces (Backdrop under Modals, Switch
    /// under Thread Sidebar).
    pub fn parent(self) -> Option<Surface> {
        match self {
            Surface::Backdrop => Some(Surface::Modals),
            Surface::Switch => Some(Surface::ThreadSidebar),
            _ => None,
        }
    }

    /// A human label for settings.
    pub fn label(self) -> &'static str {
        match self {
            Surface::Servers => "Servers",
            Surface::Channels => "Channels",
            Surface::Messages => "Messages",
            Surface::Tooltips => "Tooltips",
            Surface::Popouts => "Popouts",
            Surface::ContextMenu => "Context Menu",
            Surface::ChannelList => "Channel List",
            Surface::Layers => "Layers",
            Surface::Settings => "Settings",
            Surface::Modals => "Modals",
            Surface::Backdrop => "Backdrop",
            Surface::MembersSidebar => "Members Sidebar",
            Surface::ThreadSidebar => "Thread Sidebar",
            Surface::Switch => "Switch",
        }
    }

    /// The surfaces an alias names: `switch`, `reveal` or `sidebars`.
    pub fn alias(name: &str) -> &'static [Surface] {
        match name {
            "switch" => &[
                Surface::Servers,
                Surface::Channels,
                Surface::Settings,
                Surface::Layers,
                Surface::Switch,
            ],
            "reveal" => &[
                Surface::Popouts,
                Surface::Tooltips,
                Surface::ContextMenu,
                Surface::Messages,
                Surface::ChannelList,
                Surface::Modals,
            ],
            "sidebars" => &[Surface::MembersSidebar, Surface::ThreadSidebar],
            _ => &[],
        }
    }

    /// Whether the surface belongs to `alias` (also accepting its own key).
    pub fn in_alias(self, alias: &str) -> bool {
        Surface::from_key(alias) == Some(self) || Self::alias(alias).contains(&self)
    }

    pub fn from_key(key: &str) -> Option<Surface> {
        if key == "switch" {
            return Some(Surface::Switch);
        }
        if key == "backdrop" {
            return Some(Surface::Backdrop);
        }
        Surface::ALL
            .iter()
            .copied()
            .find(|surface| surface.key() == key || surface.label() == key)
    }
}

/// Whether an animation is entering or exiting.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    Enter,
    Exit,
}

impl Phase {
    pub fn key(self) -> &'static str {
        match self {
            Phase::Enter => "enter",
            Phase::Exit => "exit",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Axis {
    X,
    Y,
    Z,
}

impl Axis {
    /// The two opposite directions that lie on this axis, in upstream's
    /// positive-then-negative order: `[upwards, downwards]`, etc.
    pub fn directions(self) -> [Direction; 2] {
        match self {
            Axis::X => [Direction::Rightwards, Direction::Leftwards],
            Axis::Y => [Direction::Downwards, Direction::Upwards],
            Axis::Z => [Direction::Backwards, Direction::Forwards],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    Auto,
    Alternate,
    Anchor,
    Upwards,
    Downwards,
    Leftwards,
    Rightwards,
    Forwards,
    Backwards,
}

impl Direction {
    /// Whether this is one of upstream's six concrete directions.
    pub fn is_concrete(self) -> bool {
        !matches!(
            self,
            Direction::Auto | Direction::Alternate | Direction::Anchor
        )
    }

    /// The opposite concrete direction (`None` for auto modes).
    pub fn opposite(self) -> Option<Direction> {
        Some(match self {
            Direction::Upwards => Direction::Downwards,
            Direction::Downwards => Direction::Upwards,
            Direction::Leftwards => Direction::Rightwards,
            Direction::Rightwards => Direction::Leftwards,
            Direction::Forwards => Direction::Backwards,
            Direction::Backwards => Direction::Forwards,
            Direction::Auto | Direction::Alternate | Direction::Anchor => return None,
        })
    }

    /// The axis a concrete direction moves along.
    pub fn axis(self) -> Option<Axis> {
        Some(match self {
            Direction::Upwards | Direction::Downwards => Axis::Y,
            Direction::Leftwards | Direction::Rightwards => Axis::X,
            Direction::Forwards | Direction::Backwards => Axis::Z,
            Direction::Auto | Direction::Alternate | Direction::Anchor => return None,
        })
    }

    /// Upstream's `getAnchorDirection(position, isTowards)`: anchor the
    /// direction on a position, reversing it when `towards` is set.
    pub fn from_position(position: Position, towards: bool) -> Option<Direction> {
        let direction = position.to_direction()?;
        if towards {
            direction.opposite()
        } else {
            Some(direction)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Position {
    Auto,
    Center,
    Edges,
    #[serde(rename = "top left")]
    TopLeft,
    Left,
    #[serde(rename = "bottom left")]
    BottomLeft,
    Top,
    Bottom,
    #[serde(rename = "top right")]
    TopRight,
    Right,
    #[serde(rename = "bottom right")]
    BottomRight,
}

impl Position {
    /// Upstream's `toDirection(position)`.
    pub fn to_direction(self) -> Option<Direction> {
        Some(match self {
            Position::Top | Position::TopLeft | Position::TopRight => Direction::Upwards,
            Position::Bottom | Position::BottomLeft | Position::BottomRight => Direction::Downwards,
            Position::Left => Direction::Leftwards,
            Position::Right => Direction::Rightwards,
            Position::Center => Direction::Backwards,
            Position::Auto | Position::Edges => return None,
        })
    }

    /// The anchor's normalized `(x, y)` position inside the container, as
    /// upstream's `toPercent` uses for CSS `transform-origin`/clip paths.
    pub fn fractions(self) -> Option<(f32, f32)> {
        Some(match self {
            Position::TopLeft => (0.0, 0.0),
            Position::Top => (0.5, 0.0),
            Position::TopRight => (1.0, 0.0),
            Position::Left => (0.0, 0.5),
            Position::Center => (0.5, 0.5),
            Position::Right => (1.0, 0.5),
            Position::BottomLeft => (0.0, 1.0),
            Position::Bottom => (0.5, 1.0),
            Position::BottomRight => (1.0, 1.0),
            Position::Auto | Position::Edges => return None,
        })
    }

    /// The corner-aware merge upstream's `getPosition(position, align)` uses
    /// when an edge anchors a reveal anchor.
    pub fn align(self, align: Position) -> Position {
        match (self, align) {
            (Position::Center, _) => Position::Center,
            (position, Position::Center) => position,
            (Position::Top, Position::Right) | (Position::Right, Position::Top) => {
                Position::TopRight
            }
            (Position::Top, Position::Left) | (Position::Left, Position::Top) => Position::TopLeft,
            (Position::Bottom, Position::Right) | (Position::Right, Position::Bottom) => {
                Position::BottomRight
            }
            (Position::Bottom, Position::Left) | (Position::Left, Position::Bottom) => {
                Position::BottomLeft
            }
            (position, _) => position,
        }
    }
}

/// An easing preset's curve style.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EasingStyle {
    Sine,
    Quad,
    Cubic,
    Quart,
    Quint,
    Circ,
    Expo,
    Bounce,
}

/// A bezier easing's direction, as upstream's `bezier: in | out | inOut`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BezierMode {
    In,
    Out,
    InOut,
}

/// Upstream's easing types and their parameters.
///
/// Upstream's `ease` type carries a bezier mode (default `inOut`) and a
/// style (default `sine`); the `Ease` variant is that default curve and
/// `Bezier` is an `ease` with an explicit mode/style. `Back` and `Elastic`
/// are their upstream `out` variants (the defaults used by the preinstalled
/// pack), so existing callers can keep constructing them without a bezier.
#[derive(Clone, Debug, PartialEq)]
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

fn default_overshoot() -> f32 {
    1.7
}
fn default_amplitude() -> f32 {
    1.0
}
fn default_period() -> f32 {
    0.5
}
fn default_steps() -> u32 {
    10
}
fn default_bezier_mode() -> BezierMode {
    BezierMode::Out
}
fn default_sine_style() -> EasingStyle {
    EasingStyle::Sine
}
fn default_ease_bezier_mode() -> BezierMode {
    BezierMode::InOut
}
fn default_ease_style() -> EasingStyle {
    EasingStyle::Quad
}

impl Easing {
    /// Upstream's `ease` with an explicit bezier mode/style, as pack files
    /// spell `{ "type": "ease", "bezier": ..., "style": ... }`.
    pub fn ease(style: EasingStyle) -> Self {
        Easing::Bezier {
            mode: BezierMode::InOut,
            style,
        }
    }

    /// An explicit bezier (`ease` type in upstream schemas).
    pub fn bezier(mode: BezierMode, style: EasingStyle) -> Self {
        Easing::Bezier { mode, style }
    }
}

impl Default for Easing {
    fn default() -> Self {
        Easing::Ease
    }
}

impl Serialize for Easing {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        use serde::ser::SerializeMap;
        match self {
            Easing::Linear => {
                let mut map = serializer.serialize_map(Some(1))?;
                map.serialize_entry("type", "linear")?;
                map.end()
            }
            Easing::Ease => {
                let mut map = serializer.serialize_map(Some(1))?;
                map.serialize_entry("type", "ease")?;
                map.end()
            }
            Easing::Back { overshoot } => {
                let mut map = serializer.serialize_map(Some(2))?;
                map.serialize_entry("type", "back")?;
                map.serialize_entry("overshoot", &overshoot.clamp(1.0, 10.0))?;
                map.end()
            }
            Easing::Elastic { amplitude, period } => {
                let mut map = serializer.serialize_map(Some(3))?;
                map.serialize_entry("type", "elastic")?;
                map.serialize_entry("amplitude", &amplitude.clamp(1.0, 10.0))?;
                map.serialize_entry("period", &period.clamp(0.1, 2.0))?;
                map.end()
            }
            Easing::Steps { amount } => {
                let mut map = serializer.serialize_map(Some(2))?;
                map.serialize_entry("type", "steps")?;
                map.serialize_entry("amount", &(*amount).clamp(1_u32, 100_u32))?;
                map.end()
            }
            Easing::Bezier { mode, style } => {
                let mut map = serializer.serialize_map(Some(3))?;
                map.serialize_entry("type", "ease")?;
                map.serialize_entry("bezier", mode)?;
                map.serialize_entry("style", style)?;
                map.end()
            }
        }
    }
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum EasingRepr {
    Linear,
    Ease {
        #[serde(default = "default_ease_bezier_mode")]
        bezier: BezierMode,
        #[serde(default = "default_sine_style")]
        style: EasingStyle,
    },
    Back {
        #[serde(rename = "bezier", default = "default_bezier_mode")]
        _bezier: BezierMode,
        #[serde(default = "default_overshoot")]
        overshoot: f32,
    },
    Elastic {
        #[serde(rename = "bezier", default = "default_bezier_mode")]
        _bezier: BezierMode,
        #[serde(default = "default_amplitude")]
        amplitude: f32,
        #[serde(default = "default_period")]
        period: f32,
    },
    Steps {
        #[serde(default = "default_steps")]
        amount: u32,
    },
    /// Older Dislarp files used an explicit `type: "bezier"` spelling.
    Bezier {
        #[serde(default = "default_bezier_mode")]
        mode: BezierMode,
        #[serde(default = "default_ease_style")]
        style: EasingStyle,
    },
}

impl<'de> Deserialize<'de> for Easing {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        Ok(match EasingRepr::deserialize(deserializer)? {
            EasingRepr::Linear => Easing::Linear,
            EasingRepr::Ease { bezier, style } => {
                if bezier == BezierMode::InOut && style == EasingStyle::Sine {
                    Easing::Ease
                } else {
                    Easing::Bezier {
                        mode: bezier,
                        style,
                    }
                }
            }
            EasingRepr::Back { overshoot, .. } => Easing::Back { overshoot },
            EasingRepr::Elastic {
                amplitude, period, ..
            } => Easing::Elastic { amplitude, period },
            EasingRepr::Steps { amount } => Easing::Steps { amount },
            EasingRepr::Bezier { mode, style } => Easing::Bezier { mode, style },
        })
    }
}

impl Easing {
    /// Clamps parameters to upstream's slider ranges.
    pub fn clamped(self) -> Self {
        match self {
            Easing::Back { overshoot } => Easing::Back {
                overshoot: overshoot.clamp(1.0, 10.0),
            },
            Easing::Elastic { amplitude, period } => Easing::Elastic {
                amplitude: amplitude.clamp(1.0, 10.0),
                period: period.clamp(0.1, 2.0),
            },
            Easing::Steps { amount } => Easing::Steps {
                amount: amount.clamp(1, 100),
            },
            other => other,
        }
    }

    /// The eased progress for `t` in 0..=1. Always returns 1 at `t = 1` and
    /// 0 at `t = 0` for the non-spring curves; Back and Elastic overshoot in
    /// between as upstream's anime.js styles do.
    pub fn sample(&self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Easing::Linear => t,
            Easing::Ease => bezier_sample(BezierMode::InOut, EasingStyle::Sine, t),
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
                let amount = (*amount).clamp(1, 100) as f32;
                if t >= 1.0 {
                    1.0
                } else {
                    (t * amount).floor() / amount
                }
            }
            Easing::Bezier { mode, style } => bezier_sample(*mode, *style, t),
        }
    }
}

fn bezier_sample(mode: BezierMode, style: EasingStyle, t: f32) -> f32 {
    match mode {
        BezierMode::In => ease_style(style, t),
        BezierMode::Out => 1.0 - ease_style(style, 1.0 - t),
        BezierMode::InOut => {
            if t < 0.5 {
                ease_style(style, t * 2.0) / 2.0
            } else {
                1.0 - ease_style(style, (1.0 - t) * 2.0) / 2.0
            }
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
                n1 * x * x + 0.984375
            }
        }
    }
}

/// One of upstream's 15 preinstalled animation presets.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AnimationStyle {
    Fade,
    Slip,
    Slide,
    Scale,
    Point,
    Blur,
    Flip,
    OutOfBounds,
    Circle,
    CircleScale,
    Drawer,
    Wave,
    BackdropSolid,
    BackdropBlur,
    BackdropGrayscale,
    /// A key that is not in the preinstalled pack (custom/imported packs are
    /// not loaded by Dislarp, but the resolver still exposes the key).
    Custom,
}

impl AnimationStyle {
    /// The 15 preinstalled presets in upstream pack order.
    pub const ALL: [AnimationStyle; 15] = [
        AnimationStyle::Fade,
        AnimationStyle::Slip,
        AnimationStyle::Slide,
        AnimationStyle::Scale,
        AnimationStyle::Point,
        AnimationStyle::Blur,
        AnimationStyle::Flip,
        AnimationStyle::OutOfBounds,
        AnimationStyle::Circle,
        AnimationStyle::CircleScale,
        AnimationStyle::Drawer,
        AnimationStyle::Wave,
        AnimationStyle::BackdropSolid,
        AnimationStyle::BackdropBlur,
        AnimationStyle::BackdropGrayscale,
    ];

    pub fn from_key(key: &str) -> Option<AnimationStyle> {
        Some(match key {
            "fade" => AnimationStyle::Fade,
            "slip" => AnimationStyle::Slip,
            "slide" => AnimationStyle::Slide,
            "scale" => AnimationStyle::Scale,
            "point" => AnimationStyle::Point,
            "blur" => AnimationStyle::Blur,
            "flip" => AnimationStyle::Flip,
            "outOfBounds" => AnimationStyle::OutOfBounds,
            "circle" => AnimationStyle::Circle,
            "circleScale" => AnimationStyle::CircleScale,
            "drawer" => AnimationStyle::Drawer,
            "wave" => AnimationStyle::Wave,
            "backdropSolid" => AnimationStyle::BackdropSolid,
            "backdropBlur" => AnimationStyle::BackdropBlur,
            "backdropGrayscale" => AnimationStyle::BackdropGrayscale,
            _ => return None,
        })
    }

    pub fn key(self) -> &'static str {
        match self {
            AnimationStyle::Fade => "fade",
            AnimationStyle::Slip => "slip",
            AnimationStyle::Slide => "slide",
            AnimationStyle::Scale => "scale",
            AnimationStyle::Point => "point",
            AnimationStyle::Blur => "blur",
            AnimationStyle::Flip => "flip",
            AnimationStyle::OutOfBounds => "outOfBounds",
            AnimationStyle::Circle => "circle",
            AnimationStyle::CircleScale => "circleScale",
            AnimationStyle::Drawer => "drawer",
            AnimationStyle::Wave => "wave",
            AnimationStyle::BackdropSolid => "backdropSolid",
            AnimationStyle::BackdropBlur => "backdropBlur",
            AnimationStyle::BackdropGrayscale => "backdropGrayscale",
            AnimationStyle::Custom => "",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            AnimationStyle::Custom => "Custom",
            other => animation_info(other.key()).map_or("Custom", |info| info.name),
        }
    }

    /// The preinstalled duration before module/phase overrides.
    pub fn default_duration(self) -> u16 {
        animation_info(self.key()).map_or(DEFAULT_DURATION, |info| info.duration)
    }

    /// Backdrop presets animate the modal scrim, not a content element.
    pub fn is_backdrop(self) -> bool {
        matches!(
            self,
            AnimationStyle::BackdropSolid
                | AnimationStyle::BackdropBlur
                | AnimationStyle::BackdropGrayscale
        )
    }

    /// Circle Scale only supports the Switch module.
    pub fn is_switch_only(self) -> bool {
        matches!(self, AnimationStyle::CircleScale)
    }

    pub fn default_variant(self) -> &'static str {
        match self {
            AnimationStyle::Flip => "horizontal",
            AnimationStyle::BackdropSolid
            | AnimationStyle::BackdropBlur
            | AnimationStyle::BackdropGrayscale => "dark",
            _ => "",
        }
    }

    /// The `settings.variant` options upstream exposes for this animation.
    pub fn variants(self) -> &'static [(&'static str, &'static str)] {
        match self {
            AnimationStyle::Flip => &[("horizontal", "Horizontal"), ("vertical", "Vertical")],
            AnimationStyle::BackdropSolid
            | AnimationStyle::BackdropBlur
            | AnimationStyle::BackdropGrayscale => &[("dark", "Dark"), ("light", "Light")],
            _ => &[],
        }
    }

    /// Upstream's animation-meta `accordion` flag after its `accordion`
    /// preset overrides: true by default, but disabled for Messages entry and
    /// the sidebars on the presets that opt into the preset (`fade`, `slide`,
    /// `blur`, `flip`); Messages exit is re-enabled.
    pub fn accordion_allowed(self, surface: Surface, phase: Phase) -> bool {
        let opts_in = matches!(
            self,
            AnimationStyle::Fade
                | AnimationStyle::Slide
                | AnimationStyle::Blur
                | AnimationStyle::Flip
        );
        if !opts_in {
            return true;
        }
        if surface == Surface::Messages && phase == Phase::Exit {
            return true;
        }
        !matches!(
            surface,
            Surface::Messages | Surface::MembersSidebar | Surface::ThreadSidebar
        )
    }

    /// Builds the render-ready preset for one resolved config.
    pub fn spec(self, surface: Surface, phase: Phase, config: &AnimationConfig) -> PresetSpec {
        let enter = phase == Phase::Enter;
        let mut spec = PresetSpec {
            style: self,
            phase,
            duration: config.duration,
            easing: config.easing.clone(),
            direction: config.direction,
            position: config.position,
            variant: config.variant.clone(),
            opacity: None,
            translate: None,
            scale: None,
            rotation: None,
            blur_px: None,
            clip: None,
            drawer: None,
            backdrop: None,
            wave: None,
            perspective: None,
            z_index: None,
            overflow: config.overflow,
            accordion: false,
        };
        match self {
            AnimationStyle::Fade => {
                spec.opacity = Some(if enter { (0.0, 1.0) } else { (1.0, 0.0) });
            }
            AnimationStyle::Slip => {
                spec.opacity = Some(if enter { (0.0, 1.0) } else { (1.0, 0.0) });
                spec.translate = Some(directional_translate(config.direction, phase, 5.0, false));
            }
            AnimationStyle::Slide => {
                spec.translate = Some(directional_translate(config.direction, phase, 100.0, true));
            }
            AnimationStyle::Scale => {
                spec.opacity = Some(if enter { (0.0, 1.0) } else { (1.0, 0.0) });
                spec.scale = Some(scale_keyframes(config.direction, phase));
            }
            AnimationStyle::Point => {
                spec.scale = Some(if enter { (0.0, 1.0) } else { (1.0, 0.0) });
                spec.translate = Some(Translation::Point {
                    from_point: enter,
                    to_point: !enter,
                });
            }
            AnimationStyle::Blur => {
                spec.opacity = Some(if enter { (0.0, 1.0) } else { (1.0, 0.0) });
                spec.blur_px = Some(if enter { (12.0, 0.0) } else { (0.0, 12.0) });
            }
            AnimationStyle::Flip => {
                spec.opacity = Some(if enter { (0.0, 1.0) } else { (1.0, 0.0) });
                let vertical = config.variant == "vertical";
                let forwards = config.direction != Direction::Backwards;
                let from = if enter {
                    if forwards { -90.0 } else { 90.0 }
                } else {
                    0.0
                };
                let to = if enter {
                    0.0
                } else if forwards {
                    90.0
                } else {
                    -90.0
                };
                spec.rotation = Some(Rotation {
                    axis: if vertical { Axis::Y } else { Axis::X },
                    from_deg: from,
                    to_deg: to,
                });
                spec.perspective = Some(Perspective {
                    factor: 1.75,
                    min_px: 150.0,
                });
            }
            AnimationStyle::OutOfBounds => {
                let direction = if config.direction.is_concrete() {
                    config.direction
                } else {
                    Direction::Upwards
                };
                let positive = matches!(direction, Direction::Upwards | Direction::Leftwards);
                let (from_sign, to_sign) = match (enter, positive) {
                    (true, true) => (1.0, 0.0),
                    (true, false) => (-1.0, 0.0),
                    (false, true) => (0.0, -1.0),
                    (false, false) => (0.0, 1.0),
                };
                spec.translate = Some(Translation::Edge {
                    axis: direction.axis().unwrap_or(Axis::Y),
                    from_sign,
                    to_sign,
                    overshoot_px: 20.0,
                });
            }
            AnimationStyle::Circle => {
                let switch_module = surface.is_switch();
                match (enter, switch_module) {
                    (true, _) => {
                        spec.clip = Some(ClipShape::Circle {
                            position: config.position,
                            from: ClipSize::Collapsed,
                            to: ClipSize::Expanded,
                        });
                    }
                    (false, false) => {
                        spec.clip = Some(ClipShape::Circle {
                            position: config.position,
                            from: ClipSize::Expanded,
                            to: ClipSize::Collapsed,
                        });
                    }
                    (false, true) => {
                        spec.opacity = Some((1.0, 0.0));
                    }
                }
                spec.z_index = Some(if enter { 2 } else { 1 });
            }
            AnimationStyle::CircleScale => {
                let forwards = config.direction != Direction::Backwards;
                let circle = (enter && forwards) || (!enter && !forwards);
                if circle {
                    spec.clip = Some(ClipShape::Circle {
                        position: config.position,
                        from: if enter {
                            ClipSize::Collapsed
                        } else {
                            ClipSize::Expanded
                        },
                        to: if enter {
                            ClipSize::Expanded
                        } else {
                            ClipSize::Collapsed
                        },
                    });
                    spec.z_index = Some(2);
                } else {
                    spec.opacity = Some(if enter { (0.0, 1.0) } else { (1.0, 0.0) });
                    let (from, to) = match (phase, forwards) {
                        (Phase::Enter, true) => (0.9, 1.0),
                        (Phase::Enter, false) => (1.1, 1.0),
                        (Phase::Exit, true) => (1.0, 1.1),
                        (Phase::Exit, false) => (1.0, 0.9),
                    };
                    spec.scale = Some((from, to));
                    spec.z_index = Some(1);
                }
            }
            AnimationStyle::Drawer => {
                let switch_exit = surface == Surface::Switch && !enter;
                let position = config.position;
                let (x, y) = position.fractions().unwrap_or((0.5, 0.5));
                spec.opacity = Some(if enter { (0.0, 1.0) } else { (1.0, 0.0) });
                spec.clip = Some(ClipShape::Drawer {
                    position,
                    switch_exit,
                });
                spec.drawer = Some(DrawerSpec {
                    position,
                    switch_exit,
                    translate_percent: (x - 0.5) * 100.0,
                    clip_y_percent: y * 100.0,
                    transform_enter: DRAWER_TRANSFORM_ENTER,
                    transform_exit: DRAWER_TRANSFORM_EXIT,
                    clip_enter: DRAWER_CLIP_ENTER,
                    clip_exit: DRAWER_CLIP_EXIT,
                });
            }
            AnimationStyle::Wave => {
                if !enter {
                    spec.wave = Some(&WAVE_EXIT_STEPS);
                }
            }
            AnimationStyle::BackdropSolid => {
                let light = config.variant == "light";
                spec.backdrop = Some(BackdropEffect::Solid {
                    light,
                    from_alpha: if enter { 0.0 } else { 0.7 },
                    to_alpha: if enter { 0.7 } else { 0.0 },
                });
            }
            AnimationStyle::BackdropBlur => {
                spec.backdrop = Some(BackdropEffect::Blur {
                    from_px: if enter { 0.0 } else { 2.0 },
                    to_px: if enter { 2.0 } else { 0.0 },
                });
            }
            AnimationStyle::BackdropGrayscale => {
                spec.backdrop = Some(BackdropEffect::Grayscale {
                    from: if enter { 0.0 } else { 1.0 },
                    to: if enter { 1.0 } else { 0.0 },
                });
            }
            AnimationStyle::Custom => {}
        }
        spec
    }
}

/// A translation keyframe pair. `Pixels`/`Percent` are signed values along
/// `axis`; `Point` is resolved by the caller from the anchor point;
/// `Edge` is the out-of-bounds fling (distance from the element's edge to the
/// window edge plus `overshoot_px`, signed by `from_sign`/`to_sign`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Translation {
    Pixels {
        axis: Axis,
        from: f32,
        to: f32,
    },
    Percent {
        axis: Axis,
        from_percent: f32,
        to_percent: f32,
    },
    Point {
        from_point: bool,
        to_point: bool,
    },
    Edge {
        axis: Axis,
        from_sign: f32,
        to_sign: f32,
        overshoot_px: f32,
    },
}

/// A 3D flip rotation in degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rotation {
    pub axis: Axis,
    pub from_deg: f32,
    pub to_deg: f32,
}

/// Flip's container perspective: `max(side_px * factor, min_px)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Perspective {
    pub factor: f32,
    pub min_px: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipSize {
    Collapsed,
    Expanded,
}

/// The clip-path shape a preset animates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ClipShape {
    Circle {
        position: Position,
        from: ClipSize,
        to: ClipSize,
    },
    Drawer {
        position: Position,
        switch_exit: bool,
    },
}

/// An animatable cubic Bézier easing point pair (CSS `cubic-bezier`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CubicBezier {
    pub x1: f32,
    pub y1: f32,
    pub x2: f32,
    pub y2: f32,
}

impl CubicBezier {
    pub const fn new(x1: f32, y1: f32, x2: f32, y2: f32) -> Self {
        Self { x1, y1, x2, y2 }
    }

    /// Samples y for progress `t` in 0..=1 by solving x(s) = t.
    pub fn sample(&self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        let x = |s: f32| {
            let u = 1.0 - s;
            3.0 * u * u * s * self.x1 + 3.0 * u * s * s * self.x2 + s * s * s
        };
        let y = |s: f32| {
            let u = 1.0 - s;
            3.0 * u * u * s * self.y1 + 3.0 * u * s * s * self.y2 + s * s * s
        };
        let (mut low, mut high) = (0.0_f32, 1.0_f32);
        for _ in 0..24 {
            let mid = (low + high) / 2.0;
            if x(mid) < t {
                low = mid;
            } else {
                high = mid;
            }
        }
        y((low + high) / 2.0)
    }
}

pub const DRAWER_TRANSFORM_ENTER: CubicBezier = CubicBezier::new(0.25, 0.0, 0.0, 1.0);
pub const DRAWER_TRANSFORM_EXIT: CubicBezier = CubicBezier::new(1.0, 0.0, 0.75, 1.0);
pub const DRAWER_CLIP_ENTER: CubicBezier = CubicBezier::new(1.0, 0.0, 0.25, 1.0);
pub const DRAWER_CLIP_EXIT: CubicBezier = CubicBezier::new(0.75, 0.0, 0.0, 1.0);

/// Drawer's position-dependent geometry and upstream's hardcoded curves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrawerSpec {
    pub position: Position,
    pub switch_exit: bool,
    /// Horizontal translate in percent: `(position.x - 0.5) * 100`.
    pub translate_percent: f32,
    /// The Y percentage used in the drawer's clip polygons.
    pub clip_y_percent: f32,
    pub transform_enter: CubicBezier,
    pub transform_exit: CubicBezier,
    pub clip_enter: CubicBezier,
    pub clip_exit: CubicBezier,
}

impl DrawerSpec {
    /// Upstream's collapsed clip polygon (`value` is the position Y percent;
    /// a switch exit uses the special eight-point collapsed shape).
    pub fn collapsed_polygon(&self) -> String {
        let value = self.clip_y_percent;
        if self.switch_exit {
            "polygon(0% 0%, 0% 0%, 100% 0%, 100% 100%, 0% 100%, 0% 100%, 100% 100%, 100% 0%)"
                .to_owned()
        } else {
            format!("polygon(0% {value}%, 100% {value}%, 100% {value}%, 0% {value}%)")
        }
    }

    /// Upstream's expanded clip polygon.
    pub fn expanded_polygon(&self) -> String {
        let value = self.clip_y_percent;
        if self.switch_exit {
            format!(
                "polygon(0% 0%, 0% {value}%, 100% {value}%, 100% {value}%, 0% {value}%, 0% 100%, 100% 100%, 100% 0%)"
            )
        } else {
            "polygon(0% 0%, 100% 0%, 100% 100%, 0% 100%)".to_owned()
        }
    }
}

/// Upstream's `computeCircle` radius: the farthest element corner from the
/// anchor point `(anchor_x, anchor_y)` inside a `width` × `height` rect.
pub fn circle_radius(anchor_x: f32, anchor_y: f32, width: f32, height: f32) -> f32 {
    let dx = anchor_x.abs().max((anchor_x - width).abs());
    let dy = anchor_y.abs().max((anchor_y - height).abs());
    dx.hypot(dy)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BackdropEffect {
    Solid {
        light: bool,
        from_alpha: f32,
        to_alpha: f32,
    },
    Blur {
        from_px: f32,
        to_px: f32,
    },
    Grayscale {
        from: f32,
        to: f32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WaveEase {
    InQuart,
    OutSine,
    InSine,
    OutExpo,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WaveStep {
    /// Expand the wave path over `fraction * duration` (fill-in).
    PathIn,
    /// Widen the wave across the viewport.
    PathSpread,
    /// Hide the original element once the wave covers it.
    HideElement,
    /// Contract the wave from the other side.
    PathContract,
    /// Finish the wave off-screen.
    PathOut,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WaveSegment {
    pub fraction: f32,
    pub easing: WaveEase,
    pub step: WaveStep,
}

/// Upstream's wave exit timeline as fractions of the configured duration.
pub const WAVE_EXIT_STEPS: [WaveSegment; 4] = [
    WaveSegment {
        fraction: 0.3720930233,
        easing: WaveEase::InQuart,
        step: WaveStep::PathIn,
    },
    WaveSegment {
        fraction: 0.0930232558,
        easing: WaveEase::OutSine,
        step: WaveStep::PathSpread,
    },
    WaveSegment {
        fraction: 0.0697674419,
        easing: WaveEase::InSine,
        step: WaveStep::PathContract,
    },
    WaveSegment {
        fraction: 0.4651162791,
        easing: WaveEase::OutExpo,
        step: WaveStep::PathOut,
    },
];

/// The render-ready preset for one surface, phase and resolved config.
#[derive(Clone, Debug, PartialEq)]
pub struct PresetSpec {
    pub style: AnimationStyle,
    pub phase: Phase,
    pub duration: u16,
    pub easing: Easing,
    pub direction: Direction,
    pub position: Position,
    pub variant: String,
    pub opacity: Option<(f32, f32)>,
    pub translate: Option<Translation>,
    pub scale: Option<(f32, f32)>,
    pub rotation: Option<Rotation>,
    pub blur_px: Option<(f32, f32)>,
    pub clip: Option<ClipShape>,
    pub drawer: Option<DrawerSpec>,
    pub backdrop: Option<BackdropEffect>,
    pub wave: Option<&'static [WaveSegment]>,
    pub perspective: Option<Perspective>,
    pub z_index: Option<i32>,
    pub overflow: bool,
    /// Whether the module's accordion should wrap this animation.
    pub accordion: bool,
}

fn scale_keyframes(direction: Direction, phase: Phase) -> (f32, f32) {
    let forwards = direction == Direction::Forwards;
    match (phase, forwards) {
        (Phase::Enter, true) => (1.1, 1.0),
        (Phase::Enter, false) => (0.9, 1.0),
        (Phase::Exit, true) => (1.0, 0.9),
        (Phase::Exit, false) => (1.0, 1.1),
    }
}

fn directional_translate(
    direction: Direction,
    phase: Phase,
    magnitude: f32,
    percent: bool,
) -> Translation {
    let direction = if direction.is_concrete() {
        direction
    } else {
        Direction::Upwards
    };
    let axis = direction.axis().unwrap_or(Axis::Y);
    let positive = matches!(direction, Direction::Upwards | Direction::Leftwards);
    let enter = phase == Phase::Enter;
    let (from, to) = match (enter, positive) {
        (true, true) => (magnitude, 0.0),
        (true, false) => (-magnitude, 0.0),
        (false, true) => (0.0, -magnitude),
        (false, false) => (0.0, magnitude),
    };
    if percent {
        Translation::Percent {
            axis,
            from_percent: from,
            to_percent: to,
        }
    } else {
        Translation::Pixels { axis, from, to }
    }
}

/// One animation's tunables, as upstream's per-animation settings model.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AnimationConfig {
    pub duration: u16,
    pub easing: Easing,
    pub variant: String,
    pub position: Position,
    pub position_preserve: bool,
    pub direction: Direction,
    pub direction_axis: Axis,
    pub direction_reverse: bool,
    pub direction_towards: bool,
    pub overflow: bool,
}

impl Default for AnimationConfig {
    fn default() -> Self {
        Self {
            duration: DEFAULT_DURATION,
            easing: Easing::Ease,
            variant: String::new(),
            position: Position::Auto,
            position_preserve: false,
            direction: Direction::Auto,
            direction_axis: Axis::Y,
            direction_reverse: false,
            direction_towards: false,
            overflow: false,
        }
    }
}

impl AnimationConfig {
    pub fn clamped(mut self) -> Self {
        self.duration = self
            .duration
            .clamp(MIN_ANIMATION_DURATION, MAX_ANIMATION_DURATION);
        self.easing = self.easing.clamped();
        if matches!(self.position, Position::Auto) {
            self.position_preserve = false;
        }
        self
    }

    /// A fresh config whose duration comes from upstream's general default
    /// (Dislarp's compatibility control), clamped like every animation
    /// duration.
    pub fn with_default_duration(default_duration: u16) -> Self {
        Self {
            duration: default_duration.clamp(MIN_ANIMATION_DURATION, MAX_ANIMATION_DURATION),
            ..Self::default()
        }
    }
}

/// A pack animation reference: preinstalled by default.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnimationRef {
    #[serde(default = "default_pack_slug")]
    pub pack_slug: String,
    pub animation_key: String,
}

fn default_pack_slug() -> String {
    PREINSTALLED_SLUG.to_owned()
}

impl AnimationRef {
    pub fn preinstalled(key: &str) -> Self {
        Self {
            pack_slug: PREINSTALLED_SLUG.to_owned(),
            animation_key: key.to_owned(),
        }
    }
}

/// An accordion reveal's own pacing (Messages, Members and Thread sidebars).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Accordion {
    pub duration: u16,
    pub easing: Easing,
}

impl Default for Accordion {
    fn default() -> Self {
        Self {
            duration: 200,
            easing: Easing::Bezier {
                mode: BezierMode::InOut,
                style: EasingStyle::Quad,
            },
        }
    }
}

impl Accordion {
    pub fn clamped(mut self) -> Self {
        self.duration = self
            .duration
            .clamp(MIN_ANIMATION_DURATION, MAX_ACCORDION_DURATION);
        self.easing = self.easing.clamped();
        self
    }
}

/// One module's settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ModuleSettings {
    pub enabled: bool,
    /// `None` for the accordion-only sidebars.
    pub enter: Option<AnimationRef>,
    pub exit: Option<AnimationRef>,
    pub enhance_layout: bool,
    pub accordion: Option<Accordion>,
}

impl Default for ModuleSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            enter: Some(AnimationRef::preinstalled("slip")),
            exit: Some(AnimationRef::preinstalled("slip")),
            enhance_layout: false,
            accordion: None,
        }
    }
}

/// What to do with animation errors.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SuppressErrors {
    #[default]
    #[serde(rename = "none")]
    Nothing,
    Animation,
    All,
}

impl SuppressErrors {
    pub const ALL: [SuppressErrors; 3] = [
        SuppressErrors::Nothing,
        SuppressErrors::Animation,
        SuppressErrors::All,
    ];

    pub fn name(self) -> &'static str {
        match self {
            SuppressErrors::Nothing => "None",
            SuppressErrors::Animation => "Animation",
            SuppressErrors::All => "All",
        }
    }
}

/// The general settings (`config.general` upstream), defaults as shipped.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct General {
    pub quick_preview: bool,
    pub disable_hints: bool,
    pub suppress_errors: SuppressErrors,
    pub prioritize_animation_smoothness: bool,
    pub cache_user_settings_sections: bool,
    pub preload_layers: bool,
    pub switch_cooldown_duration: u16,
    /// The default duration new per-animation configs start from.
    pub default_duration: u16,
}

impl Default for General {
    fn default() -> Self {
        Self {
            quick_preview: true,
            disable_hints: false,
            suppress_errors: SuppressErrors::Nothing,
            prioritize_animation_smoothness: true,
            cache_user_settings_sections: true,
            preload_layers: true,
            switch_cooldown_duration: DEFAULT_SWITCH_COOLDOWN_MS,
            default_duration: DEFAULT_DURATION,
        }
    }
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ModulePatch {
    enabled: Option<bool>,
    #[serde(default, deserialize_with = "deserialize_ref_patch")]
    enter: Option<Option<AnimationRef>>,
    #[serde(default, deserialize_with = "deserialize_ref_patch")]
    exit: Option<Option<AnimationRef>>,
    enhance_layout: Option<bool>,
    #[serde(default, deserialize_with = "deserialize_accordion_patch")]
    accordion: Option<Accordion>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RefFields {
    pack_slug: Option<String>,
    animation_key: Option<String>,
}

fn deserialize_ref_patch<'de, D>(deserializer: D) -> Result<Option<Option<AnimationRef>>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let fields = Option::<RefFields>::deserialize(deserializer)?;
    Ok(Some(match fields {
        None => None,
        Some(fields) => fields.animation_key.map(|animation_key| AnimationRef {
            pack_slug: fields.pack_slug.unwrap_or_else(default_pack_slug),
            animation_key,
        }),
    }))
}

fn deserialize_accordion_patch<'de, D>(deserializer: D) -> Result<Option<Accordion>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = Option::<serde_json::Value>::deserialize(deserializer)?;
    Ok(value.and_then(|value| serde_json::from_value(value).ok()))
}

fn deserialize_modules<'de, D>(
    deserializer: D,
) -> Result<BTreeMap<Surface, ModuleSettings>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let raw = BTreeMap::<Surface, ModulePatch>::deserialize(deserializer)?;
    let mut modules = default_modules();
    for (surface, patch) in raw {
        let module = modules
            .entry(surface)
            .or_insert_with(|| default_module(surface));
        if let Some(enabled) = patch.enabled {
            module.enabled = enabled;
        }
        if let Some(enter) = patch.enter {
            module.enter = enter;
        }
        if let Some(exit) = patch.exit {
            module.exit = exit;
        }
        if let Some(enhance_layout) = patch.enhance_layout {
            module.enhance_layout = enhance_layout;
        }
        if let Some(accordion) = patch.accordion {
            module.accordion = Some(accordion);
        }
    }
    Ok(modules)
}

/// The whole BetterAnimations settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub general: General,
    /// Per-module settings, keyed by surface.
    #[serde(default = "default_modules", deserialize_with = "deserialize_modules")]
    pub modules: BTreeMap<Surface, ModuleSettings>,
    /// Per-animation overrides, keyed `"{surface}:{enter|exit}"`.
    pub configs: BTreeMap<String, AnimationConfig>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            general: General::default(),
            modules: default_modules(),
            configs: BTreeMap::new(),
        }
    }
}

impl Settings {
    /// The module settings for `surface`, or its defaults if absent.
    pub fn module(&self, surface: Surface) -> ModuleSettings {
        self.modules
            .get(&surface)
            .cloned()
            .unwrap_or_else(|| default_module(surface))
    }

    /// The key for one surface's phase in `configs`.
    pub fn config_key(surface: Surface, phase: Phase) -> String {
        format!("{}:{}", surface.key(), phase.key())
    }

    /// The general default duration, clamped to the animation duration range.
    pub fn default_duration(&self) -> u16 {
        self.general
            .default_duration
            .clamp(MIN_ANIMATION_DURATION, MAX_ANIMATION_DURATION)
    }

    /// Sets one surface's phase config override.
    pub fn set_config(&mut self, surface: Surface, phase: Phase, config: AnimationConfig) {
        self.configs
            .insert(Self::config_key(surface, phase), config.clamped());
    }

    /// One surface's phase config override, accepting the older
    /// `"{legacy_key}:{phase}"` key for [`Surface::Switch`].
    pub fn config(&self, surface: Surface, phase: Phase) -> Option<AnimationConfig> {
        self.configs
            .get(&Self::config_key(surface, phase))
            .or_else(|| {
                let legacy = format!("{}:{}", surface.legacy_key(), phase.key());
                self.configs.get(&legacy)
            })
            .cloned()
    }

    /// A fresh per-animation config for a surface and phase: the animation's
    /// pack default and surface/phase overrides first, and the general
    /// default duration when the referenced animation has no pack default.
    pub fn new_animation_config(&self, surface: Surface, phase: Phase) -> AnimationConfig {
        let module = self.module(surface);
        let reference = match phase {
            Phase::Enter => module.enter.as_ref(),
            Phase::Exit => module.exit.as_ref(),
        };
        match reference.filter(|reference| reference.pack_slug == PREINSTALLED_SLUG) {
            Some(reference) => base_config_with_default(
                surface,
                phase,
                &reference.animation_key,
                self.default_duration(),
            ),
            None => AnimationConfig::with_default_duration(self.default_duration()),
        }
    }
}

/// One preinstalled animation: key, display name and default duration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AnimationInfo {
    pub key: &'static str,
    pub name: &'static str,
    pub duration: u16,
}

/// The 15 animations in upstream's preinstalled pack.
pub const PREINSTALLED: [AnimationInfo; 15] = [
    AnimationInfo {
        key: "fade",
        name: "Fade",
        duration: 200,
    },
    AnimationInfo {
        key: "slip",
        name: "Slip",
        duration: 200,
    },
    AnimationInfo {
        key: "slide",
        name: "Slide",
        duration: 600,
    },
    AnimationInfo {
        key: "scale",
        name: "Scale",
        duration: 200,
    },
    AnimationInfo {
        key: "point",
        name: "Point",
        duration: 400,
    },
    AnimationInfo {
        key: "blur",
        name: "Blur",
        duration: 200,
    },
    AnimationInfo {
        key: "flip",
        name: "Flip",
        duration: 400,
    },
    AnimationInfo {
        key: "outOfBounds",
        name: "Out-of-bounds",
        duration: 400,
    },
    AnimationInfo {
        key: "circle",
        name: "Circle",
        duration: 200,
    },
    AnimationInfo {
        key: "circleScale",
        name: "Circle Scale",
        duration: 400,
    },
    AnimationInfo {
        key: "drawer",
        name: "Drawer",
        duration: 300,
    },
    AnimationInfo {
        key: "wave",
        name: "Wave",
        duration: 1000,
    },
    AnimationInfo {
        key: "backdropSolid",
        name: "Solid",
        duration: 200,
    },
    AnimationInfo {
        key: "backdropBlur",
        name: "Blur (backdrop)",
        duration: 200,
    },
    AnimationInfo {
        key: "backdropGrayscale",
        name: "Grayscale (backdrop)",
        duration: 200,
    },
];

/// Looks up one of the preinstalled animations by its key.
pub fn animation_info(key: &str) -> Option<&'static AnimationInfo> {
    PREINSTALLED.iter().find(|animation| animation.key == key)
}

/// The default module assignments, as upstream's `config.modules`.
pub fn default_module(surface: Surface) -> ModuleSettings {
    let pack = |key: &str| Some(AnimationRef::preinstalled(key));
    let mut module = ModuleSettings {
        enabled: true,
        enter: pack("slip"),
        exit: pack("slip"),
        enhance_layout: false,
        accordion: None,
    };
    match surface {
        Surface::Servers => {
            module.enter = pack("slide");
            module.exit = pack("slide");
            module.enhance_layout = true;
        }
        Surface::Channels
        | Surface::Messages
        | Surface::ChannelList
        | Surface::Tooltips
        | Surface::Popouts
        | Surface::Settings
        | Surface::Modals => {
            module.enter = pack("slip");
            module.exit = pack("slip");
        }
        Surface::Layers | Surface::ContextMenu => {
            module.enter = pack("scale");
            module.exit = pack("scale");
        }
        Surface::Backdrop => {
            module.enter = pack("backdropSolid");
            module.exit = pack("backdropSolid");
        }
        Surface::Switch => {
            module.enter = pack("fade");
            module.exit = pack("fade");
        }
        Surface::MembersSidebar | Surface::ThreadSidebar => {
            module.enter = None;
            module.exit = None;
            module.accordion = Some(Accordion {
                duration: 400,
                easing: Easing::Bezier {
                    mode: BezierMode::InOut,
                    style: EasingStyle::Quint,
                },
            });
        }
    }
    if matches!(surface, Surface::Messages | Surface::ChannelList) {
        module.accordion = Some(Accordion {
            duration: 200,
            easing: Easing::Bezier {
                mode: BezierMode::InOut,
                style: EasingStyle::Quad,
            },
        });
    }
    module
}

/// Every module's default settings.
pub fn default_modules() -> BTreeMap<Surface, ModuleSettings> {
    Surface::ALL
        .iter()
        .map(|&surface| (surface, default_module(surface)))
        .collect()
}

fn ease(style: EasingStyle) -> Easing {
    Easing::Bezier {
        mode: BezierMode::InOut,
        style,
    }
}

fn back() -> Easing {
    Easing::Back {
        overshoot: default_overshoot(),
    }
}

fn bezier(mode: BezierMode, style: EasingStyle) -> Easing {
    Easing::Bezier { mode, style }
}

/// The base config for one preinstalled animation on a surface and phase,
/// including upstream's `defaults` and matching `override` rules.
///
/// `fallback_duration` is used only when the animation has no pack default
/// (a custom/unknown key); preinstalled animations always start from their
/// pack duration and surface/phase override before any general default
/// could apply.
pub fn base_config_with_default(
    surface: Surface,
    phase: Phase,
    key: &str,
    fallback_duration: u16,
) -> AnimationConfig {
    let info = animation_info(key);
    let style = AnimationStyle::from_key(key);
    let mut config = AnimationConfig {
        duration: info.map_or(
            fallback_duration.clamp(MIN_ANIMATION_DURATION, MAX_ANIMATION_DURATION),
            |animation| animation.duration,
        ),
        variant: style
            .map(|style| style.default_variant().to_owned())
            .unwrap_or_default(),
        ..AnimationConfig::default()
    };
    match key {
        "fade" => {
            // defaults: duration 200, ease (inOut sine)
            // override: switch/messages/sidebars -> ease inOut quart;
            //           switch/sidebars -> duration 400
            if surface.in_alias("switch")
                || surface == Surface::Messages
                || surface.in_alias("sidebars")
            {
                config.easing = ease(EasingStyle::Quart);
            }
            if surface.in_alias("switch") || surface.in_alias("sidebars") {
                config.duration = 400;
            }
        }
        "slip" => {
            // defaults: duration 200, back out 1.7, upwards
            config.easing = back();
            config.direction = Direction::Upwards;
            // override: module.type=reveal & exit -> downwards, towards
            if phase == Phase::Exit && surface.in_alias("reveal") {
                config.direction = Direction::Downwards;
                config.direction_towards = true;
            }
            // override: switch/modals -> ease inOut quart
            if surface.in_alias("switch") || surface == Surface::Modals {
                config.easing = ease(EasingStyle::Quart);
            }
            // override: channelList -> downwards (both phases), exit -> upwards
            if surface == Surface::ChannelList {
                config.direction = Direction::Downwards;
                if phase == Phase::Exit {
                    config.direction = Direction::Upwards;
                }
            }
        }
        "slide" => {
            // defaults: duration 600, ease inOut quart, upwards, overflow false
            config.easing = ease(EasingStyle::Quart);
            config.direction = Direction::Upwards;
            config.overflow = false;
            // override: messages/channelList -> 400 ms, rightwards, overflow
            // override: messages/channelList & exit -> leftwards
            if matches!(surface, Surface::Messages | Surface::ChannelList) {
                config.duration = 400;
                config.direction = if phase == Phase::Exit {
                    Direction::Leftwards
                } else {
                    Direction::Rightwards
                };
                config.overflow = true;
            }
        }
        "scale" => {
            // defaults: duration 200, back out 1.7, center, backwards
            config.easing = back();
            config.position = Position::Center;
            config.direction = Direction::Backwards;
            config.direction_axis = Axis::Z;
            // override: type=exit & module.type=reveal -> forwards
            if phase == Phase::Exit && surface.in_alias("reveal") {
                config.direction = Direction::Forwards;
            }
            // override: module.type=switch -> ease inOut cubic
            if surface.in_alias("switch") {
                config.easing = ease(EasingStyle::Cubic);
            }
            // override: messages/channelList -> position left
            if matches!(surface, Surface::Messages | Surface::ChannelList) {
                config.position = Position::Left;
            }
        }
        "point" => {
            // defaults: duration 400, ease out quart, center
            config.duration = if matches!(surface, Surface::Tooltips | Surface::ContextMenu) {
                200
            } else {
                400
            };
            config.easing = bezier(
                if phase == Phase::Exit {
                    BezierMode::In
                } else {
                    BezierMode::Out
                },
                EasingStyle::Quart,
            );
            config.position = Position::Center;
        }
        "blur" => {
            // Same defaults/overrides as fade.
            if surface.in_alias("switch")
                || surface == Surface::Messages
                || surface.in_alias("sidebars")
            {
                config.easing = ease(EasingStyle::Quart);
            }
            if surface.in_alias("switch") || surface.in_alias("sidebars") {
                config.duration = 400;
            }
        }
        "flip" => {
            // defaults: duration 400, ease inOut quart, center, forwards,
            // variant horizontal
            config.easing = ease(EasingStyle::Quart);
            config.position = Position::Center;
            config.direction = Direction::Forwards;
            config.direction_axis = Axis::Z;
            // override: exit -> backwards
            if phase == Phase::Exit {
                config.direction = Direction::Backwards;
            }
            // override: tooltips/channelList/contextMenu -> 200 ms
            // override: tooltips -> back out
            config.duration = if matches!(
                surface,
                Surface::Tooltips | Surface::ChannelList | Surface::ContextMenu
            ) {
                200
            } else {
                400
            };
            if surface == Surface::Tooltips {
                config.easing = back();
            }
            // override: messages -> top
            if surface == Surface::Messages {
                config.position = Position::Top;
            }
            // override: sidebars -> right, vertical
            if surface.in_alias("sidebars") {
                config.position = Position::Right;
                config.variant = "vertical".to_owned();
            }
        }
        "outOfBounds" => {
            // defaults: duration 400, ease out quart, upwards
            config.duration = if surface == Surface::Tooltips {
                200
            } else {
                400
            };
            config.easing = bezier(
                if phase == Phase::Exit {
                    BezierMode::In
                } else {
                    BezierMode::Out
                },
                EasingStyle::Quart,
            );
            config.direction = Direction::Upwards;
            if phase == Phase::Exit {
                config.easing = bezier(BezierMode::In, EasingStyle::Quart);
                config.direction = Direction::Downwards;
                config.direction_towards = true;
            }
        }
        "circle" => {
            // defaults: duration 200, ease, center
            // override: module alias switch -> 400 ms
            config.position = Position::Center;
            if surface.in_alias("switch") {
                config.duration = 400;
            }
        }
        "circleScale" => {
            // defaults: duration 400, ease, center, preserve, forwards
            config.duration = 400;
            config.position = Position::Center;
            config.position_preserve = true;
            config.direction = Direction::Forwards;
            config.direction_axis = Axis::Z;
        }
        "drawer" => {
            // defaults: duration 300, center; override module.type=switch -> 500
            config.duration = 300;
            config.position = Position::Center;
            if surface.in_alias("switch") {
                config.duration = 500;
            }
        }
        "wave" => {
            // defaults: duration 1000
            config.duration = 1000;
        }
        "backdropSolid" | "backdropBlur" | "backdropGrayscale" => {
            // defaults: duration 200, ease inOut quart, variant dark
            config.easing = ease(EasingStyle::Quart);
            config.variant = "dark".to_owned();
        }
        _ => {
            config.duration =
                fallback_duration.clamp(MIN_ANIMATION_DURATION, MAX_ANIMATION_DURATION);
        }
    }
    config.clamped()
}

/// The base config for one preinstalled animation on a surface and phase,
/// using the general default duration only as a fallback for custom keys.
pub fn base_config(surface: Surface, phase: Phase, key: &str) -> AnimationConfig {
    base_config_with_default(surface, phase, key, DEFAULT_DURATION)
}

/// A fully resolved animation for a surface and phase.
#[derive(Clone, Debug, PartialEq)]
pub struct Resolved {
    pub surface: Surface,
    pub phase: Phase,
    pub animation_key: String,
    /// The parsed preset identity (`Custom` for keys not in the preinstalled
    /// pack).
    pub style: AnimationStyle,
    pub config: AnimationConfig,
    /// Whether the module's accordion should wrap this animation.
    pub accordion: bool,
    /// The accordion pacing for this phase, when `accordion` is true.
    pub accordion_pacing: Option<Accordion>,
    /// Render-ready keyframes/values for the preset with this config.
    pub spec: PresetSpec,
}

/// Merges a stored per-animation override over the pack default config,
/// preserving base fields the caller left at their default placeholder
/// (empty variant, `Auto` position/direction, default ease, false flags).
fn merge_override(base: AnimationConfig, over: &AnimationConfig) -> AnimationConfig {
    let mut config = base;
    config.duration = over.duration;
    if over.easing != Easing::default() {
        config.easing = over.easing.clone();
    }
    if !over.variant.is_empty() {
        config.variant = over.variant.clone();
    }
    if over.position != Position::Auto {
        config.position = over.position;
    }
    if over.position_preserve {
        config.position_preserve = true;
    }
    if over.direction != Direction::Auto {
        config.direction = over.direction;
    }
    if over.direction_axis != Axis::Y || config.direction_axis == Axis::Y {
        config.direction_axis = over.direction_axis;
    }
    if over.direction_reverse {
        config.direction_reverse = true;
    }
    if over.direction_towards {
        config.direction_towards = true;
    }
    if over.overflow {
        config.overflow = true;
    }
    config.clamped()
}

/// Resolves the animation for `surface` and `phase` under `settings`. A
/// disabled module or an accordion-only sidebar with no pack animation
/// resolves to `None` (callers keep their native pacing, or consult
/// [`accordion`]).
pub fn resolve(settings: &Settings, surface: Surface, phase: Phase) -> Option<Resolved> {
    let module = settings.module(surface);
    if !module.enabled {
        return None;
    }
    let reference = match phase {
        Phase::Enter => module.enter.as_ref(),
        Phase::Exit => module.exit.as_ref(),
    }?;
    if reference.pack_slug != PREINSTALLED_SLUG {
        return None;
    }
    let key = reference.animation_key.as_str();
    let base = base_config_with_default(surface, phase, key, settings.default_duration());
    let config = if let Some(over) = settings.config(surface, phase) {
        merge_override(base, &over)
    } else {
        base
    };
    let style = AnimationStyle::from_key(key).unwrap_or(AnimationStyle::Custom);
    let accordion_pacing = accordion_for(settings, surface, phase);
    let accordion = accordion_pacing.is_some();
    let mut spec = style.spec(surface, phase, &config);
    spec.accordion = accordion;
    Some(Resolved {
        surface,
        phase,
        animation_key: key.to_owned(),
        style,
        config,
        accordion,
        accordion_pacing,
        spec,
    })
}

/// The accordion pacing for a surface, if it has one and the module is on.
pub fn accordion(settings: &Settings, surface: Surface) -> Option<Accordion> {
    let module = settings.module(surface);
    if !module.enabled {
        return None;
    }
    module.accordion.map(Accordion::clamped)
}

/// The accordion pacing for one surface and phase, honoring the animation's
/// upstream meta `accordion` override (e.g. Messages entry disables the
/// accordion for `fade`/`slide`/`blur`/`flip`, while Messages exit keeps it).
pub fn accordion_for(settings: &Settings, surface: Surface, phase: Phase) -> Option<Accordion> {
    let module = settings.module(surface);
    if !module.enabled {
        return None;
    }
    let pacing = module.accordion?.clamped();
    let reference = match phase {
        Phase::Enter => module.enter.as_ref(),
        Phase::Exit => module.exit.as_ref(),
    };
    if let Some(reference) = reference.filter(|reference| reference.pack_slug == PREINSTALLED_SLUG)
    {
        let style =
            AnimationStyle::from_key(&reference.animation_key).unwrap_or(AnimationStyle::Custom);
        if !style.accordion_allowed(surface, phase) {
            return None;
        }
    }
    Some(pacing)
}

/// Whether the plugin is enabled right now.
static ENABLED: AtomicBool = AtomicBool::new(false);

pub fn set_enabled(on: bool) {
    ENABLED.store(on, Ordering::Relaxed);
}

pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

#[cfg(not(test))]
static HELD: Mutex<Option<Settings>> = Mutex::new(None);

#[cfg(test)]
thread_local! {
    static HELD: Mutex<Option<Settings>> = const { Mutex::new(None) };
}

fn held<T>(with: impl FnOnce(&mut Settings) -> T) -> T {
    let run = |cell: &Mutex<Option<Settings>>| {
        let mut guard = cell.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        with(guard.get_or_insert_with(Settings::default))
    };
    #[cfg(not(test))]
    return run(&HELD);
    #[cfg(test)]
    return HELD.with(run);
}

pub fn set(settings: Settings) {
    held(|held| *held = settings);
}

pub fn settings() -> Settings {
    held(|held| held.clone())
}

/// The resolved duration for a surface and phase, when the plugin is on and
/// the module has a pack animation.
pub fn duration_ms(surface: Surface, phase: Phase) -> Option<u16> {
    if !enabled() {
        return None;
    }
    resolve(&settings(), surface, phase).map(|resolved| resolved.config.duration)
}

/// The duration a native transition should use: the plugin's resolved
/// per-surface duration when it is on, otherwise `fallback` unchanged. This
/// is the single call site helper for iced's theme fade, theme transition,
/// profile fade and shell motion.
pub fn duration_or(fallback: Duration, surface: Surface, phase: Phase) -> Duration {
    match duration_ms(surface, phase) {
        Some(ms) => Duration::from_millis(u64::from(ms)),
        None => fallback,
    }
}

/// A native transition's resolved pacing: the plugin's duration and easing
/// when it is on and the surface module has a pack animation, otherwise the
/// caller's fallback duration and no easing.
#[derive(Clone, Debug, PartialEq)]
pub struct Timing {
    pub duration: Duration,
    pub easing: Option<Easing>,
}

/// Resolves a native transition's duration and easing from one settings
/// snapshot. Reading both together keeps a transition from mixing a
/// duration and easing from two different settings states, and avoids
/// copying the settings twice on every animation frame.
pub fn timing_or(fallback: Duration, surface: Surface, phase: Phase) -> Timing {
    if !enabled() {
        return Timing {
            duration: fallback,
            easing: None,
        };
    }
    match resolve(&settings(), surface, phase) {
        Some(resolved) => Timing {
            duration: Duration::from_millis(u64::from(resolved.config.duration)),
            easing: Some(resolved.config.easing),
        },
        None => Timing {
            duration: fallback,
            easing: None,
        },
    }
}

/// The native Dislarp transition or hook that consumes `surface`'s
/// BetterAnimations configuration. Every surface has a production consumer,
/// so the 14 switches in Appearance each affect Dislarp's own motion rather
/// than only saving settings.
pub fn native_consumer(surface: Surface) -> Option<&'static str> {
    match surface {
        Surface::Servers => Some("rail.rs: server tile reveal"),
        Surface::Channels => {
            Some("theme_transition.rs and sidebar/mod.rs: channel and chat reveal")
        }
        Surface::Messages => Some("message/mod.rs: message row reveal"),
        Surface::Tooltips => Some("shell.rs: tooltip show delay"),
        Surface::Popouts => Some("profile/cosmetic.rs and layers.rs: popout reveal"),
        Surface::ContextMenu => Some("menus.rs and layers.rs: context menu reveal"),
        Surface::ChannelList => Some("sidebar/mod.rs and sidebar/channels.rs: channel list reveal"),
        Surface::Layers => Some("app/theme_fade.rs: theme crossfade"),
        Surface::Settings => Some("app/layers.rs: settings window reveal"),
        Surface::Modals => Some("app/layers.rs: modal and dialog reveal"),
        Surface::Backdrop => Some("app/layers.rs: dialog backdrop reveal"),
        Surface::MembersSidebar => Some("members.rs: members sidebar reveal"),
        Surface::ThreadSidebar => {
            Some("sidebar/mod.rs and header_popovers.rs: thread sidebar reveal")
        }
        Surface::Switch => {
            Some("shell.rs and theme_transition.rs: switch cooldown and chat reveal")
        }
    }
}

/// The easing a native transition should sample with, when the plugin is on.
pub fn easing_for(surface: Surface, phase: Phase) -> Option<Easing> {
    if !enabled() {
        return None;
    }
    resolve(&settings(), surface, phase).map(|resolved| resolved.config.easing)
}

/// Whether a switch animation may start: overlapping switch animations are
/// refused during the configured cooldown after `last_switch_ms`.
pub fn switch_ready(settings: &Settings, last_switch_ms: Option<u64>, now_ms: u64) -> bool {
    let cooldown = u64::from(
        settings
            .general
            .switch_cooldown_duration
            .clamp(MIN_SWITCH_COOLDOWN_MS, MAX_SWITCH_COOLDOWN_MS),
    );
    match last_switch_ms {
        Some(last) => now_ms >= last.saturating_add(cooldown),
        None => true,
    }
}

/// The configured switch cooldown in milliseconds, clamped to upstream's
/// slider range (100..=2000).
pub fn switch_cooldown_ms(settings: &Settings) -> u64 {
    u64::from(
        settings
            .general
            .switch_cooldown_duration
            .clamp(MIN_SWITCH_COOLDOWN_MS, MAX_SWITCH_COOLDOWN_MS),
    )
}

/// An active switch-type animation slot (surface + phase), as upstream's
/// AnimationStore tracks for its switch conflict rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActiveSwitch {
    pub surface: Surface,
    pub phase: Phase,
}

/// The outcome of asking the runtime guard to start a switch animation,
/// mirroring upstream's `processAnimation` for switch modules:
///
/// - `Started`: no same-phase switch was active, so the animation may run.
/// - `Cooled`: a switch cooldown is active; the request is refused and the
///   cooldown is refreshed to another full duration from now.
/// - `Cancelled`: a switch of the same phase is already active; upstream
///   starts the cooldown, cancels all active switch animations and refuses
///   the new one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SwitchRequest {
    Started {
        token: u64,
    },
    Cooled {
        retry_after_ms: u64,
    },
    Cancelled {
        conflicts: Vec<ActiveSwitch>,
        retry_after_ms: u64,
    },
}

impl SwitchRequest {
    pub fn started(&self) -> bool {
        matches!(self, SwitchRequest::Started { .. })
    }

    pub fn token(&self) -> Option<u64> {
        match self {
            SwitchRequest::Started { token } => Some(*token),
            _ => None,
        }
    }

    pub fn retry_after_ms(&self) -> u64 {
        match self {
            SwitchRequest::Started { .. } => 0,
            SwitchRequest::Cooled { retry_after_ms }
            | SwitchRequest::Cancelled { retry_after_ms, .. } => *retry_after_ms,
        }
    }

    pub fn conflicts(&self) -> &[ActiveSwitch] {
        match self {
            SwitchRequest::Cancelled { conflicts, .. } => conflicts,
            _ => &[],
        }
    }
}

#[derive(Clone, Debug)]
struct SwitchSlot {
    token: u64,
    slot: ActiveSwitch,
}

/// A runtime switch cooldown guard for iced transitions.
#[derive(Clone, Debug, Default)]
pub struct Controller {
    last_switch: Option<Instant>,
    cooldown_until: Option<Instant>,
    active: Vec<SwitchSlot>,
    next_token: u64,
    settings: Settings,
}

impl Controller {
    pub fn new(settings: Settings) -> Self {
        Self {
            last_switch: None,
            cooldown_until: None,
            active: Vec::new(),
            next_token: 1,
            settings,
        }
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    pub fn set_settings(&mut self, settings: Settings) {
        self.settings = settings;
    }

    /// Whether a switch animation may start now under the cooldown.
    pub fn switch_ready(&self) -> bool {
        if self.is_cooling(Instant::now()) {
            return false;
        }
        let cooldown = Duration::from_millis(switch_cooldown_ms(&self.settings));
        match self.last_switch {
            Some(last) => last.elapsed() >= cooldown,
            None => true,
        }
    }

    /// Whether the cooldown is still active at `now`.
    pub fn is_cooling(&self, now: Instant) -> bool {
        self.cooldown_until.is_some_and(|until| until > now)
    }

    /// Remaining cooldown at `now` (zero when not cooling).
    pub fn cooldown_remaining(&self, now: Instant) -> Duration {
        let until = match self.cooldown_until {
            Some(until) if until > now => until,
            _ => return Duration::ZERO,
        };
        let cooldown = Duration::from_millis(switch_cooldown_ms(&self.settings));
        let legacy = self
            .last_switch
            .map(|last| last + cooldown)
            .filter(|end| *end > now);
        let end = legacy.map_or(until, |legacy| legacy.max(until));
        end.saturating_duration_since(now)
    }

    /// Notes that a switch animation started and opens the legacy cooldown.
    pub fn note_switch(&mut self) {
        self.note_switch_at(Instant::now());
    }

    /// Deterministic [`Controller::note_switch`] for tests.
    pub fn note_switch_at(&mut self, now: Instant) {
        self.last_switch = Some(now);
        self.cooldown_until = Some(now + Duration::from_millis(switch_cooldown_ms(&self.settings)));
    }

    /// Asks the guard to start a switch animation at `now`, with upstream's
    /// conflict/cooldown semantics.
    pub fn request_switch(&mut self, surface: Surface, phase: Phase) -> SwitchRequest {
        self.request_switch_at(surface, phase, Instant::now())
    }

    /// Deterministic [`Controller::request_switch`] for tests.
    pub fn request_switch_at(
        &mut self,
        surface: Surface,
        phase: Phase,
        now: Instant,
    ) -> SwitchRequest {
        let cooldown = switch_cooldown_ms(&self.settings);
        if self.is_cooling(now) {
            self.cooldown_until = Some(now + Duration::from_millis(cooldown));
            self.last_switch = Some(now);
            return SwitchRequest::Cooled {
                retry_after_ms: cooldown,
            };
        }
        let same_phase_active = self.active.iter().any(|entry| entry.slot.phase == phase);
        if same_phase_active {
            let conflicts: Vec<ActiveSwitch> = self.active.iter().map(|entry| entry.slot).collect();
            self.active.clear();
            self.cooldown_until = Some(now + Duration::from_millis(cooldown));
            self.last_switch = Some(now);
            return SwitchRequest::Cancelled {
                conflicts,
                retry_after_ms: cooldown,
            };
        }
        let token = self.next_token;
        self.next_token = self.next_token.wrapping_add(1);
        self.active.push(SwitchSlot {
            token,
            slot: ActiveSwitch { surface, phase },
        });
        SwitchRequest::Started { token }
    }

    /// Marks a started switch animation finished, freeing its conflict slot.
    pub fn finish_switch(&mut self, token: u64) -> Option<ActiveSwitch> {
        let index = self.active.iter().position(|entry| entry.token == token)?;
        Some(self.active.remove(index).slot)
    }

    /// The switch animations currently considered active.
    pub fn active_switches(&self) -> Vec<ActiveSwitch> {
        self.active.iter().map(|entry| entry.slot).collect()
    }

    /// The resolved duration for a surface and phase, or `fallback` when
    /// the plugin is off or the module is disabled.
    pub fn duration_or(&self, fallback: Duration, surface: Surface, phase: Phase) -> Duration {
        if !enabled() {
            return fallback;
        }
        resolve(&self.settings, surface, phase)
            .map(|resolved| Duration::from_millis(u64::from(resolved.config.duration)))
            .unwrap_or(fallback)
    }

    /// When smoothness is prioritised, heavy work should wait until the
    /// animation finishes: the duration in milliseconds to wait, or zero.
    pub fn smoothness_delay(&self, surface: Surface, phase: Phase) -> Duration {
        if !self.settings.general.prioritize_animation_smoothness {
            return Duration::ZERO;
        }
        self.duration_or(Duration::ZERO, surface, phase)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tests that toggle the process-wide plugin switch take turns.
    static ENABLE_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn there_are_fourteen_enabled_modules_and_fifteen_preinstalled_animations() {
        let settings = Settings::default();
        assert_eq!(Surface::ALL.len(), 14);
        assert_eq!(settings.modules.len(), 14);
        for surface in Surface::ALL {
            let module = settings.module(surface);
            assert!(module.enabled, "{surface:?} defaults on");
        }
        assert_eq!(PREINSTALLED.len(), 15);
        let mut keys: Vec<&str> = PREINSTALLED.iter().map(|a| a.key).collect();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), 15, "every animation key is unique");
    }

    #[test]
    fn general_defaults_match_upstream() {
        let g = General::default();
        assert!(g.quick_preview);
        assert!(!g.disable_hints);
        assert_eq!(g.suppress_errors, SuppressErrors::Nothing);
        assert!(g.prioritize_animation_smoothness);
        assert!(g.cache_user_settings_sections);
        assert!(g.preload_layers);
        assert_eq!(g.switch_cooldown_duration, 1000);
        assert_eq!(g.default_duration, 200);
        assert_eq!(MAX_ANIMATION_DURATION, 5000);
    }

    #[test]
    fn module_defaults_assign_expected_animations() {
        let settings = Settings::default();
        let enter = |surface| settings.module(surface).enter.unwrap().animation_key;
        assert_eq!(enter(Surface::Servers), "slide");
        for surface in [
            Surface::Channels,
            Surface::Settings,
            Surface::Tooltips,
            Surface::Popouts,
            Surface::Messages,
            Surface::ChannelList,
            Surface::Modals,
        ] {
            assert_eq!(enter(surface), "slip", "{surface:?}");
        }
        for surface in [Surface::Layers, Surface::ContextMenu] {
            assert_eq!(enter(surface), "scale", "{surface:?}");
        }
        assert_eq!(enter(Surface::Backdrop), "backdropSolid");
        assert_eq!(enter(Surface::Switch), "fade");
        for surface in [Surface::MembersSidebar, Surface::ThreadSidebar] {
            let module = settings.module(surface);
            assert!(module.enter.is_none() && module.exit.is_none());
            assert_eq!(module.accordion.unwrap().duration, 400);
        }
        assert!(settings.module(Surface::Servers).enhance_layout);
        assert_eq!(
            settings
                .module(Surface::Messages)
                .accordion
                .unwrap()
                .duration,
            200
        );
    }

    #[test]
    fn alias_groups_match_upstream() {
        assert_eq!(
            Surface::alias("switch"),
            &[
                Surface::Servers,
                Surface::Channels,
                Surface::Settings,
                Surface::Layers,
                Surface::Switch
            ]
        );
        assert_eq!(
            Surface::alias("reveal"),
            &[
                Surface::Popouts,
                Surface::Tooltips,
                Surface::ContextMenu,
                Surface::Messages,
                Surface::ChannelList,
                Surface::Modals
            ]
        );
        assert_eq!(
            Surface::alias("sidebars"),
            &[Surface::MembersSidebar, Surface::ThreadSidebar]
        );
        assert!(Surface::ContextMenu.in_alias("reveal"));
        assert!(Surface::Switch.in_alias("switch"));
        assert!(!Surface::ThreadSidebar.in_alias("switch"));
        assert!(Surface::ThreadSidebar.in_alias("sidebars"));
        assert!(Surface::MembersSidebar.in_alias("sidebars"));
        assert!(!Surface::Servers.in_alias("reveal"));
    }

    #[test]
    fn preinstalled_durations_and_overrides_resolve() {
        let settings = Settings::default();
        let resolved = |surface, phase| resolve(&settings, surface, phase).unwrap();
        assert_eq!(
            resolved(Surface::Servers, Phase::Enter).config.duration,
            600
        );
        assert_eq!(
            resolved(Surface::Channels, Phase::Enter).config.duration,
            200
        );
        assert_eq!(
            resolved(Surface::Messages, Phase::Enter).config.duration,
            200
        );
        assert_eq!(
            resolved(Surface::ChannelList, Phase::Exit).config.duration,
            200
        );
        assert_eq!(resolved(Surface::Switch, Phase::Enter).config.duration, 400);
        assert_eq!(resolved(Surface::Modals, Phase::Enter).config.duration, 200);
        assert_eq!(
            resolved(Surface::ContextMenu, Phase::Enter).config.duration,
            200
        );
        assert_eq!(
            resolved(Surface::Backdrop, Phase::Enter).animation_key,
            "backdropSolid"
        );
        assert_eq!(
            resolved(Surface::Backdrop, Phase::Enter).config.duration,
            200
        );
        assert_eq!(
            resolve(&settings, Surface::MembersSidebar, Phase::Enter),
            None
        );
        assert_eq!(
            accordion(&settings, Surface::MembersSidebar)
                .unwrap()
                .duration,
            400
        );
    }

    #[test]
    fn per_animation_override_applies_and_clamps() {
        let mut settings = Settings::default();
        settings.set_config(
            Surface::Servers,
            Phase::Enter,
            AnimationConfig {
                duration: 65_535,
                easing: Easing::Back { overshoot: 99.0 },
                variant: "bounce".into(),
                position: Position::Top,
                overflow: true,
                ..AnimationConfig::default()
            },
        );
        let resolved = resolve(&settings, Surface::Servers, Phase::Enter).unwrap();
        assert_eq!(resolved.config.duration, MAX_ANIMATION_DURATION);
        assert_eq!(resolved.config.easing, Easing::Back { overshoot: 10.0 });
        assert_eq!(resolved.config.variant, "bounce");
        assert_eq!(resolved.config.position, Position::Top);
        assert!(resolved.config.overflow);
    }

    #[test]
    fn disabled_module_resolves_to_none() {
        let mut settings = Settings::default();
        settings.modules.get_mut(&Surface::Servers).unwrap().enabled = false;
        assert_eq!(resolve(&settings, Surface::Servers, Phase::Enter), None);
        assert_eq!(
            accordion(&settings, Surface::Messages).unwrap().duration,
            200
        );
    }

    #[test]
    fn easing_samples_endpoints_and_curves() {
        for easing in [
            Easing::Linear,
            Easing::Ease,
            Easing::Back { overshoot: 1.7 },
            Easing::Elastic {
                amplitude: 1.0,
                period: 0.5,
            },
            Easing::Steps { amount: 10 },
            Easing::Bezier {
                mode: BezierMode::InOut,
                style: EasingStyle::Quart,
            },
            Easing::Bezier {
                mode: BezierMode::Out,
                style: EasingStyle::Bounce,
            },
        ] {
            assert!((easing.sample(0.0) - 0.0).abs() < 1e-4, "{easing:?}");
            assert!((easing.sample(1.0) - 1.0).abs() < 1e-4, "{easing:?}");
        }
        assert!((Easing::Linear.sample(0.25) - 0.25).abs() < 1e-6);
        assert!((Easing::Steps { amount: 4 }.sample(0.5) - 0.5).abs() < 1e-6);
        assert_eq!(
            Easing::Elastic {
                amplitude: 99.0,
                period: 0.0
            },
            Easing::Elastic {
                amplitude: 99.0,
                period: 0.0
            }
        );
        // Clamping keeps slider ranges.
        assert_eq!(
            Easing::Back { overshoot: 99.0 }.clamped(),
            Easing::Back { overshoot: 10.0 }
        );
    }

    #[test]
    fn plugin_off_keeps_native_fallback() {
        let _guard = ENABLE_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        set_enabled(false);
        set(Settings::default());
        let fallback = Duration::from_millis(220);
        assert_eq!(
            duration_or(fallback, Surface::Servers, Phase::Enter),
            fallback
        );
        assert_eq!(duration_ms(Surface::Servers, Phase::Enter), None);
        assert_eq!(easing_for(Surface::Servers, Phase::Enter), None);

        set_enabled(true);
        assert_eq!(
            duration_or(fallback, Surface::Servers, Phase::Enter),
            Duration::from_millis(600)
        );
        assert_eq!(
            easing_for(Surface::Messages, Phase::Enter).unwrap(),
            // slip on messages is Back default? Base config gives Back unless
            // the override changes it; only switch/modals change easing.
            Easing::Back { overshoot: 1.7 }
        );
        set_enabled(false);
    }

    #[test]
    fn switch_cooldown_blocks_overlap_until_elapsed() {
        let settings = Settings::default();
        assert!(switch_ready(&settings, None, 1000));
        assert!(!switch_ready(&settings, Some(1000), 1500));
        assert!(!switch_ready(&settings, Some(1000), 1999));
        assert!(switch_ready(&settings, Some(1000), 2000));
        let mut controller = Controller::new(settings);
        assert!(controller.switch_ready());
        controller.note_switch();
        assert!(!controller.switch_ready());
    }

    #[test]
    fn controller_respects_plugin_state_and_smoothness() {
        let _guard = ENABLE_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        set_enabled(false);
        let settings = Settings::default();
        let controller = Controller::new(settings.clone());
        assert_eq!(
            controller.duration_or(Duration::from_millis(250), Surface::Servers, Phase::Enter),
            Duration::from_millis(250)
        );
        set_enabled(true);
        assert_eq!(
            controller.duration_or(Duration::from_millis(250), Surface::Servers, Phase::Enter),
            Duration::from_millis(600)
        );
        assert_eq!(
            controller.smoothness_delay(Surface::Servers, Phase::Enter),
            Duration::from_millis(600)
        );
        let mut off = settings;
        off.general.prioritize_animation_smoothness = false;
        let controller = Controller::new(off);
        assert_eq!(
            controller.smoothness_delay(Surface::Servers, Phase::Enter),
            Duration::ZERO
        );
        set_enabled(false);
    }

    #[test]
    fn timing_or_reads_duration_and_easing_from_one_snapshot() {
        let _guard = ENABLE_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        set_enabled(false);
        set(Settings::default());
        let fallback = Duration::from_millis(330);
        assert_eq!(
            timing_or(fallback, Surface::Layers, Phase::Exit),
            Timing {
                duration: fallback,
                easing: None
            }
        );

        set_enabled(true);
        for (surface, phase) in [
            (Surface::Layers, Phase::Exit),
            (Surface::Channels, Phase::Enter),
            (Surface::Popouts, Phase::Enter),
            (Surface::Tooltips, Phase::Enter),
            (Surface::Switch, Phase::Enter),
        ] {
            let resolved = resolve(&settings(), surface, phase).unwrap();
            let timing = timing_or(fallback, surface, phase);
            assert_eq!(
                timing.duration,
                Duration::from_millis(u64::from(resolved.config.duration)),
                "{surface:?} {phase:?}"
            );
            assert_eq!(
                timing.easing,
                Some(resolved.config.easing),
                "{surface:?} {phase:?}"
            );
        }

        // A disabled module keeps the caller's fallback and no easing.
        let mut disabled = Settings::default();
        disabled.modules.get_mut(&Surface::Layers).unwrap().enabled = false;
        set(disabled);
        assert_eq!(
            timing_or(fallback, Surface::Layers, Phase::Exit),
            Timing {
                duration: fallback,
                easing: None
            }
        );
        set(Settings::default());
        set_enabled(false);
    }

    #[test]
    fn every_surface_claims_a_native_consumer() {
        let wired: Vec<Surface> = Surface::ALL
            .into_iter()
            .filter(|&surface| native_consumer(surface).is_some())
            .collect();
        assert_eq!(wired, Surface::ALL.to_vec());
        for surface in Surface::ALL {
            let consumer = native_consumer(surface).expect("every surface is wired");
            assert!(!consumer.is_empty(), "{surface:?}");
        }
        // Sidebar accordion pacing is exposed alongside the reveal.
        let settings = Settings::default();
        assert_eq!(
            accordion(&settings, Surface::MembersSidebar)
                .unwrap()
                .duration,
            400
        );
        assert_eq!(
            accordion(&settings, Surface::ThreadSidebar)
                .unwrap()
                .duration,
            400
        );
        assert_eq!(
            accordion(&settings, Surface::Messages).unwrap().duration,
            200
        );
    }

    #[test]
    fn surface_keys_aliases_and_module_metadata_match_upstream() {
        assert_eq!(Surface::Switch.key(), "threadSidebarSwitch");
        assert_eq!(Surface::Switch.legacy_key(), "switch");
        assert_eq!(Surface::Backdrop.key(), "modalsBackdrop");
        assert_eq!(Surface::from_key("switch"), Some(Surface::Switch));
        assert_eq!(
            Surface::from_key("threadSidebarSwitch"),
            Some(Surface::Switch)
        );
        assert_eq!(Surface::from_key("modalsBackdrop"), Some(Surface::Backdrop));
        assert_eq!(Surface::from_key("backdrop"), Some(Surface::Backdrop));
        for surface in [
            Surface::Servers,
            Surface::Channels,
            Surface::Settings,
            Surface::Layers,
            Surface::Switch,
        ] {
            assert!(surface.is_switch(), "{surface:?}");
        }
        for surface in [
            Surface::Messages,
            Surface::Tooltips,
            Surface::Popouts,
            Surface::ContextMenu,
            Surface::ChannelList,
            Surface::Modals,
            Surface::Backdrop,
            Surface::MembersSidebar,
            Surface::ThreadSidebar,
        ] {
            assert!(!surface.is_switch(), "{surface:?}");
        }
        assert_eq!(Surface::Backdrop.parent(), Some(Surface::Modals));
        assert_eq!(Surface::Switch.parent(), Some(Surface::ThreadSidebar));
        assert_eq!(Surface::Servers.parent(), None);
        assert_eq!(AnimationStyle::ALL.len(), 15);
        for style in AnimationStyle::ALL {
            assert_eq!(AnimationStyle::from_key(style.key()), Some(style));
            assert!(!style.key().is_empty());
            assert!(!style.name().is_empty());
        }
        assert_eq!(AnimationStyle::from_key("nope"), None);
        assert!(AnimationStyle::BackdropBlur.is_backdrop());
        assert!(AnimationStyle::CircleScale.is_switch_only());
        assert_eq!(
            AnimationStyle::Flip.variants(),
            &[("horizontal", "Horizontal"), ("vertical", "Vertical")]
        );
        assert_eq!(AnimationStyle::Fade.default_variant(), "");
        assert_eq!(AnimationStyle::Flip.default_variant(), "horizontal");
        assert_eq!(AnimationStyle::BackdropSolid.default_variant(), "dark");
    }

    #[test]
    fn every_surface_module_resolves_its_upstream_preset_and_pacing() {
        let settings = Settings::default();
        // (surface, enter key, enter duration, exit duration)
        for (surface, key, enter_ms, exit_ms) in [
            (Surface::Servers, "slide", 600, 600),
            (Surface::Channels, "slip", 200, 200),
            (Surface::Messages, "slip", 200, 200),
            (Surface::Tooltips, "slip", 200, 200),
            (Surface::Popouts, "slip", 200, 200),
            (Surface::ContextMenu, "scale", 200, 200),
            (Surface::ChannelList, "slip", 200, 200),
            (Surface::Layers, "scale", 200, 200),
            (Surface::Settings, "slip", 200, 200),
            (Surface::Modals, "slip", 200, 200),
            (Surface::Backdrop, "backdropSolid", 200, 200),
            (Surface::Switch, "fade", 400, 400),
        ] {
            let enter = resolve(&settings, surface, Phase::Enter)
                .unwrap_or_else(|| panic!("{surface:?} enter resolves"));
            let exit = resolve(&settings, surface, Phase::Exit)
                .unwrap_or_else(|| panic!("{surface:?} exit resolves"));
            assert_eq!(enter.animation_key, key, "{surface:?}");
            assert_eq!(exit.animation_key, key, "{surface:?}");
            assert_eq!(
                enter.style,
                AnimationStyle::from_key(key).unwrap(),
                "{surface:?}"
            );
            assert_eq!(enter.config.duration, enter_ms, "{surface:?} enter ms");
            assert_eq!(exit.config.duration, exit_ms, "{surface:?} exit ms");
        }
        // Slip's direction overrides: enter upwards, reveal exit downwards
        // with `directionTowards`, channelList enter downwards and exit upwards.
        let slip_enter = resolve(&settings, Surface::Popouts, Phase::Enter).unwrap();
        assert_eq!(slip_enter.config.direction, Direction::Upwards);
        assert!(!slip_enter.config.direction_towards);
        let slip_exit = resolve(&settings, Surface::Popouts, Phase::Exit).unwrap();
        assert_eq!(slip_exit.config.direction, Direction::Downwards);
        assert!(slip_exit.config.direction_towards);
        let list_enter = resolve(&settings, Surface::ChannelList, Phase::Enter).unwrap();
        assert_eq!(list_enter.config.direction, Direction::Downwards);
        let list_exit = resolve(&settings, Surface::ChannelList, Phase::Exit).unwrap();
        assert_eq!(list_exit.config.direction, Direction::Upwards);
        assert!(list_exit.config.direction_towards);
        // Switch-type reveals get quart inOut easing for slip; non-switch
        // reveals keep back out.
        assert_eq!(
            resolve(&settings, Surface::Channels, Phase::Enter)
                .unwrap()
                .config
                .easing,
            Easing::Bezier {
                mode: BezierMode::InOut,
                style: EasingStyle::Quart
            }
        );
        assert_eq!(
            resolve(&settings, Surface::Popouts, Phase::Enter)
                .unwrap()
                .config
                .easing,
            Easing::Back { overshoot: 1.7 }
        );
        // Scale overrides: Context Menu exit flips to forwards, Layers uses
        // the switch-type cubic easing and Z axis, messages moves left.
        let menu_exit = resolve(&settings, Surface::ContextMenu, Phase::Exit).unwrap();
        assert_eq!(menu_exit.config.direction, Direction::Forwards);
        assert_eq!(menu_exit.config.position, Position::Center);
        let layers = resolve(&settings, Surface::Layers, Phase::Enter).unwrap();
        assert_eq!(
            layers.config.easing,
            Easing::Bezier {
                mode: BezierMode::InOut,
                style: EasingStyle::Cubic
            }
        );
        assert_eq!(layers.config.direction_axis, Axis::Z);
        let scale_messages = base_config(Surface::Messages, Phase::Enter, "scale");
        assert_eq!(scale_messages.position, Position::Left);
        // Sidebars have no pack animation; their accordion pacing resolves.
        for sidebar in [Surface::MembersSidebar, Surface::ThreadSidebar] {
            assert_eq!(resolve(&settings, sidebar, Phase::Enter), None);
            assert_eq!(resolve(&settings, sidebar, Phase::Exit), None);
            let pacing = accordion(&settings, sidebar).unwrap();
            assert_eq!(pacing.duration, 400);
            assert_eq!(
                pacing.easing,
                Easing::Bezier {
                    mode: BezierMode::InOut,
                    style: EasingStyle::Quint
                }
            );
            assert!(accordion_for(&settings, sidebar, Phase::Enter).is_some());
        }
        // Channel List gained the same 200 ms accordion as Messages.
        let list_accordion = accordion(&settings, Surface::ChannelList).unwrap();
        assert_eq!(list_accordion.duration, 200);
        assert_eq!(
            list_accordion.easing,
            Easing::Bezier {
                mode: BezierMode::InOut,
                style: EasingStyle::Quad
            }
        );
    }

    #[test]
    fn preinstalled_defaults_match_pack_for_every_animation() {
        // Popouts is a reveal module, so it sees the generic defaults
        // (no switch/sidebar/messages/channelList overrides).
        for style in AnimationStyle::ALL {
            let enter = base_config(Surface::Popouts, Phase::Enter, style.key());
            assert_eq!(enter.duration, style.default_duration(), "{style:?}");
            assert_eq!(enter.variant, style.default_variant(), "{style:?}");
        }
        // Fade / blur: ease inOut sine by default, quart on messages and
        // switch/sidebar aliases, 400 ms on switch/sidebar aliases.
        for key in ["fade", "blur"] {
            let default = base_config(Surface::Popouts, Phase::Enter, key);
            assert_eq!(default.easing, Easing::Ease);
            assert_eq!(default.duration, 200);
            for surface in [
                Surface::Servers,
                Surface::Channels,
                Surface::Settings,
                Surface::Layers,
                Surface::Switch,
                Surface::MembersSidebar,
                Surface::ThreadSidebar,
            ] {
                let config = base_config(surface, Phase::Enter, key);
                assert_eq!(config.duration, 400, "{surface:?} {key}");
                assert_eq!(
                    config.easing,
                    Easing::Bezier {
                        mode: BezierMode::InOut,
                        style: EasingStyle::Quart
                    },
                    "{surface:?} {key}"
                );
            }
            let messages = base_config(Surface::Messages, Phase::Enter, key);
            assert_eq!(messages.duration, 200, "{key} messages stays 200");
            assert_eq!(
                messages.easing,
                Easing::Bezier {
                    mode: BezierMode::InOut,
                    style: EasingStyle::Quart
                }
            );
        }
        // Slide.
        let slide = base_config(Surface::Servers, Phase::Enter, "slide");
        assert_eq!(slide.duration, 600);
        assert_eq!(slide.direction, Direction::Upwards);
        assert!(!slide.overflow);
        let slide_messages = base_config(Surface::Messages, Phase::Enter, "slide");
        assert_eq!(slide_messages.duration, 400);
        assert_eq!(slide_messages.direction, Direction::Rightwards);
        assert!(slide_messages.overflow);
        assert_eq!(
            base_config(Surface::Messages, Phase::Exit, "slide").direction,
            Direction::Leftwards
        );
        // Point.
        assert_eq!(
            base_config(Surface::Popouts, Phase::Enter, "point").duration,
            400
        );
        assert_eq!(
            base_config(Surface::Tooltips, Phase::Enter, "point").duration,
            200
        );
        assert_eq!(
            base_config(Surface::ContextMenu, Phase::Enter, "point").easing,
            Easing::Bezier {
                mode: BezierMode::Out,
                style: EasingStyle::Quart
            }
        );
        assert_eq!(
            base_config(Surface::ContextMenu, Phase::Exit, "point").easing,
            Easing::Bezier {
                mode: BezierMode::In,
                style: EasingStyle::Quart
            }
        );
        // Flip.
        let flip = base_config(Surface::Messages, Phase::Enter, "flip");
        assert_eq!(flip.duration, 400);
        assert_eq!(flip.position, Position::Top);
        assert_eq!(flip.variant, "horizontal");
        assert_eq!(flip.direction, Direction::Forwards);
        assert_eq!(
            base_config(Surface::Messages, Phase::Exit, "flip").direction,
            Direction::Backwards
        );
        assert_eq!(
            base_config(Surface::Tooltips, Phase::Enter, "flip").duration,
            200
        );
        assert_eq!(
            base_config(Surface::Tooltips, Phase::Enter, "flip").easing,
            Easing::Back { overshoot: 1.7 }
        );
        let flip_sidebar = base_config(Surface::MembersSidebar, Phase::Enter, "flip");
        assert_eq!(flip_sidebar.position, Position::Right);
        assert_eq!(flip_sidebar.variant, "vertical");
        // Out-of-bounds.
        let oob = base_config(Surface::Popouts, Phase::Enter, "outOfBounds");
        assert_eq!(oob.duration, 400);
        assert_eq!(oob.direction, Direction::Upwards);
        let oob_exit = base_config(Surface::Popouts, Phase::Exit, "outOfBounds");
        assert_eq!(oob_exit.direction, Direction::Downwards);
        assert!(oob_exit.direction_towards);
        assert_eq!(
            base_config(Surface::Tooltips, Phase::Enter, "outOfBounds").duration,
            200
        );
        // Circle / circleScale / drawer / wave.
        assert_eq!(
            base_config(Surface::Servers, Phase::Enter, "circle").duration,
            400
        );
        assert_eq!(
            base_config(Surface::Popouts, Phase::Enter, "circle").duration,
            200
        );
        let circle_scale = base_config(Surface::Switch, Phase::Enter, "circleScale");
        assert_eq!(circle_scale.duration, 400);
        assert_eq!(circle_scale.position, Position::Center);
        assert!(circle_scale.position_preserve);
        assert_eq!(circle_scale.direction, Direction::Forwards);
        assert_eq!(circle_scale.direction_axis, Axis::Z);
        assert_eq!(
            base_config(Surface::Servers, Phase::Enter, "drawer").duration,
            500
        );
        assert_eq!(
            base_config(Surface::Channels, Phase::Enter, "drawer").duration,
            500
        );
        assert_eq!(
            base_config(Surface::Popouts, Phase::Enter, "drawer").duration,
            300
        );
        assert_eq!(
            base_config(Surface::Channels, Phase::Enter, "wave").duration,
            1000
        );
        // Backdrops.
        for key in ["backdropSolid", "backdropBlur", "backdropGrayscale"] {
            let backdrop = base_config(Surface::Backdrop, Phase::Enter, key);
            assert_eq!(backdrop.duration, 200, "{key}");
            assert_eq!(backdrop.variant, "dark", "{key}");
            assert_eq!(
                backdrop.easing,
                Easing::Bezier {
                    mode: BezierMode::InOut,
                    style: EasingStyle::Quart
                },
                "{key}"
            );
        }
    }

    #[test]
    fn general_default_duration_fills_only_animations_without_pack_defaults() {
        let mut settings = Settings::default();
        settings.general.default_duration = 750;
        assert_eq!(settings.default_duration(), 750);
        // Pack defaults and overrides still win.
        assert_eq!(
            resolve(&settings, Surface::Servers, Phase::Enter)
                .unwrap()
                .config
                .duration,
            600
        );
        assert_eq!(
            resolve(&settings, Surface::Messages, Phase::Enter)
                .unwrap()
                .config
                .duration,
            200
        );
        assert_eq!(
            settings
                .new_animation_config(Surface::Servers, Phase::Enter)
                .duration,
            600
        );
        // A sidebar or custom animation with no pack default picks up the
        // general default.
        assert_eq!(
            settings
                .new_animation_config(Surface::MembersSidebar, Phase::Enter)
                .duration,
            750
        );
        settings.modules.get_mut(&Surface::Servers).unwrap().enter =
            Some(AnimationRef::preinstalled("customAnim"));
        let custom = resolve(&settings, Surface::Servers, Phase::Enter).unwrap();
        assert_eq!(custom.animation_key, "customAnim");
        assert_eq!(custom.style, AnimationStyle::Custom);
        assert_eq!(custom.config.duration, 750);
        assert_eq!(
            custom
                .style
                .spec(Surface::Servers, Phase::Enter, &custom.config)
                .style,
            AnimationStyle::Custom
        );
        // Explicit configs still beat everything.
        settings.set_config(
            Surface::Servers,
            Phase::Enter,
            AnimationConfig {
                duration: 321,
                ..AnimationConfig::default()
            },
        );
        assert_eq!(
            resolve(&settings, Surface::Servers, Phase::Enter)
                .unwrap()
                .config
                .duration,
            321
        );
        // The default duration field clamps to the duration slider range.
        settings.general.default_duration = 50;
        assert_eq!(settings.default_duration(), MIN_ANIMATION_DURATION);
        settings.general.default_duration = u16::MAX;
        assert_eq!(settings.default_duration(), MAX_ANIMATION_DURATION);
    }

    #[test]
    fn sparse_override_keeps_pack_geometry_and_override_clamps() {
        let mut settings = Settings::default();
        settings.set_config(
            Surface::Servers,
            Phase::Enter,
            AnimationConfig {
                duration: 321,
                ..AnimationConfig::default()
            },
        );
        let resolved = resolve(&settings, Surface::Servers, Phase::Enter).unwrap();
        assert_eq!(resolved.config.duration, 321);
        // Kept from the slide pack defaults.
        assert_eq!(
            resolved.config.easing,
            Easing::Bezier {
                mode: BezierMode::InOut,
                style: EasingStyle::Quart
            }
        );
        assert_eq!(resolved.config.direction, Direction::Upwards);
        assert_eq!(resolved.spec.opacity, None);
        assert_eq!(
            resolved.spec.translate,
            Some(Translation::Percent {
                axis: Axis::Y,
                from_percent: 100.0,
                to_percent: 0.0
            })
        );
        // Clamps and explicit minimal durations.
        settings.set_config(
            Surface::Servers,
            Phase::Enter,
            AnimationConfig {
                duration: 0,
                ..AnimationConfig::default()
            },
        );
        assert_eq!(
            resolve(&settings, Surface::Servers, Phase::Enter)
                .unwrap()
                .config
                .duration,
            MIN_ANIMATION_DURATION
        );
        settings.set_config(
            Surface::Servers,
            Phase::Enter,
            AnimationConfig {
                duration: 65_535,
                easing: Easing::Elastic {
                    amplitude: 99.0,
                    period: 0.0,
                },
                ..AnimationConfig::default()
            },
        );
        let clamped = resolve(&settings, Surface::Servers, Phase::Enter).unwrap();
        assert_eq!(clamped.config.duration, MAX_ANIMATION_DURATION);
        assert_eq!(
            clamped.config.easing,
            Easing::Elastic {
                amplitude: 10.0,
                period: 0.1
            }
        );
    }

    #[test]
    fn accordion_phase_resolution_follows_meta_overrides() {
        let mut settings = Settings::default();
        // Messages' default slip keeps the accordion on both phases.
        let enter = resolve(&settings, Surface::Messages, Phase::Enter).unwrap();
        let exit = resolve(&settings, Surface::Messages, Phase::Exit).unwrap();
        assert!(enter.accordion && exit.accordion);
        assert_eq!(enter.accordion_pacing.as_ref().unwrap().duration, 200);
        assert_eq!(enter.spec.accordion, true);
        // Fade opts into the accordion meta preset: disabled on Messages
        // enter, re-enabled on Messages exit.
        settings.modules.get_mut(&Surface::Messages).unwrap().enter =
            Some(AnimationRef::preinstalled("fade"));
        settings.modules.get_mut(&Surface::Messages).unwrap().exit =
            Some(AnimationRef::preinstalled("fade"));
        let enter = resolve(&settings, Surface::Messages, Phase::Enter).unwrap();
        let exit = resolve(&settings, Surface::Messages, Phase::Exit).unwrap();
        assert!(!enter.accordion);
        assert_eq!(
            accordion_for(&settings, Surface::Messages, Phase::Enter),
            None
        );
        assert!(exit.accordion);
        assert_eq!(
            accordion_for(&settings, Surface::Messages, Phase::Exit)
                .unwrap()
                .duration,
            200
        );
        // Sidebars keep their 400 ms accordion when the module is on and lose
        // it when disabled.
        assert!(accordion_for(&settings, Surface::ThreadSidebar, Phase::Enter).is_some());
        settings
            .modules
            .get_mut(&Surface::ThreadSidebar)
            .unwrap()
            .enabled = false;
        assert_eq!(
            accordion_for(&settings, Surface::ThreadSidebar, Phase::Enter),
            None
        );
        assert_eq!(accordion(&settings, Surface::ThreadSidebar), None);
    }

    #[test]
    fn each_preset_style_builds_render_ready_specs() {
        // Fade.
        let fade = base_config(Surface::Popouts, Phase::Enter, "fade");
        let spec = AnimationStyle::Fade.spec(Surface::Popouts, Phase::Enter, &fade);
        assert_eq!(spec.opacity, Some((0.0, 1.0)));
        assert_eq!(
            AnimationStyle::Fade
                .spec(Surface::Popouts, Phase::Exit, &fade)
                .opacity,
            Some((1.0, 0.0))
        );
        // Slip: 5 px along direction, enter from +5 to 0, exit to -5 for
        // upwards; down exits to +5.
        let slip = base_config(Surface::Popouts, Phase::Enter, "slip");
        let spec = AnimationStyle::Slip.spec(Surface::Popouts, Phase::Enter, &slip);
        assert_eq!(
            spec.translate,
            Some(Translation::Pixels {
                axis: Axis::Y,
                from: 5.0,
                to: 0.0
            })
        );
        let slip_exit = base_config(Surface::Popouts, Phase::Exit, "slip");
        assert_eq!(
            AnimationStyle::Slip
                .spec(Surface::Popouts, Phase::Exit, &slip_exit)
                .translate,
            Some(Translation::Pixels {
                axis: Axis::Y,
                from: 0.0,
                to: 5.0
            })
        );
        // Slide: 100% translate, messages enters rightwards from -100%.
        let slide = base_config(Surface::Servers, Phase::Enter, "slide");
        assert_eq!(
            AnimationStyle::Slide
                .spec(Surface::Servers, Phase::Enter, &slide)
                .translate,
            Some(Translation::Percent {
                axis: Axis::Y,
                from_percent: 100.0,
                to_percent: 0.0
            })
        );
        let slide_msg = base_config(Surface::Messages, Phase::Enter, "slide");
        let spec = AnimationStyle::Slide.spec(Surface::Messages, Phase::Enter, &slide_msg);
        assert_eq!(
            spec.translate,
            Some(Translation::Percent {
                axis: Axis::X,
                from_percent: -100.0,
                to_percent: 0.0
            })
        );
        assert!(spec.overflow);
        // Scale: back out, forwards/backwards keyframes.
        let scale_exit = base_config(Surface::ContextMenu, Phase::Exit, "scale");
        let spec = AnimationStyle::Scale.spec(Surface::ContextMenu, Phase::Exit, &scale_exit);
        assert_eq!(spec.opacity, Some((1.0, 0.0)));
        assert_eq!(spec.scale, Some((1.0, 0.9)));
        let scale_enter = base_config(Surface::Popouts, Phase::Enter, "scale");
        assert_eq!(
            AnimationStyle::Scale
                .spec(Surface::Popouts, Phase::Enter, &scale_enter)
                .scale,
            Some((0.9, 1.0))
        );
        // Point.
        let point = base_config(Surface::Popouts, Phase::Enter, "point");
        let spec = AnimationStyle::Point.spec(Surface::Popouts, Phase::Enter, &point);
        assert_eq!(spec.scale, Some((0.0, 1.0)));
        assert_eq!(
            spec.translate,
            Some(Translation::Point {
                from_point: true,
                to_point: false
            })
        );
        // Blur.
        let blur = base_config(Surface::Popouts, Phase::Enter, "blur");
        let spec = AnimationStyle::Blur.spec(Surface::Popouts, Phase::Enter, &blur);
        assert_eq!(spec.blur_px, Some((12.0, 0.0)));
        assert_eq!(spec.opacity, Some((0.0, 1.0)));
        // Flip: horizontal maps to X, vertical to Y; exit backwards is -90.
        let flip = base_config(Surface::Popouts, Phase::Enter, "flip");
        let spec = AnimationStyle::Flip.spec(Surface::Popouts, Phase::Enter, &flip);
        assert_eq!(
            spec.rotation,
            Some(Rotation {
                axis: Axis::X,
                from_deg: -90.0,
                to_deg: 0.0
            })
        );
        assert_eq!(
            spec.perspective,
            Some(Perspective {
                factor: 1.75,
                min_px: 150.0
            })
        );
        let flip_sidebar = base_config(Surface::MembersSidebar, Phase::Enter, "flip");
        assert_eq!(
            AnimationStyle::Flip
                .spec(Surface::MembersSidebar, Phase::Enter, &flip_sidebar)
                .rotation
                .unwrap()
                .axis,
            Axis::Y
        );
        let flip_exit = base_config(Surface::Popouts, Phase::Exit, "flip");
        assert_eq!(
            AnimationStyle::Flip
                .spec(Surface::Popouts, Phase::Exit, &flip_exit)
                .rotation,
            Some(Rotation {
                axis: Axis::X,
                from_deg: 0.0,
                to_deg: -90.0
            })
        );
        // Out-of-bounds: edge fling with 20 px overshoot.
        let oob = base_config(Surface::Popouts, Phase::Exit, "outOfBounds");
        assert_eq!(
            AnimationStyle::OutOfBounds
                .spec(Surface::Popouts, Phase::Exit, &oob)
                .translate,
            Some(Translation::Edge {
                axis: Axis::Y,
                from_sign: 0.0,
                to_sign: 1.0,
                overshoot_px: 20.0
            })
        );
        // Circle: clip on reveal, opacity-only exit on switch modules.
        let circle = base_config(Surface::Popouts, Phase::Exit, "circle");
        let spec = AnimationStyle::Circle.spec(Surface::Popouts, Phase::Exit, &circle);
        assert_eq!(
            spec.clip,
            Some(ClipShape::Circle {
                position: Position::Center,
                from: ClipSize::Expanded,
                to: ClipSize::Collapsed
            })
        );
        assert_eq!(spec.z_index, Some(1));
        let circle_switch = base_config(Surface::Servers, Phase::Exit, "circle");
        let spec = AnimationStyle::Circle.spec(Surface::Servers, Phase::Exit, &circle_switch);
        assert_eq!(spec.clip, None);
        assert_eq!(spec.opacity, Some((1.0, 0.0)));
        // Circle Scale: forwards enters with the circle, exits with scale.
        let cs = base_config(Surface::Switch, Phase::Enter, "circleScale");
        let spec = AnimationStyle::CircleScale.spec(Surface::Switch, Phase::Enter, &cs);
        assert_eq!(spec.clip.is_some(), true);
        assert_eq!(spec.z_index, Some(2));
        let spec = AnimationStyle::CircleScale.spec(Surface::Switch, Phase::Exit, &cs);
        assert_eq!(spec.scale, Some((1.0, 1.1)));
        assert_eq!(spec.opacity, Some((1.0, 0.0)));
        let mut backwards = cs.clone();
        backwards.direction = Direction::Backwards;
        let spec = AnimationStyle::CircleScale.spec(Surface::Switch, Phase::Exit, &backwards);
        assert!(matches!(spec.clip, Some(ClipShape::Circle { .. })));
        // Drawer: position-derived translate + upstream curves, switch exit
        // uses the special clip polygon branch.
        let drawer = base_config(Surface::Servers, Phase::Enter, "drawer");
        let spec = AnimationStyle::Drawer.spec(Surface::Servers, Phase::Enter, &drawer);
        assert_eq!(
            spec.drawer,
            Some(DrawerSpec {
                position: Position::Center,
                switch_exit: false,
                translate_percent: 0.0,
                clip_y_percent: 50.0,
                transform_enter: DRAWER_TRANSFORM_ENTER,
                transform_exit: DRAWER_TRANSFORM_EXIT,
                clip_enter: DRAWER_CLIP_ENTER,
                clip_exit: DRAWER_CLIP_EXIT,
            })
        );
        let drawer_switch = base_config(Surface::Switch, Phase::Exit, "drawer");
        assert!(
            AnimationStyle::Drawer
                .spec(Surface::Switch, Phase::Exit, &drawer_switch)
                .drawer
                .unwrap()
                .switch_exit
        );
        // Wave: exit carries the four upstream timeline segments.
        let wave = base_config(Surface::Channels, Phase::Exit, "wave");
        let spec = AnimationStyle::Wave.spec(Surface::Channels, Phase::Exit, &wave);
        let segments = spec.wave.unwrap();
        assert_eq!(segments.len(), 4);
        let total: f32 = segments.iter().map(|segment| segment.fraction).sum();
        assert!((total - 1.0).abs() < 1e-6, "fractions sum to {total}");
        assert_eq!(segments[0].easing, WaveEase::InQuart);
        assert_eq!(segments[3].step, WaveStep::PathOut);
        assert_eq!(
            AnimationStyle::Wave
                .spec(Surface::Channels, Phase::Enter, &wave)
                .wave,
            None
        );
        // Backdrops.
        let solid = base_config(Surface::Backdrop, Phase::Enter, "backdropSolid");
        assert_eq!(
            AnimationStyle::BackdropSolid
                .spec(Surface::Backdrop, Phase::Enter, &solid)
                .backdrop,
            Some(BackdropEffect::Solid {
                light: false,
                from_alpha: 0.0,
                to_alpha: 0.7
            })
        );
        let mut light = solid.clone();
        light.variant = "light".into();
        assert!(matches!(
            AnimationStyle::BackdropSolid
                .spec(Surface::Backdrop, Phase::Enter, &light)
                .backdrop,
            Some(BackdropEffect::Solid { light: true, .. })
        ));
        let blur_bg = base_config(Surface::Backdrop, Phase::Enter, "backdropBlur");
        assert_eq!(
            AnimationStyle::BackdropBlur
                .spec(Surface::Backdrop, Phase::Enter, &blur_bg)
                .backdrop,
            Some(BackdropEffect::Blur {
                from_px: 0.0,
                to_px: 2.0
            })
        );
        let gray = base_config(Surface::Backdrop, Phase::Enter, "backdropGrayscale");
        assert_eq!(
            AnimationStyle::BackdropGrayscale
                .spec(Surface::Backdrop, Phase::Enter, &gray)
                .backdrop,
            Some(BackdropEffect::Grayscale { from: 0.0, to: 1.0 })
        );
    }

    #[test]
    fn config_json_matches_upstream_easing_and_surface_spelling() {
        let ease: Easing = serde_json::from_str(r#"{"type":"ease"}"#).unwrap();
        assert_eq!(ease, Easing::Ease);
        let quart: Easing = serde_json::from_str(r#"{"type":"ease","style":"quart"}"#).unwrap();
        assert_eq!(
            quart,
            Easing::Bezier {
                mode: BezierMode::InOut,
                style: EasingStyle::Quart
            }
        );
        let out: Easing =
            serde_json::from_str(r#"{"type":"ease","bezier":"out","style":"quart"}"#).unwrap();
        assert_eq!(
            out,
            Easing::Bezier {
                mode: BezierMode::Out,
                style: EasingStyle::Quart
            }
        );
        let back: Easing = serde_json::from_str(r#"{"type":"back"}"#).unwrap();
        assert_eq!(back, Easing::Back { overshoot: 1.7 });
        let elastic: Easing =
            serde_json::from_str(r#"{"type":"elastic","amplitude":2,"period":0.3}"#).unwrap();
        assert_eq!(
            elastic,
            Easing::Elastic {
                amplitude: 2.0,
                period: 0.3
            }
        );
        let steps: Easing = serde_json::from_str(r#"{"type":"steps","amount":5}"#).unwrap();
        assert_eq!(steps, Easing::Steps { amount: 5 });
        let encoded = serde_json::to_string(&quart).unwrap();
        assert!(encoded.contains(r#""type":"ease""#), "{encoded}");
        // Upstream configs spell the nested surfaces with their module keys.
        let settings: Settings = serde_json::from_str(
            r#"{
                "general": {"switchCooldownDuration": 1500},
                "modules": {
                    "modalsBackdrop": {"enabled": false},
                    "threadSidebarSwitch": {"enabled": false}
                },
                "configs": {
                    "switch:enter": {"duration": 333}
                }
            }"#,
        )
        .unwrap();
        assert_eq!(settings.general.switch_cooldown_duration, 1500);
        assert!(!settings.module(Surface::Backdrop).enabled);
        assert!(!settings.module(Surface::Switch).enabled);
        let mut enabled = settings.clone();
        enabled.modules.get_mut(&Surface::Switch).unwrap().enabled = true;
        assert_eq!(
            resolve(&enabled, Surface::Switch, Phase::Enter)
                .unwrap()
                .config
                .duration,
            333
        );
        // Older Dislarp spellings still deserialize through the aliases.
        let legacy: Settings = serde_json::from_str(
            r#"{"modules":{"backdrop":{"enabled":false},"switch":{"enabled":false}}}"#,
        )
        .unwrap();
        assert!(!legacy.module(Surface::Backdrop).enabled);
        assert!(!legacy.module(Surface::Switch).enabled);
        // Partial per-module configs merge over each surface's own defaults,
        // including upstream's null animation pointers.
        let partial: Settings = serde_json::from_str(
            r#"{
                "modules": {
                    "servers": {"enter": {"animationKey": "fade"}},
                    "membersSidebar": {
                        "enter": {"packSlug": null, "animationKey": null},
                        "exit": {"packSlug": null, "animationKey": null}
                    }
                }
            }"#,
        )
        .unwrap();
        let servers = partial.module(Surface::Servers);
        let enter = servers.enter.unwrap();
        assert_eq!(enter.animation_key, "fade");
        assert_eq!(enter.pack_slug, PREINSTALLED_SLUG);
        assert_eq!(
            servers.exit.unwrap().animation_key,
            "slide",
            "missing exit keeps the surface default"
        );
        assert!(partial.module(Surface::MembersSidebar).enter.is_none());
        assert_eq!(
            partial
                .module(Surface::Backdrop)
                .enter
                .unwrap()
                .animation_key,
            "backdropSolid"
        );
        // Easing::Ease actually samples upstream's default inOut sine curve.
        assert!((Easing::Ease.sample(0.25) - 0.146_446_6).abs() < 1e-4);
    }

    #[test]
    fn switch_request_matches_upstream_conflict_and_cooldown_semantics() {
        let settings = Settings::default();
        let base = Instant::now();
        let mut controller = Controller::new(settings);
        let first = controller.request_switch_at(Surface::Servers, Phase::Enter, base);
        let token = first.token().expect("first switch starts");
        assert!(first.started());
        assert_eq!(
            controller.active_switches(),
            vec![ActiveSwitch {
                surface: Surface::Servers,
                phase: Phase::Enter
            }]
        );
        // Opposite phase may coexist with an active switch.
        let second = controller.request_switch_at(
            Surface::Channels,
            Phase::Exit,
            base + Duration::from_millis(50),
        );
        assert!(second.started());
        assert_eq!(controller.active_switches().len(), 2);
        // Another enter conflicts with the active enter: upstream opens the
        // cooldown, cancels every active switch and refuses the request.
        let conflict = controller.request_switch_at(
            Surface::Settings,
            Phase::Enter,
            base + Duration::from_millis(100),
        );
        assert!(matches!(conflict, SwitchRequest::Cancelled { .. }));
        assert_eq!(conflict.retry_after_ms(), 1000);
        assert_eq!(conflict.conflicts().len(), 2);
        assert!(controller.active_switches().is_empty());
        assert!(controller.is_cooling(base + Duration::from_millis(100)));
        assert!(!controller.switch_ready());
        // A request during the cooldown is refused and refreshes the full
        // cooldown from that moment (base + 200 ms -> base + 1200 ms).
        let cooled = controller.request_switch_at(
            Surface::Channels,
            Phase::Enter,
            base + Duration::from_millis(200),
        );
        assert_eq!(
            cooled,
            SwitchRequest::Cooled {
                retry_after_ms: 1000
            }
        );
        assert!(controller.is_cooling(base + Duration::from_millis(1199)));
        assert_eq!(
            controller.cooldown_remaining(base + Duration::from_millis(1199)),
            Duration::from_millis(1)
        );
        assert!(!controller.is_cooling(base + Duration::from_millis(1200)));
        // Once the refreshed cooldown ends a new switch starts again.
        let restarted = controller.request_switch_at(
            Surface::Channels,
            Phase::Enter,
            base + Duration::from_millis(1200),
        );
        let token2 = restarted.token().expect("starts after cooldown");
        assert_ne!(token, token2);
        // Finishing releases the conflict slot.
        assert_eq!(
            controller.finish_switch(token2),
            Some(ActiveSwitch {
                surface: Surface::Channels,
                phase: Phase::Enter
            })
        );
        let again = controller.request_switch_at(
            Surface::Channels,
            Phase::Enter,
            base + Duration::from_millis(1250),
        );
        assert!(again.started(), "finished switch no longer conflicts");
        // Cooldown duration comes from the settings and clamps to 100..=2000.
        let mut short = Settings::default();
        short.general.switch_cooldown_duration = 50;
        assert_eq!(switch_cooldown_ms(&short), 100);
        short.general.switch_cooldown_duration = 9_000;
        assert_eq!(switch_cooldown_ms(&short), 2000);
        let mut short_controller = Controller::new(short);
        let start = Instant::now();
        assert!(
            short_controller
                .request_switch_at(Surface::Servers, Phase::Enter, start)
                .started()
        );
        let cancelled = short_controller.request_switch_at(
            Surface::Servers,
            Phase::Enter,
            start + Duration::from_millis(1),
        );
        assert_eq!(cancelled.retry_after_ms(), 2000);
    }
}
