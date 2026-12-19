//! Embed More Images plugin gate: extra image formats (BMP, ICO, CUR, JFIF)
//! decode only while the plugin is on. JPEG/PNG/GIF/WebP and APNG stay on
//! always.

use std::sync::atomic::{AtomicBool, Ordering};

static ENABLED: AtomicBool = AtomicBool::new(false);

pub fn set_enabled(on: bool) {
    ENABLED.store(on, Ordering::Relaxed);
}

pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}
