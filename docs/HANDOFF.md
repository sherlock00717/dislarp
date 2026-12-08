# Dislarp — Handoff for a New Session

## Working rules
- Work in `~/dislarp`, branch `dislarp-on-0.5`. No push, no credentials, no remote touches.
- Never edit `nix/flake.lock` or Skia/WebRTC pins. Keep LICENSE/copyright.
- Icons need visual approval before install.
- Extend existing code; keep changes to upstream (Yapfast) sidebar minimal.
- Local-only storage in dislarp config; never write Discord's `guild_folders`.
- Run checks with `nix develop path:./nix --command ...`.
- Commit small commits; update `docs/PROGRESS.md`.
- Bundle backup: `git bundle create ~/dislarp-backup.bundle --all`.

## Project
- App ID `io.github.sherlock00717.dislarp`; base is iced Yapfast v0.5.0.
- Local-only org state in `OrganizationState`.

## Current state
- Slices 1-5,6,7-step1 done. Slice 7 batches A/B/C pending; Batch A not started.
- App-wide plugin registry: `App.plugins` + `Cx.plugins`; Startup in `App::new`; Shutdown in `App::quit` (best-effort).
- corrupt plugins.json -> defaults + .bad rename + warning.
- Baseline cleanup done: `chore: cargo fmt` (54ebfaa2), `chore: clippy` (732520b6). fmt and clippy now pass.
- Last full checks (2026-12-08): `scripts/check` fmt 0, doc-links 0, clippy 0, test 101 (only the known failure), build 0, smoke 0. Same with `--fast`.

## Batch A hook map (updated 2026-12-08)
- Message row frame: `timeline/view.rs::timeline_row`. No Batch A plugin needs this.
- Author name and tags: `message/mod.rs::author_line`. BetterChatNames (name) and StaffTag (chip after bot/OP). StaffTag DEFERRED until role data is in the app state (ChatMessage has no role ids; AppState.members has role ids but the timeline has no role->permission map).
- Attachments: `message/mod.rs::message_content` -> `message/attachments.rs::gallery`/`file_card`/`stickers`. No Batch A plugin.
- Embeds: `message/mod.rs::message_content` embed loop -> `message/embed.rs::embed`. Embed More Images.
- ClearURLs (done): one helper `crates/dislarp-iced/src/plugins.rs::outgoing_text(plugins, text)`, gated on `plugins.is_enabled("clear-urls")` (off by default), applies `dislarp_core::plugins::clean_text`. Applied at: main composer send (`composer.rs::send`, before the `Action::SetDraft` dispatch), thread/aside send (`thread.rs::send_aside`, before the `Action::SetAsideDraft` dispatch), edit save (`edit.rs::save_edit`, before the `Action::SetEditText` dispatch). Replies and new-thread post bodies route through those drafts.
- Display plugins need render-time hooks: `PluginEvent` (Startup/Shutdown/SettingsChanged) only reports lifecycle, it cannot change what is drawn.
- GifProviderSwitcher DEFERRED to the PRIVACY slice (needs api.tenor.com / api.giphy.com search endpoints; dislarp does not use them).
- DirectFileDownload: findings only for now; awaiting owner OK (no code).

## Shutdown dispatch
- Location: `App::quit()` in `crates/dislarp-iced/src/shell.rs`. Best-effort.

## Test commands
```
nix develop path:./nix --command cargo check --workspace
nix develop path:./nix --command cargo test --workspace
```

## Pre-existing failure
- `tests::calls::stream_audio_can_change_while_sharing_without_picking_a_new_source` (upstream).

## Key files
- `crates/dislarp-core/src/plugins.rs`
- `crates/dislarp-iced/src/app/mod.rs`
- `crates/dislarp-iced/src/ctx.rs`
- `crates/dislarp-iced/src/settings/plugins.rs`
- `crates/dislarp-iced/src/shell.rs`
- `docs/PROGRESS.md`
