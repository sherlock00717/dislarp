# Runtime window and tray icon switching (plan only)

Status: planned, NOT implemented. Do not implement until Phase 3 (themes) exist.

## Goal
Switch the application window icon and tray icon at runtime to match the active theme/variant, using the per-variant icon assets produced by `scripts/generate-branding.py`.

## Inputs
- `assets/branding/palettes.json` defines 7 variants.
- `assets/branding/variants/<slug>/` holds `icon.svg` and `simplified.svg` for each variant.
- A single default variant is chosen for the exe/installer/Linux icon (see Phase 2 report).

## Required work (future)
1. Theme system (Phase 3) must expose the active variant slug and a change signal.
2. `src/icon.rs`: load icon bytes from the active variant instead of the compiled-in `packaging/icon.svg`; rebuild the window icon on theme change.
3. `src/tray.rs`: update the tray icon when the theme changes.
4. Windows: the exe icon (compiled into the binary via `packaging/windows/dislarp.rc`) cannot change at runtime; only the window/tray icons can. Document this limitation.
5. Linux: desktop entry icon name is fixed to `io.github.sherlock00717.dislarp`; runtime window icon can still change via Slint/Skia. AppStream icon remains the default variant.
6. Persist the chosen variant in settings and apply on startup before the window is shown.

## Out of scope for now
- Dynamic native plugin icons.
- Per-server or per-account icons.
