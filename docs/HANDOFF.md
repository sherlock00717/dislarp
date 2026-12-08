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

## Batch A render hooks (planned, awaiting OK)
- Message row frame: `timeline/view.rs::timeline_row`. No Batch A plugin needs this.
- Author name and tags: `message/mod.rs::author_line`. BetterChatNames (name) and StaffTag (chip after bot/OP).
- Attachments: `message/mod.rs::message_content` -> `message/attachments.rs::gallery`/`file_card`/`stickers`. No Batch A plugin.
- Embeds: `message/mod.rs::message_content` embed loop -> `message/embed.rs::embed`. Embed More Images.
- Composer send: `composer.rs::send`, reached from `composer.rs::update` on `field::Event::Send`. Before-send text hook; no Batch A plugin uses it yet.
- Display plugins need render-time hooks: `PluginEvent` (Startup/Shutdown/SettingsChanged) only reports lifecycle, it cannot change what is drawn.
- Open question: StaffTag needs role data. `ChatMessage` has no role ids; `AppState.members` has role ids but the timeline has no role->permission map (roles arrive only through Server Settings' `ServerRoles`). Decide between a small core role accessor, a configured staff-role list, or deferring StaffTag.
- Size: 4 code files, about 120-135 lines: new `crates/dislarp-iced/src/plugins.rs` (~95), `lib.rs` (+1), `message/mod.rs` (~20), `composer.rs` (~5).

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
