//! Animated preview, sheen and brand art for the sign-in screen.
//!
//! The three canvases here mirror the "Quiet Orbit" sign-in art direction:
//!
//! * [`preview`] — the living orrery: a breathing halo, two incommensurate
//!   rings (A is 13 s with two satellites half a period apart; B is 8.5 s,
//!   reversed, with one), each ring drawn in two halves so it passes behind
//!   the tile on its far side and in front of it on its near side, the softly
//!   floating tile, the axis-aligned mark at its centre, and a ring of slow
//!   specks twinkling around the stage.
//! * [`sheen`] — the low-alpha diagonal band sweeping across the card
//!   (`sheen`, 9 s).
//! * [`brand`] — the static header mark: centred and axis-aligned, with no
//!   motion at all.
//!
//! The preview and sheen are pure functions of `phase` (seconds), so with
//! reduced motion the caller simply stops advancing `phase`; the module
//! itself keeps no animation state and owns no clock. Every pose is composed
//! at `phase = 0`: the tile is level and at rest, the halo is at full breath,
//! each satellite sits on a ring vertex and the sheen is parked off the card.

use std::cell::RefCell;
use std::collections::HashMap;
use std::f32::consts::{PI, TAU};
use std::thread::LocalKey;

use dislarp_iced_kit::canvas as kit_canvas;
use iced::Color;
use iced::advanced::image::{FilterMethod, Handle};
use iced::border;
use iced::widget::canvas::{self, Path, Stroke, path::arc::Elliptical};
use iced::{
    Element, Length, Point, Radians, Rectangle, Renderer, Size, Theme as IcedTheme, Vector, mouse,
};

/// The preview canvas, in logical pixels: the orrery is centred on a 340×320
/// stage, which is the width the right-hand live-window column holds, so the
/// rings and specks are never clipped at the canvas corners.
const PREVIEW_WIDTH: f32 = 340.0;
const PREVIEW_HEIGHT: f32 = 320.0;

/// The tile behind the logo, its corner radius, and the logo over it.
const TILE_SIZE: f32 = 138.0;
const TILE_CORNER_RADIUS: f32 = 32.0;
const LOGO_SIZE: f32 = 104.0;
/// The tile's diagonal gradient (top-left lighter) and its 1 px edge.
const TILE_LIGHT: Color = Color::from_rgba8(0x35, 0x39, 0x55, 1.0);
const TILE_DARK: Color = Color::from_rgba8(0x24, 0x27, 0x3a, 1.0);

/// Half-size of the soft shadow behind the tile, in logical pixels, and how
/// much further it spreads at the fullest breath of the halo.
const TILE_SHADOW_REACH: f32 = 35.0;
const TILE_SHADOW_SWING: f32 = 30.0;
/// The tile halo's opacity at its dimmest and its swing up to full breath.
const HALO_BASE_OPACITY: f32 = 0.12;
const HALO_SWING_OPACITY: f32 = 0.13;
/// The glow behind the mark, at full breath.
const LOGO_HALO_OPACITY: f32 = 0.35;
/// How far the halo's breath dips from full at the middle of its period.
const HALO_DIP: f32 = 0.45;

/// Ring A: the long 13 s orbit.
const ORBIT_RADIUS_X: f32 = 78.0;
const ORBIT_RADIUS_Y: f32 = 29.0;
const ORBIT_TILT_DEG: f32 = -16.0;
const ORBIT_PERIOD: f32 = 13.0;
/// Ring B: the smaller, faster, reversed orbit. The direction's 46×17 ring
/// would sit wholly inside the 104 px mark and never be seen, so it is
/// widened just enough to clear the mark (and the 138 px tile) on both sides.
const ORBIT2_RADIUS_X: f32 = 76.0;
const ORBIT2_RADIUS_Y: f32 = 25.0;
const ORBIT2_TILT_DEG: f32 = 12.0;
const ORBIT2_PERIOD: f32 = 8.5;
const ORBIT2_REVERSE: bool = true;

/// The ring strokes: width, then `(rgb, alpha)` for ring A and ring B.
const RING_WIDTH: f32 = 1.0;
const RING_INK: [(u32, f32); 2] = [(0xc6a0f6, 0.56), (0x8a7bff, 0.66)];

/// A satellite's soft halo as a multiple of its core radius, and its alpha.
const SATELLITE_HALO_RATIO: f32 = 2.6;
const SATELLITE_HALO_ALPHA: f32 = 0.22;
/// How far inside the mark's edge a front arc or satellite ends, so the cut
/// is tucked under the mark instead of showing beside it.
const MARK_TUCK: f32 = 2.5;
/// How far outside the mark's box a front satellite fades up from nothing.
const SATELLITE_FADE: f32 = 7.0;

/// The tile's halo breath (5 s) and the tile's float (6 s): the lift and the
/// ± tilt of the tile. Calm enough to read as weightlessness, not bobbing.
const TILE_PULSE_PERIOD: f32 = 5.0;
const FLOAT_PERIOD: f32 = 6.0;
const FLOAT_LIFT: f32 = 6.5;
const FLOAT_TILT_DEG: f32 = 1.6;

/// The sheen's card corner radius and its gradient stops: a narrow, soft
/// band, violet-white at its 3.4% peak, easing in and out of the sweep.
const SHEEN_RADIUS: f32 = 22.0;
const SHEEN_STOP_START: f32 = 0.20;
const SHEEN_STOP_PEAK: f32 = 0.50;
const SHEEN_STOP_END: f32 = 0.72;
const SHEEN_SHINE_ALPHA: f32 = 0.034;
const SHEEN_TINT: u32 = 0xf2ecff;
const SHEEN_PERIOD: f32 = 9.0;

/// The speck field around the stage: count, the ring it is placed in (clear
/// of the tile's square even at the top of its float), how deep a speck dims
/// over its breath and how far it drifts.
const SPECK_COUNT: usize = 14;
const SPECK_INNER: f32 = 104.0;
const SPECK_OUTER: f32 = 152.0;
const SPECK_TWINKLE_DEPTH: f32 = 0.68;
const SPECK_DRIFT: f32 = 2.4;

/// Most baked sprites kept per cache before it starts again.
const SPRITE_CACHE_LIMIT: usize = 8;

/// A soft violet falloff, used behind the tile and behind the logo. Its
/// alpha is modulated by the `opacity` of the image it is drawn as.
const GLOW_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100" viewBox="0 0 100 100">
  <defs>
    <radialGradient id="glow" gradientUnits="userSpaceOnUse" cx="50" cy="50" r="50">
      <stop offset="0" stop-color="#664dff" stop-opacity="1"/>
      <stop offset="0.7" stop-color="#664dff" stop-opacity="0.7"/>
      <stop offset="1" stop-color="#664dff" stop-opacity="0"/>
    </radialGradient>
  </defs>
  <rect width="100" height="100" fill="url(#glow)"/>
</svg>"##;

// Baked glow and sheen sprites, keyed by the pixel size (and for the sheen,
// the card's logical size) they were drawn at.
thread_local! {
    static GLOW_SPRITES: RefCell<HashMap<u32, Handle>> = RefCell::new(HashMap::new());
    static SHEEN_SPRITES: RefCell<HashMap<(u32, u32, u32), Handle>> =
        RefCell::new(HashMap::new());
}

/// A colour from `0xRRGGBB` and an alpha in 0..=1.
const fn ink(rgb: u32, alpha: f32) -> Color {
    Color::from_rgba8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, alpha)
}

/// The tile's 1 px violet edge.
const TILE_EDGE: Color = ink(0xc6a0f6, 0.30);

/// The pixel size to bake a `logical`-pixel sprite at for `scale`.
fn bake_px(logical: f32, scale: f32) -> u32 {
    let scale = if scale.is_finite() {
        scale.clamp(0.1, 16.0)
    } else {
        1.0
    };
    (logical * scale).ceil().clamp(1.0, 2048.0) as u32
}

/// Returns the cached sprite for `px`, drawing it with `draw` the first
/// time. The caches are small and bounded; a resize just redraws.
fn cached(
    cache: &'static LocalKey<RefCell<HashMap<u32, Handle>>>,
    px: u32,
    draw: impl FnOnce() -> Handle,
) -> Handle {
    if let Some(found) = cache.with_borrow(|sprites| sprites.get(&px).cloned()) {
        return found;
    }
    let handle = draw();
    cache.with_borrow_mut(|sprites| {
        if sprites.len() >= SPRITE_CACHE_LIMIT {
            sprites.clear();
        }
        sprites.insert(px, handle.clone());
    });
    handle
}

/// The soft radial glow sprite at the densest size it is drawn: the tile's
/// shadow reaches `TILE_SHADOW_REACH + TILE_SHADOW_SWING` at full breath, so
/// every smaller breath is drawn by scaling this one down rather than
/// upscaling a smaller bake each frame.
fn glow_sprite(scale: f32) -> Handle {
    glow_sprite_at(
        TILE_SIZE + 2.0 * (TILE_SHADOW_REACH + TILE_SHADOW_SWING),
        scale,
    )
}

/// The glow behind the logo, baked at the halo's own size so the frame
/// draws it 1:1 instead of stretching the tile glow.
fn halo_sprite(scale: f32) -> Handle {
    glow_sprite_at(logo_halo(), scale)
}

/// The halo around the logo: 32 px of glow past each edge of the mark.
fn logo_halo() -> f32 {
    LOGO_SIZE + 64.0
}

/// A glow sprite baked at `logical` pixels times `scale`, cached per pixel
/// size.
fn glow_sprite_at(logical: f32, scale: f32) -> Handle {
    let px = bake_px(logical, scale);
    cached(&GLOW_SPRITES, px, || {
        kit_canvas::handle(kit_canvas::svg_drawn(GLOW_SVG, px))
    })
}

/// `0.5 - 0.5 cos(2π phase / period)`, clamped to 0..=1: the 0→1→0 wave
/// shared by every `ease-in-out infinite` keyframe pair.
fn breathe(phase: f32, period: f32) -> f32 {
    if !period.is_finite() || period <= 0.0 || !phase.is_finite() {
        return 0.0;
    }
    (0.5 - 0.5 * (TAU * phase / period).cos()).clamp(0.0, 1.0)
}

/// `halo`: 1 (full) at 0 s, dipped to `1 - HALO_DIP` at 2.5 s, full again at
/// 5 s. Phase 0 is the full-breath golden frame.
fn halo_p(phase: f32) -> f32 {
    1.0 - HALO_DIP * breathe(phase, TILE_PULSE_PERIOD)
}

/// `tileFloat`: 0 at rest, 1 at the top of the float, over 6 s.
fn float_p(phase: f32) -> f32 {
    breathe(phase, FLOAT_PERIOD)
}

/// The tile's float pose: its vertical offset `dy` (upward is negative) and
/// its tilt in degrees. The lift breathes over 6 s; the tilt rocks ±1.6° a
/// quarter period either side of rest, so the tile is level at the bottom
/// and the top of the float and at `phase = 0`.
fn float_pose(phase: f32) -> (f32, f32) {
    let lift = float_p(phase);
    let dy = -FLOAT_LIFT * lift;
    let tilt = if phase.is_finite() {
        FLOAT_TILT_DEG * (TAU * phase / FLOAT_PERIOD).sin()
    } else {
        0.0
    };
    (dy, tilt)
}

/// Ease-in-out between 0 and 1, flat at both ends.
fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The fraction of a turn (0..1) `phase` is through `period`, travelling in
/// `dir` (+1 clockwise, -1 counter-clockwise). One full period is 0 again.
fn turn(phase: f32, period: f32, dir: f32) -> f32 {
    if !phase.is_finite() || !period.is_finite() || period <= 0.0 || !dir.is_finite() {
        return 0.0;
    }
    (dir * phase / period).rem_euclid(1.0)
}

/// A point on an ellipse in its own frame.
fn ellipse_point(rx: f32, ry: f32, angle: f32) -> Point {
    Point::new(rx * angle.cos(), ry * angle.sin())
}

/// Rotates `point` clockwise on screen by `deg` degrees about the origin,
/// matching the canvas frame's own `rotate`.
fn rotate_deg(point: Point, deg: f32) -> Point {
    let (sin, cos) = deg.to_radians().sin_cos();
    Point::new(point.x * cos - point.y * sin, point.x * sin + point.y * cos)
}

/// An orbit ring: the ellipse a satellite rides and the ring is stroked on.
#[derive(Clone, Copy, Debug)]
struct Orbit {
    rx: f32,
    ry: f32,
    /// The resting tilt of the ring's major axis, clockwise on screen.
    tilt_deg: f32,
    /// Seconds for one full turn of its satellites.
    period: f32,
    /// +1 for clockwise travel in the ring's own frame, -1 for reversed.
    dir: f32,
}

/// The two rings of the orrery: no common period, and they run opposite
/// ways, so the pair never visibly repeats.
const ORBITS: [Orbit; 2] = [
    Orbit {
        rx: ORBIT_RADIUS_X,
        ry: ORBIT_RADIUS_Y,
        tilt_deg: ORBIT_TILT_DEG,
        period: ORBIT_PERIOD,
        dir: 1.0,
    },
    Orbit {
        rx: ORBIT2_RADIUS_X,
        ry: ORBIT2_RADIUS_Y,
        tilt_deg: ORBIT2_TILT_DEG,
        period: ORBIT2_PERIOD,
        dir: if ORBIT2_REVERSE { -1.0 } else { 1.0 },
    },
];

/// The smallest |sin| that counts as a satellite being on the far half; a
/// satellite exactly on a ring vertex (the golden frame) counts as near.
const SATELLITE_DEPTH_EPS: f32 = 1e-4;

impl Orbit {
    /// The ring ellipse's fixed rotation: its tilt. The ring itself never
    /// spins (a spinning ellipse is the same ellipse); its satellites travel.
    fn rotation(&self) -> Radians {
        Radians(self.tilt_deg.to_radians())
    }

    /// A satellite's angle in the ring's own frame (0..TAU), `delay` seconds
    /// behind the ring's start, travelling in the ring's direction.
    fn sat_angle(&self, phase: f32, delay: f32) -> f32 {
        TAU * turn(phase - delay, self.period, self.dir)
    }

    /// A satellite's point on the ellipse, before the ring's tilt.
    fn sat_local(&self, phase: f32, delay: f32) -> Point {
        ellipse_point(self.rx, self.ry, self.sat_angle(phase, delay))
    }

    /// A point of the ring ellipse at parameter `t`, tilted, relative to the
    /// orrery centre.
    fn ring_point(&self, t: f32) -> Point {
        rotate_deg(ellipse_point(self.rx, self.ry, t), self.tilt_deg)
    }

    /// A satellite's position on the stage, about `center`.
    fn sat_position(&self, center: Point, phase: f32, delay: f32) -> Point {
        let local = rotate_deg(self.sat_local(phase, delay), self.tilt_deg);
        Point::new(center.x + local.x, center.y + local.y)
    }

    /// Whether a satellite is on the far (upper) half of its orbit, behind
    /// the tile. The far half is the ring's own upper half, `t` in `π..TAU`,
    /// and the tilt keeps it on top of the screen.
    fn sat_behind(&self, phase: f32, delay: f32) -> bool {
        self.sat_angle(phase, delay).sin() < -SATELLITE_DEPTH_EPS
    }
}

/// A satellite: which ring it rides, how many seconds behind the ring's
/// start it sits, its core radius and its colour.
#[derive(Clone, Copy, Debug)]
struct Satellite {
    ring: usize,
    delay: f32,
    radius: f32,
    ink: u32,
}

/// Ring A carries two satellites half a period apart, ring B one.
const SATELLITES: [Satellite; 3] = [
    Satellite {
        ring: 0,
        delay: 0.0,
        radius: 4.4,
        ink: 0xe6cfff,
    },
    Satellite {
        ring: 0,
        delay: ORBIT_PERIOD / 2.0,
        radius: 3.0,
        ink: 0xcad3f5,
    },
    Satellite {
        ring: 1,
        delay: 0.0,
        radius: 3.4,
        ink: 0xf2e4ff,
    },
];

/// The mark's exclusion box, relative to the orrery centre: half the mark's
/// side less `MARK_TUCK`, so the cut front arc ends tucked under its edge.
fn mark_half() -> f32 {
    LOGO_SIZE / 2.0 - MARK_TUCK
}

/// Whether `point`, relative to the orrery centre, is clear of the mark's
/// exclusion box.
fn clears_mark(point: Point, half: f32) -> bool {
    point.x.abs() >= half || point.y.abs() >= half
}

/// 0 while `point` is inside the mark's box, 1 once it is `SATELLITE_FADE`
/// px clear of it: the soft edge a front satellite fades across as it passes
/// behind the mark.
fn mark_fade(point: Point, half: f32) -> f32 {
    let reach = point.x.abs().max(point.y.abs()) - half;
    if !reach.is_finite() {
        return 0.0;
    }
    smoothstep(reach / SATELLITE_FADE)
}

/// Most arcs the mark's box can cut a ring's front half into.
const FRONT_ARCS: usize = 3;
/// Samples the front half is walked in while looking for the mark's edges.
const FRONT_SAMPLES: usize = 96;

/// The parts of a ring's near (lower) half that stay outside the mark's
/// box: `(start, end)` angles in the ring's own frame, inside `0..=π`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct FrontArcs {
    spans: [(f32, f32); FRONT_ARCS],
    len: usize,
}

impl FrontArcs {
    fn spans(&self) -> &[(f32, f32)] {
        &self.spans[..self.len]
    }

    fn push(&mut self, start: f32, end: f32) {
        if self.len < FRONT_ARCS && end > start {
            self.spans[self.len] = (start, end);
            self.len += 1;
        }
    }
}

/// The sub-arcs of a ring's near half (parameter `0..=π`, the lower half in
/// the ring's own frame) that are clear of the mark's box. Walked in fixed
/// steps and bisected at each crossing; no allocation.
fn front_arcs(orbit: &Orbit, half: f32) -> FrontArcs {
    let visible = |t: f32| clears_mark(orbit.ring_point(t), half);
    let step = PI / FRONT_SAMPLES as f32;
    let mut arcs = FrontArcs::default();
    let mut prev_t = 0.0_f32;
    let mut prev = visible(0.0);
    let mut open = prev.then_some(0.0_f32);
    for i in 1..=FRONT_SAMPLES {
        let t = step * i as f32;
        let now = visible(t);
        if now != prev {
            let (mut lo, mut hi) = (prev_t, t);
            for _ in 0..12 {
                let mid = 0.5 * (lo + hi);
                if visible(mid) == prev {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            let crossing = 0.5 * (lo + hi);
            if now {
                open = Some(crossing);
            } else if let Some(start) = open.take() {
                arcs.push(start, crossing);
            }
        }
        prev_t = t;
        prev = now;
    }
    if let Some(start) = open {
        arcs.push(start, PI);
    }
    arcs
}

/// One speck of the stage's starfield: position, radius, base alpha, breath
/// period, delay and colour.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Speck {
    x: f32,
    y: f32,
    radius: f32,
    alpha: f32,
    period: f32,
    delay: f32,
    ink: u32,
}

/// Deterministic noise in 0..1: the same every run and every frame, so the
/// field is part of the composition and never reshuffles.
fn hash(n: u32) -> f32 {
    let x = (n as f32 * 127.1 + 311.7).sin() * 43758.5453;
    x - x.floor()
}

/// The stage's starfield: `SPECK_COUNT` specks spread round the tile in an
/// annulus that clears both the tile's square and the canvas edge.
fn speck_field() -> [Speck; SPECK_COUNT] {
    std::array::from_fn(|i| {
        let k = i as u32;
        let angle = TAU * (i as f32 + 0.5 + 0.7 * (hash(k * 3 + 1) - 0.5)) / SPECK_COUNT as f32;
        let reach = SPECK_INNER + (SPECK_OUTER - SPECK_INNER) * hash(k * 3 + 2);
        Speck {
            x: PREVIEW_WIDTH / 2.0 + reach * angle.cos(),
            y: PREVIEW_HEIGHT / 2.0 + reach * angle.sin(),
            radius: 0.7 + hash(k * 3 + 3).powi(2),
            alpha: 0.30 + 0.32 * hash(k * 7 + 1),
            period: 3.4 + 4.1 * hash(k * 11 + 1),
            delay: 6.0 * hash(k * 13 + 1),
            ink: if i % 4 == 0 { 0xc6a0f6 } else { 0xcad3f5 },
        }
    })
}

/// One 0→1→0 breath of a speck over its own period, delayed.
fn speck_wave(speck: &Speck, phase: f32) -> f32 {
    breathe(phase + speck.delay, speck.period)
}

/// A speck's opacity at `phase`: its base alpha, dimmed by
/// `SPECK_TWINKLE_DEPTH` at the bottom of its breath.
fn speck_alpha(speck: &Speck, phase: f32) -> f32 {
    (speck.alpha * (1.0 - SPECK_TWINKLE_DEPTH * speck_wave(speck, phase))).clamp(0.0, 1.0)
}

/// A speck's slow vertical drift, ±`SPECK_DRIFT / 2` px.
fn speck_dy(speck: &Speck, phase: f32) -> f32 {
    SPECK_DRIFT * (speck_wave(speck, phase) - 0.5)
}

/// `sheen`: the horizontal translation of the gradient band, as a
/// fraction of the card's width. Keyframes: `0%, 65%, 100%` at -110%,
/// `82%` at +110%, eased in and out of the peak.
fn sheen_dx(phase: f32) -> f32 {
    const HOLD: f32 = 0.65;
    const PEAK: f32 = 0.82;
    const REACH: f32 = 1.1;

    let t = if phase.is_finite() {
        (phase / SHEEN_PERIOD).rem_euclid(1.0)
    } else {
        0.0
    };
    let sweep = if t <= HOLD {
        0.0
    } else if t <= PEAK {
        smoothstep((t - HOLD) / (PEAK - HOLD))
    } else {
        1.0 - smoothstep((t - PEAK) / (1.0 - PEAK))
    };
    -REACH + 2.0 * REACH * sweep
}

/// The sheen's alpha at gradient position `t` along the 115° line: clear at
/// 20%, peak at 50%, clear again at 72%, with smooth shoulders either side
/// of the peak.
fn sheen_alpha(t: f32) -> f32 {
    if t <= SHEEN_STOP_START || t >= SHEEN_STOP_END {
        0.0
    } else if t < SHEEN_STOP_PEAK {
        SHEEN_SHINE_ALPHA
            * smoothstep((t - SHEEN_STOP_START) / (SHEEN_STOP_PEAK - SHEEN_STOP_START))
    } else {
        SHEEN_SHINE_ALPHA * smoothstep((SHEEN_STOP_END - t) / (SHEEN_STOP_END - SHEEN_STOP_PEAK))
    }
}

/// The horizontal extent `(min_x, max_x)` in the band's local coordinates
/// over which the gradient has any alpha, across the card's full height.
/// Used to skip a frame's draw once the band has slid clear of the card.
fn sheen_band_x_span(width: f32, height: f32) -> (f32, f32) {
    let angle = 115.0_f32.to_radians();
    let (ux, uy) = (angle.sin(), -angle.cos());
    let length = width * ux.abs() + height * uy.abs();
    let (cx, cy) = (width / 2.0, height / 2.0);
    let x_at = |t: f32, y: f32| cx + (t - 0.5) * length / ux - (y - cy) * uy / ux;
    // x grows with t and shrinks with y (uy is positive), so the span
    // reaches its minimum at the lower edge and its maximum at the top.
    (x_at(SHEEN_STOP_START, height), x_at(SHEEN_STOP_END, 0.0))
}

/// Whether the translated band can touch the card at all, `dx` being the
/// fraction of the card width it is shifted by.
fn sheen_band_visible(width: f32, height: f32, dx: f32) -> bool {
    let (min_x, max_x) = sheen_band_x_span(width, height);
    let shift = dx * width;
    shift + max_x > 0.0 && shift + min_x < width
}

/// The gradient position of a point in a `width`×`height` card, measured
/// along the 115° line through its centre.
fn sheen_t(width: f32, height: f32, x: f32, y: f32) -> f32 {
    let angle = 115.0_f32.to_radians();
    let (ux, uy) = (angle.sin(), -angle.cos());
    let length = width * ux.abs() + height * uy.abs();
    let (cx, cy) = (width / 2.0, height / 2.0);
    0.5 + ((x - cx) * ux + (y - cy) * uy) / length
}

/// Anti-aliased coverage of the rounded card rectangle at physical pixel
/// `(px, py)`, matching [`kit_canvas::Canvas::rounded`].
fn rounded_coverage(px: u32, py: u32, width: u32, height: u32, radius: f32) -> f32 {
    let (w, h) = (width as f32, height as f32);
    let radius = radius.min(w / 2.0).min(h / 2.0);
    let (cx, cy) = (w / 2.0, h / 2.0);
    let (hw, hh) = (w / 2.0 - radius, h / 2.0 - radius);
    let x = px as f32 + 0.5 - cx;
    let y = py as f32 + 0.5 - cy;
    let dx = (x.abs() - hw).max(0.0);
    let dy = (y.abs() - hh).max(0.0);
    let distance = (dx * dx + dy * dy).sqrt() + (x.abs() - hw).max(y.abs() - hh).min(0.0) - radius;
    (0.5 - distance).clamp(0.0, 1.0)
}

/// Bakes the sheen band for a `width`×`height` card at `scale`: a
/// transparent raster containing the 115° gradient (violet-white at 3.4%
/// alpha at its peak) clipped to the card's rounded corners.
fn bake_sheen(width: f32, height: f32, scale: f32) -> Handle {
    let px_w = bake_px(width, scale);
    let px_h = bake_px(height, scale);
    let mut canvas = kit_canvas::Canvas::new(px_w, px_h);
    let scale_px = (px_w as f32 / width + px_h as f32 / height) / 2.0;
    let radius = SHEEN_RADIUS * scale_px;

    for py in 0..px_h {
        let y = (py as f32 + 0.5) * height / px_h as f32;
        for px in 0..px_w {
            let x = (px as f32 + 0.5) * width / px_w as f32;
            let alpha = sheen_alpha(sheen_t(width, height, x, y));
            if alpha <= 0.0 {
                continue;
            }
            let coverage = rounded_coverage(px, py, px_w, px_h, radius);
            if coverage <= 0.0 {
                continue;
            }
            canvas.over(px, py, kit_canvas::Ink(SHEEN_TINT, alpha), coverage);
        }
    }
    kit_canvas::handle(canvas)
}

/// The sheen band raster for `(width, height, scale)`, baked once and
/// cached; per frame only the already-rasterised band is blitted.
fn sheen_sprite(width: f32, height: f32, scale: f32) -> Handle {
    let key = (width.to_bits(), height.to_bits(), scale.to_bits());
    if let Some(found) = SHEEN_SPRITES.with_borrow(|sprites| sprites.get(&key).cloned()) {
        return found;
    }
    let handle = bake_sheen(width, height, scale);
    SHEEN_SPRITES.with_borrow_mut(|sprites| {
        if sprites.len() >= SPRITE_CACHE_LIMIT {
            sprites.clear();
        }
        sprites.insert(key, handle.clone());
    });
    handle
}

/// One ring's near-half paths: one per arc the mark's box leaves.
struct FrontPaths {
    arcs: [Option<Path>; FRONT_ARCS],
}

/// Every path the preview draws, built once per thread: the tile outline,
/// both rings' far halves and mark-cut near halves, the speck dots and a unit
/// circle the satellites are scaled from. A frame only moves, scales and
/// recolours these, so the draw path builds no paths and allocates nothing.
struct Stage {
    tile: Path,
    ring_back: [Path; 2],
    ring_front: [FrontPaths; 2],
    specks: [Path; SPECK_COUNT],
    field: [Speck; SPECK_COUNT],
    unit_circle: Path,
}

thread_local! {
    static STAGE: RefCell<Option<Stage>> = const { RefCell::new(None) };
}

impl Stage {
    fn build() -> Self {
        let half = mark_half();
        let ring_back = ORBITS.map(|orbit| {
            Path::new(|path| {
                path.ellipse(Elliptical {
                    center: Point::ORIGIN,
                    radii: Vector::new(orbit.rx, orbit.ry),
                    rotation: Radians(0.0),
                    start_angle: Radians(PI),
                    end_angle: Radians(TAU),
                });
            })
        });
        let ring_front = ORBITS.map(|orbit| {
            let spans = front_arcs(&orbit, half);
            let mut arcs = [None, None, None];
            for (slot, &(start, end)) in arcs.iter_mut().zip(spans.spans()) {
                *slot = Some(Path::new(|path| {
                    path.ellipse(Elliptical {
                        center: Point::ORIGIN,
                        radii: Vector::new(orbit.rx, orbit.ry),
                        rotation: Radians(0.0),
                        start_angle: Radians(start),
                        end_angle: Radians(end),
                    });
                }));
            }
            FrontPaths { arcs }
        });
        let field = speck_field();
        let specks = field.map(|speck| Path::circle(Point::new(speck.x, speck.y), speck.radius));
        let tile = Path::rounded_rectangle(
            Point::new(-TILE_SIZE / 2.0, -TILE_SIZE / 2.0),
            Size::new(TILE_SIZE, TILE_SIZE),
            border::Radius::from(TILE_CORNER_RADIUS),
        );
        Self {
            tile,
            ring_back,
            ring_front,
            specks,
            field,
            unit_circle: Path::circle(Point::ORIGIN, 1.0),
        }
    }
}

/// Runs `draw` with the thread's cached stage, building it on first use.
fn with_stage<R>(draw: impl FnOnce(&Stage) -> R) -> R {
    STAGE.with_borrow_mut(|slot| {
        let stage = slot.get_or_insert_with(Stage::build);
        draw(stage)
    })
}

/// Preview column art: the orrery's rings, tile, mark and specks.
pub fn preview<'a, Message: 'a>(phase: f32, scale: f32, logo: Handle) -> Element<'a, Message> {
    canvas::Canvas::new(PreviewArt { phase, scale, logo })
        .width(Length::Fixed(PREVIEW_WIDTH))
        .height(Length::Fixed(PREVIEW_HEIGHT))
        .into()
}

/// Sheen sweeping across the sign-in card.
pub fn sheen<'a, Message: 'a>(phase: f32, scale: f32) -> Element<'a, Message> {
    canvas::Canvas::new(Sheen { phase, scale })
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

/// Header brand mark, static: centred, axis-aligned and drawn once.
pub fn brand<'a, Message: 'a>(
    _phase: f32,
    _scale: f32,
    logo: Handle,
    size: f32,
) -> Element<'a, Message> {
    canvas::Canvas::new(BrandArt { logo, size })
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .into()
}

/// The preview canvas widget: the phase, pixel-density scale and mark logo
/// come in with the widget each frame.
struct PreviewArt {
    phase: f32,
    scale: f32,
    logo: Handle,
}

/// One ring's stroke, by ring index.
fn ring_stroke(index: usize) -> Stroke<'static> {
    let (rgb, alpha) = RING_INK[index];
    Stroke::default()
        .with_width(RING_WIDTH)
        .with_color(ink(rgb, alpha))
}

/// A satellite at `at`: a soft halo at `SATELLITE_HALO_RATIO` times the core
/// radius and the core itself, both vector circles scaled from the cached
/// unit circle, faded by `visibility` (the mark's edge fade on the near half).
fn draw_satellite(
    frame: &mut canvas::Frame,
    unit: &Path,
    at: Point,
    satellite: Satellite,
    visibility: f32,
) {
    if visibility <= 0.0 {
        return;
    }
    let core = ink(satellite.ink, 1.0);
    frame.with_save(|frame| {
        frame.translate(Vector::new(at.x, at.y));
        frame.scale(satellite.radius * SATELLITE_HALO_RATIO);
        frame.fill(
            unit,
            Color {
                a: SATELLITE_HALO_ALPHA * visibility,
                ..core
            },
        );
    });
    frame.with_save(|frame| {
        frame.translate(Vector::new(at.x, at.y));
        frame.scale(satellite.radius);
        frame.fill(
            unit,
            Color {
                a: visibility,
                ..core
            },
        );
    });
}

impl<Message> canvas::Program<Message> for PreviewArt {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &IcedTheme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let center = frame.center();
        let phase = self.phase;
        let halo = halo_p(phase);
        let (dy, tilt_deg) = float_pose(phase);
        let orrery = Point::new(center.x, center.y + dy);
        let half = mark_half();

        // 1. The halo behind the tile: it breathes over 5 s, spreading from a
        //    35 px to a 65 px blur while its alpha rises a little. The sprite
        //    is baked at the 65 px peak, so every breath is a cheap downscale
        //    of one cached texture, never an upscale.
        let side = TILE_SIZE + 2.0 * (TILE_SHADOW_REACH + TILE_SHADOW_SWING * halo);
        let glow_bounds = Rectangle::new(
            Point::new(orrery.x - side / 2.0, orrery.y - side / 2.0),
            Size::new(side, side),
        );
        frame.draw_image(
            glow_bounds,
            canvas::Image::new(glow_sprite(self.scale))
                .opacity(HALO_BASE_OPACITY + HALO_SWING_OPACITY * halo),
        );

        with_stage(|stage| {
            // 2. The specks around the stage: a slow twinkle and a drift of a
            //    pixel or two, all placed clear of the tile's square.
            for (speck, path) in stage.field.iter().zip(stage.specks.iter()) {
                let alpha = speck_alpha(speck, phase);
                if alpha <= 0.0 {
                    continue;
                }
                frame.with_save(|frame| {
                    frame.translate(Vector::new(0.0, speck_dy(speck, phase)));
                    frame.fill(path, ink(speck.ink, alpha));
                });
            }

            // 3. The far halves of both rings and every satellite on them,
            //    drawn before the tile: the tile hides whatever crosses its
            //    face, so a ring passes behind it and comes out the other side.
            for (index, orbit) in ORBITS.iter().enumerate() {
                let stroke = ring_stroke(index);
                frame.with_save(|frame| {
                    frame.translate(Vector::new(center.x, center.y));
                    frame.rotate(orbit.rotation());
                    frame.stroke(&stage.ring_back[index], stroke);
                });
            }
            for satellite in SATELLITES {
                let orbit = &ORBITS[satellite.ring];
                if orbit.sat_behind(phase, satellite.delay) {
                    let at = orbit.sat_position(center, phase, satellite.delay);
                    draw_satellite(&mut frame, &stage.unit_circle, at, satellite, 1.0);
                }
            }

            // 4. The tile: a rounded square with a diagonal gradient and a 1 px
            //    violet edge, drawn as vector geometry, so its slow ±1.6° tilt
            //    costs a transform rather than a rotated bitmap.
            frame.with_save(|frame| {
                frame.translate(Vector::new(orrery.x, orrery.y));
                frame.rotate(Radians(tilt_deg.to_radians()));
                let fill = canvas::gradient::Linear::new(
                    Point::new(-TILE_SIZE / 2.0, -TILE_SIZE / 2.0),
                    Point::new(TILE_SIZE / 2.0, TILE_SIZE / 2.0),
                )
                .add_stop(0.0, TILE_LIGHT)
                .add_stop(1.0, TILE_DARK);
                frame.fill(&stage.tile, fill);
                frame.stroke(
                    &stage.tile,
                    Stroke::default().with_width(1.0).with_color(TILE_EDGE),
                );
            });

            // 5. The near halves of both rings and the satellites on them,
            //    drawn over the tile. The part of each ring that would cross
            //    the mark is cut where it meets the mark's edge, and a near
            //    satellite fades as it slips under it, so a front ring never
            //    draws over the logo: it slides behind it.
            for (index, orbit) in ORBITS.iter().enumerate() {
                let stroke = ring_stroke(index);
                frame.with_save(|frame| {
                    frame.translate(Vector::new(center.x, center.y));
                    frame.rotate(orbit.rotation());
                    for arc in stage.ring_front[index].arcs.iter().flatten() {
                        frame.stroke(arc, stroke);
                    }
                });
            }
            for satellite in SATELLITES {
                let orbit = &ORBITS[satellite.ring];
                if !orbit.sat_behind(phase, satellite.delay) {
                    let at = orbit.sat_position(center, phase, satellite.delay);
                    let offset = Point::new(at.x - center.x, at.y - center.y);
                    let fade = mark_fade(offset, half);
                    draw_satellite(&mut frame, &stage.unit_circle, at, satellite, fade);
                }
            }
        });

        // 6. The mark's halo and the mark itself, floating with the tile and
        //    axis-aligned: no rotation, so it is never resampled through an
        //    angle and stays crisp at the centre of the orrery.
        let halo_side = logo_halo();
        let halo_bounds = Rectangle::new(
            Point::new(orrery.x - halo_side / 2.0, orrery.y - halo_side / 2.0),
            Size::new(halo_side, halo_side),
        );
        frame.draw_image(
            halo_bounds,
            canvas::Image::new(halo_sprite(self.scale)).opacity(LOGO_HALO_OPACITY * halo),
        );

        let logo_bounds = Rectangle::new(
            Point::new(orrery.x - LOGO_SIZE / 2.0, orrery.y - LOGO_SIZE / 2.0),
            Size::new(LOGO_SIZE, LOGO_SIZE),
        );
        frame.draw_image(
            logo_bounds,
            canvas::Image::new(self.logo.clone()).filter_method(FilterMethod::Linear),
        );

        vec![frame.into_geometry()]
    }
}

/// The sheen overlay: one cached diagonal band sliding across the card.
struct Sheen {
    phase: f32,
    scale: f32,
}

impl<Message> canvas::Program<Message> for Sheen {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &IcedTheme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let (width, height) = (bounds.width, bounds.height);

        if width > 0.0 && height > 0.0 {
            let dx = sheen_dx(self.phase);
            if sheen_band_visible(width, height, dx) {
                let band = sheen_sprite(width, height, self.scale);
                frame.with_clip(Rectangle::with_size(bounds.size()), |frame| {
                    frame.translate(Vector::new(dx * width, 0.0));
                    frame.draw_image(
                        Rectangle::new(Point::ORIGIN, Size::new(width, height)),
                        canvas::Image::new(band).filter_method(FilterMethod::Linear),
                    );
                });
            }
        }

        vec![frame.into_geometry()]
    }
}

/// The static header brand.
struct BrandArt {
    logo: Handle,
    size: f32,
}

/// The brand's draw rectangle: centred on `center`, axis-aligned, with no
/// phase term at all. `phase` is kept in the signature so tests can state
/// plainly that the geometry does not move with it.
fn brand_bounds(_phase: f32, center: Point, size: f32) -> Rectangle {
    Rectangle::new(
        Point::new(center.x - size / 2.0, center.y - size / 2.0),
        Size::new(size, size),
    )
}

impl<Message> canvas::Program<Message> for BrandArt {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &IcedTheme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let center = frame.center();
        let logo_bounds = brand_bounds(0.0, center, self.size);

        // No animation, no rotation: the brand is a small raster drawn at
        // its physical size, so Nearest lets the compositor copy it 1:1
        // instead of bilinearly resampling it.
        frame.draw_image(
            logo_bounds,
            canvas::Image::new(self.logo.clone()).filter_method(FilterMethod::Nearest),
        );

        vec![frame.into_geometry()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32, tolerance: f32) -> bool {
        (a - b).abs() <= tolerance
    }

    fn stage_center() -> Point {
        Point::new(PREVIEW_WIDTH / 2.0, PREVIEW_HEIGHT / 2.0)
    }

    #[test]
    fn halo_breathes_from_full_to_just_over_half() {
        assert!(close(halo_p(0.0), 1.0, 1e-4));
        assert!(close(halo_p(TILE_PULSE_PERIOD / 2.0), 1.0 - HALO_DIP, 1e-4));
        assert!(close(halo_p(TILE_PULSE_PERIOD), 1.0, 1e-4));
        for step in 0..120 {
            let p = halo_p(step as f32 * 0.11);
            assert!((1.0 - HALO_DIP..=1.0).contains(&p), "halo={p}");
        }
    }

    #[test]
    fn tile_float_is_calm_and_level_at_rest() {
        assert!(close(float_p(0.0), 0.0, 1e-4));
        assert!(close(float_p(FLOAT_PERIOD / 2.0), 1.0, 1e-4));
        assert!(close(float_p(FLOAT_PERIOD), 0.0, 1e-4));
        let (dy, tilt) = float_pose(0.0);
        assert!(close(dy, 0.0, 1e-4));
        assert!(close(tilt, 0.0, 1e-4));
        // At the top of the float the tile is lifted the whole 6.5 px, and it
        // rocks to ±1.6° a quarter period either side of rest.
        assert!(close(float_pose(FLOAT_PERIOD / 2.0).0, -FLOAT_LIFT, 1e-4));
        assert!(close(
            float_pose(FLOAT_PERIOD / 4.0).1,
            FLOAT_TILT_DEG,
            1e-4
        ));
        assert!(close(
            float_pose(3.0 * FLOAT_PERIOD / 4.0).1,
            -FLOAT_TILT_DEG,
            1e-4
        ));
        for step in 0..200 {
            let phase = step as f32 * 0.071;
            let (dy, tilt) = float_pose(phase);
            assert!((-FLOAT_LIFT..=0.0).contains(&dy), "dy={dy}");
            assert!(
                (-FLOAT_TILT_DEG..=FLOAT_TILT_DEG).contains(&tilt),
                "tilt={tilt}"
            );
        }
    }

    #[test]
    fn the_two_rings_are_incommensurate_and_opposed() {
        assert!(close(ORBIT_PERIOD, 13.0, 1e-4));
        assert!(close(ORBIT2_PERIOD, 8.5, 1e-4));
        assert!(ORBIT2_REVERSE);
        assert_eq!(ORBITS[0].dir, 1.0);
        assert_eq!(ORBITS[1].dir, -1.0);
        // Ring B is the smaller ring in both radii.
        assert!(ORBITS[1].rx < ORBITS[0].rx);
        assert!(ORBITS[1].ry < ORBITS[0].ry);
        // The two periods share no whole-number ratio, so the pair never
        // comes back to the same pose.
        assert_ne!(ORBIT_PERIOD * 2.0, ORBIT2_PERIOD * 3.0);
    }

    #[test]
    fn satellites_ride_their_ring_and_wrap_at_their_period() {
        for orbit in ORBITS {
            for delay in [0.0_f32, 3.25] {
                for step in 0..=24 {
                    let phase = step as f32 * orbit.period / 24.0;
                    let p = orbit.sat_local(phase, delay);
                    let on = (p.x / orbit.rx).powi(2) + (p.y / orbit.ry).powi(2);
                    assert!(close(on, 1.0, 1e-4), "on={on}");
                }
                // One full period later it is back where it started.
                let start = orbit.sat_local(0.0, delay);
                let wrapped = orbit.sat_local(orbit.period, delay);
                assert!(close(start.x, wrapped.x, 1e-3) && close(start.y, wrapped.y, 1e-3));
                // The angle always wraps into 0..TAU.
                for step in 0..100 {
                    let angle = orbit.sat_angle(step as f32 * 0.37, delay);
                    assert!((0.0..TAU).contains(&angle), "angle={angle}");
                }
            }
        }
    }

    #[test]
    fn ring_b_runs_the_other_way() {
        let a = ORBITS[0];
        let b = ORBITS[1];
        // A quarter of the way round: ring A is on its lower vertex, ring B
        // (reversed) on its upper one.
        let a_local = a.sat_local(ORBIT_PERIOD / 4.0, 0.0);
        assert!(close(a_local.x, 0.0, 1e-3) && close(a_local.y, a.ry, 1e-3));
        let b_local = b.sat_local(ORBIT2_PERIOD / 4.0, 0.0);
        assert!(close(b_local.x, 0.0, 1e-3) && close(b_local.y, -b.ry, 1e-3));
    }

    #[test]
    fn ring_a_carries_two_satellites_half_a_period_apart() {
        let orbit = ORBITS[0];
        let [first, second, third] = SATELLITES;
        assert_eq!(first.ring, 0);
        assert_eq!(second.ring, 0);
        assert_eq!(third.ring, 1);
        assert!(close(second.delay, ORBIT_PERIOD / 2.0, 1e-4));
        for step in 0..24 {
            let phase = step as f32 * 0.7;
            let one = orbit.sat_local(phase, first.delay);
            let two = orbit.sat_local(phase, second.delay);
            // Opposite sides of the ring, so they never bunch up.
            assert!(close(one.x, -two.x, 1e-3) && close(one.y, -two.y, 1e-3));
        }
    }

    #[test]
    fn satellites_change_sides_half_a_period_apart() {
        for orbit in ORBITS {
            for delay in [0.0_f32, 6.5] {
                // A quarter period in, the satellite is on its near vertex if
                // the ring runs forward, its far one if it runs reversed.
                let quarter = orbit.sat_behind(delay + orbit.period / 4.0, delay);
                assert_eq!(quarter, orbit.dir < 0.0);
                assert_eq!(
                    orbit.sat_behind(delay + 3.0 * orbit.period / 4.0, delay),
                    orbit.dir > 0.0
                );
                // Half a period later is always the other side of the ring.
                for step in 0..40 {
                    let phase = delay + 0.41 + step as f32 * 0.29;
                    // Skip the instant a satellite crosses a ring vertex, where
                    // the side test has a hairline dead band either side.
                    if orbit.sat_angle(phase, delay).sin().abs() < 1e-2 {
                        continue;
                    }
                    assert_ne!(
                        orbit.sat_behind(phase, delay),
                        orbit.sat_behind(phase + orbit.period / 2.0, delay)
                    );
                }
            }
        }
    }

    #[test]
    fn front_arcs_stop_at_the_mark() {
        let half = mark_half();
        assert!(half < LOGO_SIZE / 2.0);
        // The expected cuts, from where each tilted ellipse crosses the
        // mark's exclusion box on its near half.
        let expected = [
            [(0.0_f32, 0.960_f32), (2.394, PI)],
            [(0.0, 0.774), (2.228, PI)],
        ];
        for (index, orbit) in ORBITS.iter().enumerate() {
            let arcs = front_arcs(orbit, half);
            assert_eq!(arcs.len, 2, "ring {index} cut into {} arcs", arcs.len);
            let spans = arcs.spans();
            assert_eq!(spans.len(), 2);
            for (span, want) in spans.iter().zip(expected[index]) {
                assert!(
                    close(span.0, want.0, 0.01),
                    "start={} want={}",
                    span.0,
                    want.0
                );
                assert!(
                    close(span.1, want.1, 0.01),
                    "end={} want={}",
                    span.1,
                    want.1
                );
            }
            for &(start, end) in spans {
                // The cut lands on the mark's edge...
                for edge in [start, end] {
                    if edge <= 0.001 || (edge - PI).abs() <= 0.001 {
                        // The ring's own vertex: the span starts where the
                        // ring leaves the tile's side, not at a cut.
                        continue;
                    }
                    let p = orbit.ring_point(edge);
                    let reach = p.x.abs().max(p.y.abs());
                    assert!(close(reach, half, 0.05), "edge={edge} reach={reach}");
                }
                // ...and every point inside a span clears the mark.
                for step in 1..30 {
                    let t = start + (end - start) * step as f32 / 30.0;
                    assert!(
                        clears_mark(orbit.ring_point(t), half - 0.05),
                        "ring {index} arc point at t={t} sits on the mark"
                    );
                }
            }
            // The gap between the two spans is the part hidden by the mark.
            let gap = spans[0].1 + (spans[1].0 - spans[0].1) * 0.5;
            assert!(!clears_mark(orbit.ring_point(gap), half + 0.05));
        }
    }

    #[test]
    fn golden_frame_is_composed_at_phase_zero() {
        // Level tile at rest, halo at full breath.
        let (dy, tilt) = float_pose(0.0);
        assert!(close(dy, 0.0, 1e-4) && close(tilt, 0.0, 1e-4));
        assert!(close(halo_p(0.0), 1.0, 1e-4));
        // Every satellite sits on a ring vertex, in front, clear of the mark.
        let center = stage_center();
        for satellite in SATELLITES {
            let orbit = &ORBITS[satellite.ring];
            let local = orbit.sat_local(0.0, satellite.delay);
            assert!(close(local.y, 0.0, 1e-3), "local={local:?}");
            assert!(close(local.x.abs(), orbit.rx, 1e-3));
            assert!(!orbit.sat_behind(0.0, satellite.delay));
            let at = orbit.sat_position(center, 0.0, satellite.delay);
            let offset = Point::new(at.x - center.x, at.y - center.y);
            assert!(close(mark_fade(offset, mark_half()), 1.0, 1e-4));
        }
        // The sheen is parked off the card.
        assert!(close(sheen_dx(0.0), -1.1, 1e-4));
        assert!(!sheen_band_visible(1100.0, 520.0, sheen_dx(0.0)));
        // Every speck is lit to at least a third of its base alpha.
        for speck in speck_field() {
            let alpha = speck_alpha(&speck, 0.0);
            assert!(alpha >= speck.alpha * (1.0 - SPECK_TWINKLE_DEPTH) - 1e-6);
            assert!(alpha <= speck.alpha + 1e-6);
        }
    }

    #[test]
    fn satellites_stay_inside_the_stage() {
        let center = stage_center();
        for satellite in SATELLITES {
            let orbit = &ORBITS[satellite.ring];
            let halo = satellite.radius * SATELLITE_HALO_RATIO;
            let reach = orbit.rx.hypot(orbit.ry) + halo;
            assert!(reach < PREVIEW_HEIGHT / 2.0, "reach={reach}");
            assert!(reach < PREVIEW_WIDTH / 2.0, "reach={reach}");
            for step in 0..120 {
                let phase = step as f32 * 0.41;
                let at = orbit.sat_position(center, phase, satellite.delay);
                assert!(at.x - halo >= 0.0 && at.x + halo <= PREVIEW_WIDTH);
                assert!(at.y - halo >= 0.0 && at.y + halo <= PREVIEW_HEIGHT);
            }
        }
    }

    #[test]
    fn the_mark_fits_inside_the_tile_and_both_fit_the_stage() {
        assert!(close(TILE_SIZE, 138.0, 1e-4));
        assert!(close(LOGO_SIZE, 104.0, 1e-4));
        assert!(LOGO_SIZE < TILE_SIZE);
        assert!(TILE_SIZE / 2.0 + FLOAT_LIFT < PREVIEW_HEIGHT / 2.0);
        assert!(TILE_SIZE / 2.0 < PREVIEW_WIDTH / 2.0);
        // The mark's exclusion box is smaller than the mark, so the cut ring
        // ends tucked under its edge rather than beside it.
        assert!(mark_half() < LOGO_SIZE / 2.0);
        // Both rings reach past the tile's sides and past the mark, so their
        // far halves are visible either side of the tile.
        for orbit in ORBITS {
            let tip = orbit.ring_point(0.0);
            assert!(tip.x.abs() > TILE_SIZE / 2.0, "tip={tip:?}");
            assert!(tip.x.abs() > mark_half(), "tip={tip:?}");
            assert!(tip.y.abs() < mark_half(), "tip={tip:?}");
        }
    }

    #[test]
    fn specks_sit_around_the_stage_and_clear_the_tile() {
        let field = speck_field();
        assert_eq!(field.len(), SPECK_COUNT);
        let (cx, cy) = (PREVIEW_WIDTH / 2.0, PREVIEW_HEIGHT / 2.0);
        let drift = SPECK_DRIFT / 2.0;
        for (index, speck) in field.iter().enumerate() {
            assert!(
                (0.7..=1.7).contains(&speck.radius),
                "radius={}",
                speck.radius
            );
            assert!(speck.x - speck.radius > 0.0 && speck.x + speck.radius < PREVIEW_WIDTH);
            assert!(speck.y - speck.radius - drift > 0.0);
            assert!(speck.y + speck.radius + drift < PREVIEW_HEIGHT);
            // Clear of the tile's square, even at the top of its float.
            let clear_x = (speck.x - cx).abs() >= TILE_SIZE / 2.0 + speck.radius;
            let clear_y = (speck.y - cy).abs() >= TILE_SIZE / 2.0 + FLOAT_LIFT + speck.radius;
            assert!(
                clear_x || clear_y,
                "speck {index} at ({}, {}) sits on the tile",
                speck.x,
                speck.y
            );
            assert!(
                (3.4..=7.5).contains(&speck.period),
                "period={}",
                speck.period
            );
            assert!((0.0..=6.0).contains(&speck.delay), "delay={}", speck.delay);
            assert_eq!(speck.ink, if index % 4 == 0 { 0xc6a0f6 } else { 0xcad3f5 });
        }
    }

    #[test]
    fn specks_twinkle_within_their_base_alpha() {
        for speck in speck_field() {
            let mut dimmest = f32::MAX;
            let mut brightest = 0.0_f32;
            for step in 0..240 {
                let phase = step as f32 * 0.083;
                let alpha = speck_alpha(&speck, phase);
                assert!((0.0..=speck.alpha).contains(&alpha), "alpha={alpha}");
                dimmest = dimmest.min(alpha);
                brightest = brightest.max(alpha);
                let dy = speck_dy(&speck, phase);
                assert!(
                    (-SPECK_DRIFT / 2.0..=SPECK_DRIFT / 2.0).contains(&dy),
                    "dy={dy}"
                );
            }
            assert!(close(brightest, speck.alpha, 0.05), "brightest={brightest}");
            assert!(
                close(dimmest, speck.alpha * (1.0 - SPECK_TWINKLE_DEPTH), 0.05),
                "dimmest={dimmest}"
            );
        }
    }

    #[test]
    fn the_speck_field_is_deterministic() {
        assert_eq!(speck_field(), speck_field());
    }

    #[test]
    fn sheen_dx_follows_the_keyframes() {
        let width = 1100.0_f32;
        // 0%, 65% and 100% hold at -110% of the card width.
        assert!(close(sheen_dx(0.0), -1.1, 1e-4));
        assert!(close(sheen_dx(0.65 * SHEEN_PERIOD), -1.1, 1e-4));
        assert!(close(sheen_dx(1.0 * SHEEN_PERIOD), -1.1, 1e-4));
        // The peak at 82% reaches +110%.
        assert!(close(sheen_dx(0.82 * SHEEN_PERIOD), 1.1, 1e-3));
        // The sweep segment is monotone and stays inside the range.
        let mut previous = sheen_dx(0.65 * SHEEN_PERIOD);
        for step in 1..=17 {
            let t = 0.65 + 0.17 * step as f32 / 17.0;
            let dx = sheen_dx(t * SHEEN_PERIOD);
            assert!(dx >= previous - 1e-5, "dx went backwards at {t}");
            assert!((-1.1..=1.1).contains(&dx), "dx={dx}");
            previous = dx;
        }
        // Return segment heads back towards the hold.
        let back = sheen_dx(0.91 * SHEEN_PERIOD);
        assert!(back < 1.1 && back > -1.1, "back={back}");
        // And the band translates by the fraction of the card width.
        assert!(close(
            sheen_dx(0.82 * SHEEN_PERIOD) * width,
            1.1 * width,
            1.0
        ));
    }

    #[test]
    fn sheen_alpha_matches_the_gradient_stops() {
        assert!(close(sheen_alpha(0.0), 0.0, 1e-6));
        assert!(close(sheen_alpha(SHEEN_STOP_START), 0.0, 1e-6));
        assert!(close(sheen_alpha(SHEEN_STOP_PEAK), SHEEN_SHINE_ALPHA, 1e-6));
        assert!(close(sheen_alpha(SHEEN_STOP_END), 0.0, 1e-6));
        assert!(close(sheen_alpha(1.0), 0.0, 1e-6));
        // Smooth shoulders at half height either side of the peak.
        assert!(close(sheen_alpha(0.35), SHEEN_SHINE_ALPHA / 2.0, 1e-6));
        assert!(close(sheen_alpha(0.61), SHEEN_SHINE_ALPHA / 2.0, 1e-6));
        // No frame of the band is brighter than the peak, and it rises to the
        // peak then falls away.
        let mut previous = 0.0_f32;
        for step in 0..=50 {
            let t = step as f32 / 100.0;
            let alpha = sheen_alpha(t);
            assert!((0.0..=SHEEN_SHINE_ALPHA + 1e-6).contains(&alpha));
            assert!(
                alpha >= previous - 1e-6,
                "alpha fell before the peak at {t}"
            );
            previous = alpha;
        }
        let mut previous = SHEEN_SHINE_ALPHA;
        for step in 50..=100 {
            let t = step as f32 / 100.0;
            let alpha = sheen_alpha(t);
            assert!(alpha <= previous + 1e-6, "alpha rose after the peak at {t}");
            previous = alpha;
        }
    }

    #[test]
    fn sheen_is_skipped_once_the_band_leaves_the_card() {
        let (width, height) = (1100.0_f32, 520.0_f32);
        // Held off the left and right edges of its sweep.
        assert!(!sheen_band_visible(width, height, -1.1));
        assert!(!sheen_band_visible(width, height, 1.1));
        // Across the card there is always a frame where it shows.
        assert!(sheen_band_visible(width, height, 0.0));
        assert!(sheen_band_visible(width, height, 0.5));
        assert!(sheen_band_visible(width, height, -0.5));
    }

    #[test]
    fn sheen_bake_is_cached_and_has_the_peak_alpha_at_its_centre() {
        let (width, height) = (120.0_f32, 80.0_f32);
        let first = sheen_sprite(width, height, 1.0);
        let second = sheen_sprite(width, height, 1.0);
        assert_eq!(first.id(), second.id(), "sheen band was baked twice");
        // The band is transparent in the corners, and brightest where the
        // diagonal crosses the centre.
        let Handle::Rgba {
            width: px_w,
            height: px_h,
            pixels,
            ..
        } = first
        else {
            panic!("sheen bake should be an RGBA handle");
        };
        assert_eq!((px_w, px_h), (120, 80));
        let alpha = |x: u32, y: u32| pixels[((y * px_w + x) * 4 + 3) as usize];
        assert_eq!(alpha(0, 0), 0);
        assert_eq!(alpha(px_w - 1, px_h - 1), 0);
        assert!(
            alpha(px_w / 2, px_h / 2) >= 8,
            "centre={}",
            alpha(px_w / 2, px_h / 2)
        );
    }

    #[test]
    fn brand_geometry_is_independent_of_phase() {
        let center = Point::new(24.0, 24.0);
        let neutral = brand_bounds(0.0, center, 48.0);
        assert_eq!(
            neutral,
            Rectangle::new(Point::new(0.0, 0.0), Size::new(48.0, 48.0))
        );
        for phase in [0.0_f32, 0.37, 1.0, 2.0, 4.0] {
            let bounds = brand_bounds(phase, center, 48.0);
            assert_eq!(bounds.x, neutral.x);
            assert_eq!(bounds.y, neutral.y);
            assert_eq!(bounds.width, neutral.width);
            assert_eq!(bounds.height, neutral.height);
        }
    }

    #[test]
    fn sprite_bakes_cover_their_largest_draw_size() {
        // The tile glow is baked at its fullest breath, so no frame upscales
        // it; every breath in 0..=1 fits inside that bake.
        let glow = TILE_SIZE + 2.0 * (TILE_SHADOW_REACH + TILE_SHADOW_SWING);
        assert!(close(glow, 268.0, 1e-4));
        for step in 0..=20 {
            let halo = 1.0 - HALO_DIP * step as f32 / 20.0;
            let side = TILE_SIZE + 2.0 * (TILE_SHADOW_REACH + TILE_SHADOW_SWING * halo);
            assert!(side <= glow + 1e-4, "side={side}");
        }
        // The logo halo is baked at its own draw size, not the tile's.
        assert!(close(logo_halo(), 168.0, 1e-4));
        assert!(logo_halo() < glow);
        // And each bake follows the pixel density exactly.
        for scale in [1.0_f32, 1.25, 1.5, 2.0] {
            assert_eq!(bake_px(glow, scale), (glow * scale).ceil() as u32);
            assert_eq!(
                bake_px(logo_halo(), scale),
                (logo_halo() * scale).ceil() as u32
            );
        }
        // Nonsense densities still give a drawable sprite: zero clamps up
        // to a tenth of a pixel per point, and a non-finite scale falls
        // back to 1:1.
        assert_eq!(bake_px(glow, 0.0), (glow * 0.1).ceil() as u32);
        assert_eq!(bake_px(glow, f32::NAN), glow as u32);
        assert_eq!(bake_px(glow, f32::INFINITY), glow as u32);
    }

    #[test]
    fn front_arcs_stay_under_the_logo_while_the_tile_floats() {
        let half = mark_half();
        // The lowest edge the axis-aligned logo can have relative to the
        // orrery centre while the tile floats upward inside the rings.
        let logo_cover = LOGO_SIZE / 2.0 - FLOAT_LIFT;
        assert!(logo_cover > 0.0);
        for (index, orbit) in ORBITS.iter().enumerate() {
            for &(start, end) in front_arcs(orbit, half).spans() {
                for step in 0..=60 {
                    let t = start + (end - start) * step as f32 / 60.0;
                    let p = orbit.ring_point(t);
                    // Never inside the mark's cut box...
                    assert!(
                        p.x.abs() >= half - 0.05 || p.y.abs() >= half - 0.05,
                        "ring {index} front arc at t={t} lies on the mark"
                    );
                    // ...and where the arc crosses the logo's width it is
                    // covered by the logo at every point of the float.
                    if p.x.abs() < LOGO_SIZE / 2.0 {
                        assert!(
                            p.y.abs() <= logo_cover,
                            "ring {index} front arc at t={t} peeks out at {p:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn mark_fade_is_zero_inside_the_mark_and_full_clear_of_it() {
        let half = mark_half();
        assert_eq!(mark_fade(Point::new(0.0, 0.0), half), 0.0);
        assert_eq!(mark_fade(Point::new(half - 1e-3, half - 1e-3), half), 0.0);
        assert_eq!(mark_fade(Point::new(half + SATELLITE_FADE, 0.0), half), 1.0);
        assert_eq!(
            mark_fade(Point::new(0.0, -(half + SATELLITE_FADE)), half),
            1.0
        );
        assert!(close(
            mark_fade(Point::new(half + SATELLITE_FADE / 2.0, 0.0), half),
            0.5,
            1e-4
        ));
        // Monotone across the fade band on both axes.
        let mut previous = 0.0_f32;
        for step in 0..=20 {
            let d = half + SATELLITE_FADE * step as f32 / 20.0;
            let horizontal = mark_fade(Point::new(d, 4.0), half);
            let vertical = mark_fade(Point::new(4.0, -d), half);
            assert!((0.0..=1.0).contains(&horizontal));
            assert!((0.0..=1.0).contains(&vertical));
            assert!(horizontal >= previous - 1e-6 && vertical >= previous - 1e-6);
            previous = horizontal.min(vertical);
        }
        // Nonsense coordinates never light a satellite up.
        assert_eq!(mark_fade(Point::new(f32::NAN, 0.0), half), 0.0);
    }

    #[test]
    fn poses_stay_finite_and_bounded_for_any_phase() {
        let half = mark_half();
        let nasty = [
            0.0_f32,
            0.017,
            -3.3,
            -1000.0,
            1.0e6,
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
        ];
        for &phase in &nasty {
            let halo = halo_p(phase);
            assert!(halo.is_finite() && (1.0 - HALO_DIP..=1.0).contains(&halo));
            let (dy, tilt) = float_pose(phase);
            assert!(dy.is_finite() && (-FLOAT_LIFT..=0.0).contains(&dy));
            assert!(tilt.is_finite() && (-FLOAT_TILT_DEG..=FLOAT_TILT_DEG).contains(&tilt));
            let dx = sheen_dx(phase);
            assert!(dx.is_finite() && (-1.1..=1.1).contains(&dx));
            for orbit in ORBITS {
                let angle = orbit.sat_angle(phase, 0.0);
                assert!(angle.is_finite() && (0.0..TAU).contains(&angle));
                let at = orbit.sat_position(stage_center(), phase, 0.0);
                assert!(at.x.is_finite() && at.y.is_finite());
                let p = orbit.ring_point(angle);
                assert!(p.x.is_finite() && p.y.is_finite());
            }
            for speck in speck_field() {
                let alpha = speck_alpha(&speck, phase);
                assert!(
                    alpha.is_finite() && (0.0..=speck.alpha + 1e-6).contains(&alpha),
                    "alpha={alpha}"
                );
                let dy = speck_dy(&speck, phase);
                assert!(
                    dy.is_finite() && (-SPECK_DRIFT / 2.0..=SPECK_DRIFT / 2.0).contains(&dy),
                    "dy={dy}"
                );
            }
            let fade = mark_fade(Point::new(phase, phase), half);
            assert!(fade.is_finite() && (0.0..=1.0).contains(&fade));
        }
    }

    #[test]
    fn the_three_satellites_never_leave_the_stage_dark_for_long() {
        // A satellite is hidden when it is behind the tile's square on its
        // far half, or inside the mark's box on its near half. The two ring
        // periods share a 221 s combined cycle; walk it in 5 ms steps.
        let period = ORBIT_PERIOD * 17.0;
        assert!(close(period, ORBIT2_PERIOD * 26.0, 1e-3));
        let tile_half = TILE_SIZE / 2.0;
        let half = mark_half();
        let visible = |satellite: &Satellite, phase: f32| {
            let orbit = &ORBITS[satellite.ring];
            let center = stage_center();
            let at = orbit.sat_position(center, phase, satellite.delay);
            let offset = Point::new(at.x - center.x, at.y - center.y);
            if orbit.sat_behind(phase, satellite.delay) {
                // The tile floats by `dy` while the satellites stay centred.
                let dy = float_pose(phase).0;
                offset.x.abs() >= tile_half || (offset.y - dy).abs() >= tile_half
            } else {
                mark_fade(offset, half) > 0.0
            }
        };
        let samples = 44_200;
        let mut hidden = [0usize; SATELLITES.len()];
        let mut longest_hidden = [0usize; SATELLITES.len()];
        let mut all_hidden = 0usize;
        let mut longest_all = 0usize;
        for step in 0..samples {
            let phase = period * step as f32 / samples as f32;
            let mut any = false;
            for (index, satellite) in SATELLITES.iter().enumerate() {
                if visible(satellite, phase) {
                    hidden[index] = 0;
                    any = true;
                } else {
                    hidden[index] += 1;
                    longest_hidden[index] = longest_hidden[index].max(hidden[index]);
                }
            }
            if any {
                all_hidden = 0;
            } else {
                all_hidden += 1;
                longest_all = longest_all.max(all_hidden);
            }
        }
        let step_s = period / samples as f32;
        for (index, &run) in longest_hidden.iter().enumerate() {
            assert!(
                run as f32 * step_s <= 5.1,
                "satellite {index} hidden for {:.2}s",
                run as f32 * step_s
            );
        }
        // The three satellites cover each other's occlusions: no beat leaves
        // the stage without a satellite for longer than a few seconds.
        assert!(
            longest_all as f32 * step_s <= 3.3,
            "all satellites hidden for {:.2}s",
            longest_all as f32 * step_s
        );
    }
}
