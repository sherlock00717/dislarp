# Decisions

Decisions already made for completing dislarp. When a task is ambiguous, the
smallest change that fits these decisions is taken and logged in the task
log below.

## Fixed decisions

- Folders, pins and sorting are LOCAL ONLY: never write Discord's
  `guild_folders` or any Discord setting from dislarp's folder code.
  Upstream's own "file server into a Discord folder" action stays as is; make
  sure the two cannot be confused.
- ClearURLs is the single control for URL cleaning (on by default, skips code
  spans).
- RISKY plugins (FakeNitro, FakeProfileThemes, SendStickersAsLinks): off by
  default, explicit opt-in, a warning dialog before enabling that states the
  Discord policy risk and possible account consequences, never activated
  silently.
- PRIVACY plugins (MessageLogger, Translator, GifProviderSwitcher): opt-in,
  local-only where possible, consent dialog before any content leaves the
  machine, retention and size limits, a clear-all button, a disclosure of what
  is stored or sent. No API keys in the repo; the user supplies their own.
- Plugins never execute downloaded code. Online pack fetch: HTTPS only, plugin
  index, SHA-256 verified BEFORE parsing, size and timeout limits, preview with
  permissions, explicit confirm, no auto-update.
- The app must never update itself from Yapfast. Credit links to Yapfast stay;
  ACTIVE ones (fetching code, themes, releases, bug reports) must point at
  sherlock00717/dislarp or be disabled. If dislarp has no releases yet, disable
  update checks in release builds.
- README warns that third-party Discord clients may violate Discord's terms.
  NOTICE credits Yapfast, adryd, thororen and other plugin authors.
- Settings > Plugins must never show a toggle that does nothing.

## Status words

- DONE-VERIFIED: automated checks plus the app started and the feature
  exercised headless or via the fake-Discord harness.
- NEEDS-OWNER-TEST: cannot be proven here (real Windows, real Discord login,
  how it looks).
- BLOCKED: with evidence.

## Known upstream test

`tests::calls::stream_audio_can_change_while_sharing_without_picking_a_new_source`
fails on upstream v0.5.0 too. It is not a regression and does not block a task.

## Task log

### Task 1 — Folders, pins and sorting are local only

Status: DONE-VERIFIED

What was found:
- Local organization state lives in `crates/dislarp-core/src/organization.rs`
  (`OrganizationState`) and is saved in the local `layout.json`
  (`crates/dislarp-iced/src/layout.rs:168`).
- `crates/dislarp-iced/src/settings/organization.rs` changes only that local
  state and dispatches `Action::SetPinned` (local pinned DMs). It never calls
  `Action::FileServer` or any Discord settings command.
- Discord's own server folder drag on the rail (`crates/dislarp-iced/src/rail.rs:877`)
  calls `Action::FileServer` and writes `guild_folders` through
  `crates/dislarp-discord/src/settings.rs`. This is upstream's action, kept as
  decided.

What was changed:
- `crates/dislarp-iced/src/settings/organization.rs`: the Folders & DMs page
  now states that its folders and pins are local only and never sent to
  Discord, and that folders in the server rail are Discord's own and are
  changed by dragging servers there.
- Test added in `crates/dislarp-iced/src/tests/settings.rs`:
  `local_folder_and_pin_actions_stay_local_and_never_change_discord_folders`.
  It creates a local folder, adds a preview server to it, pins a DM, checks
  that Discord's server folders and order are unchanged, that the local state
  is saved in `layout.json`, that it comes back after a restart, and that the
  page shows the separation text.

Verification: see the command output in the task report.
