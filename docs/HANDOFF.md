# Dislarp — Handoff for a New Session

Work branch: `wip/all-features`.

## Working rules
- Work in `~/dislarp`, branch `wip/all-features` (older notes mention `dislarp-on-0.5`). No push, no credentials, no remote touches.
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
- Slices 1-10 and all 14 built-in plugins are in the tree; Wave A (2026-12-25) changed the default theme, background model, plugins page/settings windows, keybinds and folder sorting (see below). Older 2026-12-08 Batch A notes are historical.
- App-wide plugin registry: `App.plugins` + `Cx.plugins`; Startup in `App::new`; Shutdown in `App::quit` (best-effort).
- corrupt plugins.json -> defaults + .bad rename + warning.
- Baseline cleanup done: `chore: cargo fmt` (54ebfaa2), `chore: clippy` (732520b6). fmt and clippy now pass.
- Last full checks (2026-12-08): `scripts/check` fmt 0, doc-links 0, clippy 0, test 101 (only the known failure), build 0, smoke 0. Same with `--fast`. Newer recorded plugin counts are under Plugin status; neither set was re-run by the 2026-12-25 docs pass.

## Wave A (2026-12-25; other agents still edit source)

- Themes: Catppuccin Macchiato is `theme::DEFAULT`; `yap` is out of `BUILT_IN` (27 entries) and `lookup("yap")`/an unknown id falls back to Macchiato. `find("yap")` still returns the retired Yap palette so layouts, custom themes and package variants with `base: "yap"` keep working. Appearance groups Dislarp, Catppuccin and Classic palettes; custom themes are sorted by name.
- Background: `Prefs` keeps one source. `BackgroundType` is None/Image/Video; `background_image::exclusive` and `Prefs::normalize_background` clear the other slot (a usable video wins over an image; a disabled video is dropped for an image). Settings > Appearance chooses the type. Background video is prepared at `background_video::prepare_size` (at most 1920 px on a side and 1920×1080 pixels, aspect kept) before decode.
- Plugins: Settings > Plugins lists built-in cards; clicking one opens its own settings window (`plugin_open`) with the Enabled switch and all its settings (BetterAnimations' per-surface switches live in Appearance); destructive actions use a confirm dialog. All 14 built-ins ship. FakeNitro now has the APNG sticker upload path (download, convert to GIF, stage as attachment; Attach Files and upload room required) and an embed-permission gate that holds the send and shows the composer notice, with a second send confirming; Translator has the engine chooser, advanced endpoint/key fields only for engines that need them, and composer/message translate buttons; GIF tiles use provider previews and provider changes invalidate cached lists/pictures; BetterAnimations has native consumers for all 14 surfaces (rail tiles, channel/chat, messages, tooltips, popouts, context menus, channel list, theme crossfade, settings, modals/backdrop, members/thread sidebars, switch cooldown).
- Keybinds: one Default Shortcuts list over `Shortcut::ALL` with effective keys (override → legacy row → built-in default), Record/Stop, and Reset; the old separate default/shortcut lists are gone. Push-to-talk stays on Voice. Recording an override also folds/clears legacy rows and unbinds conflicts.
- Folders: `OrganizationState::normalize` repairs order lists/dedupes on load; folder membership follows `server_order` on server moves; Sort by name (all) and per-list folders/servers/DMs buttons exist; moving a server in a folder also updates the global manual order.

## Batch A hook map (updated 2026-12-08 — historical, superseded by shipped state)
- Message row frame: `timeline/view.rs::timeline_row`. No Batch A plugin needs this.
- Author name and tags: `message/mod.rs::author_line`. BetterChatNames (name) and StaffTag (chip after bot/OP). StaffTag DEFERRED until role data is in the app state (ChatMessage has no role ids; AppState.members has role ids but the timeline has no role->permission map).
- Attachments: `message/mod.rs::message_content` -> `message/attachments.rs::gallery`/`file_card`/`stickers`. No Batch A plugin.
- Embeds: `message/mod.rs::message_content` embed loop -> `message/embed.rs::embed`. Embed More Images.
- ClearURLs (done): one helper `crates/dislarp-iced/src/plugins.rs::outgoing_text(plugins, text)`, gated on `plugins.is_enabled("clear-urls")` (off by default), applies `dislarp_core::plugins::clean_text`. Applied at: main composer send (`composer.rs::send`, before the `Action::SetDraft` dispatch), thread/aside send (`thread.rs::send_aside`, before the `Action::SetAsideDraft` dispatch), edit save (`edit.rs::save_edit`, before the `Action::SetEditText` dispatch). Replies and new-thread post bodies route through those drafts.
- Display plugins need render-time hooks: `PluginEvent` (Startup/Shutdown/SettingsChanged) only reports lifecycle, it cannot change what is drawn.
- GifProviderSwitcher DEFERRED to the PRIVACY slice (needs api.tenor.com / api.giphy.com search endpoints; dislarp does not use them).
- DirectFileDownload: DEFERRED as redundant (historical; now shipped — see Plugin status).

## Shutdown dispatch
- Location: `App::quit()` in `crates/dislarp-iced/src/shell.rs`. Best-effort.

## Plugin status (current, 2026-12-25)

All 14 researched plugins are shipped, implemented and opt-in; `register_builtins`
registers 14. Last recorded results (branch `wip/all-features`, working tree;
reported by the implementation agents, not re-run by the docs pass, with other
agents still editing source at the time):

- `cargo test -p dislarp-core --lib`: 1216 passed, 0 failed (36 ignored).
- `cargo test --profile fast -p dislarp-iced --lib`: 782 passed, 0 failed.
- Workspace tests: green at last check (the earlier "2698+" total was not
  re-recorded; re-run to confirm).
- `cargo test -p dislarp-core --lib plugin_parity::`: 16/16 passed.
- Manifest metadata/permissions covered by
  `plugins::manifests_match_upstream_metadata` (SendStickers 2.3.6, Embed More
  Images 1.14 with `Ui` only, BetterChatNames 1.9.3, StaffTag 1.7.4, ClearURLs
  no permissions, ReadAll/BetterAnimations off by default).
- Wave A wired FakeNitro's APNG upload conversion and the embed-permission
  hold/notice, Translator's engine/endpoint UI and GIF preview/invalidation;
  BetterAnimations has native consumers for all 14 surfaces. MessageLogger's unused
  `pick`/`pick_message` helpers remain; `general.default_duration` and some
  BetterAnimations compatibility flags are still inert.
- `docs/PLUGINS-AUDIT.md` / `docs/PLUGIN-PARITY.md` carry the per-plugin status
  and remaining UI/integration gaps; `NOTICE` records attribution and the
  bundled ClearURLs Rules database.

Re-run the test commands below before quoting these counts as current.

The 2026-12-08 entries below (DirectFileDownload "deferred", "other 13 built-ins
are data-only", "8 non-implemented built-ins", "dropped ReadAll/...") are
historical and superseded by the shipped state above.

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
- Plugin status: the 8 non-implemented built-ins (translator, voice-messages, embed-more-images, gif-provider-switcher, read-all-notifications, better-chat-names, staff-tag, better-animations) marked implemented=false, enabled_by_default=false; UI shows "Not implemented" (no toggle), sorted after implemented. clear-urls and send-stickers-as-links are implemented.
- Batch B overlap (research only): ReadAllNotificationsButton -> already covered (drop); BetterChatNames -> not covered (defer); Embed More Images -> partly covered (defer). No code written for Batch B.

## Batch A follow-up 3 (2026-12-08)
- Dropped ReadAllNotificationsButton and DirectFileDownload; deferred BetterChatNames and Embed More Images.
- Startup mapping moved to pure functions `strip_tracking_from_clear_urls` / `strip_tracking_from_plugins` in crates/dislarp-iced/src/plugins.rs; App::new calls them.
- Settings > Plugins: "Available" (toggles) then "Planned" (names only); DirectFileDownload hidden; ClearURLs in one section. (Historical; current page uses cards and settings windows.)
- Old Strip tracking preference ignored; plugin state decides.
- Removed outgoing_text helper + tests; added 4 new iced plugins tests.

## 2026-12-10 additions

- Stray root files IMPLEMENTATION_STATUS.md and FINAL_IMPLEMENTATION_REPORT.md
  were removed; their content lives in docs/PROGRESS.md. They were untracked,
  so no git record of the deletion exists.
- Recording bubble UI groundwork: `crates/dislarp-iced/src/voice_recorder.rs`
  (module `pub mod voice_recorder;`). Not wired into the composer; no
  microphone button. Dev preview = its unit tests (run with
  `nix develop path:./nix --command cargo test -p dislarp-iced --lib voice_recorder`).
- Discord voice message requirements recorded in docs/discord-voice-message.md.
- Muxer implemented (ogg crate 0.9.2, BSD-3-Clause, ~29.3 KiB; Opus via
  the already-linked libopus): `crates/dislarp-core/src/ogg_mux.rs`
  muxes `&[OggPacket]` into an Ogg stream, plans the standard 19-byte
  OpusHead (version 1, 1 channel, 48000 Hz, gain 0, channel mapping 0)
  and the 24-byte OpusTags (vendor "dislarp") packets, encodes a mono
  48 kHz recording into those headers plus one Opus packet per 20 ms
  frame (each ending at its last sample's granule position), and has
  unit tests; the first packet ends its page (the OpusHead is alone
  on the first page, which FFmpeg's Opus demuxer requires) and the
  muxed recording opens as sound via the FFmpeg-based
  `Video::open_sound` reader; VoiceMessages still deferred (no
  recording capture or upload path).

## HTTPS plugin-pack fetch (2026-12-10)

- Core now fetches plugin packs over HTTPS: `PluginRegistry::fetch_plugin_pack`
  (HTTPS only, at most 3 redirects, each to an HTTPS address, 30 s total
  timeout, 256 KiB size limit, optional SHA-256 verify before the bytes are
  returned) and `PluginRegistry::fetch_plugin_pack_index`;
  `PluginRegistry::fetch_plugin_pack_entry` fetches the pack an index
  entry names, verifying its SHA-256 when the index entry has one;
  `reqwest` 0.13 (http2, rustls-no-provider) added to
  `crates/dislarp-core/Cargo.toml`.
- Index: `PluginPackIndexEntry`, `parse_plugin_pack_index`,
  `PLUGIN_PACK_INDEX_URL`, `MAX_INDEX_BYTES`; format is a JSON list of
  `{id, name, version, kind, url, sha256?}`.
- The index address is a constant that must be published there.
- The reuse of the preview+confirm install path in the UI is still pending.

## Background video playback (2026-12-10)

- Core validation: `background_video::check_source` (local file, exists,
  is a video, max 64 MiB) with tests.
- `Prefs::sanitize_background` now also turns off a stored background
  video that can't be drawn; test added.
- Settings > Appearance (WINDOW BACKGROUND) has background video
  controls: Choose video…, Enable, Opacity, Mute, Volume, Loop, Clear;
  events `BackgroundVideoChoose` / `BackgroundVideoChosen` /
  `BackgroundVideoClear` / `BackgroundVideoEnabled` /
  `BackgroundVideoOpacity` / `BackgroundVideoVolume` /
  `BackgroundVideoMuted` / `BackgroundVideoLooping`.
- The window view plays the chosen video's decoded animation behind the
  chat: the source is decoded with `dislarp_core::chat::decode_picture_at`
  at the window's size and played through the animated-picture player
  (`Pictures::animated`), with the fit's Cover behaviour and the
  opacity. Volume/muted are set in Settings (Mute, Volume), and looping
  beyond the decoded window is wired: the view sets the decoded
  animation's play count from the background video's `looping` (0 for
  forever, 1 for a single pass).

## FakeNitro / Fake Profile Themes (2026-12-11)

- The `fake-nitro` and `fake-profile-themes` plugins are now implemented
  (not data-only). Each is a custom `Plugin` (`FakeNitroPlugin`,
  `FakeProfileThemesPlugin`) in `crates/dislarp-core/src/plugins.rs`;
  enabling either sets a fake-Nitro override (module `fake_nitro` in
  `crates/dislarp-core/src/plugins.rs`).
- The override is consulted wherever Nitro status gates features:
  `Application::discord_nitro`, the emoji set/by-id Nitro gating in
  `Application::emoji_sets_for` / `emoji_by_id_in`, `soundboard::nitro`,
  the custom-emoji status check in `discord_account`,
  `ProfileEditor::nitro` / `ProfileEditor::premium_type` (so profile
  theme fields and banner pictures become editable without a real
  Nitro subscription), and the `premium` used for message length
  limits and index updates in `discord.rs` / `discord_text.rs`.
- Cross-guild emoji sends are rewritten: outgoing message bodies
  (`application/compose.rs::outgoing_body`) rewrite emoji tokens that
  name no usable emoji into hyperlinks to the emoji's media address
  (`chat::rewrite_cross_guild_emoji`), when the fake-Nitro override is
  on.
- 3y3 bio encoding/decoding: `crates/dislarp-discord/src/fake_profile_themes.rs`
  encodes two colours as the "3y3" text (each character's code point
  shifted by 0xe0000) and decodes it from a bio; profile parsing
  (`crates/dislarp-discord/src/profile.rs::parse`) now reads a theme
  from the bio's 3y3 when `theme_colors` is absent.
- Theme-system patching and stream-quality bypass are not implemented
  here: this codebase has no client-theme or stream-quality Nitro gate
  to bypass (features that consult the fake-Nitro override already
  see it as Nitro).

## DirectFileDownload (2026-12-11)

- The `direct-file-download` plugin is now implemented (not data-only).
  `DirectFileDownloadPlugin`'s manifest has `implemented: true`;
  Settings > Plugins lists it under "Available" with a toggle
  (`enabled_by_default: false`). (Historical; current page uses cards.)
- New `dislarp_core::direct_file_download` module decides which links
  the plugin intercepts: the allowed hosts
  (`cdn.discordapp.com`, `media.discordapp.net`) and only openable
  web addresses on them.
- With the plugin enabled, the file-attachment "Open Link" menu action
  (`crates/dislarp-iced/src/image_viewer.rs::media_act`,
  `MenuAct::OpenMediaLink`) saves the attachment through the existing
  Save flow instead of opening the link in the browser, when the
  attachment's address is on an allowed host.
- Bare links in message text (`links.rs::follow_link`) also use the Save
  dialog (`image_viewer.rs::save_link`) and download through
  `Command::Discord(DiscordCommand::SaveLink)` -> `open_channel::save_link`.
  The file name comes from `direct_file_download::file_name` and the same
  `Done::Saved` notice reports success or failure.
- Tests: `direct_file_download::tests::*` including `names_the_file_from_the_links_path`,
  and iced `saving_a_web_link_asks_the_backend_to_download_it`.

## SendStickersAsLinks (2026-12-11)

- The `send-stickers-as-links` plugin is now implemented (not data-only).
  Its manifest has `implemented: true`; it stays `class: Risky`, so
  enabling it still needs the risky acknowledgement.
- New `dislarp_core::send_stickers_as_links` module holds the plugin's
  rules: settings (send directly, ignore embed permissions, send
  animated stickers, highlight animated, sticker size), whether a
  sticker is animated (anything but a PNG), whether it is a Lottie,
  whether it is a highlight candidate (animated but not a Lottie),
  the link to its media at a size, and `should_send_as_link`
  (animated stickers are sent as links only when "send animated
  stickers" is on; links go in a channel without embed permission
  only when "ignore embed permissions" is on).
- The picker-click send path is rewired: with the plugin enabled, a
  sticker this account may not send as a sticker is clickable (the
  iced sticker picker allows the click only when the plugin is on),
  and picking it sends the sticker's link instead of the sticker:
  as a message in the open room when `send_directly` is on, or into
  the chat box (the room's draft becomes the link) when it is off.
  Guard rails still apply: animated stickers go as links only when
  "send animated stickers" is on, and links go in a channel without
  embed permission only when "ignore embed permissions" is on (a
  channel whose account lacks the Embed Links permission does not
  send links). The permission is modelled: a Discord room's
  `can_embed_links` comes from the channel's overwrites and the
  server's role permissions via `Server::may_embed_links`, and a
  direct or Matrix room allows links. A sticker this account may
  not use still goes nowhere when the plugin is off.
- The picker shows the highlight: an animated, non-Lottie sticker's
  tile gets a small green corner badge (the upstream
  `.animatedSticker:before` style) when the "Highlight animated
  stickers" setting is on.
- Settings > Plugins shows the plugin's own switches next to its
  toggle (send directly, ignore embed permissions, send animated
  stickers, highlight animated) and a "Sticker Size" slider
  (range 80..=160, default 160) that updates the setting's
  `sticker_size`.

## Translator auto timeline (2026-12-22)

- `crates/dislarp-iced/src/translator.rs` calls the core
  `translator::auto_translate` for new messages in the open channel when the
  plugin is on and that channel has Auto on. Existing history on room open
  is marked seen and is not sent. `sync.rs` calls the sync step; `App` keeps
  the per-message translation states in `translations`.
- `message/mod.rs` shows `Translating…`, `Translated: ...` or
  `Translation failed: ...` under the message body. The message menu
  `Translate` row uses the same line.
- Core tests include a fake HTTPS provider path (request body, cache, 403
  error); iced tests cover the timeline trigger and visible lines. Consent
  and Settings wording now describe manual and Auto sending and provider
  cost. Real provider calls remain NEEDS-OWNER-TEST.
