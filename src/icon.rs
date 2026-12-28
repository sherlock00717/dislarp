//! Desktop icon artwork, imported icons, and pictures drawn from SVG.

use std::{
    io::{Cursor, Read, Write},
    path::Path,
};

use dislarp_core::theme::{self, Theme};
use dislarp_iced::{IconChoice, IconTarget};
use image::{ImageFormat, ImageReader, RgbaImage, imageops};

pub use crate::APP_ID;

/// A picture as straight (not premultiplied) RGBA, four bytes a pixel.
pub struct Rgba {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

const ICON_SIZE: u32 = 256;
const MAX_FILE: u64 = 8 * 1024 * 1024;
const MAX_SIDE: u32 = 4096;

fn filename(target: IconTarget) -> &'static str {
    match target {
        IconTarget::Application => "application-icon.png",
        IconTarget::Tray => "tray-icon.png",
    }
}

/// Reads a supported image and fits it on a square canvas.
pub fn prepare(path: &Path) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .and_then(|file| file.take(MAX_FILE + 1).read_to_end(&mut bytes))
        .map_err(|_| "Could not read the chosen image.")?;
    if bytes.len() as u64 > MAX_FILE {
        return Err("Choose an image no larger than 8 MiB.".into());
    }
    let invalid = "Choose a readable PNG, ICO, JPEG or WebP image.";
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| invalid)?;
    if !matches!(
        reader.format(),
        Some(ImageFormat::Png | ImageFormat::Ico | ImageFormat::Jpeg | ImageFormat::WebP)
    ) {
        return Err(invalid.into());
    }
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);
    let decoded = reader.decode().map_err(|err| match err {
        image::ImageError::Limits(_) => "Choose an image up to 4096 × 4096 pixels.",
        _ => invalid,
    })?;
    let mut resized = if (decoded.width(), decoded.height()) == (ICON_SIZE, ICON_SIZE) {
        decoded.into_rgba8()
    } else {
        decoded
            .resize(ICON_SIZE, ICON_SIZE, imageops::FilterType::Lanczos3)
            .into_rgba8()
    };
    if resized.dimensions() != (ICON_SIZE, ICON_SIZE) {
        let mut square = RgbaImage::new(ICON_SIZE, ICON_SIZE);
        imageops::replace(
            &mut square,
            &resized,
            i64::from((ICON_SIZE - resized.width()) / 2),
            i64::from((ICON_SIZE - resized.height()) / 2),
        );
        resized = square;
    }
    let mut png = Cursor::new(Vec::new());
    resized
        .write_to(&mut png, ImageFormat::Png)
        .map_err(|_| "Could not prepare the icon.")?;
    Ok(png.into_inner())
}

/// Replaces the saved copy only once the new file is complete.
pub fn save(root: &Path, target: IconTarget, png: &[u8]) -> Result<(), String> {
    let save = "Could not save the icon in Dislarp’s data folder.";
    std::fs::create_dir_all(root).map_err(|_| save)?;
    let mut file = tempfile::NamedTempFile::new_in(root).map_err(|_| save)?;
    file.write_all(png).map_err(|_| save)?;
    file.persist(root.join(filename(target)))
        .map_err(|_| save)?;
    Ok(())
}

/// The full and simplified SVG text for a Dislarp branding variant, if known.
pub fn variant_artwork(slug: &str) -> Option<(&'static str, &'static str)> {
    match slug {
        "neon-synthwave" => Some((
            include_str!("../assets/branding/variants/neon-synthwave/icon.svg"),
            include_str!("../assets/branding/variants/neon-synthwave/simplified.svg"),
        )),
        "sakura-pink" => Some((
            include_str!("../assets/branding/variants/sakura-pink/icon.svg"),
            include_str!("../assets/branding/variants/sakura-pink/simplified.svg"),
        )),
        "mocha" => Some((
            include_str!("../assets/branding/variants/mocha/icon.svg"),
            include_str!("../assets/branding/variants/mocha/simplified.svg"),
        )),
        "aurora-green" => Some((
            include_str!("../assets/branding/variants/aurora-green/icon.svg"),
            include_str!("../assets/branding/variants/aurora-green/simplified.svg"),
        )),
        "ocean" => Some((
            include_str!("../assets/branding/variants/ocean/icon.svg"),
            include_str!("../assets/branding/variants/ocean/simplified.svg"),
        )),
        "sunset" => Some((
            include_str!("../assets/branding/variants/sunset/icon.svg"),
            include_str!("../assets/branding/variants/sunset/simplified.svg"),
        )),
        "monochrome" => Some((
            include_str!("../assets/branding/variants/monochrome/icon.svg"),
            include_str!("../assets/branding/variants/monochrome/simplified.svg"),
        )),
        _ => None,
    }
}

pub enum Artwork {
    Default,
    Theme(&'static Theme),
    Variant {
        full: &'static str,
        simplified: &'static str,
    },
    Custom(RgbaImage),
}

impl Artwork {
    pub fn load(root: &Path, target: IconTarget, choice: &IconChoice) -> Self {
        match choice {
            IconChoice::Default => Self::Default,
            IconChoice::Theme(id) => {
                theme::find(id).map_or(Self::Default, |preset| Self::Theme(&preset.theme))
            }
            IconChoice::Variant(id) => variant_artwork(id)
                .map(|(full, simplified)| Self::Variant { full, simplified })
                .unwrap_or(Self::Default),
            IconChoice::Custom => {
                let path = root.join(filename(target));
                let result = ImageReader::open(path).ok().and_then(|mut reader| {
                    let mut limits = image::Limits::default();
                    limits.max_image_width = Some(ICON_SIZE);
                    limits.max_image_height = Some(ICON_SIZE);
                    reader.limits(limits);
                    reader.decode().ok()
                });
                result.map_or(Self::Default, |image| Self::Custom(image.into_rgba8()))
            }
        }
    }

    #[cfg(any(target_os = "linux", windows))]
    pub fn window(&self, size: u32) -> Option<Rgba> {
        let svg = include_str!("../assets/icons/app/icon.svg");
        let small = include_str!("../assets/icons/app/simplified.svg");
        match self {
            Self::Default => {
                if size > 16
                    && let Ok(image) = image::load_from_memory(ICON_512)
                {
                    let scaled = scale(&image.into_rgba8(), size);
                    let scaled = if (24..=96).contains(&size) {
                        sharpen_small(scaled)
                    } else {
                        scaled
                    };
                    return Some(rgba(scaled));
                }
                rasterize(if size <= 16 { small } else { svg }.as_bytes(), size)
            }
            Self::Theme(theme) => themed_image(theme, size).map(rgba),
            Self::Variant { full, simplified } => {
                rasterize(if size <= 16 { simplified } else { full }.as_bytes(), size)
            }
            Self::Custom(image) => Some(rgba(scale(image, size))),
        }
    }

    pub fn tray(&self, size: u32, unread: bool) -> Option<Rgba> {
        match self {
            Self::Default => {
                let full = include_str!("../assets/icons/app/icon.svg");
                let small = include_str!("../assets/icons/app/simplified.svg");
                let svg = if size <= 16 { small } else { full };
                let rendered = rasterize(svg.as_bytes(), size)?;
                let mut pixels =
                    RgbaImage::from_raw(rendered.width, rendered.height, rendered.pixels)?;
                if unread {
                    let badge = rasterize(
                        br##"<svg xmlns="http://www.w3.org/2000/svg" width="78" height="78">
                            <circle cx="61" cy="61" r="16" fill="#202126"/>
                            <circle cx="61" cy="61" r="12" fill="#f0545e"/>
                        </svg>"##,
                        size,
                    )?;
                    let badge = RgbaImage::from_raw(badge.width, badge.height, badge.pixels)?;
                    imageops::overlay(&mut pixels, &badge, 0, 0);
                }
                Some(rgba(pixels))
            }
            Self::Theme(theme) => {
                let mut pixels = themed_image(theme, size)?;
                if unread {
                    let badge = rasterize(
                        br##"<svg xmlns="http://www.w3.org/2000/svg" width="78" height="78">
                            <circle cx="61" cy="61" r="16" fill="#202126"/>
                            <circle cx="61" cy="61" r="12" fill="#f0545e"/>
                        </svg>"##,
                        size,
                    )?;
                    let badge = RgbaImage::from_raw(badge.width, badge.height, badge.pixels)?;
                    imageops::overlay(&mut pixels, &badge, 0, 0);
                }
                Some(rgba(pixels))
            }
            Self::Custom(image) => {
                let mut pixels = scale(image, size);
                if unread {
                    let badge = rasterize(
                        br##"<svg xmlns="http://www.w3.org/2000/svg" width="78" height="78">
                            <circle cx="61" cy="61" r="16" fill="#202126"/>
                            <circle cx="61" cy="61" r="12" fill="#f0545e"/>
                        </svg>"##,
                        size,
                    )?;
                    let badge = RgbaImage::from_raw(badge.width, badge.height, badge.pixels)?;
                    imageops::overlay(&mut pixels, &badge, 0, 0);
                }
                Some(rgba(pixels))
            }
            Self::Variant { simplified, .. } => {
                let rendered = rasterize(simplified.as_bytes(), size)?;
                let mut pixels =
                    RgbaImage::from_raw(rendered.width, rendered.height, rendered.pixels)?;
                if unread {
                    let badge = rasterize(
                        br##"<svg xmlns="http://www.w3.org/2000/svg" width="78" height="78">
                            <circle cx="61" cy="61" r="16" fill="#202126"/>
                            <circle cx="61" cy="61" r="12" fill="#f0545e"/>
                        </svg>"##,
                        size,
                    )?;
                    let badge = RgbaImage::from_raw(badge.width, badge.height, badge.pixels)?;
                    imageops::overlay(&mut pixels, &badge, 0, 0);
                }
                Some(rgba(pixels))
            }
        }
    }
}

fn scale(image: &RgbaImage, size: u32) -> RgbaImage {
    imageops::resize(image, size, size, imageops::FilterType::Lanczos3)
}

/// A mild 3×3 unsharp mask for small downscales of the soft raster mark.
/// It works in alpha-weighted (premultiplied) colour so transparent pixels
/// cannot bleed into edges, leaves alpha untouched, and skips low-contrast
/// changes to avoid amplifying noise or building rings around hard edges.
fn sharpen_small(image: RgbaImage) -> RgbaImage {
    const STRENGTH: f32 = 0.45;
    const THRESHOLD: f32 = 2.0;
    const KERNEL: [[f32; 3]; 3] = [[1.0, 2.0, 1.0], [2.0, 4.0, 2.0], [1.0, 2.0, 1.0]];

    let (width, height) = image.dimensions();
    if width < 3 || height < 3 {
        return image;
    }
    let source = image.as_raw().clone();
    let mut out = image;
    for y in 0..height {
        for x in 0..width {
            let index = ((y * width + x) * 4) as usize;
            let [red, green, blue, alpha] = [
                source[index],
                source[index + 1],
                source[index + 2],
                source[index + 3],
            ];
            if alpha == 0 {
                continue;
            }
            let (mut weight_sum, mut red_sum, mut green_sum, mut blue_sum) =
                (0.0f32, 0.0f32, 0.0f32, 0.0f32);
            for (kernel_y, row) in KERNEL.iter().enumerate() {
                for (kernel_x, weight) in row.iter().enumerate() {
                    let nx = x as i64 + kernel_x as i64 - 1;
                    let ny = y as i64 + kernel_y as i64 - 1;
                    if nx < 0 || ny < 0 || nx >= width as i64 || ny >= height as i64 {
                        continue;
                    }
                    let neighbor = ((ny as u32 * width + nx as u32) * 4) as usize;
                    let neighbor_alpha = source[neighbor + 3] as f32 / 255.0;
                    let factor = weight * neighbor_alpha;
                    if factor == 0.0 {
                        continue;
                    }
                    weight_sum += factor;
                    red_sum += factor * source[neighbor] as f32;
                    green_sum += factor * source[neighbor + 1] as f32;
                    blue_sum += factor * source[neighbor + 2] as f32;
                }
            }
            if weight_sum <= 0.0 {
                continue;
            }
            let blurred = [
                red_sum / weight_sum,
                green_sum / weight_sum,
                blue_sum / weight_sum,
            ];
            let original = [red as f32, green as f32, blue as f32];
            let mut sharpened = original;
            for channel in 0..3 {
                let delta = original[channel] - blurred[channel];
                if delta.abs() > THRESHOLD {
                    sharpened[channel] = (original[channel] + STRENGTH * delta)
                        .round()
                        .clamp(0.0, 255.0);
                }
            }
            out.as_mut()[index] = sharpened[0] as u8;
            out.as_mut()[index + 1] = sharpened[1] as u8;
            out.as_mut()[index + 2] = sharpened[2] as u8;
        }
    }
    out
}

/// The default mark, as RGBA (the new Dislarp artwork).
const ICON_PNG: &[u8] = include_bytes!("../assets/icons/app/icon.png");
/// The same artwork at 512 px: the sharper source for large previews.
const ICON_512: &[u8] = include_bytes!("../assets/icons/app/icon-512.png");

/// The new mark recolored toward `theme`'s accent: every hue is rotated by
/// the gap between the accent's hue and the mark's warm orange, so the
/// whole gradient shifts together and the artwork stays the same.
fn themed_image(theme: &Theme, size: u32) -> Option<RgbaImage> {
    let decoded = image::load_from_memory(ICON_PNG).ok()?.into_rgba8();
    let rgb = theme.accent.rgb_part();
    let accent = [
        ((rgb >> 16) & 0xff) as u8,
        ((rgb >> 8) & 0xff) as u8,
        (rgb & 0xff) as u8,
    ];
    let target = rgb_hue(accent);
    // The mark's warm upper arc sits near this hue in the default artwork.
    let delta = target - 25.0;
    let mut out = scale(&decoded, size);
    for pixel in out.pixels_mut() {
        let [r, g, b, a] = pixel.0;
        if a == 0 {
            continue;
        }
        let (hue, sat, value) = rgb_to_hsv(r, g, b);
        let (nr, ng, nb) = hsv_to_rgb((hue + delta).rem_euclid(360.0), sat, value);
        pixel.0 = [nr, ng, nb, a];
    }
    Some(out)
}

/// The hue of an RGB colour, in degrees from 0 to 360.
fn rgb_hue([r, g, b]: [u8; 3]) -> f32 {
    let (max, min) = (r.max(g).max(b) as f32, r.min(g).min(b) as f32);
    let span = max - min;
    if span == 0.0 {
        return 0.0;
    }
    let (r, g, b) = (r as f32, g as f32, b as f32);
    let hue = if max == r {
        60.0 * (((g - b) / span) % 6.0)
    } else if max == g {
        60.0 * (((b - r) / span) + 2.0)
    } else {
        60.0 * (((r - g) / span) + 4.0)
    };
    hue.rem_euclid(360.0)
}

fn rgb_to_hsv(r: u8, g: u8, b: u8) -> (f32, f32, f32) {
    let (r, g, b) = (r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let span = max - min;
    let hue = rgb_hue([r as u8, g as u8, b as u8]);
    let sat = if max == 0.0 { 0.0 } else { span / max };
    (hue, sat, max)
}

fn hsv_to_rgb(hue: f32, sat: f32, value: f32) -> (u8, u8, u8) {
    let c = value * sat;
    let x = c * (1.0 - ((hue / 60.0).rem_euclid(2.0) - 1.0).abs());
    let m = value - c;
    let (r1, g1, b1) = match hue as u32 / 60 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let to_byte = |v: f32| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    (to_byte(r1), to_byte(g1), to_byte(b1))
}

fn rgba(image: RgbaImage) -> Rgba {
    let (width, height) = image.dimensions();
    Rgba {
        width,
        height,
        pixels: image.into_raw(),
    }
}

/// An SVG drawn `size` pixels across its wider side, with resvg.
pub fn rasterize(svg: &[u8], size: u32) -> Option<Rgba> {
    use resvg::{tiny_skia, usvg};
    let tree = usvg::Tree::from_data(svg, &usvg::Options::default()).ok()?;
    let view = tree.size();
    let scale = size as f32 / view.width().max(view.height()).max(1.0);
    let width = (view.width() * scale).round().max(1.0) as u32;
    let height = (view.height() * scale).round().max(1.0) as u32;
    let mut pixmap = tiny_skia::Pixmap::new(width, height)?;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    let pixels = pixmap
        .pixels()
        .iter()
        .flat_map(|pixel| {
            let pixel = pixel.demultiply();
            [pixel.red(), pixel.green(), pixel.blue(), pixel.alpha()]
        })
        .collect();
    Some(Rgba {
        width,
        height,
        pixels,
    })
}

/// The icon in packaging/windows/dislarp.rc.
#[cfg(windows)]
const RESOURCE: u16 = 1;

#[cfg(windows)]
pub(crate) struct NativeIcon(pub windows_sys::Win32::UI::WindowsAndMessaging::HICON);

#[cfg(windows)]
impl NativeIcon {
    pub fn from_rgba(mut image: Rgba) -> Option<Self> {
        use windows_sys::Win32::{
            System::LibraryLoader::GetModuleHandleW, UI::WindowsAndMessaging::CreateIcon,
        };
        for pixel in image.pixels.as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
        }
        // Rows of the 1-bit mask are padded to 16 bits.
        let mask = vec![0u8; image.width.div_ceil(16) as usize * 2 * image.height as usize];
        // SAFETY: both buffers hold the requested number of rows and live across the call.
        let handle = unsafe {
            CreateIcon(
                GetModuleHandleW(std::ptr::null()),
                image.width as i32,
                image.height as i32,
                1,
                32,
                mask.as_ptr(),
                image.pixels.as_ptr(),
            )
        };
        (!handle.is_null()).then(|| Self(handle))
    }

    fn from_resource(size: i32) -> Option<Self> {
        use windows_sys::Win32::{
            System::LibraryLoader::GetModuleHandleW,
            UI::WindowsAndMessaging::{IMAGE_ICON, LR_DEFAULTCOLOR, LoadImageW},
        };
        // SAFETY: RESOURCE identifies the icon in this executable's resource table.
        let handle = unsafe {
            LoadImageW(
                GetModuleHandleW(std::ptr::null()),
                RESOURCE as usize as *const u16,
                IMAGE_ICON,
                size,
                size,
                LR_DEFAULTCOLOR,
            )
        };
        (!handle.is_null()).then(|| Self(handle))
    }
}

#[cfg(windows)]
impl Drop for NativeIcon {
    fn drop(&mut self) {
        // SAFETY: this icon is owned here and no longer in use.
        unsafe { windows_sys::Win32::UI::WindowsAndMessaging::DestroyIcon(self.0) };
    }
}

#[cfg(windows)]
type WindowIcons = [NativeIcon; 2];
#[cfg(windows)]
const ICON_PROPERTY: windows_sys::core::PCWSTR = windows_sys::w!("DislarpWindowIcons");

/// Gives the running window its own icons at the Windows title bar and
/// taskbar sizes. The window owns both until they are replaced or it closes.
#[cfg(windows)]
pub fn set_on(window: windows_sys::Win32::Foundation::HWND, artwork: &Artwork, unread: u8) {
    use windows_sys::Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        UI::{
            Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
            WindowsAndMessaging::{
                GetPropW, GetSystemMetrics, ICON_SMALL, RemovePropW, SM_CXICON, SM_CXSMICON,
                SendMessageW, SetPropW, WM_NCDESTROY, WM_SETICON,
            },
        },
    };

    const SUBCLASS_ID: usize = 0;

    unsafe extern "system" fn dispose(
        window: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        id: usize,
        _: usize,
    ) -> LRESULT {
        // SAFETY: the subclass runs on the window's thread. On destruction
        // its property owns the box installed by set_on.
        unsafe {
            if message == WM_NCDESTROY {
                RemoveWindowSubclass(window, Some(dispose), id);
                let icons = RemovePropW(window, ICON_PROPERTY).cast::<WindowIcons>();
                let result = DefSubclassProc(window, message, wparam, lparam);
                if !icons.is_null() {
                    drop(Box::from_raw(icons));
                }
                return result;
            }
            DefSubclassProc(window, message, wparam, lparam)
        }
    }

    let load = |metric| {
        // SAFETY: the metric has no pointer arguments and is a system icon size.
        let size = unsafe { GetSystemMetrics(metric) }.clamp(16, ICON_SIZE as i32);
        if matches!(artwork, Artwork::Default)
            && let Some(icon) = NativeIcon::from_resource(size)
        {
            return Some(icon);
        }
        NativeIcon::from_rgba(artwork.window(size as u32)?)
    };
    let (Some(small), Some(big)) = (load(SM_CXSMICON), load(SM_CXICON)) else {
        return;
    };
    let small_handle = small.0;
    let icons = Box::into_raw(Box::new([small, big]));
    // SAFETY: the caller owns the live window on this thread. The subclass
    // releases its icon property on destruction. Only the previous box can
    // be released after replacing the icons.
    unsafe {
        let previous = GetPropW(window, ICON_PROPERTY).cast::<WindowIcons>();
        if SetWindowSubclass(window, Some(dispose), SUBCLASS_ID, 0) == 0
            || SetPropW(window, ICON_PROPERTY, icons.cast()) == 0
        {
            drop(Box::from_raw(icons));
            return;
        }
        SendMessageW(
            window,
            WM_SETICON,
            ICON_SMALL as usize,
            small_handle as isize,
        );
        set_taskbar(window, unread);
        if !previous.is_null() {
            drop(Box::from_raw(previous));
        }
    }
}

#[cfg(windows)]
pub fn set_taskbar(window: windows_sys::Win32::Foundation::HWND, unread: u8) {
    use std::{mem::ManuallyDrop, sync::OnceLock};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetPropW, GetSystemMetrics, ICON_BIG, SM_CXICON, SendMessageW, WM_SETICON,
    };

    static BADGES: [OnceLock<isize>; 10] = [const { OnceLock::new() }; 10];
    // SAFETY: calls for this window run on its owning thread. Its icon
    // property, when present, is the box installed by set_on.
    let base = unsafe {
        GetPropW(window, ICON_PROPERTY)
            .cast::<WindowIcons>()
            .as_ref()
    }
    .map_or(0, |icons| icons[1].0 as isize);
    let icon = if unread == 0 {
        base
    } else {
        let badge = *BADGES[usize::from(unread.min(10) - 1)].get_or_init(|| {
            // SAFETY: the metric has no pointer arguments.
            let size = unsafe { GetSystemMetrics(SM_CXICON) }.clamp(16, ICON_SIZE as i32);
            crate::tray::taskbar_badge(size as u32, unread)
                .and_then(NativeIcon::from_rgba)
                .map_or(0, |icon| ManuallyDrop::new(icon).0 as isize)
        });
        if badge == 0 { base } else { badge }
    };
    if icon != 0 {
        // SAFETY: the window is live and the icon is owned by its property
        // or held in the process-lifetime badge cache.
        unsafe { SendMessageW(window, WM_SETICON, ICON_BIG as usize, icon) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "linux")]
    #[test]
    fn the_window_icon_is_drawn_square() {
        let icon = Artwork::Default.window(64).unwrap();
        assert_eq!((icon.width, icon.height), (64, 64));
        assert!(
            icon.pixels
                .as_chunks::<4>()
                .0
                .iter()
                .any(|pixel| pixel[3] == 255)
        );
    }

    #[test]
    fn a_custom_icon_is_kept_independently_and_the_tray_badges_it() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path();
        let source = root.join("source.png");
        let green = image::Rgba([40, 180, 60, 255]);
        RgbaImage::from_pixel(64, 32, green).save(&source).unwrap();
        let prepared = prepare(&source).unwrap();
        save(root, IconTarget::Tray, &prepared).unwrap();
        std::fs::remove_file(source).unwrap();

        let artwork = Artwork::load(root, IconTarget::Tray, &IconChoice::Custom);
        let Artwork::Custom(image) = &artwork else {
            panic!("the saved tray icon should survive removal of its source");
        };
        assert_eq!(image.dimensions(), (ICON_SIZE, ICON_SIZE));
        assert_eq!(image.get_pixel(128, 128), &green);
        assert_eq!(image.get_pixel(128, 0)[3], 0);
        assert!(matches!(
            Artwork::load(root, IconTarget::Application, &IconChoice::Custom),
            Artwork::Default
        ));

        let red = |pixel: &[u8]| pixel == [0xf0, 0x54, 0x5e, 255];
        assert!(
            !artwork
                .tray(32, false)
                .unwrap()
                .pixels
                .as_chunks::<4>()
                .0
                .iter()
                .any(|pixel| red(pixel))
        );
        assert!(
            artwork
                .tray(32, true)
                .unwrap()
                .pixels
                .as_chunks::<4>()
                .0
                .iter()
                .any(|pixel| red(pixel))
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn small_default_icons_are_sharpened_without_changing_alpha() {
        let source = image::load_from_memory(ICON_512).unwrap().into_rgba8();
        let baseline = rgba(scale(&source, 48));
        let sharpened = Artwork::Default.window(48).unwrap();
        assert_eq!((sharpened.width, sharpened.height), (48, 48));
        let alpha = |image: &Rgba| -> Vec<u8> {
            image
                .pixels
                .as_chunks::<4>()
                .0
                .iter()
                .map(|pixel| pixel[3])
                .collect()
        };
        assert_eq!(
            alpha(&sharpened),
            alpha(&baseline),
            "sharpening must not change alpha"
        );
        let before = laplacian_sharpness(&baseline);
        let after = laplacian_sharpness(&sharpened);
        eprintln!("48 px sharpness: before {before:.2}, after {after:.2}");
        assert!(
            after > before * 1.05,
            "expected a crisper 48 px icon: before {before:.2}, after {after:.2}"
        );

        // Large previews keep the plain Lanczos path.
        let large_baseline = rgba(scale(&source, 200));
        let large = Artwork::Default.window(200).unwrap();
        assert_eq!(large.pixels, large_baseline.pixels);

        if let Ok(dir) = std::env::var("ICON_PREVIEW_DIR") {
            let write = |name: &str, image: &Rgba| {
                RgbaImage::from_raw(image.width, image.height, image.pixels.clone())
                    .unwrap()
                    .save(std::path::Path::new(&dir).join(name))
                    .unwrap();
            };
            write("icon48_before.png", &baseline);
            write("icon48.png", &sharpened);
        }
    }

    #[cfg(target_os = "linux")]
    fn laplacian_sharpness(image: &Rgba) -> f32 {
        let (width, height) = (image.width as i64, image.height as i64);
        let luma = |x: i64, y: i64| -> Option<f32> {
            if x < 0 || y < 0 || x >= width || y >= height {
                return None;
            }
            let index = ((y as u32 * image.width + x as u32) * 4) as usize;
            let pixel = &image.pixels[index..index + 4];
            if pixel[3] != 255 {
                return None;
            }
            Some(0.2126 * pixel[0] as f32 + 0.7152 * pixel[1] as f32 + 0.0722 * pixel[2] as f32)
        };
        let (mut total, mut count) = (0.0f32, 0u32);
        for y in 0..height {
            for x in 0..width {
                let Some(center) = luma(x, y) else { continue };
                let Some(up) = luma(x, y - 1) else { continue };
                let Some(down) = luma(x, y + 1) else { continue };
                let Some(left) = luma(x - 1, y) else { continue };
                let Some(right) = luma(x + 1, y) else {
                    continue;
                };
                let laplacian = 4.0 * center - up - down - left - right;
                total += laplacian.abs();
                count += 1;
            }
        }
        if count == 0 {
            0.0
        } else {
            total / count as f32
        }
    }

    #[test]
    fn the_16_px_icon_uses_the_simplified_mark() {
        let simplified = include_str!("../assets/icons/app/simplified.svg");
        let expected = rasterize(simplified.as_bytes(), 16).unwrap();
        let window = Artwork::Default.window(16).unwrap();
        assert_eq!((window.width, window.height), (16, 16));
        assert_eq!(window.pixels, expected.pixels);
        let tray = Artwork::Default.tray(16, false).unwrap();
        assert_eq!(tray.pixels, expected.pixels);
        let variant = Artwork::Variant {
            full: include_str!("../assets/branding/variants/ocean/icon.svg"),
            simplified: include_str!("../assets/branding/variants/ocean/simplified.svg"),
        };
        let ocean_small = rasterize(
            include_str!("../assets/branding/variants/ocean/simplified.svg").as_bytes(),
            16,
        )
        .unwrap();
        assert_eq!(variant.window(16).unwrap().pixels, ocean_small.pixels);
    }
}
