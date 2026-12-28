//! Animated preview, sheen and brand art for the sign-in screen.
//!
//! The canvases here carry the "Quiet Orbit" sign-in art direction:
//!
//! * [`preview`] — the quiet stage: a soft violet halo breathing behind a
//!   rounded tile, the tile, a faint inner rim, the mark's own halo and the
//!   application mark itself. The tile, rim, halo and mark are composed in
//!   one rigid transform (a slow vertical float and a small breathing scale),
//!   so the mark always sits exactly at the centre of its tile and never
//!   slips, rocks or hangs relative to it. There are no orbits, satellites or
//!   speck dots: the tile, its halo and the card sheen carry the stage.
//! * [`sheen`] — the low-alpha diagonal band sweeping across the card
//!   (`sheen`, 9 s).
//! * [`brand`] — the static header mark: centred and axis-aligned, with no
//!   motion at all.
//!
//! The preview and sheen are pure functions of `phase` (seconds), so with
//! reduced motion the caller simply stops advancing `phase`; the module
//! itself keeps no animation state and owns no clock. Every pose is composed
//! at `phase = 0`: the tile is level and at rest, the halo is at full breath,
//! the breathing scale is 1 and the sheen is parked off the card.

use std::cell::RefCell;
use std::collections::HashMap;
use std::f32::consts::TAU;
use std::thread::LocalKey;

use dislarp_iced_kit::canvas as kit_canvas;
use iced::Color;
use iced::advanced::image::{FilterMethod, Handle};
use iced::border;
use iced::widget::canvas::{self, Path, Stroke};
use iced::{Element, Length, Point, Rectangle, Renderer, Size, Theme as IcedTheme, Vector, mouse};

/// The preview canvas, in logical pixels: the stage is centred on a 340×320
/// rectangle, which is the width the right-hand live-window column holds, so
/// the breathing halo is never clipped at the canvas corners.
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
const LOGO_HALO_OPACITY: f32 = 0.30;
/// How far the halo's breath dips from full at the middle of its period.
const HALO_DIP: f32 = 0.45;

/// The violet accent pair shared by the stage: the tile edge and the faint
/// inner rim drawn just inside it.
const RING_INK: [(u32, f32); 2] = [(0xc6a0f6, 0.56), (0x8a7bff, 0.66)];
/// How far inside the tile's edge the inner rim sits.
const TILE_RIM_INSET: f32 = 1.0;

/// The tile's halo breath (5 s) and the tile's float (6 s). The lift is a
/// calm ±6.5 px drift and the scale pulse is a 2.2% breath of the whole
/// tile-mark group, so the mark reads as alive without ever appearing to
/// slide or tilt inside its tile.
const TILE_PULSE_PERIOD: f32 = 5.0;
const FLOAT_PERIOD: f32 = 6.0;
const FLOAT_LIFT: f32 = 6.5;
/// The breathing scale swing of the tile-mark group at the bottom of the
/// halo's breath (the group is at scale 1 at full breath, `phase = 0`).
const TILE_PULSE_SCALE: f32 = 0.022;

/// The sheen's card corner radius and its gradient stops: a narrow, soft
/// band, violet-white at its 3.4% peak, easing in and out of the sweep.
const SHEEN_RADIUS: f32 = 22.0;
const SHEEN_STOP_START: f32 = 0.20;
const SHEEN_STOP_PEAK: f32 = 0.50;
const SHEEN_STOP_END: f32 = 0.72;
const SHEEN_SHINE_ALPHA: f32 = 0.034;
const SHEEN_TINT: u32 = 0xf2ecff;
const SHEEN_PERIOD: f32 = 9.0;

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

/// The tile's 1 px violet edge and its faint inner rim.
const TILE_EDGE: Color = ink(RING_INK[0].0, 0.30);
const TILE_RIM: Color = ink(RING_INK[1].0, 0.06);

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

/// The stage group's pose: its vertical offset `dy` (upward is negative) and
/// its uniform scale. The tile, rim, mark halo and mark are all drawn inside
/// this one transform, so the mark can never drift, tilt or hang relative to
/// its tile. The lift breathes over 6 s; the scale breathes with the halo
/// (1 at `phase = 0`, shrinking slightly at the bottom of the breath).
fn float_pose(phase: f32) -> (f32, f32) {
    let lift = float_p(phase);
    let dy = -FLOAT_LIFT * lift;
    let scale = 1.0 - TILE_PULSE_SCALE * (1.0 - halo_p(phase));
    (dy, scale)
}

/// Ease-in-out between 0 and 1, flat at both ends.
fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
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

/// Every path the preview draws, built once per thread: the tile, its
/// inner rim and the tile-local mark halo / mark rectangles. A frame only
/// translates and scales these, so the draw path builds no paths and
/// allocates nothing.
struct Stage {
    tile: Path,
    rim: Path,
    logo_bounds: Rectangle,
    halo_bounds: Rectangle,
}

thread_local! {
    static STAGE: RefCell<Option<Stage>> = const { RefCell::new(None) };
}

impl Stage {
    fn build() -> Self {
        let tile = Path::rounded_rectangle(
            Point::new(-TILE_SIZE / 2.0, -TILE_SIZE / 2.0),
            Size::new(TILE_SIZE, TILE_SIZE),
            border::Radius::from(TILE_CORNER_RADIUS),
        );
        let rim_size = TILE_SIZE - 2.0 * TILE_RIM_INSET;
        let rim_offset = -rim_size / 2.0;
        let rim = Path::rounded_rectangle(
            Point::new(rim_offset, rim_offset),
            Size::new(rim_size, rim_size),
            border::Radius::from(TILE_CORNER_RADIUS - TILE_RIM_INSET),
        );
        let logo_bounds = Rectangle::new(
            Point::new(-LOGO_SIZE / 2.0, -LOGO_SIZE / 2.0),
            Size::new(LOGO_SIZE, LOGO_SIZE),
        );
        let halo_side = logo_halo();
        let halo_bounds = Rectangle::new(
            Point::new(-halo_side / 2.0, -halo_side / 2.0),
            Size::new(halo_side, halo_side),
        );
        Self {
            tile,
            rim,
            logo_bounds,
            halo_bounds,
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

/// Preview column art: the quiet breathing tile, halo and mark.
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
        let (dy, group_scale) = float_pose(phase);
        let stage = Point::new(center.x, center.y + dy);

        // 1. The halo behind the tile: it breathes over 5 s, spreading from a
        //    35 px to a 65 px blur while its alpha rises a little. The sprite
        //    is baked at the 65 px peak, so every breath is a cheap downscale
        //    of one cached texture, never an upscale.
        let side = TILE_SIZE * group_scale + 2.0 * (TILE_SHADOW_REACH + TILE_SHADOW_SWING * halo);
        let glow_bounds = Rectangle::new(
            Point::new(stage.x - side / 2.0, stage.y - side / 2.0),
            Size::new(side, side),
        );
        frame.draw_image(
            glow_bounds,
            canvas::Image::new(glow_sprite(self.scale))
                .opacity(HALO_BASE_OPACITY + HALO_SWING_OPACITY * halo),
        );

        // 2. The tile group: tile, inner rim, mark halo and mark are all
        //    drawn in one transform, so the mark is locked to the centre of
        //    its tile at every phase: it can never rock, slip or hang beside
        //    the tile as the group floats and breathes.
        let logo = self.logo.clone();
        let sprite_scale = self.scale;
        with_stage(|stage_paths| {
            frame.with_save(|frame| {
                frame.translate(Vector::new(stage.x, stage.y));
                frame.scale(group_scale);

                // The tile: a rounded square with a diagonal gradient and a
                // 1 px violet edge, drawn as vector geometry so its slow
                // breathing scale costs a transform, not a new bitmap.
                let fill = canvas::gradient::Linear::new(
                    Point::new(-TILE_SIZE / 2.0, -TILE_SIZE / 2.0),
                    Point::new(TILE_SIZE / 2.0, TILE_SIZE / 2.0),
                )
                .add_stop(0.0, TILE_LIGHT)
                .add_stop(1.0, TILE_DARK);
                frame.fill(&stage_paths.tile, fill);
                frame.stroke(
                    &stage_paths.tile,
                    Stroke::default().with_width(1.0).with_color(TILE_EDGE),
                );
                // A faint inner rim: a single hairline just inside the edge
                // that reads as a soft bevel without any ornament.
                frame.stroke(
                    &stage_paths.rim,
                    Stroke::default().with_width(1.0).with_color(TILE_RIM),
                );

                // The mark's halo, then the mark itself: axis-aligned and
                // exactly centred in the tile-local frame.
                frame.draw_image(
                    stage_paths.halo_bounds,
                    canvas::Image::new(halo_sprite(sprite_scale)).opacity(LOGO_HALO_OPACITY * halo),
                );
                frame.draw_image(
                    stage_paths.logo_bounds,
                    canvas::Image::new(logo).filter_method(FilterMethod::Linear),
                );
            });
        });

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
        let (dy, scale) = float_pose(0.0);
        assert!(close(dy, 0.0, 1e-4));
        assert!(close(scale, 1.0, 1e-4));
        // At the top of the float the group is lifted the whole 6.5 px.
        assert!(close(float_pose(FLOAT_PERIOD / 2.0).0, -FLOAT_LIFT, 1e-4));
        for step in 0..200 {
            let phase = step as f32 * 0.071;
            let (dy, scale) = float_pose(phase);
            assert!((-FLOAT_LIFT..=0.0).contains(&dy), "dy={dy}");
            assert!(
                (1.0 - TILE_PULSE_SCALE * HALO_DIP..=1.0).contains(&scale),
                "scale={scale}"
            );
        }
    }

    #[test]
    fn golden_frame_is_composed_at_phase_zero() {
        // Level, at rest, full breath: the group is unscaled and unshifted.
        let (dy, scale) = float_pose(0.0);
        assert!(close(dy, 0.0, 1e-4) && close(scale, 1.0, 1e-4));
        assert!(close(halo_p(0.0), 1.0, 1e-4));
        // The sheen is parked off the card.
        assert!(close(sheen_dx(0.0), -1.1, 1e-4));
        assert!(!sheen_band_visible(1100.0, 520.0, sheen_dx(0.0)));
    }

    #[test]
    fn the_mark_fits_inside_the_tile_and_both_fit_the_stage() {
        assert!(close(TILE_SIZE, 138.0, 1e-4));
        assert!(close(LOGO_SIZE, 104.0, 1e-4));
        const {
            assert!(LOGO_SIZE < TILE_SIZE);
            // The mark has a comfortable margin to the tile edge on every side.
            assert!((TILE_SIZE - LOGO_SIZE) / 2.0 >= 12.0);
            assert!(TILE_SIZE / 2.0 + FLOAT_LIFT < PREVIEW_HEIGHT / 2.0);
            assert!(TILE_SIZE / 2.0 < PREVIEW_WIDTH / 2.0);
        }
        // The tile and mark share one positive scale: the mark stays inside
        // the tile at every phase of the breath.
        for step in 0..200 {
            let phase = step as f32 * 0.071;
            let (_, scale) = float_pose(phase);
            assert!(scale > 0.0);
            assert!(LOGO_SIZE * scale < TILE_SIZE * scale);
        }
    }

    #[test]
    fn tile_and_mark_share_one_rigid_transform() {
        // The mark's bounds are centred on the tile-local origin, exactly
        // like the tile path, so both inherit the same translate + scale.
        let stage = Stage::build();
        let tile_top_left = -TILE_SIZE / 2.0;
        let tile_center = tile_top_left + TILE_SIZE / 2.0;
        let logo_center = stage.logo_bounds.x + stage.logo_bounds.width / 2.0;
        assert!(close(tile_center, logo_center, 1e-5));
        let logo_center_y = stage.logo_bounds.y + stage.logo_bounds.height / 2.0;
        assert!(close(tile_center, logo_center_y, 1e-5));
        // The mark halo is concentric with the mark.
        let halo_center = stage.halo_bounds.x + stage.halo_bounds.width / 2.0;
        assert!(close(halo_center, logo_center, 1e-5));
        let halo_center_y = stage.halo_bounds.y + stage.halo_bounds.height / 2.0;
        assert!(close(halo_center_y, logo_center_y, 1e-5));
        assert_eq!(stage.halo_bounds.width, logo_halo());
        // The inner rim is inset by one pixel inside the tile.
        const {
            assert!(TILE_RIM_INSET > 0.0);
            assert!(TILE_CORNER_RADIUS > TILE_RIM_INSET);
        }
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
    fn poses_stay_finite_and_bounded_for_any_phase() {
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
            let (dy, scale) = float_pose(phase);
            assert!(dy.is_finite() && (-FLOAT_LIFT..=0.0).contains(&dy));
            assert!(
                scale.is_finite()
                    && (1.0 - TILE_PULSE_SCALE * HALO_DIP..=1.0 + 1e-6).contains(&scale)
            );
            let dx = sheen_dx(phase);
            assert!(dx.is_finite() && (-1.1..=1.1).contains(&dx));
        }
    }
}
