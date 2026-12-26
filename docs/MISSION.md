# Dislarp mission

Dislarp is a native, light-on-memory Discord client for Linux and Windows,
forked from Yapfast and rebuilt under its own name, app id and release
identity. It must stay honest about what works: a feature is listed as done
only when a test or a real run exercised it, and anything that needs a
display, a real microphone, a real network provider or a Windows machine is
listed for the owner to test in `docs/MANUAL-TEST.md`.

## Rules for changes

- Work in `~/dislarp` on `wip/all-features`; do not stash or push without
  being asked.
- Make the smallest change that closes the gap; do not fake progress.
- Keep Discord changes local unless the user asks to touch Discord data.
- Run `scripts/check` after each change; the known upstream test
  `tests::calls::stream_audio_can_change_while_sharing_without_picking_a_new_source`
  is the only accepted failure until upstream fixes it.
- Never reuse Yapfast's URLs, keys or identity. Releases use Dislarp's own
  HTTPS addresses and Dislarp's own minisign keys (`packaging/keys/*.pub`;
  private keys stay outside the repository).
- Downloaded plugin packs are data only. They are fetched over HTTPS, their
  SHA-256 is checked before parsing, and nothing installs without a preview
  and explicit confirmation.
- Privacy plugins are off by default, ask for consent, and say what leaves
  the machine.
- Keep this report current: `docs/STATE-REPORT.md` counts and statuses must
  match the evidence in the repository; `docs/MANUAL-TEST.md` lists every
  unproven check with exact Linux and Windows click paths.

## Mission ledger (R0-R11)

| Task | Status | Evidence | Commit | Open items |
| --- | --- | --- | --- | --- |
| R0 Baseline | DONE-VERIFIED | branch `wip/all-features`, clean tree at `942978eb`; debug `scripts/check`: fmt 0, doc-links 0, clippy 0, test 101, build 0, smoke 0; 2401 passed, 1 failed (known `stream_audio_can_change_while_sharing_without_picking_a_new_source`), 142 ignored; log `~/mission-r0-check2.log`. | pending | none |
| R1 Folder/server drag and menus | INCOMPLETE (code + core/iced tests pass; headless screenshots not run) | Local folders on rail as local:<id>, drag/drop and context menus, color, rename via Settings, delete, add/remove, channel/DM pin rows; `local_folder` tests pass. | 6afeae9d | Headless UI screenshots not exercised; `scripts/check` not rerun after R1/R2. |
| R2 Pins and sorting completeness | INCOMPLETE (code + tests; screenshots missing) | Local channel pins on top, DM pin order moves, pins pruning, folder/server/name/unread/recent/manual sorting; core tests 22 pass, iced `local_folder` tests pass. | 6afeae9d | Headless UI screenshots not exercised; settings page visual check pending. |
| R3 BetterAnimations (Appearance) | INCOMPLETE (tests pass; screenshots missing) | Settings > Appearance Animations Off/Reduced/Normal/Lively + Reduce Motion switch, OS default; `motion_` tests 11 pass. | 6afeae9d | Headless UI screenshots not exercised; list of upstream animation file:line not written. |
| R4 BetterChatNames | DONE (code + tests; visual check pending) | Core formatter, channel-mention display and window-title formatting tests pass; applied to header, sidebar/favorites, search, timeline, composer placeholder, inbox, unreads, peek, forward, browse channels, switcher, rail, call/voice labels and the guild window title; iced markdown and UI tests pass. | uncommitted | Real-window visual check pending. |
| R5 Embed More Images | DONE (code + fixture tests; real-window visual check pending) | BMP/ICO/CUR gated decoders via image features bmp/ico; CUR header patch; still-AVIF fixture decodes through the bundled FFmpeg/dav1d path; fixture test covers plugin off/on for BMP/ICO/CUR and AVIF; existing iced media tests cover attachment/embed rendering; JPEG/APNG/WebP unchanged. | uncommitted | Real-window visual check pending. |
| R6 StaffTag | INCOMPLETE | Core `Application::author_is_staff` + bit test; STAFF chip in author line; plugin toggle flag. | 6afeae9d | No fake-Discord integration test with roles changing/cache missing; UI test missing. |
| R7 Per-channel auto translation | DONE (code + tests; real provider visual pending) | Core auto flag (off by default), code/URL stripping, 10 msg/min and 5000 char/min caps; timeline Auto trigger in `crates/dislarp-iced/src/translator.rs` called from `sync.rs`; result/error line under each message in `message/mod.rs`; fake HTTPS provider core test and iced timeline test pass; consent and Settings wording now describe manual and Auto sending plus provider cost. | uncommitted | Real provider call and visible lines in a real window pending. |
| R8 Plugins/settings audit | pending | | | |
| R9 Dropped items evidence | pending | | | |
| R10 Release hardening | pending | | | |
| R11 Final docs and bundle | pending | | | |

### R0 baseline note

The first baseline run had a second failure,
`tests::settings::translator_plugin_consent_saved_settings_and_visible_errors`.
It passed alone; other tests starting an `App` in parallel reset the shared
Translator enabled flag. The Translator and GIF Provider tests now hold
`APP_START_LOCK` across the whole test and use `start_unguarded`, as the Voice
Messages tests do. The full re-run has only the known upstream failure.
