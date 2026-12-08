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
- DirectFileDownload: DEFERRED as redundant (Save button covers attachments; clicking a CDN link already opens the browser). Plugin entry marked "Not implemented" in Settings > Plugins (Plugin::implemented() returns false; UI shows a disabled label, no toggle). No downloader code written. Awaiting owner OK before any revival.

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

## Batch A follow-up (2026-12-08)
- ClearURLs vs "Strip tracking": both clean tracking params on send. Core setting (`crates/dislarp-core/src/application/compose.rs::outgoing_body`, state.strip_tracking, default true) cleans ALL URLs incl. code spans; toggle in Settings > Messages. ClearURLs plugin (off by default) exempts code spans. Two overlapping switches. Recommendation to owner: Option A — consolidate: plugin toggle becomes the single control (hide the Messages toggle, plugin toggle dispatches Action::StripTracking, flip clear-urls enabled_by_default to true). Effort small-medium. Option B — drop the plugin entry, keep upstream setting (smaller, loses code-span exemption). Awaiting decision; nothing changed.
- DirectFileDownload: DEFERRED as redundant. Plugin entry marked "Not implemented" (Plugin::implemented() false; UI label instead of toggle).
- Built-in plugin status audit: only clear-urls has behavior. Other 13 built-ins are data-only toggles. Proposed (not done): hide or label "Coming soon". Awaiting decision.

## Batch A follow-up 2 (2026-12-08)
- Option A taken: clear-urls is the single control. Messages-page switch removed (note instead); plugin toggle drives Action::StripTracking; startup applies plugin state to core. without_tracking now code-span-exempt. Core path (outgoing_body -> without_tracking) is the only cleaner; iced hook removed. New composer test covers startup mapping.
- Plugin status: 12 no-behavior built-ins + direct-file-download marked implemented=false, enabled_by_default=false; UI shows "Coming soon" (no toggle), sorted after implemented. clear-urls is the only implemented built-in.
- Batch B overlap (research only): ReadAllNotificationsButton -> already covered (drop); BetterChatNames -> not covered (defer); Embed More Images -> partly covered (defer). No code written for Batch B.

## Batch A follow-up 3 (2026-12-08)
- Dropped ReadAllNotificationsButton and DirectFileDownload; deferred BetterChatNames and Embed More Images.
- Startup mapping moved to pure functions `strip_tracking_from_clear_urls` / `strip_tracking_from_plugins` in crates/dislarp-iced/src/plugins.rs; App::new calls them.
- Settings > Plugins: "Available" (toggles) then "Planned" (names only); DirectFileDownload hidden; ClearURLs in one section.
- Old Strip tracking preference ignored; plugin state decides.
- Removed outgoing_text helper + tests; added 4 new iced plugins tests.
