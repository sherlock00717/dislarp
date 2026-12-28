//! Animated ambient background for the sign-in screen.
//!
//! The backdrop is a dark violet cosmic scene: a base wash, masked grid,
//! contour rings, corner grids, two soft corner blobs with their glow and
//! two orbs. All of it is static, so it is rasterised from SVG once per
//! window size and pixel density, composited into a single opaque
//! full-window picture, and copied onto the frame 1:1.
//!
//! The living layer is drawn every frame as soft vector aurora ribbons
//! under the canvas transform. tiny-skia rasterises vectors with
//! anti-aliasing at sub-pixel positions, so their motion is continuous at
//! any speed instead of stepping a whole device pixel at a time the way
//! translating a cached raster does, and there is no per-frame bilinear
//! resampling of large sprites. The two layers are separate canvases
//! stacked by [`ambient`] so the ribbons draw over the baked backdrop.
//!
//! There are no dot, speck or sparkle decorations in the scene: the
//! backdrop is a calm wash of soft gradients and drifting aurora only.
//!
//! Everything is a pure function of `phase` (seconds): with reduced motion
//! the caller stops advancing the clock and the scene rests.

use std::cell::RefCell;
use std::f32::consts::{SQRT_2, TAU};
use std::fmt::Write as _;
use std::time::Instant;

use dislarp_iced_kit::canvas::{Canvas, handle as canvas_handle, svg_handle};
use dislarp_iced_kit::renderer::gpu;
use iced::advanced::image::Handle;
use iced::widget::canvas;
use iced::widget::canvas::Path;
use iced::widget::stack;
use iced::{Color, Element, Length, Point, Rectangle, Renderer, Size, Theme as IcedTheme, mouse};

/// Advances a scene clock by the time since the last tick. A clock that has
/// not ticked yet starts at `now` without moving.
pub fn advance(elapsed: &mut f32, last: &mut Option<Instant>, now: Instant) {
    if let Some(previous) = *last {
        let step = now.saturating_duration_since(previous).as_secs_f32();
        // A long pause (sleep, hidden window) does not jump the scene.
        *elapsed += step.min(0.25);
    }
    *last = Some(now);
}

/// Full-window ambient background behind the sign-in page.
pub fn ambient<'a, Message: 'a>(phase: f32, scale: f32) -> Element<'a, Message> {
    let phase = if phase.is_finite() { phase } else { 0.0 };
    stack![
        canvas(Backdrop { scale })
            .width(Length::Fill)
            .height(Length::Fill),
        canvas(Living { phase })
            .width(Length::Fill)
            .height(Length::Fill),
    ]
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

// ---------------------------------------------------------------------------
// Motion helpers.
// ---------------------------------------------------------------------------

/// A colour from `0xRRGGBB` and an alpha, clamped to valid canvas colour
/// bounds.
fn ink(rgb: u32, alpha: f32) -> Color {
    let alpha = if alpha.is_finite() {
        alpha.clamp(0.0, 1.0)
    } else {
        0.0
    };
    Color::from_rgba(
        ((rgb >> 16) & 0xff) as f32 / 255.0,
        ((rgb >> 8) & 0xff) as f32 / 255.0,
        (rgb & 0xff) as f32 / 255.0,
        alpha,
    )
}

// ---------------------------------------------------------------------------
// Layout constants (logical CSS pixels).
// ---------------------------------------------------------------------------

const BLOB_TOP: (f32, f32) = (760.0, 620.0);
const BLOB_BOTTOM: (f32, f32) = (850.0, 520.0);
/// Room around a blob sprite for its outer glow (`0 30px 90px`).
const BLOB_PAD: f32 = 120.0;
/// Resting rotations of the two blobs, baked into their sprite SVGs.
const BLOB_TOP_ROTATION: f32 = -9.0;
const BLOB_BOTTOM_ROTATION: f32 = -8.0;
const CONTOUR_TOP: (f32, f32) = (780.0, 330.0);
const CONTOUR_BOTTOM: (f32, f32) = (760.0, 300.0);
const CORNER: (f32, f32) = (260.0, 220.0);
const ORB_ONE: f32 = 180.0;
const ORB_TWO: f32 = 90.0;
/// The outer glow is soft enough to rasterise at a quarter of the
/// resolution and stretch back up once into the blob sprite: a full-size
/// blur filter would stall the first frame for hundreds of milliseconds.
const GLOW_SCALE: f32 = 0.25;

// Living layer tuning.
/// (vertical fraction, amplitude fraction, wavelength fraction, speed, shift)
const RIBBONS: [(f32, f32, f32, f32, f32); 3] = [
    (0.13, 0.045, 1.05, 0.21, 0.4),
    (0.52, 0.038, 0.86, -0.16, 2.1),
    (0.87, 0.045, 1.22, 0.18, 4.0),
];
const AURORA_STEPS: usize = 16;

// ---------------------------------------------------------------------------
// Baked backdrop: one static full-window picture.
// ---------------------------------------------------------------------------

/// The key of a baked backdrop: its width, height and pixel density.
type BackdropKey = (u32, u32, u32);

thread_local! {
    static BACKDROPS: RefCell<Vec<(BackdropKey, Handle)>> = const { RefCell::new(Vec::new()) };
}

/// Device pixels per logical unit for baking, kept sane.
fn baked_scale(scale: f32) -> f32 {
    if scale.is_finite() && scale > 0.0 {
        scale.clamp(0.5, 4.0)
    } else {
        1.0
    }
}

/// The logical size at which a baked handle lands 1:1 on the renderer's
/// pixels: its pixel size divided by the bake scale. `fallback` is used
/// when the handle is not an in-memory raster.
fn fitted(handle: &Handle, fallback: (f32, f32), scale: f32) -> (f32, f32) {
    match handle {
        Handle::Rgba { width, height, .. } if scale.is_finite() && scale > 0.0 => {
            (*width as f32 / scale, *height as f32 / scale)
        }
        _ => fallback,
    }
}

/// The top-left corner and native size of a sprite centred on `(cx, cy)`.
fn centered(
    handle: &Handle,
    cx: f32,
    cy: f32,
    fallback: (f32, f32),
    scale: f32,
) -> (f32, f32, f32, f32) {
    let (width, height) = fitted(handle, fallback, scale);
    (cx - width / 2.0, cy - height / 2.0, width, height)
}

/// A handle's pixels as premultiplied BGRA: the CPU's format already, the
/// GPU's straight RGBA premultiplied and swapped back here.
fn to_premultiplied_bgra(pixels: &[u8], on_gpu: bool) -> Vec<u8> {
    if !on_gpu {
        return pixels.to_vec();
    }
    let mut out = vec![0u8; pixels.len()];
    for (dst, src) in out
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(pixels.as_chunks::<4>().0)
    {
        let [r, g, b, a] = [src[0], src[1], src[2], src[3]];
        let scale = |channel: u8| ((u32::from(channel) * u32::from(a) + 127) / 255) as u8;
        *dst = [scale(b), scale(g), scale(r), a];
    }
    out
}

/// A handle's premultiplied BGRA pixels and size.
fn premultiplied(handle: &Handle) -> Option<(u32, u32, Vec<u8>)> {
    let Handle::Rgba {
        width,
        height,
        pixels,
        ..
    } = handle
    else {
        return None;
    };
    Some((*width, *height, to_premultiplied_bgra(pixels, gpu())))
}

/// Lays premultiplied `source` over opaque premultiplied `target` at
/// `(left, top)` in device pixels, scaled by `opacity`.
#[allow(
    clippy::too_many_arguments,
    reason = "two raster sizes and the paste position"
)]
fn composite(
    target: &mut [u8],
    tw: u32,
    th: u32,
    source: &[u8],
    sw: u32,
    sh: u32,
    left: i32,
    top: i32,
    opacity: f32,
) {
    if sw == 0 || sh == 0 || tw == 0 || th == 0 {
        return;
    }
    let opacity = if opacity.is_finite() {
        (opacity.clamp(0.0, 1.0) * 256.0).round() as u32
    } else {
        0
    };
    if opacity == 0 {
        return;
    }
    let x0 = left.max(0) as u32;
    let y0 = top.max(0) as u32;
    let x1 = (left + sw as i32).min(tw as i32).max(0) as u32;
    let y1 = (top + sh as i32).min(th as i32).max(0) as u32;
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    for y in y0..y1 {
        let sy = (y as i32 - top) as u32;
        for x in x0..x1 {
            let sx = (x as i32 - left) as u32;
            let si = ((sy * sw + sx) * 4) as usize;
            let di = ((y * tw + x) * 4) as usize;
            let src = &source[si..si + 4];
            let alpha = u32::from(src[3]);
            if alpha == 0 {
                continue;
            }
            let coverage = (alpha * opacity) >> 8;
            if coverage >= 255 {
                target[di..di + 4].copy_from_slice(src);
                continue;
            }
            let keep = 256 - coverage;
            let dst = &mut target[di..di + 4];
            for channel in 0..4 {
                let over = (u32::from(src[channel]) * opacity) >> 8;
                let under = (u32::from(dst[channel]) * keep) >> 8;
                dst[channel] = (over + under).min(255) as u8;
            }
        }
    }
}

/// Draws a sprite handle centred on logical `(cx, cy)` over the backdrop.
#[allow(
    clippy::too_many_arguments,
    reason = "the backdrop and the sprite's place over it"
)]
fn overlay(
    target: &mut [u8],
    tw: u32,
    th: u32,
    handle: Option<Handle>,
    cx: f32,
    cy: f32,
    opacity: f32,
    scale: f32,
) {
    let Some(handle) = handle else {
        return;
    };
    let Some((sw, sh, source)) = premultiplied(&handle) else {
        return;
    };
    let left = (cx * scale - sw as f32 / 2.0).round() as i32;
    let top = (cy * scale - sh as f32 / 2.0).round() as i32;
    composite(target, tw, th, &source, sw, sh, left, top, opacity);
}

/// The full-window static backdrop, baked once per `(w, h, scale)`.
fn backdrop_handle(w: f32, h: f32, scale: f32) -> Option<Handle> {
    let key = (w.round() as u32, h.round() as u32, scale.to_bits());
    if let Some((_, handle)) = BACKDROPS.with_borrow(|cache| {
        cache
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(k, h)| (*k, h.clone()))
    }) {
        return Some(handle);
    }
    let handle = build_backdrop(w, h, scale)?;
    BACKDROPS.with_borrow_mut(|cache| {
        if cache.len() >= 3 {
            cache.remove(0);
        }
        cache.push((key, handle.clone()));
    });
    Some(handle)
}

/// Rasterises the still scene and layers every resting sprite into it, so
/// a frame copies one opaque picture instead of blending six.
fn build_backdrop(w: f32, h: f32, scale: f32) -> Option<Handle> {
    let scene = svg_handle(&scene_svg(w.round(), h.round()), scale)?;
    let (width, height, mut pixels) = premultiplied(&scene)?;

    // Top-left blob: rest pose dx = dy = 0.
    let (tw, th) = (BLOB_TOP.0 + BLOB_PAD * 2.0, BLOB_TOP.1 + BLOB_PAD * 2.0);
    overlay(
        &mut pixels,
        width,
        height,
        blob_handle(&blob_top(), scale),
        -390.0 - BLOB_PAD + tw / 2.0,
        -330.0 - BLOB_PAD + th / 2.0,
        1.0,
        scale,
    );

    // Bottom-right blob: rest pose dx = dy = 0.
    let (bw, bh) = (
        BLOB_BOTTOM.0 + BLOB_PAD * 2.0,
        BLOB_BOTTOM.1 + BLOB_PAD * 2.0,
    );
    overlay(
        &mut pixels,
        width,
        height,
        blob_handle(&blob_bottom(), scale),
        w - 430.0 - BLOB_PAD + bw / 2.0,
        h - 175.0 - BLOB_PAD + bh / 2.0,
        1.0,
        scale,
    );

    // Orbs: their .22 opacity is baked into the gradient stops.
    overlay(
        &mut pixels,
        width,
        height,
        svg_handle(&orb_svg(ORB_ONE), scale),
        w * 0.89 - ORB_ONE / 2.0,
        h * 0.14 + ORB_ONE / 2.0,
        1.0,
        scale,
    );
    overlay(
        &mut pixels,
        width,
        height,
        svg_handle(&orb_svg(ORB_TWO), scale),
        w * 0.08 + ORB_TWO / 2.0,
        h * 0.81 - ORB_TWO / 2.0,
        1.0,
        scale,
    );

    Some(canvas_handle(Canvas {
        width,
        height,
        pixels,
    }))
}

// ---------------------------------------------------------------------------
// The two canvas programs.
// ---------------------------------------------------------------------------

struct Backdrop {
    scale: f32,
}

impl<Message> canvas::Program<Message> for Backdrop {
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
        let w = bounds.width.max(1.0);
        let h = bounds.height.max(1.0);
        let scale = baked_scale(self.scale);
        let (sw, sh) = (w.round().max(1.0), h.round().max(1.0));
        if let Some(handle) = backdrop_handle(sw, sh, scale) {
            let (x, y, dw, dh) = centered(&handle, sw / 2.0, sh / 2.0, (sw, sh), scale);
            frame.draw_image(
                Rectangle::new(Point::new(x, y), Size::new(dw, dh)),
                canvas::Image::new(handle),
            );
        }
        vec![frame.into_geometry()]
    }
}

struct Living {
    phase: f32,
}

/// The vertical displacement of an aurora ribbon at `x`: two summed waves,
/// bounded by `amplitude`.
fn wave_y(x: f32, base_y: f32, amplitude: f32, wavelength: f32, shift: f32) -> f32 {
    let primary = (TAU * x / wavelength + shift).sin();
    let secondary = (TAU * x / (wavelength * 0.43) - shift * 1.3).sin();
    base_y + amplitude * (0.75 * primary + 0.25 * secondary)
}

fn draw_aurora(frame: &mut canvas::Frame<Renderer>, w: f32, h: f32, phase: f32) {
    let breathe = 0.8 + 0.2 * (phase * 0.17).sin();
    // Sample the three ribbons once and reuse their geometry for every
    // thickness band: six times fewer wave evaluations than rebuilding the
    // curves per band.
    let x0 = -40.0;
    let dx = (w + 80.0) / AURORA_STEPS as f32;
    let mut xs = [0.0f32; AURORA_STEPS + 1];
    for (i, x) in xs.iter_mut().enumerate() {
        *x = x0 + dx * i as f32;
    }
    let mut ys = [[0.0f32; AURORA_STEPS + 1]; RIBBONS.len()];
    for (index, &(base, amp, wavelength, speed, shift)) in RIBBONS.iter().enumerate() {
        let base_y = h * base;
        let amplitude = h * amp;
        let wavelength = w * wavelength;
        let shift = shift + phase * speed;
        for (row, &x) in ys[index].iter_mut().zip(xs.iter()) {
            *row = wave_y(x, base_y, amplitude, wavelength, shift);
        }
    }
    // A soft wide wash and a crisp violet filament: two fills, down from
    // three, which is the largest pixel lever in the backdrop.
    let bands = [
        (9.5, 0x7260ff, 0.064 * breathe),
        (1.4, 0xa48fff, 0.16 * breathe),
    ];
    for (thickness, rgb, alpha) in bands {
        let half = thickness * 0.5;
        let path = Path::new(|path| {
            for row in &ys {
                path.move_to(Point::new(xs[0], row[0] - half));
                for i in 1..=AURORA_STEPS {
                    path.line_to(Point::new(xs[i], row[i] - half));
                }
                for i in (0..=AURORA_STEPS).rev() {
                    path.line_to(Point::new(xs[i], row[i] + half));
                }
                path.close();
            }
        });
        frame.fill(&path, ink(rgb, alpha));
    }
}

impl<Message> canvas::Program<Message> for Living {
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
        let w = bounds.width.max(1.0);
        let h = bounds.height.max(1.0);
        let phase = if self.phase.is_finite() {
            self.phase
        } else {
            0.0
        };

        draw_aurora(&mut frame, w, h, phase);

        vec![frame.into_geometry()]
    }
}

// ---------------------------------------------------------------------------
// SVG bakes.
// ---------------------------------------------------------------------------

/// Appends formatted text to an SVG being built. Writing into a `String`
/// never fails, so there is no error the caller could handle.
#[allow(
    clippy::let_underscore_must_use,
    reason = "writing to a String cannot fail"
)]
fn append(out: &mut String, args: std::fmt::Arguments<'_>) {
    let _ = out.write_fmt(args);
}

fn stop(svg: &mut String, offset: f32, rgb: u32, alpha: f32) {
    append(
        svg,
        format_args!(
            r##"<stop offset="{offset:.4}" stop-color="#{rgb:06x}" stop-opacity="{alpha:.4}"/>"##
        ),
    );
}

/// A CSS `linear-gradient(<angle>deg, ...)` over a `w`×`h` box: the angle is
/// measured clockwise from up, and its line runs through the box's centre
/// with the CSS gradient-line length.
fn linear_svg(svg: &mut String, id: &str, w: f32, h: f32, angle: f32, stops: &[(f32, u32, f32)]) {
    let a = angle.to_radians();
    let (sin, cos) = (a.sin(), a.cos());
    let length = w * sin.abs() + h * cos.abs();
    let (cx, cy) = (w / 2.0, h / 2.0);
    let (ux, uy) = (sin, -cos);
    let x1 = cx - ux * length / 2.0;
    let y1 = cy - uy * length / 2.0;
    let x2 = cx + ux * length / 2.0;
    let y2 = cy + uy * length / 2.0;
    append(
        svg,
        format_args!(
            r##"<linearGradient id="{id}" gradientUnits="userSpaceOnUse" x1="{x1:.3}" y1="{y1:.3}" x2="{x2:.3}" y2="{y2:.3}">"##
        ),
    );
    for &(offset, rgb, alpha) in stops {
        stop(svg, offset, rgb, alpha);
    }
    svg.push_str("</linearGradient>");
}

/// The still full-window layer: base wash and the horizontally masked grid.
fn scene_svg(w: f32, h: f32) -> String {
    let mut s = String::new();
    append(
        &mut s,
        format_args!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}"><defs>"##
        ),
    );

    // radial-gradient(ellipse at 50% 50%, rgba(44,31,112,.14), transparent 49%)
    let (cx, cy) = (w * 0.5, h * 0.5);
    let (rx, ry) = (w * 0.5 * SQRT_2, h * 0.5 * SQRT_2);
    append(
        &mut s,
        format_args!(
            r##"<radialGradient id="wash" gradientUnits="userSpaceOnUse" cx="0" cy="0" r="1" gradientTransform="translate({cx} {cy}) scale({rx} {ry})">"##
        ),
    );
    stop(&mut s, 0.0, 0x2c1f70, 0.14);
    stop(&mut s, 0.49, 0x2c1f70, 0.0);
    s.push_str("</radialGradient>");

    // radial-gradient(ellipse at 0% 0%, rgba(68,39,205,.18), transparent 34%)
    let (rx, ry) = (w * SQRT_2, h * SQRT_2);
    append(
        &mut s,
        format_args!(
            r##"<radialGradient id="corner" gradientUnits="userSpaceOnUse" cx="0" cy="0" r="1" gradientTransform="translate(0 0) scale({rx} {ry})">"##
        ),
    );
    stop(&mut s, 0.0, 0x4427cd, 0.18);
    stop(&mut s, 0.34, 0x4427cd, 0.0);
    s.push_str("</radialGradient>");

    // mask-image: linear-gradient(90deg, black 0%, transparent 27%,
    // transparent 73%, black 100%), multiplying the lines' .23 alpha by
    // the grid's .13 opacity.
    append(
        &mut s,
        format_args!(
            r##"<linearGradient id="gridFade" gradientUnits="userSpaceOnUse" x1="0" y1="0" x2="{w}" y2="0">"##
        ),
    );
    stop(&mut s, 0.0, 0x7762ff, 0.23 * 0.13);
    stop(&mut s, 0.27, 0x7762ff, 0.0);
    stop(&mut s, 0.73, 0x7762ff, 0.0);
    stop(&mut s, 1.0, 0x7762ff, 0.23 * 0.13);
    s.push_str("</linearGradient>");

    // Corner-grid fade: the grid's own radial mask times its .17 opacity.
    let (gw, gh) = CORNER;
    let (gcx, gcy) = (gw / 2.0, gh / 2.0);
    let (grx, gry) = (gw * 0.5 * SQRT_2, gh * 0.5 * SQRT_2);
    append(
        &mut s,
        format_args!(
            r##"<radialGradient id="cornerFade" gradientUnits="userSpaceOnUse" cx="0" cy="0" r="1" gradientTransform="translate({gcx} {gcy}) scale({grx} {gry})">"##
        ),
    );
    stop(&mut s, 0.0, 0x7d66ff, 0.4 * 0.17);
    stop(&mut s, 0.72, 0x7d66ff, 0.0);
    append(
        &mut s,
        format_args!(
            r##"</radialGradient><clipPath id="cornerClip"><rect width="{gw}" height="{gh}"/></clipPath></defs>"##
        ),
    );

    // 1. Base.
    append(
        &mut s,
        format_args!(
            r##"<rect width="{w}" height="{h}" fill="#080812"/><rect width="{w}" height="{h}" fill="url(#wash)"/><rect width="{w}" height="{h}" fill="url(#corner)"/>"##
        ),
    );

    // 2. 54px grid.
    let mut x = 0.0;
    while x < w {
        append(
            &mut s,
            format_args!(
                r##"<rect x="{x:.1}" y="0" width="1" height="{h}" fill="url(#gridFade)"/>"##
            ),
        );
        x += 54.0;
    }
    let mut y = 0.0;
    while y < h {
        append(
            &mut s,
            format_args!(
                r##"<rect x="0" y="{y:.1}" width="{w}" height="1" fill="url(#gridFade)"/>"##
            ),
        );
        y += 54.0;
    }

    // 3. Contour rings: fixed transforms baked once with the scene.
    contour_into(&mut s, 80.0, 265.0, CONTOUR_TOP.0, CONTOUR_TOP.1, -28.0);
    contour_into(
        &mut s,
        w + 10.0,
        h - 225.0,
        CONTOUR_BOTTOM.0,
        CONTOUR_BOTTOM.1,
        -23.0,
    );

    // 4. Corner grids, clipped to their boxes.
    corner_grid_into(&mut s, -65.0, h - 320.0);
    corner_grid_into(&mut s, w - 220.0, h - 300.0);

    s.push_str("</svg>");
    s
}

/// Bakes one contour ring into the scene at a fixed centre and turn.
fn contour_into(s: &mut String, cx: f32, cy: f32, width: f32, height: f32, rotation: f32) {
    append(
        s,
        format_args!(
            r##"<g transform="translate({cx:.2} {cy:.2}) rotate({rotation:.1})"><ellipse cx="0" cy="0" rx="{:.2}" ry="{:.2}" fill="none" stroke="#6f53ff" stroke-opacity="0.42" stroke-width="1"/></g>"##,
            width / 2.0,
            height / 2.0
        ),
    );
}

/// Bakes one faded corner grid into the scene at `(x, y)`.
fn corner_grid_into(s: &mut String, x: f32, y: f32) {
    let (w, h) = CORNER;
    append(
        s,
        format_args!(
            r##"<g transform="translate({x:.2} {y:.2})"><g clip-path="url(#cornerClip)">"##
        ),
    );
    let mut gx = 0.0;
    while gx < w {
        append(
            s,
            format_args!(
                r##"<rect x="{gx:.1}" y="0" width="1" height="{h}" fill="url(#cornerFade)"/>"##
            ),
        );
        gx += 28.0;
    }
    let mut gy = 0.0;
    while gy < h {
        append(
            s,
            format_args!(
                r##"<rect x="0" y="{gy:.1}" width="{w}" height="1" fill="url(#cornerFade)"/>"##
            ),
        );
        gy += 28.0;
    }
    s.push_str("</g></g>");
}

struct Blob {
    width: f32,
    height: f32,
    shape: String,
    angle: f32,
    /// Resting turn in degrees, baked around the sprite's centre.
    rotation: f32,
    stops: [(f32, u32, f32); 3],
    highlight: (u32, f32),
    /// How far the inner shape is moved to leave the inset shadow's strip.
    hole: (f32, f32),
    glow: (u32, f32),
    glow_dy: f32,
    blur: f32,
}

fn blob_svg(blob: &Blob) -> String {
    let (w, h) = (blob.width + BLOB_PAD * 2.0, blob.height + BLOB_PAD * 2.0);
    let (cx, cy) = (w / 2.0, h / 2.0);
    let mut s = String::new();
    append(
        &mut s,
        format_args!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w:.2}" height="{h:.2}" viewBox="0 0 {w:.2} {h:.2}"><defs>"##
        ),
    );
    linear_svg(
        &mut s,
        "blob",
        blob.width,
        blob.height,
        blob.angle,
        &blob.stops,
    );
    let (hx, hy) = blob.hole;
    append(
        &mut s,
        format_args!(
            r##"<mask id="inset" maskUnits="userSpaceOnUse" x="0" y="0" width="{:.2}" height="{:.2}"><path d="{}" fill="#ffffff"/><path d="{}" fill="#000000" transform="translate({hx} {hy})"/></mask></defs><g transform="rotate({:.2} {cx:.2} {cy:.2}) translate({BLOB_PAD} {BLOB_PAD})">"##,
            blob.width, blob.height, blob.shape, blob.shape, blob.rotation
        ),
    );
    append(
        &mut s,
        format_args!(r##"<path d="{}" fill="url(#blob)"/>"##, blob.shape),
    );
    let (highlight_rgb, highlight_alpha) = blob.highlight;
    append(
        &mut s,
        format_args!(
            r##"<path d="{}" fill="#{highlight_rgb:06x}" fill-opacity="{highlight_alpha:.3}" mask="url(#inset)"/></g></svg>"##,
            blob.shape
        ),
    );
    s
}

/// Only the blob's soft outer glow, to bake small and draw stretched.
fn blob_glow_svg(blob: &Blob) -> String {
    let (w, h) = (blob.width + BLOB_PAD * 2.0, blob.height + BLOB_PAD * 2.0);
    let (cx, cy) = (w / 2.0, h / 2.0);
    let mut s = String::new();
    append(
        &mut s,
        format_args!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w:.2}" height="{h:.2}" viewBox="0 0 {w:.2} {h:.2}"><defs>"##
        ),
    );
    // box-shadow blur radius is twice the Gaussian's standard deviation.
    append(
        &mut s,
        format_args!(
            r##"<filter id="glow" x="-60%" y="-60%" width="220%" height="220%" color-interpolation-filters="sRGB"><feGaussianBlur stdDeviation="{:.2}"/></filter></defs><g transform="rotate({:.2} {cx:.2} {cy:.2}) translate({BLOB_PAD} {BLOB_PAD})">"##,
            blob.blur * 0.5,
            blob.rotation
        ),
    );
    let (glow_rgb, glow_alpha) = blob.glow;
    append(
        &mut s,
        format_args!(
            r##"<path d="{}" fill="#{glow_rgb:06x}" fill-opacity="{glow_alpha:.3}" transform="translate(0 {})" filter="url(#glow)"/></g></svg>"##,
            blob.shape, blob.glow_dy
        ),
    );
    s
}

/// A blob's body with its soft outer glow baked underneath, as one sprite.
///
/// The glow is rasterised small and scaled up bilinearly here, once per
/// scale, instead of being drawn stretched every frame; both pictures are
/// laid in premultiplied BGRA and the result is turned into the renderer's
/// pixel format by [`canvas_handle`].
fn blob_handle(blob: &Blob, scale: f32) -> Option<Handle> {
    let body = svg_handle(&blob_svg(blob), scale)?;
    let Handle::Rgba {
        width,
        height,
        pixels: body_pixels,
        ..
    } = &body
    else {
        return Some(body);
    };
    let glow = svg_handle(&blob_glow_svg(blob), scale * GLOW_SCALE)?;
    let Handle::Rgba {
        width: gw,
        height: gh,
        pixels: glow_pixels,
        ..
    } = &glow
    else {
        return Some(body);
    };
    let on_gpu = gpu();
    let body = to_premultiplied_bgra(body_pixels, on_gpu);
    let glow = to_premultiplied_bgra(glow_pixels, on_gpu);
    let glow = upscale_bilinear(&glow, *gw, *gh, *width, *height);
    let mut merged = vec![0u8; body.len()];
    for ((out, body), glow) in merged
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(body.as_chunks::<4>().0)
        .zip(glow.as_chunks::<4>().0)
    {
        // The body drawn over the glow, both premultiplied.
        let keep = 255 - u32::from(body[3]);
        for channel in 0..4 {
            let over = (u32::from(glow[channel]) * keep + 127) / 255;
            out[channel] = (u32::from(body[channel]) + over).min(255) as u8;
        }
    }
    Some(canvas_handle(Canvas {
        width: *width,
        height: *height,
        pixels: merged,
    }))
}

/// Premultiplied BGRA pixels scaled up bilinearly, sampling each target
/// pixel's centre between the four source pixels round it, as the
/// renderer's own scaling does.
fn upscale_bilinear(source: &[u8], sw: u32, sh: u32, dw: u32, dh: u32) -> Vec<u8> {
    if sw == 0 || sh == 0 || dw == 0 || dh == 0 {
        return Vec::new();
    }
    // Target index → (left, right, weight of 256), in 16.16 source pixels.
    let axis = |from: u32, to: u32| -> Vec<(usize, usize, u32)> {
        let step = (i64::from(from) << 16) / i64::from(to);
        let start = step / 2 - 0x8000;
        let last = i64::from(from - 1) << 16;
        (0..to)
            .map(|at| {
                let at = (start + i64::from(at) * step).clamp(0, last);
                let index = (at >> 16) as usize;
                let weight = ((at >> 8) & 0xff) as u32;
                (index, (index + 1).min(from as usize - 1), weight)
            })
            .collect()
    };
    let columns = axis(sw, dw);
    let rows = axis(sh, dh);
    let pixel = |x: usize, y: usize| -> [u32; 4] {
        let at = (y * sw as usize + x) * 4;
        [
            u32::from(source[at]),
            u32::from(source[at + 1]),
            u32::from(source[at + 2]),
            u32::from(source[at + 3]),
        ]
    };
    let mut out = vec![0u8; (dw as usize) * (dh as usize) * 4];
    for (y, &(above, below, down)) in rows.iter().enumerate() {
        for (x, &(left, right, across)) in columns.iter().enumerate() {
            let corners = [
                pixel(left, above),
                pixel(right, above),
                pixel(left, below),
                pixel(right, below),
            ];
            let w = [
                (256 - across) * (256 - down),
                across * (256 - down),
                (256 - across) * down,
                across * down,
            ];
            let at = (y * dw as usize + x) * 4;
            for channel in 0..4 {
                let sum = (0..4).map(|i| corners[i][channel] * w[i]).sum::<u32>();
                out[at + channel] = ((sum + 32_768) >> 16).min(255) as u8;
            }
        }
    }
    out
}

fn blob_top() -> Blob {
    let (w, h) = BLOB_TOP;
    // border-radius: 0 0 58% 0
    let rx = w * 0.58;
    let ry = h * 0.58;
    let shape = format!(
        "M 0 0 H {w:.2} V {:.2} A {rx:.2} {ry:.2} 0 0 1 {:.2} {h:.2} H 0 Z",
        h - ry,
        w - rx
    );
    Blob {
        width: w,
        height: h,
        shape,
        angle: 135.0,
        rotation: BLOB_TOP_ROTATION,
        stops: [
            (0.0, 0x4721d4, 1.0),
            (0.54, 0x251078, 1.0),
            (1.0, 0x150f39, 0.9),
        ],
        highlight: (0x9d84ff, 0.42),
        hole: (-2.0, -2.0),
        glow: (0x3b23be, 0.18),
        glow_dy: 30.0,
        blur: 90.0,
    }
}

fn blob_bottom() -> Blob {
    let (w, h) = BLOB_BOTTOM;
    // border-radius: 62% 0 0 0
    let rx = w * 0.62;
    let ry = h * 0.62;
    let shape =
        format!("M {rx:.2} 0 H {w:.2} V {h:.2} H 0 V {ry:.2} A {rx:.2} {ry:.2} 0 0 1 {rx:.2} 0 Z");
    Blob {
        width: w,
        height: h,
        shape,
        angle: 145.0,
        rotation: BLOB_BOTTOM_ROTATION,
        stops: [
            (0.0, 0x2a147d, 1.0),
            (0.48, 0x5528ef, 1.0),
            (1.0, 0x30139c, 1.0),
        ],
        highlight: (0xa993ff, 0.5),
        hole: (2.0, 2.0),
        glow: (0x4327d4, 0.2),
        glow_dy: -20.0,
        blur: 85.0,
    }
}

fn orb_svg(size: f32) -> String {
    // radial-gradient(circle at 35% 30%, #9c83ff, rgba(100,65,255,.12)
    // 65%, transparent 72%): the circle reaches the farthest corner.
    // The mockup's .22 opacity on the orb layer is multiplied into the
    // stops so the sprite is drawn at full opacity and the renderer's
    // per-pixel opacity multiply is skipped.
    let r = size * 0.955_25;
    let alpha = 0.22;
    let mut s = String::new();
    append(
        &mut s,
        format_args!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="{size}" height="{size}" viewBox="0 0 {size} {size}"><defs><radialGradient id="orb" gradientUnits="userSpaceOnUse" cx="0" cy="0" r="1" gradientTransform="translate({} {}) scale({r} {r})">"##,
            size * 0.35,
            size * 0.30
        ),
    );
    stop(&mut s, 0.0, 0x9c83ff, 1.0 * alpha);
    stop(&mut s, 0.65, 0x6441ff, 0.12 * alpha);
    stop(&mut s, 0.72, 0x6441ff, 0.0);
    append(
        &mut s,
        format_args!(
            r##"</radialGradient></defs><circle cx="{}" cy="{}" r="{}" fill="url(#orb)"/></svg>"##,
            size / 2.0,
            size / 2.0,
            size / 2.0
        ),
    );
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(actual: f32, expected: f32) {
        assert!(
            (actual - expected).abs() < 1e-4,
            "{actual} is not close to {expected}"
        );
    }

    #[test]
    fn ribbons_stay_within_their_amplitude() {
        let (base, amp) = (140.0, 42.0);
        for step in 0..400 {
            let x = step as f32 * 3.7;
            let shift = step as f32 * 0.05;
            let y = wave_y(x, base, amp, 900.0, shift);
            assert!((y - base).abs() <= amp + 1e-3, "{y} vs {base} ± {amp}");
            assert!(y.is_finite());
        }
        // Two phases differ, so the ribbon drifts.
        assert!(
            (wave_y(100.0, base, amp, 900.0, 0.0) - wave_y(100.0, base, amp, 900.0, 0.6)).abs()
                > 1.0
        );
    }

    #[test]
    fn the_scene_bakes_contours_and_corner_grids() {
        let svg = scene_svg(941.0, 1066.0);
        assert_eq!(svg.matches(r##"stroke="#6f53ff""##).count(), 2);
        assert!(svg.contains(r##"translate(80.00 265.00) rotate(-28.0)"##));
        assert!(svg.contains(r##"translate(951.00 841.00) rotate(-23.0)"##));
        assert!(svg.contains(r##"translate(-65.00 746.00)"##));
        assert!(svg.contains(r##"translate(721.00 766.00)"##));
        // Ten columns and eight rows of lines per corner grid.
        assert_eq!(svg.matches(r##"fill="url(#cornerFade)""##).count(), 36);
        assert_eq!(svg.matches(r##"clip-path="url(#cornerClip)""##).count(), 2);
    }

    #[test]
    fn sprites_bake_their_resting_rotation() {
        assert!(blob_svg(&blob_top()).contains(r##"rotate(-9.00 500.00 430.00)"##));
        assert!(blob_glow_svg(&blob_top()).contains(r##"rotate(-9.00 500.00 430.00)"##));
        assert!(blob_svg(&blob_bottom()).contains(r##"rotate(-8.00 545.00 380.00)"##));
        assert!(blob_glow_svg(&blob_bottom()).contains(r##"rotate(-8.00 545.00 380.00)"##));
    }

    #[test]
    fn the_mascot_stays_retired() {
        // The top-right mascot silhouette collided with the build pill, so
        // it is gone from both the code and the baked backdrop.
        let source = include_str!("signin_art.rs");
        for gone in [
            concat!("fn ", "mas", "cot", "_svg"),
            concat!("const ", "MAS", "COT"),
            concat!("mas", "cot", "_svg()"),
        ] {
            assert!(!source.contains(gone), "{gone} should be retired");
        }
        let svg = scene_svg(941.0, 1066.0);
        assert!(!svg.contains("#5635e8"));
        // The bake itself still succeeds with the overlay removed.
        let handle = backdrop_handle(320.0, 240.0, 1.0).expect("backdrop bakes");
        assert!(matches!(handle, Handle::Rgba { .. }));
    }

    #[test]
    fn phase_zero_composes_a_finite_calm_frame() {
        let (w, h) = (941.0, 1066.0);
        // Every ribbon sample is finite and stays inside its amplitude at
        // rest and at motion phases.
        for phase in [0.0, 1.0, f32::NAN, f32::INFINITY] {
            for &(base, amp, wavelength, speed, shift) in &RIBBONS {
                let base_y = h * base;
                let amplitude = h * amp;
                let shift = shift
                    + if phase.is_finite() {
                        phase * speed
                    } else {
                        0.0
                    };
                for step in 0..AURORA_STEPS {
                    let x = step as f32 / AURORA_STEPS as f32 * w;
                    let y = wave_y(x, base_y, amplitude, w * wavelength, shift);
                    assert!(y.is_finite());
                    assert!((y - base_y).abs() <= amplitude + 1e-3);
                }
            }
        }
        // The living layer has no dot decorations left to compose.
        let source = include_str!("signin_art.rs");
        for gone in [
            concat!("fn ", "draw_", "starfield"),
            concat!("fn ", "draw_", "motes"),
            concat!("fn ", "draw_", "sparkles"),
            concat!("fn ", "append_", "sparkle"),
            concat!("struct ", "Star"),
            concat!("struct ", "Mote"),
            concat!("STAR_", "SEEDS"),
            concat!("MOTE_", "SEEDS"),
        ] {
            assert!(!source.contains(gone), "{gone} should be removed");
        }
        // Building the element for a non-finite phase must not panic.
        let _: Element<'_, ()> = ambient(f32::NAN, 1.0);
        let _: Element<'_, ()> = ambient(0.0, 1.0);
    }

    #[test]
    fn advance_clamps_long_pauses_and_ignores_out_of_order_ticks() {
        use std::time::{Duration, Instant};

        let start = Instant::now();
        let mut elapsed = 0.0f32;
        let mut last = None;
        // The first tick starts the clock without moving it.
        advance(&mut elapsed, &mut last, start);
        close(elapsed, 0.0);
        // A normal step advances by its duration.
        advance(
            &mut elapsed,
            &mut last,
            start + Duration::from_secs_f32(0.05),
        );
        close(elapsed, 0.05);
        // A long pause (sleep, hidden window) is clamped to 250 ms.
        advance(&mut elapsed, &mut last, start + Duration::from_secs(30));
        close(elapsed, 0.05 + 0.25);
        // An out-of-order timestamp neither rewinds nor advances the clock.
        advance(&mut elapsed, &mut last, start + Duration::from_secs(10));
        close(elapsed, 0.30);
        // Every step keeps the clock finite and non-decreasing.
        let mut previous = 0.0f32;
        for step in 0..600 {
            advance(
                &mut elapsed,
                &mut last,
                start + Duration::from_secs_f32(31.0 + step as f32 / 60.0),
            );
            assert!(elapsed.is_finite());
            assert!(elapsed >= previous);
            previous = elapsed;
        }
    }

    #[test]
    fn sprites_are_measured_in_whole_device_pixels() {
        let handle = Handle::from_rgba(1250, 1075, vec![0u8; 1250 * 1075 * 4]);
        let (w, h) = fitted(&handle, (1000.0, 860.0), 1.25);
        close(w, 1000.0);
        close(h, 860.0);
        let (w, h) = fitted(&handle, (1.0, 1.0), 1.0);
        close(w, 1250.0);
        close(h, 1075.0);
    }

    #[test]
    fn a_scaled_copy_keeps_premultiplied_pixels_exact() {
        let source: Vec<u8> = [10u8, 20, 30, 40]
            .into_iter()
            .chain([0u8, 0, 0, 0])
            .chain([255, 200, 100, 255])
            .chain([5, 5, 5, 0])
            .collect();
        assert_eq!(upscale_bilinear(&source, 2, 2, 2, 2), source);
    }

    #[test]
    fn a_blob_glow_is_baked_under_its_body() {
        let blob = blob_top();
        let body = svg_handle(&blob_svg(&blob), 0.25).expect("body rasterises");
        let merged = blob_handle(&blob, 0.25).expect("merged blob rasterises");
        let (
            Handle::Rgba {
                width,
                height,
                pixels: merged,
                ..
            },
            Handle::Rgba {
                width: bw,
                height: bh,
                pixels: body,
                ..
            },
        ) = (&merged, &body)
        else {
            panic!("both blobs should be rasters");
        };
        assert_eq!((width, height), (bw, bh));
        let mut glow_only = 0;
        let mut lifted = 0;
        for (body, merged) in body
            .as_chunks::<4>()
            .0
            .iter()
            .zip(merged.as_chunks::<4>().0)
        {
            for channel in 0..3 {
                assert!(merged[channel] <= merged[3], "premultiplied");
            }
            if body[3] == 0 && merged[3] > 0 {
                glow_only += 1;
            }
            if body[3] > 0 && merged[3] > body[3] {
                lifted += 1;
            }
        }
        assert!(glow_only > 0, "the glow should reach past the body");
        assert!(lifted > 0, "the glow should back the body's translucency");
    }

    #[test]
    fn compositing_lays_a_translucent_sprite_over_the_target() {
        // Opaque mid-grey target, one half-covered red pixel.
        let mut target = vec![100u8, 100, 100, 255];
        let source = vec![128u8, 0, 0, 128];
        composite(&mut target, 1, 1, &source, 1, 1, 0, 0, 1.0);
        // The half-covered premultiplied source over grey.
        assert_eq!(target, vec![178, 50, 50, 255]);

        // Clipped completely outside changes nothing.
        let mut untouched = vec![7u8, 8, 9, 255];
        composite(&mut untouched, 1, 1, &source, 1, 1, 5, 5, 1.0);
        assert_eq!(untouched, vec![7, 8, 9, 255]);

        // Zero opacity skips.
        let mut skipped = vec![7u8, 8, 9, 255];
        composite(&mut skipped, 1, 1, &source, 1, 1, 0, 0, 0.0);
        assert_eq!(skipped, vec![7, 8, 9, 255]);
    }

    #[test]
    fn the_backdrop_bakes_one_opaque_window() {
        let handle = backdrop_handle(320.0, 240.0, 1.0).expect("backdrop bakes");
        let Handle::Rgba {
            width,
            height,
            pixels,
            ..
        } = handle
        else {
            panic!("backdrop should be an in-memory raster");
        };
        assert_eq!((width, height), (320, 240));
        for pixel in pixels.as_chunks::<4>().0 {
            assert_eq!(pixel[3], 255, "backdrop should be opaque");
        }
    }

    #[test]
    fn the_baked_svgs_rasterise() {
        let handle = svg_handle(&scene_svg(320.0, 240.0), 1.0).expect("scene parses");
        let Handle::Rgba {
            width,
            height,
            pixels,
            ..
        } = handle
        else {
            panic!("scene should be an in-memory raster");
        };
        assert_eq!((width, height), (320, 240));
        // The left corner grid's line at local x = 84 lands on scene x = 19
        // and must be brighter (red channel, BGRA pixels) than the cell at
        // x = 22 beside it.
        let red = |x: usize, y: usize| u16::from(pixels[(y * width as usize + x) * 4 + 2]);
        let line = red(19, 30);
        let cell = red(22, 30);
        assert!(
            line > cell,
            "grid line {line} is not brighter than cell {cell}"
        );
        for svg in [
            blob_svg(&blob_top()),
            blob_glow_svg(&blob_top()),
            blob_svg(&blob_bottom()),
            blob_glow_svg(&blob_bottom()),
            orb_svg(180.0),
        ] {
            assert!(svg_handle(&svg, 0.1).is_some());
        }
    }
}
