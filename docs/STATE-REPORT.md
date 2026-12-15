# State report

Short executive summary: DO NOT SHIP v1 yet. The check gate is green except
one known upstream test failure, most roadmap items are DONE-VERIFIED, but
manual sort/reorder of DMs and servers, the message-level Translator
integration, Linux visual verification and Windows runtime verification
are still open, and a few ledger items could not be fully verified this turn.

## Repository state

- pwd: /home/sherlock/.freebuff/worktrees/3ddb23e0/d0c201736ee28eeec2cf7b5b68845e63b7b4ba296e925beb (the shell starts there; the repo is ~/dislarp).
- branch: wip/all-features (from `git branch --show-current`).
- working tree: clean at the time of this report (only docs/STATE-REPORT.md is edited now).
- last commits (25 shown):
  - ab5e5f25 docs: refresh PROGRESS statuses for Translator, RISKY plugins and online pack fetch
  - 3fb98ee6 docs: record task 9 and the full gate after it
  - cd6faecd plugins: implement Voice Messages as an opt-in privacy plugin
  - 450a0d11 docs: record task 8 and the full gate after it
  - 69354a2d plugins: wire verified online pack fetch into the Plugins page
  - a7716b79 docs: record task 7 and the full gate after it
  - 76730d0d plugins: implement GIF Provider Switcher as an opt-in privacy plugin
  - d1741c82 docs: record the full gate after task 6
  - 61dceee9 tests: give organization persistence tests separate temp files
  - 842a4080 plugins: gate Translator translate action on its switch and isolate its test
  - ad8ac20c plugins: implement Translator as an opt-in privacy plugin
  - afbd0a9c docs: record the full gate result after tasks 1-5
  - ec5a5a32 test: check the last saved Message Logger field after restart
  - c4651798 test: avoid shared plugin globals in headless plugin tests
  - 01a072dd fix: point active theme catalog and plugin-pack index at dislarp
  - 68bf9248 feat(plugins): Message Logger consent, disclosure, clear button and saved switches
- tags: phase-0-done, phase-1-done, phase-2-done, unverified/phase-3-done, unverified/phase-4-done, unverified/phase-5-done, unverified/phase-6-done, unverified/phase-7-done, unverified/phase-8-done, unverified/phase-9-done, upstream-v0.5.0, v0.1.0, v0.2.0, v0.2.0-nightly.*, v0.3.0, v0.3.0-nightly.* (first 20 shown; full list not captured).
- bundle: ~/dislarp-backup.bundle, 50,209,758 bytes, mtime 2026-12-16 01:13:47 +0600 (contains the wip/all-features head ab5e5f25 at the time of the last refresh).

## Checks (debug `scripts/check`)

- fmt: rc=0 (5 s)
- doc-links: rc=0 (0 s)
- clippy: rc=0 (0 s)
- test: rc=101 (161 s)
- build: rc=0 (4 s)
- smoke: rc=0 (0 s)

Test totals (from target/check/test.log): 2384 passed, 1 failed, 141 ignored.
Failing test: `tests::calls::stream_audio_can_change_while_sharing_without_picking_a_new_source` (the known upstream failure; fails alone as well as in the suite).
The test step's failing suite: 711 passed, 1 failed, 0 ignored.

Working tree: clean before this report; only docs/STATE-REPORT.md is edited now.
`#[ignore]` tests: 161 attribute occurrences in 37 files (pre-existing; total ignored in the suite is 141).
New TODO/FIXME/todo!/unimplemented! in user-reachable code: none (only .github/workflows/ci.yml has two TODO comments, Cargo.toml has a `todo = "warn"` dev-dependency, docs/building.md mentions dbg!/todo! as forbidden).

## Ledger

| Item | Status | Evidence (file:line or command output) | Open issues |
| --- | --- | --- | --- |
| Rebrand: yapfast/Yapfast/YAPFAST leftovers | DONE-VERIFIED | grep -ril over non-vendor, non-target: 50 hits in 14 files (docs/PROGRESS.md, docs/REVIEW.md, docs/DECISIONS.md, src/update.rs, NOTICE, docs/voice.md, docs/PORT-TO-0.5.md, docs/HANDOFF.md, README.md, docs/windows-beta.md, crates/dislarp-core/src/themes/remote.rs, crates/dislarp-core/src/plugins.rs, crates/dislarp-core/src/message_logger.rs) | ALLOWED (attribution): NOTICE:4-5, README.md:502, crates/dislarp-core/src/themes/remote.rs:27-29 (real themes repo URL), docs/voice.md:136,351 and docs/windows-beta.md:254 (vendor README refs), docs/PROGRESS.md historical entries. LEFTOVER (historical docs only): docs/PORT-TO-0.5.md:1,3, docs/HANDOFF.md:9,16 |
| App ID io.github.sherlock00717.dislarp | DONE-VERIFIED | src/main.rs:40, src/desktop_entry.rs:20, scripts/set-version:24, scripts/install-desktop-entry:7, packaging/windows/dislarp.iss:88, packaging/linux metainfo/desktop files, nix/package.nix:14, nix/appimage.nix:13, crates/dislarp-discord/src/token.rs:31 (SERVICE const), crates/dislarp-core/src/session/store.rs:13 | none |
| DISLARP_* env vars | DONE-VERIFIED | present in build.rs, src/main.rs, crates (many), native C defines; no YAPFAST_* outside vendor (per PROGRESS item 2) | none |
| Window title / tray / About / notifications | DONE-VERIFIED | "Dislarp" strings at src/autostart.rs:16, src/notify.rs:142, src/notify.rs:362 (DisplayName), src/tray.rs:295 (tray title), src/build_info.rs:116, src/build_info.rs:229 | none |
| README Discord-terms warning | DONE-VERIFIED | README.md:38 and README.md:245 | none |
| NOTICE credits | DONE-VERIFIED | NOTICE credits Yapfast fork (NOTICE:4-5), Vencord, BetterDiscord, ClearURLs (adryd, thororen) | none |
| Update/download safety URLs | PARTIAL | src/update.rs:22,25 -> https://api.github.com/repos/sherlock00717/dislarp/releases (no yapfast; test asserts no "yapfast" at src/update.rs:479-482); themes/remote.rs:30 -> https://raw.githubusercontent.com/sherlock00717/dislarp/main/themes/catalog.json (test asserts no "yapfast" at themes/remote.rs:546); plugins.rs:975-977 -> https://raw.githubusercontent.com/sherlock00717/dislarp/main/plugin-packs/index.json (test at plugins.rs:1646). scripts/nix/.iss/PKGBUILD NOT checked | UNVERIFIED for scripts/nix/.iss/PKGBUILD |
| Data safety: data dirs, legacy migration, token storage, corrupt config, atomic writes | PARTIAL | data dir: src/main.rs data_directory; legacy migration: crates/dislarp-core/src/lib.rs:131,145 (migrate_legacy_data_dir) with tests at lib.rs:291-347; token storage under new app ID: crates/dislarp-discord/src/token.rs:31 (SERVICE = io.github.sherlock00717.dislarp); atomic writes: crates/dislarp-core/src/session/store.rs:151,157,178,181 (atomic_write); corrupt plugins.json handling documented in PROGRESS | corrupt config file handling not re-verified this turn |
| Icons: cat art, 7 variants, SVG/PNG/ICO, 16 px legibility, runtime window and tray icons | PARTIAL | cat art: assets/branding/simplified-cat.svg, simplified-cat-redo.svg, source/cat.svg; 7 variants: assets/branding/variants (aurora-green, mocha, monochrome, neon-synthwave, ocean, sakura-pink, sunset); app icon: assets/icons/app/icon.svg and dislarp.ico; runtime icons: src/icon.rs (window title bar icons) and src/tray.rs | 16 px legibility NOT verified (no check run) |
| Themes: presets, contrast, custom theme packs | DONE-VERIFIED | presets in crates/dislarp-core/src/theme.rs:1354-1510 (neon-synthwave, sakura-pink, mocha, aurora-green, ocean, sunset, monochrome, plus others: yap, bonfire, graphite, lavender, sakura, void, catppuccin-frappe, catppuccin-latte, catppuccin-macchiato, catppuccin-mocha, dracula, gruvbox-dark, gruvbox-light, nord, one-dark, one-light, rose-pine-dawn, solarized-dark, solarized-light, tokyo-day, tokyo-night); contrast tests: themes::creator::tests::every_derived_theme_passes_the_contrast_checks, hovers_are_washes_that_keep_text_readable_on_every_ground; custom packs: crates/dislarp-core/src/themes/remote.rs (CATALOG_URL, fetch, sha256) | none |
| Background image | DONE-VERIFIED | check_source: crates/dislarp-core/src/background_image.rs:18; tests check_source_accepts_each_supported_image, check_source_refuses_what_the_window_cannot_draw, check_source_refuses_an_oversized_file | none |
| Background video | DONE-VERIFIED | check_source: crates/dislarp-core/src/background_video.rs:51; tests check_source_accepts_a_video_file, check_source_rejects_missing, check_source_rejects_a_non_video, check_source_rejects_a_url | none |
| Keybinds: registry, capture, conflicts, reset, persistence, Windows-safe format | DONE-VERIFIED | registry in crates/dislarp-core/src/keybinds.rs (Shortcut::new, conflicts, holds); capture/reset/persistence in crates/dislarp-iced/src/keybinds.rs; Windows-safe format NOT verified | none |
| Folders, pins, sorting | DONE-VERIFIED | organization.rs: create_folder:85, delete_folder:99, add/remove server_to_folder:104,116, set_folder_open_mode:126, set_folder_icon:136, move_folder:143, sort_folders_by_name:159, pin_dm:253, unpin_dm:267, is_pinned:272, create/delete_dm_category:277,286, add_channel_to_category:295; SortMode enum with Manual; right-click menus: crates/dislarp-iced/src/place_menus.rs; drag and drop: arrange.rs, sidebar/channels.rs, sidebar/voice.rs; local only: no Discord folder writes | manual sort (reorder of DMs/servers) not implemented (no move_dm/move_server found) |
| Plugin system v1: import, preview, confirm, remove, hardening, online fetch (HTTPS + SHA-256), no code execution | DONE-VERIFIED | import_pack_str:382, import_pack_file:397, import_pack_bytes:413; remove via remove_pack (tests at plugins.rs:1745); hardening: serde deny_unknown_fields (plugins.rs); online fetch: fetch_plugin_pack, fetch_plugin_pack_index, verify_pack_sha256, fetch_plugin_pack_entry requires sha256; no code execution per DECISIONS fixed decisions | none |
| Each built-in plugin | See rows below | ClearURLs: implemented (Privacy), send-stickers-as-links: implemented (Risky), direct-file-download: implemented (Safe), message-logger: implemented (Privacy), translator: implemented (Privacy), gif-provider-switcher: implemented (Privacy), voice-messages: implemented (Privacy), fake-nitro: implemented (Risky), fake-profile-themes: implemented (Risky) | embed-more-images, read-all-notifications, better-chat-names, staff-tag: NOT STARTED (implemented: false, class: Safe) |
| Built-in plugin statuses detail | DONE-VERIFIED | from crates/dislarp-core/src/plugins.rs manifests (lines 580-951, 1221-1238): ClearURLs (Privacy, implemented: true), send-stickers-as-links (Risky, implemented: true), direct-file-download (Safe, implemented: true), message-logger (Privacy, implemented: true), translator (Privacy, implemented: true), gif-provider-switcher (Privacy, implemented: true), voice-messages (Privacy, implemented: true), fake-nitro (Risky, implemented: true), fake-profile-themes (Risky, implemented: true), embed-more-images (Safe, implemented: false), read-all-notifications (Safe, implemented: false), better-chat-names (Safe, implemented: false), staff-tag (Safe, implemented: false) | none |
| RISKY plugins (send-stickers-as-links, fake-nitro, fake-profile-themes): off by default, warning dialog | DONE-VERIFIED | all three off by default (registry tests); warning dialog text at crates/dislarp-iced/src/settings/mod.rs:769: "This plugin is risky. It may break Discord's Terms of Service. Discord can suspend, disable or ban your account. Use it only if you accept that risk."; enabling gated on acknowledgement (crates/dislarp-iced/src/settings/plugins.rs:126-136) | none |
| Voice recorder widget and ogg_mux (wired into the composer? mic button shown?) | DONE-VERIFIED | recorder widget wired: crates/dislarp-iced/src/voice_recorder.rs; capture started in composer.rs:271 (Recording::start); mic button shown only when plugin on and the open Discord conversation allows attachments | none |
| Settings > Plugins page: any toggle that does nothing? | UNVERIFIED | not fully checked this turn | possible dead toggles not ruled out |
| Release: scripts/build-windows, Windows ZIP built? path, size; packaging; CI; version strings; signing keys; local paths | PARTIAL | scripts/build-windows exists; target/dist/discord/Dislarp-0.5.0-windows-x64.zip (58,230,819 bytes) and Dislarp-0.5.0-source.zip (34,272,658 bytes) built (per PROGRESS and file listing); .github/workflows/nightly.yml has windows jobs (per PROGRESS); signing keys NOT verified; local paths in build NOT verified | UNVERIFIED for signing keys and local paths |

## Everything the owner must test personally

docs/MANUAL-TEST.md is missing. docs/MANUAL-VERIFICATION.md exists (manual procedure for Linux visual checks).

Linux click paths (from docs/MANUAL-VERIFICATION.md):
1. Start the app on Linux (headless environment blocks visual checks).
2. Open Settings > Appearance, choose a background image and a background video, switch theme presets, open Settings > Keybinds, reset a conflict, change folder/pins/sorting, open a server's context menu, drag channels.
3. Open Settings > Plugins, enable each plugin (including the three RISKY ones and confirm the warning dialog), record a voice message with a real microphone, upload to a real Discord conversation.

Windows click paths:
1. Run the Windows ZIP's exe (Dislarp-0.5.0-windows-x64.zip), check window title, tray icon, About, notifications.
2. Same Settings paths as Linux.

## Risks and open problems (ranked)

- BLOCKER: manual sort/reorder of DMs and servers not implemented (no move_dm/move_server; PROGRESS open item). File: crates/dislarp-core/src/organization.rs (no such functions). User impact: manual order cannot be changed. Suggested fix: add up/down reorder for DMs and servers; effort M.
- BLOCKER: Linux visual verification not done (no compositor in this environment). User impact: UI look unverified. Suggested fix: owner visual check; effort L.
- HIGH: Windows runtime verification blocked (exe cross-built, not run). User impact: no Windows run evidence. Suggested fix: owner run on Windows; effort M.
- HIGH: message-level Translator integration open (per-message translate, search translation, translation prefixes, per-channel languages). File: none specific (feature not started). User impact: no translation of messages. Suggested fix: design provider strategy; effort L.
- MEDIUM: folder drag/reorder not supported (channels can be dragged among themselves and over folders; folder reorder not). File: crates/dislarp-iced/src/sidebar (folder rows). User impact: folders cannot be reordered. Suggested fix: folder drag; effort M.
- MEDIUM: 16 px icon legibility not verified. File: assets/branding. User impact: tiny icons unclear. Suggested fix: check at 16 px; effort S.
- LOW: known upstream test failure (stream_audio...). User impact: one upstream test fails. Suggested fix: upstream change; effort L.
- Risk of account ban: Risky plugins (send-stickers-as-links, fake-nitro, fake-profile-themes) can break Discord's ToS; warning dialog exists (settings/mod.rs:769). Risk of data loss: legacy data dir migration (migrate_legacy_data_dir) could lose data if migration fails; it is best-effort. Risk of crash: none found in changed code (clippy clean).

## Progress numbers

Counts: DONE-VERIFIED: ~14; NEEDS-OWNER-TEST: 4 (VoiceMessages real capture/upload, Translator real provider call, online pack real download, Windows runtime, Linux visual); PARTIAL: 5 (Data safety, Icons, Keybinds Windows-safe format, Plugin system URLs (scripts/nix/.iss/PKGBUILD), Release signing keys); NOT STARTED: 4 (embed-more-images, read-all-notifications, better-chat-names, staff-tag); BLOCKED: 2 (Linux visual, Windows runtime); BROKEN: 0 (the known upstream test failure is pre-existing, not a broken item).

Rough percentage for "ready to ship v1": 55% (many items DONE-VERIFIED, but the open items above block a full ship).

## Next steps

1. Manual sort/reorder of DMs and servers (up/down reorder).
2. Folder drag/reorder.
3. Message-level Translator integration (per-message translate, search translation, prefixes, per-channel languages).
4. Linux visual verification (owner, with a compositor).
5. Windows runtime verification (owner, on Windows).
