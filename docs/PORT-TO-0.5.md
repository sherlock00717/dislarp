# Port to Yapfast v0.5.0 (iced) — feature inventory

This branch (`dislarp-on-0.5`) is Yapfast v0.5.0 (iced) renamed to Dislarp.
The owner phases from the old Slint fork (`impl/phase-0-1`) are **not** ported yet.
This document records what v0.5.0 already provides, with file names, so we know
what to build on top of and what is still missing. Nothing here was copied from
the old branch.

## Themes
v0.5.0 has a full theme system as data packages.
- `crates/dislarp-core/src/themes.rs` — module hub; `Package`, `Resolved`, `Mode`.
- `crates/dislarp-core/src/themes/` submodules: `check` (+ `check/art`, `check/budget`, `check/plain`), `chrome`, `content`, `creator` (+ tests), `install`, `layout`, `lists`, `media`, `motion`, `options`, `package` (+ `package/art`), `remote`, `scaffold`, `window`.
- `crates/dislarp-core/src/theme.rs` — token application.
- `crates/dislarp-iced/src/settings/theme_page.rs`, `theme_creator.rs`, `theme_keys.rs`, `theme_marketplace.rs` — UI.
- `docs/themes.md` — documentation.

## Keybinds
- `crates/dislarp-core/src/keybinds.rs` — core model.
- `crates/dislarp-iced/src/keybinds.rs` — iced wiring.
- `crates/dislarp-iced/src/shortcuts.rs` — shortcut handling.
- `crates/dislarp-iced/src/settings/keybinds.rs` — settings page.
- `src/keybinds.rs` — entry-point keybinds.
- `src/desktop.rs` — desktop integration.

## Backgrounds
v0.5.0 has **no** app-window background image/video feature.
- Backgrounds exist only as profile banners (`crates/dislarp-core/src/application/cosmetics.rs`, `background` field on cosmetics).
- No `background_image` / `background_video` modules in core or iced. Owner phases 6 and 9 must be built from scratch (core models + iced UI + settings).

## Folders / pins
Server folders and pinned channels are present in core and iced.
- `crates/dislarp-core/src/application/rooms.rs` — `is_folder`, `folder_servers`, `folder_unread`.
- `crates/dislarp-core/src/application/places.rs` — `channel_pinned`, `folder_notifications`.
- `crates/dislarp-core/src/application.rs` — `pinned: Vec<String>` (channel list and rooms).
- `crates/dislarp-core/src/chat.rs` — `pinned` on chat/server.
- `crates/dislarp-core/src/discord_text/open_channel.rs` — `pin`, `pinned`.
- `crates/dislarp-iced/src/arrange.rs`, `header_popovers.rs`, `menus.rs` — UI for folders/pins.

## Plugins
v0.5.0 has **no** user plugin / plugin-pack system.
- Only `crates/dislarp-core/src/voice_modules.rs` (voice modules), unrelated to user plugins.
- README states "Dislarp has none yet".
- Owner phase 7 (plugin packs + Risky gating) must be built from scratch.

## Owner phases still to port (from `impl/phase-0-1`)
- Phase 2 (trendy theme presets) — may partially overlap themes above; verify.
- Phase 3 (background image UI), Phase 9 (background video UI) — missing entirely.
- Phase 4 (folders/pins UI polish) — core present; iced UI present but verify parity.
- Phase 5 (keybinds) — core + iced present; verify parity.
- Phase 6 (background image core model) — missing (`background_image.rs`).
- Phase 7 (plugin packs + Risky gating) — missing entirely.
- Phase 8c (Risky gating) — missing.
- Plus the credential-store login fix (`crates/dislarp-discord/src/token.rs` private-file fallback) — not yet ported.
