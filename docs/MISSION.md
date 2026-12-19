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
| R1 Folder/server drag and menus | pending | | | |
| R2 Pins and sorting completeness | pending | | | |
| R3 BetterAnimations (Appearance) | pending | | | |
| R4 BetterChatNames | pending | | | |
| R5 Embed More Images | pending | | | |
| R6 StaffTag | pending | | | |
| R7 Per-channel auto translation | pending | | | |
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
