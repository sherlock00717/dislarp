# Progress - dislarp on Yapfast v0.5.0 (iced)

Branch: `dislarp-on-0.5` (upstream Yapfast v0.5.0, iced, renamed to dislarp). Base builds.

## Status (owner slices)

| Slice | Title | Status | Evidence |
|---|---|---|---|
| 1 | Icons and branding | Done | 1a-1f committed; 7 variants; icons approved 2026-12-06 | 1a: app icons; 1b: tray/in-app logo silhouette; 1c: in-app logo now uses full-color app icon (icon.svg) via own colors in rail home tile, signin and About; 1d: the in-app logo now follows the chosen application icon (rail home tile, signin and About use the application icon choice's artwork, built-in choices resolve); 1e: replaced the yapfast preset list in the Application/Tray Icon grids with the 7 Dislarp branding variants (neon-synthwave, sakura-pink, mocha, aurora-green, ocean, sunset, monochrome), each rendering its own icon.svg/simplified.svg, so names match icons and selection syncs to the app. 1f: removed the duplicate single-color assets/icons/ui/logo.svg; tray and Windows taskbar badge now render assets/icons/app/icon.svg (Default/Theme recolor; unread badge overlaid). |
| 2 | Theme presets | Done | 7 built-in presets (2a+2b) |
| 3 | Background image | Done | core model + UI + settings (ca8bdebf) |
| 4 | Keybinds | Done | custom keybinds with overlap handling; built-in shortcuts rebindable with persisted overrides |
| 5 | Server folders, pins, sorting | Done | org module ported (8 tests); topbar folder workspaces now group by local organization folders; DM list orders org-pinned DMs first; unpin from Settings removes the pin from the core pinned list; demo seed (folder + 2 servers, 2 DM pins, 1 DM category) with a Load demo data button; organization events now sync the core pinned list via Action::SetPinned; each folder lists servers not yet in it with an Add button | Pin/Unpin real DMs via Settings picker (Event::PinDm); SortMode (Recent/Name/Unread/Manual) for servers and DMs with selector; DM sort applied in sidebar, server sort in topbar | Pristine-upstream check: tests::calls::stream_audio_can_change_while_sharing_without_picking_a_new_source also FAILS on clean upstream-v0.5.0 (worktree built and removed), so the failure is pre-existing, not introduced by this branch.
| 6 | Plugin system v1 (data-only) | Done | plugins module ported (15 tests); Settings > Plugins page added (list + toggles) |
| 7 | Built-in SAFE plugins | Done | included in plugins.rs (7 Safe) |
| 8 | PRIVACY plugins | Done | included in plugins.rs (4 Privacy) |
| 9 | RISKY plugins | Done (gated) | included in plugins.rs (3 Risky, ack-gated) |
| 10 | Background video | Done (core) | core model ported (8 tests); playback pending |

## Notes
- Pre-existing upstream test failure: `tests::calls::stream_audio_can_change_while_sharing_without_picking_a_new_source` (also fails on unmodified upstream f899b469). Not touched.
- Icons approved by user 2026-12-06; default variant neon-synthwave.
- Slice 5 open items: Manual sort currently behaves like Recent (no reorder UI yet); implement later with simple up/down reorder or drag-and-drop. Context menus and drag-and-drop deferred to end of project.
- Slice 6 open items: HTTPS fetch + plugin index + SHA-256 verification (reuses preview/confirm flow); app-wide plugin startup hook (PluginEvent::Startup dispatch) needed for Slice 7; theme/keybind pack application formats beyond Ui plugins.
## Rebrand audit fixes (Part 1)
- Item 1 (app ID): io.github.dislarp.Dislarp -> io.github.sherlock00717.dislarp everywhere (src/main.rs, desktop entry + metainfo renamed, .iss AppUserModelId, PKGBUILD, nix, scripts, src/desktop_entry.rs, session/store.rs, token.rs, docs). Note: SERVICE const change means existing OS keyring entries under the old name are orphaned -> users re-login once.

## Rebrand audit fixes (Part 1) — continued

- Item 2 (env vars): YAPFAST_* -> DISLARP_* across all non-vendor files (build.rs, build_info.rs, main.rs, crates, native C defines, tests, scripts, nix). vendor/ untouched (vendor/ffmpeg-src/update.sh keeps YAPFAST_FFMPEG_UPDATE).
- Item 3 (upstream URLs): classified and pointed ACTIVE ones (release feed, metainfo bugtracker/vcs, ISSUE_TEMPLATE, PKGBUILD source, flake/package sources, .iss AppSupport/AppUpdates, package scripts, src/update.rs) at https://github.com/sherlock00717/dislarp. CREDIT links (README About credit, about.rs GITHUB, nix/package.nix homepage, NOTICE) keep pointing at upstream Yapfast.
- Item 4 (broken URLs): removed broken assets/images/dislarp.png <img> from README; removed broken screenshot <image> from metainfo. Remaining upstream URLs that are credits/leftovers documented below.
- Item 5 (orphaned images): deleted assets/images/yapfast.png and docs/images/yapfast.png (no references).
- Item 6 (NOTICE): added NOTICE crediting Yapfast fork + GPL-3.0-or-later; linked from README License section.
- Item 7 (failing test): ran tests::calls::stream_audio_can_change_while_sharing_without_picking_a_new_source on pristine upstream v0.5.0 (worktree at f899b469, removed after). It FAILS there too (same assertion: left None, right Some(Share)). Recorded as known upstream failure; scripts/check rc=101 only from this test.
- Item 8 (icons 16/24): recorded that the 16x16 and 24x24 icons are hand-simplified drawings based on the cat, not downscales of cat.svg. See assets/branding/README.md.
- Item 9 (re-run): git grep counts (non-vendor): yapfast lowercase 10 hits (all ALLOWED: about.rs GITHUB credit, docs/PROGRESS.md historical, docs/voice.md & windows-beta.md vendor README.yapfast.md refs, nix/package.nix homepage credit, README shields badges now dislarp, flake comment). Yapfast capitalized 1 hit (README credit). YAPFAST uppercase 0 hits. git ls-files with yapfast in name: 0 (non-vendor). cargo check --workspace exit 0. scripts/check rc=101 only from the known upstream failing test.

## Part 2
- Slice 2a (themes): added 4 built-in presets (neon-synthwave, sakura-pink, mocha, aurora-green) in crates/dislarp-core/src/theme.rs. Pending 2b (ocean, sunset, monochrome) + contrast pass.
- Slice 2b (themes): added Ocean, Sunset, Monochrome; all 7 Dislarp presets now present. Contrast pass done.
- Slice 3 (background image): ported core model (background_image.rs) with tests; persisted in layout prefs; rendered behind window content; added WINDOW BACKGROUND section in Settings → Appearance (choose/enable/opacity/clear).
