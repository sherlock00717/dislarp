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
- Slices 1-5,6,7-step1 done. Slice 7 batches A/B/C pending.
- App-wide plugin registry: `App.plugins` + `Cx.plugins`; Startup in `App::new`; Shutdown in `App::quit` (best-effort).
- corrupt plugins.json -> defaults + .bad rename + warning.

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
