# State report

Honest status of the 9 gap-closure items from the previous report on
`wip/all-features`, updated after commits `325ce362` through the final docs
commit. This report does not mark a behavior verified unless a test or a real
command exercised it. Runtime checks that need a display, a real
microphone/Discord account, a network provider or a Windows machine are in
`docs/MANUAL-TEST.md`.

## Environment and checks

- Repository: `~/dislarp`, branch `wip/all-features`. No push, no stash, no
  `cargo fmt --all`.
- Full `scripts/check` after the final commit: `fmt` rc=0,
  `doc-links` rc=0, `clippy` rc=0, `build` rc=0, `smoke` rc=0.
  `test` rc=101 only because of the pre-existing upstream failure
  `tests::calls::stream_audio_can_change_while_sharing_without_picking_a_new_source`
  in `dislarp-iced` (suite result: 715 passed, 1 failed, 0 ignored; full
  workspace totals: 2394 passed, 1 failed, 142 ignored across 11 test
  binaries).
  During item 9 a second failure appeared once in
  `voice_messages_consent_settings_and_visible_errors` because parallel tests
  building their own window reset the shared Voice Messages flag.
  `APP_START_LOCK` in `tests/mod.rs` now serializes Voice Messages tests
  with app construction; the final check has only the known upstream failure.
- `scripts/test-fake-discord sends_a_voice_message_upload_and_posts_it`:
  passed (1 test) using `testing/fake_discord.ts`.
- Item 8 Windows build (run without the `XWIN_SDK_VERSION=10.0.19041`
  workaround): `nix develop path:./nix#windows --command scripts/build-windows
  discord --no-installer` succeeded on the first try, rc=0, 5m 18s
  (`~/win-build.log`). No SDK error occurred. Output:
  - `target/x86_64-pc-windows-msvc/release/dislarp.exe`: 131,494,912 bytes.
    Its SHA-256 changes with each commit because build info embeds the commit
    hash; the final value is in `BUILD.json`/`SHA256SUMS.txt` and the final
    response.
  - `target/dist/discord/Dislarp-0.5.0-windows-x64.zip`: built; 58,442,880
    bytes (55.7 MiB) at the first item 8 run, then rebuilt from the final
    commit. Exact final size and SHA-256 are in `SHA256SUMS.txt` and the final
    response. It holds
    `Dislarp-0.5.0-windows-x64/dislarp.exe` (131,494,912 bytes) plus
    `BUILD.json`, `LICENSE.txt`, `README.txt`, `SOURCE.txt`,
    `THIRD-PARTY.json`, `licenses/` (1,047 entries total).
  - `strings -a dislarp.exe`: 0 matches for `/home/`; 1 match for
    `/nix/store` but it is not a path (it is part of the package-store-name
    detection string `.../nix/store/Nix/...`); build directory: 1 match,
    `/dislarp/target/x86_64-pc-windows-msvc/release/build/glutin_wgl_sys/fc2639cc783976e0/out/wgl_extra_bindings.rs`
    (home prefix is remapped to `/dislarp` by `scripts/release-env`, but this
    still names the build target directory). This remains an open issue.
- Icons rendered and viewed: `/tmp/dislarp-icons/all-simplified-16.png` and
  `/tmp/dislarp-icons/neon-render-16-big.png`.
- Signing keys: `packaging/keys/{stable,stable-backup,nightly}.pub` were
  replaced with new Dislarp minisign keys. Fingerprints: stable
  `DF6D1FFAAEC4807C`, stable-backup `10C92A8EBBA3A31E`, nightly
  `0C0E141A1B8E26B6`. Private keys are outside the repository at
  `~/.minisign/dislarp-{stable,stable-backup,nightly}.key` (mode 600, no
  passphrase because they were generated non-interactively).
- Working tree: clean after the final commit; this commit includes the
  test-isolation fix and this report. Backup bundle:
  `~/dislarp-backup.bundle`, recreated after the final commit.

## What changed in these 9 items

1. Re-rated item 1 and fixed real defects:
   `background_video::plays(focused, minimized)` now stops background video
   when the window loses focus or is minimized, or images are off;
   `app/view.rs` clears `picture.animation` and keeps the static first frame.
   The Ogg muxer rejected by `opusinfo` was fixed (`ogg_mux.rs`: serial,
   page layout, pre-skip from encoder lookahead=312; `opus.rs` lookahead),
   and both `opusinfo` and `ffprobe` now read the prepared file. The fake
   Discord server stores voice attachment flags, waveform and duration, and
   the fake-Discord voice-upload test passes. The mic button stays hidden
   without attach permission.
2. Removed `read-all-notifications` and `better-animations` from the
   planned plugin list (14 to 12 plugins); BetterAnimations is covered by
   Settings > Accessibility reduced motion and is documented as such.
3. Added `themes/catalog.json` (`{"version":1,"themes":[]}`) and
   `plugin-packs/index.json` (one real sample entry for
   `docs/plugin-packs/theme-pack.json` with matching SHA-256, because the
   parser rejects an empty list). Added core validity tests and UI tests
   for 404/offline notices.
4. Hid `Manual` from both DM and server sort menus (the smaller change);
   kept `SortMode::Manual` for compatibility.
5. Wrote `docs/PLUGINS-AUDIT.md` listing every Settings > Plugins control
   and what it changes; no dead control was found by the code audit.
6. Checked scripts, nix, `.iss`, PKGBUILD for active Yapfast URLs (none),
   replaced reused Yapfast signing keys, recorded URL/key/icon audit in
   `docs/RELEASE-AUDIT.md`, and rendered 16 px icons (simplified cat faces
   are legible; full neon `icon.svg` at 16 px is noisy and still open).
7. Wrote `docs/MANUAL-TEST.md` with Linux and Windows click paths for all
   unprovable items.
8. Built the Windows ZIP from the current source (results above).
9. Updated this report, added `docs/MISSION.md`, fixed the Voice Messages
   test-isolation race, and created a backup bundle after the final commit.

## Ledger

| Item | Status | Evidence (file:line or command output) | Open issues |
| --- | --- | --- | --- |
| Rebrand: yapfast/Yapfast/YAPFAST leftovers | DONE-VERIFIED | grep over non-vendor/non-target: only attribution and historical docs; see prior audit | Allowed attribution/historical docs only |
| App ID io.github.sherlock00717.dislarp | DONE-VERIFIED | src/main.rs:40, src/desktop_entry.rs:20, scripts/set-version:24, scripts/install-desktop-entry:7, packaging/windows/dislarp.iss:88, Linux metainfo/desktop, nix/package.nix:14, nix/appimage.nix:13, crates/dislarp-discord/src/token.rs:31, crates/dislarp-core/src/session/store.rs:13 | none |
| DISLARP_* env vars | DONE-VERIFIED | present in build.rs, src/main.rs, crates and native C defines; no YAPFAST_* outside vendor | none |
| Window title / tray / About / notifications | PARTIAL | "Dislarp" strings at src/autostart.rs:16, src/notify.rs:142,362, src/tray.rs:295, src/build_info.rs:116,229 | Runtime window/tray/About/notification display needs Linux and Windows manual checks |
| README Discord-terms warning | DONE-VERIFIED | README.md:38,245 | none |
| NOTICE credits | DONE-VERIFIED | NOTICE credits Yapfast fork, Vencord, BetterDiscord, ClearURLs (adryd, thororen) | none |
| Update/download safety URLs | DONE-VERIFIED | src/update.rs:22,25 -> https://api.github.com/repos/sherlock00717/dislarp/releases (test asserts no "yapfast"); themes/remote.rs:30 -> https://raw.githubusercontent.com/sherlock00717/dislarp/main/themes/catalog.json; plugins.rs:975-977 -> .../plugin-packs/index.json; scripts/nix/.iss/PKGBUILD checked, no active yapfast links | Real network update/download not run here; see MANUAL-TEST |
| Data safety: data dirs, legacy migration, token storage, corrupt config, atomic writes | PARTIAL | data dir src/main.rs; migrate_legacy_data_dir crates/dislarp-core/src/lib.rs:131,145 with tests 291-347; token SERVICE io.github.sherlock00717.dislarp; atomic_write crates/dislarp-core/src/session/store.rs:151,157,178,181; corrupt plugins.json handling documented in PROGRESS | Corrupt config file handling not re-verified this turn |
| Icons: cat art, 7 variants, SVG/PNG/ICO, 16 px legibility, runtime window/tray icons | PARTIAL | simplified-cat.svg, simplified-cat-redo.svg, source/cat.svg; variants aurora-green, mocha, monochrome, neon-synthwave, ocean, sakura-pink, sunset; icon.svg and dislarp.ico (16,24,32,48,64,128,256 px); window/tray, variant and generated 16 px frames now use `simplified.svg` (commit `cf5d7e80`); test `the_16_px_icon_uses_the_simplified_cat_face` passes | Linux/Windows desktop visual check of window/tray icons still pending |
| Background image | DONE-VERIFIED | check_source crates/dislarp-core/src/background_image.rs:18; tests check_source_accepts_each_supported_image, check_source_refuses_what_the_window_cannot_draw, check_source_refuses_an_oversized_file | none |
| Background video | PARTIAL | check_source background_video.rs:51; tests check_source_accepts_a_video_file, rejects_missing/non_video/url, oversized file, off switch/disabled video, plays(focused,minimized) pause gating; view test handles bad file and pause states; app/view.rs clears animation when not playing; 64 MiB size limit enforced by check_source | CPU use unmeasured in headless environment; static fallback appearance needs visual check; see MANUAL-TEST |
| Keybinds: registry, capture, conflicts, reset, persistence, Windows-safe format | PARTIAL | registry crates/dislarp-core/src/keybinds.rs (Shortcut::new, conflicts, holds); capture/reset/persistence crates/dislarp-iced/src/keybinds.rs | Windows-safe format not verified on Windows; see MANUAL-TEST |
| Folders, pins, sorting | PARTIAL | organization.rs create_folder:85, delete_folder:99, server_to_folder:104,116, set_folder_open_mode:126, set_folder_icon:136, move_folder:143, sort_folders_by_name:159, pin_dm:253, unpin_dm:267, is_pinned:272, create/delete_dm_category:277,286, add_channel_to_category:295; place_menus.rs; drag arrange.rs, sidebar/channels.rs, sidebar/voice.rs; Manual option offered; up/down reorder for servers and DMs; folder drag handle in Settings; rail follows manual server order, sidebar follows manual DM order; tests `manual_sort_is_offered_with_reorder`, `manual_reorder_moves_servers_and_dms` and organization manual order tests pass | Visual drag check in a real window manual |
| Plugin system v1: import, preview, confirm, remove, hardening, online fetch (HTTPS + SHA-256), no code execution | DONE-VERIFIED | import_pack_str:382, import_pack_file:397, import_pack_bytes:413; remove_pack tests at plugins.rs:1745; serde deny_unknown_fields; fetch_plugin_pack, fetch_plugin_pack_index, verify_pack_sha256, fetch_plugin_pack_entry requires sha256; no code execution per DECISIONS | Live network fetch UI needs owner test |
| Built-in plugin registry statuses (12 plugins: 9 implemented, 3 planned) | DONE-VERIFIED | crates/dislarp-core/src/plugins.rs manifests: ClearURLs, send-stickers-as-links, direct-file-download, message-logger, translator, gif-provider-switcher, voice-messages, fake-nitro, fake-profile-themes are implemented; embed-more-images, better-chat-names, staff-tag are planned (`implemented: false`); plugins core tests pass (48) | 3 planned plugins are NOT STARTED (embed-more-images, better-chat-names, staff-tag) |
| Built-in plugin behaviors: ClearURLs, direct-file-download, message-logger, send-stickers-as-links, fake-nitro, fake-profile-themes | DONE-VERIFIED | Core logic/settings tests and options handling in crates/dislarp-core/src/plugins.rs; RISKY warning gate in settings/mod.rs:769 and settings/plugins.rs:126-136; no real Discord posting run here | Real Discord side effects need owner test with a test account |
| Translator plugin (explicit translate box) | PARTIAL | Plugin module, settings and validation/tests exist; explicit box, per-channel languages, `$xx` prefix, per-message menu Translate (result banner), `$xx` search translation; consent gating checked on every send path and stale TranslateSubmit is refused; core translator tests (12) and settings tests pass | No real provider API call run; search translation only through a `$xx` prefix; no automatic translation (per-channel or other) exists |
| GIF Provider Switcher | PARTIAL | Plugin module/settings and tests exist; docs/PROGRESS.md records implemented status | Real Tenor/Giphy API call and GIF picking need owner network test |
| Voice Messages | PARTIAL | Voice recorder widget wired (crates/dislarp-iced/src/voice_recorder.rs, Recording::start in composer.rs:271); mic button only when plugin on and conversation allows attachments; test voice_message_button_is_hidden_without_attach_permission passes; Ogg mux fixed and `prepared_ogg_is_readable_by_an_independent_reader` passes with `opusinfo` and `ffprobe`; fake-Discord `sends_a_voice_message_upload_and_posts_it` passes | Real microphone capture and real Discord upload need owner test in MANUAL-TEST |
| RISKY plugins (send-stickers-as-links, fake-nitro, fake-profile-themes): off by default, warning dialog | DONE-VERIFIED | All three off by default (registry tests); warning text settings/mod.rs:769; enabling gated on acknowledgement settings/plugins.rs:126-136 | Account-ban risk remains if owner enables them |
| BetterAnimations native reduced motion | DONE-VERIFIED | Settings > Accessibility: Enable Reduced Motion, Sync with computer setting, animation choices; tests reduced_motion_stills_animations_and_can_follow_the_desktop and accessibility_keeps_the_text_size_and_the_animations pass | Desktop "sync with computer" itself needs visual/Windows check in MANUAL-TEST |
| ReadAllNotificationsButton removed from Planned list | DONE-VERIFIED | Removed manifest/assertions; Planned count 14 -> 12; plugins tests updated and pass; docs/PROGRESS.md notes it | none |
| Settings > Plugins page: any control that does nothing? | DONE-VERIFIED | docs/PLUGINS-AUDIT.md lists every control and its handler/setting; code audit found no dead control; plugin configuration/state reads checked in core settings | Controls that call external providers or real devices are covered by PARTIAL rows and MANUAL-TEST |
| Fetched repository files themes/catalog.json and plugin-packs/index.json | DONE-VERIFIED | themes/catalog.json and plugin-packs/index.json added; core tests the_repository_catalog_file_is_valid and the_repository_plugin_pack_index_is_valid pass; iced assertions for 404/offline index errors and theme_marketplace_shows_404_and_offline_notices pass | Real network download needs owner test |
| Manual sort and local reorder | DONE-VERIFIED | settings/organization.rs offers Manual for DM and server sort, up/down reorder for servers and DMs, drag handle on local folders; rail and sidebar apply the manual order; tests `manual_sort_is_offered_with_reorder`, `manual_reorder_moves_servers_and_dms`, organization manual order tests pass | Drag in a real window needs a visual check |
| Active release URLs (scripts, nix, .iss, PKGBUILD) | DONE-VERIFIED | grep found no active yapfast links; .iss and PKGBUILD point to sherlock00717/dislarp; docs/RELEASE-AUDIT.md records audit | Real release/update run needs owner test |
| Release signing keys | PARTIAL | Replaced reused Yapfast keys in packaging/keys/{stable,stable-backup,nightly}.pub with new Dislarp minisign keys; built-in key test passes; private keys outside repo at ~/.minisign/dislarp-*.key (mode 600, no passphrase) | Owner must copy/protect the private keys and add the nightly signing secret for CI; signed update flow not run end-to-end |
| Release Windows ZIP and local-path audit | PARTIAL | Rebuilt after mapping `$dislarp_root/target=/dislarp-target` in scripts/release-env: build rc=0 (18m02s); exe 131,608,064 bytes; ZIP 58,474,778 bytes at target/dist/discord/Dislarp-0.5.0-windows-x64.zip (SHA-256 `69e62606...`); strings: 0 `/home/`, 1 non-path `/nix/store`, 1 build-dir match `/dislarp-target/x86_64-pc-windows-msvc/release/build/glutin_wgl_sys/.../wgl_extra_bindings.rs` | Remapped target-dir string still appears; Windows runtime not tested |
| Message-level Translator integration | PARTIAL | Per-message menu Translate (Action::Notice banner), search `$xx` translation, `$xx` prefixes, per-channel languages in Settings and translator::directed/translate_for; core and settings tests pass | Real provider call needs owner test; search translation only via `$xx` prefix |
| Linux visual verification | BLOCKED | Not run this turn (no visual check executed); MANUAL-TEST.md gives click paths | Owner must run on a Linux desktop |
| Windows runtime verification | NEEDS-OWNER-TEST | Windows exe and ZIP cross-built; no Windows machine here; MANUAL-TEST.md gives click paths | Owner must run on Windows |
| Owner-only runtime checks (real mic/upload, real Translator/GIF providers, live network UI, desktop reduced-motion sync) | NEEDS-OWNER-TEST | docs/MANUAL-TEST.md lists exact Linux and Windows click paths for all unprovable items | Owner tests and records results |
| Release signing keys without a passphrase | NEEDS-OWNER-TEST | Private keys in `~/.minisign/dislarp-*.key`; passphrase and GitHub `NIGHTLY_SIGNING_KEY` secret were not changed (non-interactive environment, no GitHub access) | Owner sets the passphrase, updates nightly.yml/minisign usage, and adds the repository secret |
| Known upstream test failure tracking | DONE-VERIFIED | `docs/UPSTREAM-ISSUES.md` records test, crate, cause, effect and next step | Upstream fix still needed |

## Everything the owner must test personally

`docs/MANUAL-TEST.md` now exists and gives exact Linux and Windows click
paths for every unprovable item: window/tray/About/notifications, theme
marketplace 404/offline/online fetch, plugin pack index/download, background
video pause on focus loss/minimize and static fallback/CPU use, real
microphone voice recording and real Discord upload, Translator and GIF
provider calls, Settings > Plugins controls, RISKY plugin warning/off-by-
default, keybinds on Windows, folder/pin/sorting drag behavior, reduced
motion sync with the computer setting, and Windows ZIP runtime checks.
`docs/MANUAL-VERIFICATION.md` remains the older Linux visual checklist.

## Risks and open problems (ranked)

- BLOCKER: Linux visual verification not done (no compositor run here). User
  impact: UI appearance and static fallback unverified. Suggested fix: owner
  runs docs/MANUAL-TEST.md on Linux.
- HIGH: Windows runtime verification blocked (exe cross-built, not run). User
  impact: no Windows run evidence. Suggested fix: owner runs MANUAL-TEST.md
  on Windows.
- MEDIUM: Signing private keys still have no passphrase (non-interactive
  environment); owner must set one with `minisign -C` and add the nightly
  secret to CI. Steps: `docs/RELEASE.md`.
- MEDIUM: Windows exe still contains a remapped target-dir string
  `/dislarp-target/x86_64-pc-windows-msvc/release/build/glutin_wgl_sys/.../wgl_extra_bindings.rs`
  (no `/home/` or real `/nix/store/` paths).
- LOW: Known upstream test failure (stream_audio...); tracked in
  `docs/UPSTREAM-ISSUES.md`.
- Message-level Translator is partial: explicit translate box, message-menu
  Translate, `$xx` search prefix and per-channel languages exist; automatic
  translation (including per-channel) is NOT built, so text is never sent
  without a user action, and each action is gated on plugin consent. Real
  provider calls need owner tests.
- Manual sort/reorder and the 16 px simplified icons are implemented;
  drag behavior and desktop icon appearance still need a visual check.
- Risks: Risky plugins can break Discord ToS (warning dialog exists);
  legacy data dir migration is best-effort and could lose data if migration
  fails; background video CPU use is unmeasured in headless mode; no crash
  found in changed code (clippy clean).

## Not built

These are not implemented, are not verified, and are not counted as done:

- **BetterAnimations**: not a plugin. Its behavior is covered by
  Settings > Accessibility (Enable Reduced Motion, animation choices, Sync
  with computer setting); removed from the planned plugin list.
- **EmbedMoreImages**: planned plugin (`implemented: false`), deferred. The
  app embeds PNG, JPEG and GIF; extra formats (APNG, WebP, AVIF, BMP, ICO,
  CUR, jfif) were not added; niche value.
- **BetterChatNames**: planned plugin (`implemented: false`), deferred.
  Cosmetic only; channel names show as Discord sends them.
- **StaffTag**: planned plugin (`implemented: false`), deferred. The
  timeline has no role ids or role-to-permission map to find staff by.

## Progress numbers

Counts by ledger row (34 rows):
- DONE-VERIFIED: 18
- PARTIAL: 12
- NEEDS-OWNER-TEST: 3 (Windows runtime; owner-only runtime checks; signing
  keys without a passphrase)
- BLOCKED: 1 (Linux visual verification)
- NOT STARTED: 0 ledger rows; the four "Not built" items above (and the
  planned plugins) are not counted as done.
- BROKEN: 0 (the known upstream test failure is pre-existing, not a broken
  item).

## Full check after this update

`scripts/check` (debug) on the committed tree: fmt rc=0, doc-links rc=0,
clippy rc=0, test rc=101 (only
`tests::calls::stream_audio_can_change_while_sharing_without_picking_a_new_source`
failed), build rc=0, smoke rc=0. Test totals: 2400 passed, 1 failed,
142 ignored (previous report: 2394 passed, 1 failed, 142 ignored).
