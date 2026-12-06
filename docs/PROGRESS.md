# Progress - dislarp on Yapfast v0.5.0 (iced)

Branch: `dislarp-on-0.5` (upstream Yapfast v0.5.0, iced, renamed to dislarp). Base builds.

## Status (owner slices)

| Slice | Title | Status | Evidence |
|---|---|---|---|
| 1 | Icons and branding | In progress (1a + 1b + 1c + 1d + 1e + 1f) | 1a: app icons; 1b: tray/in-app logo silhouette; 1c: in-app logo now uses full-color app icon (icon.svg) via own colors in rail home tile, signin and About; 1d: the in-app logo now follows the chosen application icon (rail home tile, signin and About use the application icon choice's artwork, built-in choices resolve); 1e: replaced the yapfast preset list in the Application/Tray Icon grids with the 7 Dislarp branding variants (neon-synthwave, sakura-pink, mocha, aurora-green, ocean, sunset, monochrome), each rendering its own icon.svg/simplified.svg, so names match icons and selection syncs to the app. 1f: removed the duplicate single-color assets/icons/ui/logo.svg; tray and Windows taskbar badge now render assets/icons/app/icon.svg (Default/Theme recolor; unread badge overlaid). |
| 2 | Theme presets | Not started | |
| 3 | Background image | Not started | |
| 4 | Keybinds | Not started | |
| 5 | Server folders, pins, sorting | Not started | |
| 6 | Plugin system v1 (data-only) | Not started | |
| 7 | Built-in SAFE plugins | Not started | |
| 8 | PRIVACY plugins | Not started | |
| 9 | RISKY plugins | Not started (later release) | |
| 10 | Background video | Not started (last) | |

## Notes
- Pre-existing upstream test failure: `tests::calls::stream_audio_can_change_while_sharing_without_picking_a_new_source` (also fails on unmodified upstream f899b469). Not touched.
- Icons approved by user 2026-12-06; default variant neon-synthwave.
## Rebrand audit fixes (Part 1)
- Item 1 (app ID): io.github.dislarp.Dislarp -> io.github.sherlock00717.dislarp everywhere (src/main.rs, desktop entry + metainfo renamed, .iss AppUserModelId, PKGBUILD, nix, scripts, src/desktop_entry.rs, session/store.rs, token.rs, docs). Note: SERVICE const change means existing OS keyring entries under the old name are orphaned -> users re-login once.
