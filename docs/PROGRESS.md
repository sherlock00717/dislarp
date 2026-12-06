# Progress - dislarp on Yapfast v0.5.0 (iced)

Branch: `dislarp-on-0.5` (upstream Yapfast v0.5.0, iced, renamed to dislarp). Base builds.

## Status (owner slices)

| Slice | Title | Status | Evidence |
|---|---|---|---|
| 1 | Icons and branding | Done (1a + 1b) | cat.svg (SHA 5428a15b...) copied; 7 palettes; generator run; neon variant chosen as default; `assets/icons/app/dislarp.ico` + `icon.svg` replaced with neon cat art; `assets/icons/ui/logo.svg` replaced with cat silhouette (original 78-space viewBox retained so tray/taskbar badge machinery keeps working); `cargo test` tray/icon pass. |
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