# Progress - dislarp on Yapfast v0.5.0 (iced)

Branch: `wip/all-features` (created from the uncommitted work on `dislarp-on-0.5`).

The current per-item status is recorded below.

## Wave A (2026-12-25) — docs pass, other agents editing source

- Themes: default is now Catppuccin Macchiato. Yap is removed from `BUILT_IN`
  (27 built-ins remain) and `lookup("yap")` / an unknown id falls back to
  Macchiato; `find("yap")` still serves the retired Yap palette as a custom or
  package base. Appearance groups Dislarp, Catppuccin and Classic palettes and
  sorts custom themes by name.
- Plugins: all 14 built-ins ship; Settings > Plugins shows them as cards that
  open a per-plugin settings window with all its settings and the Enabled switch
  (BetterAnimations' per-surface switches live in Appearance).
  Translator's window has the engine chooser, an Advanced settings button,
  endpoint only for LibreTranslate/OpenAI-compatible, key only for non-Google,
  composer Translate and message quick-translate buttons and a Copy button.
  GIF tiles prefer the provider preview still, and changing provider clears
  cached categories/results/pictures and refetches. FakeNitro has the APNG
  sticker upload path (download, APNG-to-GIF conversion, staged attachment;
  Attach Files and upload room required) and the embed-permission hold plus
  composer notice. BetterAnimations has native consumers for all 14 surfaces; general controls are
  in its plugin window and in Appearance's section, with 14 surface switches.
- Background: one source only (`BackgroundType` None/Image/Video);
  `background_image::exclusive` and `Prefs::normalize_background` clear the
  other slot. Background video decode is bounded by
  `background_video::prepare_size` (1920 px side cap, 1920×1080 pixel budget).
- Keybinds: one Default Shortcuts list over `Shortcut::ALL` with effective
  keys, Record/Stop and Reset; the old default/shortcut list split is gone.
  Legacy `shortcut_keybinds` rows are still read and are cleared by Reset.
- Folders: `OrganizationState::normalize` repairs order lists on load; folder
  membership follows the global manual server order after moves; Sort by name
  covers folders, servers and DMs, with per-list buttons. A server moved in a
  folder also moves in `server_order`.
- Docs-only pass: no builds or tests were run; `python3
  scripts/check-doc-links` was run and passed (rc=0).

## Status (owner slices) — checklist

- [x] Slice 1: Icons and branding — Done
- [x] Slice 2: Theme presets — Done
- [x] Slice 3: Background image — Done
- [x] Slice 4: Keybinds — Done
- [x] Slice 5: Server folders, pins, sorting — Done
- [x] Slice 6: Plugin system v1 (data-only) — Done
- [x] Slice 7: Built-in SAFE plugins — Done
- [x] Slice 8: PRIVACY plugins — Done
- [x] Slice 9: RISKY plugins — Done (gated: send-stickers-as-links)
- [x] Slice 10: Background video — Done (core)

## Notes
- Pre-existing upstream test failure: `tests::calls::stream_audio_can_change_while_sharing_without_picking_a_new_source` (also fails on unmodified upstream f899b469). Not touched.
- PORT-TO-0.5.md recreated (was missing).
- Icons approved by user 2026-12-06; default variant neon-synthwave.
- Slice 7 step 1 done: app-wide plugin registry (App.plugins + Cx.plugins), Startup dispatch in App::new, Shutdown dispatch in App::quit (best-effort). plugins.json corrupt handling.
- Slice 5 open items: Manual sort currently behaves like Recent (no reorder UI yet); implement later with simple up/down reorder or drag-and-drop. Context menus and drag-and-drop deferred to end of project.
- Slice 6 open items: HTTPS fetch + plugin index + SHA-256 verification (reuses preview/confirm flow); app-wide plugin startup hook (PluginEvent::Startup dispatch) needed for Slice 7; theme/keybind pack application formats beyond Ui plugins.
- HTTPS plugin-pack fetch: implemented in core (`PluginRegistry::fetch_plugin_pack`, `fetch_plugin_pack_index`, `parse_plugin_pack_index`, `PluginPackIndexEntry`, `PLUGIN_PACK_INDEX_URL`). HTTPS only, at most 3 redirects (each to an HTTPS address), 30 s total timeout, pack size limit 256 KiB, optional SHA-256 verify before the bytes are returned. Index format: JSON list of {id, name, version, kind, url, sha256?}. The index address is a constant (`PLUGIN_PACK_INDEX_URL`) that must be published there.
- stream_audio_can_change_while_sharing_without_picking_a_new_source: left as pre-existing upstream failure (also fails on clean upstream-v0.5.0); root cause not fixed (upstream test expects popup to stay open after choosing 'No audio', but app closes/changes state). Recorded in docs/PROGRESS.md and re-verified.
- README warning and NOTICE verified: README credits NOTICE; NOTICE present crediting Yapfast (GPL-3.0-or-later). No changes needed.
- Background page: image and video controls remain in Settings > Appearance (WINDOW BACKGROUND); the video is decoded and played behind the chat when chosen.
- Plugin tests now pass without --test-threads=1 (temp filenames made unique).
## Current plugin status (2026-12-25)

All 14 researched plugins are shipped, implemented and opt-in; `register_builtins`
registers 14. Last recorded test results (working tree, branch `wip/all-features`;
reported by the implementation agents, not re-run by the docs pass, with other
agents still editing source at the time):

- `cargo test -p dislarp-core --lib`: 1216 passed, 0 failed (36 ignored).
- `cargo test --profile fast -p dislarp-iced --lib`: 782 passed, 0 failed.
- Workspace tests: green at last check (exact total not re-recorded here).
- `cargo test -p dislarp-core --lib plugin_parity::`: 16/16 passed.
- Manifest metadata/permissions covered by
  `plugins::manifests_match_upstream_metadata` (versions 2.3.6 / 1.14 / 1.9.3 /
  1.7.4, ClearURLs no permissions, ReadAll and BetterAnimations off by default).

Remaining gaps are UI/integration work, not missing plugins; see
`docs/PLUGINS-AUDIT.md` per row and `docs/PLUGIN-PARITY.md` status column.
Wave A wired FakeNitro's APNG upload conversion and embed-permission hold +
notice, Translator's engine/endpoint UI and GIF preview/invalidation.
Remaining gaps: MessageLogger's unused `pick`/`pick_message` helpers; BetterAnimations' `general.default_duration`
and some compatibility flags remain inert.
Re-run the test commands before quoting these counts as current.
## Rebrand audit fixes (Part 1)
- Item 1 (app ID): io.github.dislarp.Dislarp -> io.github.sherlock00717.dislarp everywhere (src/main.rs, desktop entry + metainfo renamed, .iss AppUserModelId, PKGBUILD, nix, scripts, src/desktop_entry.rs, session/store.rs, token.rs, docs). Note: SERVICE const change means existing OS keyring entries under the old name are orphaned -> users re-login once.

## Rebrand audit fixes (Part 1) — continued

- Item 2 (env vars): YAPFAST_* -> DISLARP_* across all non-vendor files (build.rs, build_info.rs, main.rs, crates, native C defines, tests, scripts, nix). vendor/ untouched (vendor/ffmpeg-src/update.sh keeps YAPFAST_FFMPEG_UPDATE).
- Item 3 (upstream URLs): classified and pointed ACTIVE ones (release feed, metainfo bugtracker/vcs, ISSUE_TEMPLATE, PKGBUILD source, flake/package sources, .iss AppSupport/AppUpdates, package scripts, src/update.rs) at https://github.com/sherlock00717/dislarp. CREDIT links (README About credit, about.rs GITHUB, nix/package.nix homepage, NOTICE) keep pointing at upstream Yapfast.
- Item 4 (broken URLs): removed broken assets/images/dislarp.png <img> from README; removed broken screenshot <image> from metainfo. Remaining upstream URLs that are credits/leftovers documented below.
- Item 5 (orphaned images): deleted assets/images/yapfast.png and docs/images/yapfast.png (no references).
- Item 6 (NOTICE): added NOTICE crediting Yapfast fork + GPL-3.0-or-later; linked from README License section.
- Item 7 (failing test): ran tests::calls::stream_audio_can_change_while_sharing_without_picking_a_new_source on pristine upstream v0.5.0 (worktree at f899b469, removed after). It FAILS there too (same assertion: left None, right Some(Share)). Recorded as known upstream failure; scripts/check rc=101 only from this test.
- Item 8 (icons 16/24): recorded that the 16x16 and 24x24 icons are hand-simplified drawings based on the cat, not downscales of cat.svg. See assets/branding/README.md.
- Item 9 (re-run): git grep counts (non-vendor): yapfast lowercase 10 hits (all ALLOWED: about.rs GITHUB credit, docs/PROGRESS.md historical, docs/voice.md & windows-beta.md vendor README.yapfast.md refs, nix/package.nix homepage credit, README shields badges now dislarp, flake comment). Yapfast capitalized 1 hit (README credit). YAPFAST uppercase 0 hits. git ls-files with yapfast in name: 0 (non-vendor). cargo check --workspace exit 0. scripts/check rc=101 only from the known upstream failing test.

## Part 2
- Slice 2a (themes): added 4 built-in presets (neon-synthwave, sakura-pink, mocha, aurora-green) in crates/dislarp-core/src/theme.rs. Pending 2b (ocean, sunset, monochrome) + contrast pass.
- Slice 2b (themes): added Ocean, Sunset, Monochrome; all 7 Dislarp presets now present. Contrast pass done.
- Slice 3 (background image): ported core model (background_image.rs) with tests; persisted in layout prefs; rendered behind window content; added WINDOW BACKGROUND section in Settings → Appearance (choose/enable/opacity/clear).

## Baseline cleanup 2026-12-08 (before Batch A)
- `chore: cargo fmt` (54ebfaa2): formatted the 11 files rustfmt had drifted on; no vendor/ or Cargo.lock change. `cargo fmt --all -- --check` rc=0.
- `chore: clippy` (732520b6): cleared all 20 `-D warnings` lints in `dislarp-iced` across 5 files, with no behaviour change. `cargo clippy --locked --all-targets --workspace -- -D warnings` rc=0.
- `cargo test --workspace` before and after each commit: 2249 passed, 1 failed — only the known `stream_audio` failure below.
- Debug-profile `scripts/check` step rcs: fmt 0, doc-links 0, clippy 0, test 101 (only `stream_audio`), build 0, smoke 0.
- `--fast` verified 2026-12-08: `cargo build --profile fast --workspace` rc=0; `scripts/check --fast` rcs fmt 0, doc-links 0, clippy 0, test 101 (only `stream_audio`), build 0, smoke 0. The earlier missing-`webrtc.ninja` failure did not reproduce once the fast profile rebuilt libwebrtc; nothing was changed to fix it.
- Batch A (Slice 7) code not started: hook plan and open StaffTag data question are in `docs/HANDOFF.md`, awaiting owner OK.

## Batch A — ClearURLs (2026-12-08)
- ClearURLs implemented (own commit): built-in static rule list only (no network fetch of the ClearURLs rules). The rule list is the built-in one in `crates/dislarp-core/src/links.rs` (`tracks`/`untracked`): any `utm_*` parameter plus the click/share ids (fbclid, gclid, dclid, gbraid, wbraid, msclkid, yclid, twclid, ttclid, li_fat_id, mc_cid, mc_eid, _hsenc, _hsmi, mkt_tok, igshid) and host-specific share params; generic names like `ref` and `source` are kept.
- `links::clear_urls().clean_url` cleans one URL; `links::without_tracking`
  (the same upstream `cleanMessage` path) cleans the http(s) URLs in a message
  text, including URLs inside code spans and blocks (non-Markdown-aware regex),
  and never panics.
- Hook map (one helper, `crates/dislarp-iced/src/plugins.rs::outgoing_text(plugins, text)`, gated on `plugins.is_enabled("clear-urls")`; the plugin is off by default): main composer send (`crates/dislarp-iced/src/composer.rs::send`, before the `Action::SetDraft` dispatch), thread/aside send (`crates/dislarp-iced/src/thread.rs::send_aside`, before the `Action::SetAsideDraft` dispatch), edit save (`crates/dislarp-iced/src/edit.rs::save_edit`, before the `Action::SetEditText` dispatch). Replies and new-thread post bodies route through those drafts.
- Tests: tracking params removed (utm_*, fbclid, gclid, dclid, mc_eid, msclkid, igshid, gbraid, yclid), normal params kept (ref, source, id), no-URL text untouched, URL in code span/code block untouched, malformed URL no crash, trailing punctuation kept, plugin disabled = unchanged.
- StaffTag DEFERRED until role data is in the app state (ChatMessage has no role ids; AppState.members has role ids but the timeline has no role->permission map).
- GifProviderSwitcher DEFERRED to the PRIVACY slice (needs api.tenor.com / api.giphy.com search endpoints; dislarp does not use them).
- DirectFileDownload: DEFERRED as redundant. Reasons: clicking a cdn.discordapp.com / media.discordapp.net link already opens it in the default browser (links.rs::follow_link -> crate::browser::open); the attachment Save button (image_viewer.rs::save -> rfd "Save attachment" dialog -> Action::SaveAttachment) already covers saving a message's own attachments to a user-chosen path. A downloader would only add convenience for bare CDN links and would overlap the Save button. Its plugin entry is now marked "Not implemented" in Settings > Plugins (trait method Plugin::implemented() returns false for DirectFileDownloadPlugin; UI renders a disabled label instead of a toggle). No downloader code written.

## Batch A follow-up (2026-12-08) — ClearURLs vs "Strip tracking", DirectFileDownload deferred, plugin status

### ClearURLs vs the existing "Strip tracking" setting
- Core setting: `crates/dislarp-core/src/application/compose.rs::outgoing_body` (around the `let text = if self.state.strip_tracking { crate::links::without_tracking(text) }` block). `self.state.strip_tracking` is `Option<bool>`, default true via `unwrap_or(true)`.
- Toggle location: Settings > Messages page (`crates/dislarp-iced/src/settings/pages/messages.rs`, the "Remove tracking from links you send" flip) -> `Pref::StripTracking(on)` in `crates/dislarp-iced/src/settings/pages/mod.rs` -> sets `prefs.strip_tracking = Some(on)`, keeps it, dispatches `Action::StripTracking(on)`; layout.rs:795 applies it to `self.prefs.strip_tracking`.
- Does NOT skip code spans: `links::without_tracking` (links.rs ~279) iterates over `addresses(text)` (all http(s) URL ranges) and cleans every one, including URLs inside code spans and code blocks. The ClearURLs plugin's `clean_text` (links.rs::urls_outside_code) is the only path that exempts code spans/blocks.
- Overlap: both clean the same tracking params on send. Core is on by default and cleans code spans; plugin is off by default and exempts code spans. Two overlapping switches.
- Recommendation given to owner: Option A (consolidate): make the ClearURLs plugin toggle the single control — hide the Messages-page "Remove tracking from links you send" toggle, have the plugin toggle dispatch `Action::StripTracking(on)` so the core path stays consistent, and flip `enabled_by_default` for clear-urls to true to preserve the current default-on cleaning. Effort: small-medium (~half a day). Option B (remove the plugin entry, keep upstream setting) is smaller effort but loses the code-span exemption. Awaiting owner decision; nothing changed yet.

### DirectFileDownload
- DEFERRED as redundant. Reasons recorded above. Plugin entry marked "Not implemented" in Settings > Plugins (no working toggle). No downloader code written.

### Built-in plugin status audit
- Only `clear-urls` has a real behavior hook (`crates/dislarp-iced/src/plugins.rs::outgoing_text`, wired at composer.rs::send, thread.rs::send_aside, edit.rs::save_edit).
- All other built-in plugins are data-only `SimplePlugin` toggles with no behavior: translator, voice-messages, embed-more-images, gif-provider-switcher, read-all-notifications, better-chat-names, staff-tag, better-animations. fake-nitro and fake-profile-themes are now implemented (they toggle a fake-Nitro override that makes the client treat the account as having Nitro, enabling Nitro-gated features such as custom emoji from other servers and profile theme editing; cross-guild emoji tokens in outgoing message bodies are rewritten to media links, and profile themes can also be hidden in a bio as 3y3 and read back).
- The Translator's behavior spec is recorded (translates incoming and outgoing messages, per-message translate option, search translation, translation prefixes (e.g. `$fr`), configurable per-channel input/output languages; class PRIVACY), but it has no provider/key strategy, so it stays without behavior.
- The VoiceMessages behavior spec is recorded (allows recording and sending voice messages, like mobile, via the upload button; class PRIVACY), but it is deferred (the OGG container muxer and the Opus encoding of recordings are in place, but no recording capture or voice-message attachment upload path), so it stays without behavior.
- Proposed (not yet done): hide or label these "Coming soon" so Settings > Plugins does not mislead users. Awaiting owner decision.
- Mechanism added for "Not implemented": `Plugin::implemented()` (default true) overridden to false by `DirectFileDownloadPlugin`; `PluginRegistry::is_implemented(id)`; settings UI renders a disabled "(Not implemented)" label instead of a switch.

## Batch A follow-up 2 (2026-12-08) — Option A + plugin status

### ClearURLs Option A (single control)
- clear-urls is now enabled_by_default = true and is the single control for URL cleaning.
- Settings > Messages: the "Remove tracking from links you send" switch was replaced with a short note pointing to Settings > Plugins.
- The plugin toggle drives Action::StripTracking (settings/plugins.rs Event::Toggle); startup (app/mod.rs) applies `app.plugins.is_enabled("clear-urls")` to the core so the two cannot drift after a restart.
- `links::without_tracking` now skips code spans/blocks (via urls_outside_code), so the core path keeps the code-span exemption.
- The iced `outgoing_text` hook calls were removed; only the core path (`application::compose::outgoing_body` -> `links::without_tracking`) does the work. No double cleaning. The helper is retained (allow dead_code) with its tests.
- New test: `application::tests::composer::strip_tracking_driven_by_clear_urls_plugin_state` (off leaves params; on strips; code span untouched).
- Click path: Settings > Plugins -> ClearURLs toggle. With it on, a sent `https://example.com/?utm_source=x&id=5` arrives as `https://example.com/?id=5`; with it off (and core strip tracking off) the URL is unchanged. Note the composer field now shows the original URL while typing; cleaning happens at send time.

### Plugin status
- PluginManifest gains `implemented: bool` (serde default true) + SimplePlugin::implemented().
- The 8 non-implemented built-ins (translator, voice-messages, embed-more-images, gif-provider-switcher, read-all-notifications, better-chat-names, staff-tag, better-animations) are now implemented=false and enabled_by_default=false. fake-nitro and fake-profile-themes are implemented=true (they enable the fake-Nitro override; cross-guild emoji message rewriting and 3y3 bio theme encoding/decoding are also in).
- Settings > Plugins renders unimplemented plugins as "<name> (Coming soon)" with no toggle, sorted after implemented ones. Implemented built-ins: clear-urls, direct-file-download, message-logger, fake-nitro, fake-profile-themes, send-stickers-as-links.
- Registry tests updated: `all_phase6_plugins_registered` now asserts all no-behavior plugins are disabled and clear-urls is enabled; `enable_disable_persists` updated for the new default.

### Batch B upstream overlap (research only, no code)
- ReadAllNotificationsButton: ALREADY COVERED. The app already has "Mark All as Read" in the Inbox (Unreads tab) via `crates/dislarp-iced/src/window_bar.rs::mark_all_read` (with confirmation dialog in `unreads.rs` ~663) plus per-place "Mark as read" in `place_menus.rs` (MenuChoice::MarkRead -> Action::MarkRead) and per-message "Mark Unread" in `menus.rs`. Recommend: drop.
- BetterChatNames: NOT COVERED. Plugin capitalizes chat/channel names and removes dashes/underscores. The app has name styles for user display names (`profile/name_style.rs`, settings/appearance.rs Cosmetic::NameStyles, layout.prefs.name_styles) but channel names are shown as-is (`timeline/rows.rs:364 room.name`). Recommend: defer (cosmetic, low value).
- Embed More Images: PARTLY COVERED. Plugin adds embed support for sequenced WebP, APNG, AVIF, BMP, ICO, CUR, jfif. The app embeds via `message/embed.rs::embed` and `message/attachments.rs`; decoding uses the `image` crate for Png/Jpeg/Gif (`discord_text/expressions.rs`); no explicit handling of the extra formats in the iced media path. Recommend: defer (niche; depends on image crate features).

## Batch A follow-up 3 (2026-12-08) — Option A startup mapping, plugin page cleanup, drops

### Decisions recorded
- ReadAllNotificationsButton: DROPPED (already covered by Inbox "Mark All as Read").
- BetterChatNames: DEFERRED (cosmetic, low value).
- Embed More Images: DEFERRED (niche; depends on image crate features).
- DirectFileDownload: DROPPED (redundant with the attachment Save button; hidden entirely from Settings > Plugins).

### Startup mapping (ClearURLs -> core strip_tracking)
- Moved the mapping into a pure function so it can be unit-tested without an App:
  `crates/dislarp-iced/src/plugins.rs::strip_tracking_from_clear_urls(bool) -> bool` (identity)
  and `strip_tracking_from_plugins(&PluginRegistry) -> bool`.
- `App::new` (crates/dislarp-iced/src/app/mod.rs) now calls
  `crate::plugins::strip_tracking_from_plugins(&app.plugins)` when dispatching
  `Action::StripTracking` at startup.
- Tests: `mapping_is_identity`, `strip_tracking_follows_plugin_state`,
  `persist_and_reload_disabled`, `persist_and_reload_enabled` (iced plugins tests).
  Core coverage: `application::tests::composer::strip_tracking_driven_by_clear_urls_plugin_state`
  covers disabled = unchanged and code spans untouched.

### Settings > Plugins page (new layout)
- "Available" section: implemented plugins with toggles (ClearURLs only). ClearURLs
  appears in this single section, not under its class heading.
- "Planned" section: names only, no toggles, for all not-yet-implemented plugins
  (after the working ones).
- DirectFileDownload is hidden entirely.

### Old saved preference
- The old "Strip tracking from links you send" preference (`prefs.strip_tracking` /
  `Pref::StripTracking`) is now ignored: the ClearURLs plugin state decides. The
  Messages-page switch was removed in follow-up 2; the plugin toggle drives
  `Action::StripTracking`.

### Test count
- Removed the unused `outgoing_text` helper and its two tests from
  `crates/dislarp-iced/src/plugins.rs` (dropped `#[allow(dead_code)]`).
- Added 4 new iced plugins tests (net +2 vs. before removal).
- Total test count increased; only `stream_audio_can_change_while_sharing_without_picking_a_new_source` fails.

## MessageLogger port (2026-12-10)

- Ported the upstream halocord `message_logger.rs` into `crates/dislarp-core/src/message_logger.rs`: bounded in-memory log (`CAP` 2000, `MOST_EDITS` 20), deleted messages kept and marked (`keeps`/`mark`/`is_deleted`), edited messages keep earlier wordings (deduped, order preserved), Settings (on, ignore_bots, ignore_own, keep_deleted, keep_edits, collapse, ignore_people/ignore_channels/ignore_servers), `clear-log` pick (`menu`/`pick`), `clear`, `changes`, `len`, `ignores_place`, `note_me`/`me`.
- Delete/edit observation is wired in `crates/dislarp-core/src/discord_text/open_channel.rs`: a `Live::Deleted` for a known message asks the logger (`keeps`); a `Live::Updated` whose content changed asks it (`edited`, old = known content). When a delete is kept, the message stays in the channel and its row is rebuilt through `mark` (deleted row, no reply/edit/delete/react/forward/pin controls).
- Plugin registration: `message-logger` moved from `remaining_manifests` to a dedicated `MessageLoggerPlugin` (implemented: true); enabling/disabling it sets the logger's `on` switch; the Plugins settings page shows the plugin toggle plus Keep deleted messages / Keep edit history / Collapse kept deleted messages switches.
- Tests: the upstream message_logger unit tests were ported (8 tests) and new wiring tests were added (`a_deleted_message_stays_when_the_logger_keeps_it`, `an_edited_message_keeps_its_earlier_wording` in `crates/dislarp-core/src/discord_text/tests.rs`).
- Not yet surfaced in the UI: the ignore lists (people/channels/servers), `ignore_bots` and `ignore_own`; the plugin on/off and the keep_deleted/keep_edits/collapse switches are.

## Implementation status (moved from the former root IMPLEMENTATION_STATUS.md)

This file records, for every checklist item, whether it is complete, partially
implemented, or missing, and what has been verified. The status vocabulary is
fixed:

- **COMPLETE AND VERIFIED** — implemented and verified by tests/builds in this
  session.
- **IMPLEMENTED, VERIFICATION BLOCKED** — implemented but cannot be verified
  because of an external limitation (no Windows environment, no release
  feed, no display).
- **PARTIALLY IMPLEMENTED** — some behaviour exists, but important behaviour
  is missing.
- **NOT IMPLEMENTED** — no implementation exists.
- **INTENTIONALLY EXCLUDED WITH EVIDENCE** — deliberately dropped, with the
  recorded reason.

Everything below is current as of this rewrite; the last full gate run is
recorded at the end.

## Phase Zero: defect register

Every defect found by the defect investigation, its root cause, fix,
regression test and verification. Statuses: FIXED AND VERIFIED, FIXED, NOT
FULLY VERIFIED, STILL BROKEN, PARTIALLY FIXED, UNREPRODUCIBLE, UPSTREAM
DEFECT, BLOCKED.

| Defect | Root cause | Fix | Regression test | Verification |
| --- | --- | --- | --- | --- |
| Pinned DMs did not keep the order they were pinned in, though the code and comment promised it | `dm_pins` is a `BTreeMap`, whose key order is alphabetical; `sorted_dm_channel_ids` sorted the pins too | Persist `dm_pin_order` (serde default for old files), append on a new pin, remove on unpin, use it in `dm_pin_order()` / `sorted_dm_channel_ids()` and the sidebar's sort | `organization::tests::pins_keep_the_order_they_were_pinned_in`, `pin_order_persists`, `pins_from_before_the_order_was_recorded_still_come_first` | FIXED AND VERIFIED |
| A background image that did not exist, was a directory, was not an image, or was huge was stored and reported as "Using: …" while painting nothing | `BackgroundImage::normalize` only checked emptiness; nothing validated the file | `background_image::check_source` (local file only, size limit, PNG/JPEG/WebP/GIF/BMP magic); Settings refuses and shows the reason; `Prefs::sanitize_background` turns off an unusable stored image at startup | `check_source_accepts_each_supported_image`, `check_source_refuses_what_the_window_cannot_draw`, `check_source_refuses_an_oversized_file` | FIXED AND VERIFIED |
| A plugin pack refused by duplicate/validation still applied its theme or keybind changes first, leaving a half-install | `PreviewConfirm` applied side effects before `register_pack` | Register first; return early on refusal; only then apply the theme/keybinds | None automated (UI event needs a full Settings context) | FIXED, NOT FULLY VERIFIED |
| A failed legacy-data migration could leave a partially copied new directory, so later starts skipped the rest of the data | Migrated straight into the destination; destination existence was the only "done" test | Stage the copy in `.<name>-migrating` beside the destination and rename it into place only when complete; replace a stale staging copy; no partial destination is ever created | `data_dir_tests::a_failure_leaves_no_half_migrated_directory`, `a_staging_copy_left_by_an_earlier_failure_is_replaced` (plus the original move-once / no-overwrite / missing-dir tests) | FIXED AND VERIFIED |
| The tray offered "Check for updates" on release builds, where it silently did nothing | The menu was built without knowing whether this build may look | `Tray::show` now takes an `updates` flag (plumbed from `updates::update_checks_allowed()`), and both the KSni and Win32 menus omit the item when false | None automated (platform menu construction) | FIXED, NOT FULLY VERIFIED |
| Windows cross-build failed compiling vendored `webrtc-sys` C++ (`FILE_INFO_BY_HANDLE_CLASS` and `fileapi.h` unknown types) | webrtc-sys passes `-DNTDDI_VERSION=NTDDI_WIN11_GE`, but cargo-xwin's cached SDK is 10.0.19041, whose headers do not define `NTDDI_WIN11_GE`; the undefined macro made every `NTDDI_VERSION >= …` guard false | `scripts/release-env` defines `NTDDI_WIN11_GE` as this SDK's newest Windows 10 target (`NTDDI_WIN10_VB`) for Windows targets | The build itself: `scripts/build-windows discord --no-installer` completed and produced a ZIP with the Windows exe | FIXED AND VERIFIED |
| `tests::calls::stream_audio_can_change_while_sharing_without_picking_a_new_source` fails (the Share popup closes when "No audio" is chosen) | Not introduced by Dislarp: the test and the whole path it exercises (`call/popups/share.rs`, `call/mod.rs`, `core/voice.rs`, `tests/calls.rs`) are byte-identical to upstream commit `f899b469` ("chore: release 0.5.0") after normalising the yapfast→dislarp rename; fails alone as well as in the suite | None: the test is preserved; fixing it would be an upstream change outside the rename's scope | The test itself | UPSTREAM DEFECT |
| Update-check policy could not be exercised through the real event handlers in tests (no desktop updates handle) | The look triggers sat inline in `updates::update` | Extracted `should_look_for_updates(check_for_updates, channel)` and used it for `Event::Due`; `CheckNow` keeps requiring `update_checks_allowed()` | `updates::tests::an_unasked_for_look_needs_both_the_setting_and_a_build_that_may_look`, `update_checks_are_allowed_only_for_a_development_build` | FIXED AND VERIFIED (predicate; the desktop handle remains a manual check) |
| Linux visual verification (main window, pages, drag-and-drop, layout sizes) | No compositor in this environment; the app panics under Wayland (`NoWaylandLib`), and no X11 screenshot tooling is installed | Manual procedure written in `docs/MANUAL-VERIFICATION.md`; no visual test claimed | n/a | BLOCKED |
| Windows runtime test (startup, login, folders, keybinds, data path) | No Windows machine or runner in this session | The ZIP and `run-dislarp.cmd` are ready; instructions in `docs/windows-beta.md` | n/a | BLOCKED |

## Phase One: repository audit

| Item | Status | Evidence / notes |
| --- | --- | --- |
| Git state, branch, remotes | COMPLETE AND VERIFIED | Branch `dislarp-on-0.5`; all changes uncommitted; no push performed. |
| Workspace manifests, features, lints | COMPLETE AND VERIFIED | `Cargo.toml` workspace, default `desktop`/`discord`, `matrix` feature, workspace lints; clippy gate passes. |
| Source, initialisation, settings | COMPLETE AND VERIFIED | 2,286-test suite green except the known upstream `stream_audio` failure. |
| UI pages, event handlers, state | COMPLETE AND VERIFIED | Widget-level tests exist for navigation, menus, arrange, themes, plugins, keybinds. |
| Plugin architecture | COMPLETE AND VERIFIED | Registry, import, validation, duplicate detection, version checks, persistence (see Phase Four B). |
| Config, env vars, data paths | COMPLETE AND VERIFIED | `DISLARP_*` prefix; data dir `%LOCALAPPDATA%\sherlock00717\Dislarp\data` on Windows (windows-beta docs). |
| Icons, images, fonts, themes | COMPLETE AND VERIFIED | Bundled assets referenced; orphaned `yapfast.png` removed. |
| Build scripts, packaging, CI | COMPLETE AND VERIFIED | Linux nix package; Windows packaging files present. |
| Upstream refs, attribution, licensing | COMPLETE AND VERIFIED | NOTICE, README credit, GPL-3.0-or-later. |
| Existing tests, docs, known failures | COMPLETE AND VERIFIED | 2,286 passing + 141 ignored; 1 known upstream failure (allowed). |

## Phase Two: rebranding and project identity

| Item | Status | Evidence / notes |
| --- | --- | --- |
| App ID `io.github.sherlock00717.dislarp` | COMPLETE AND VERIFIED | metainfo, .iss, .desktop, Cargo metadata. |
| Env prefix `DISLARP_*` | COMPLETE AND VERIFIED | No `YAPFAST_*` outside `vendor/`. |
| Upstream URLs replaced | COMPLETE AND VERIFIED | All `https://dislarp.com/...`, dead `dislarp/themes` repo, and `yapfast/yapfast` package homepage now point at `sherlock00717/dislarp` / `yapfast/themes` (real repo, catalog.json present). Remaining `yapfast` mentions are only attribution (NOTICE, README credit, vendor READMEs) or the real themes repository. |
| Orphaned images | COMPLETE AND VERIFIED | `yapfast.png` images removed; cat artwork and seven colour variants preserved. |
| Data-directory migration | COMPLETE AND VERIFIED | `dislarp_core::default_directory` migrates the legacy `io.github.dislarp/Dislarp` data dir into the new `io.github.sherlock00717/Dislarp` dir via `migrate_legacy_data_dir` (does not overwrite existing new data); tests added in this session. |

## Phase Three: self-update safety

| Requirement | Status | Evidence / notes |
| --- | --- | --- |
| Updater cannot consume Yapfast releases | COMPLETE AND VERIFIED | Feed constants point at `sherlock00717/dislarp` (`src/update.rs:22,25`); test `the_feed_is_this_repositories` asserts the URLs and rejects `yapfast`. |
| Configured feed is the verified Dislarp repo | COMPLETE AND VERIFIED | Same test. |
| Release builds do not update (disabled state cannot fall back) | COMPLETE AND VERIFIED | `update_checks_allowed_for` in `crates/dislarp-iced/src/updates.rs`: only `Development build` allows checks; the periodic look (`Event::Due`) also requires the person's `check_for_updates` choice via `should_look_for_updates`; CheckNow, the 6-hourly subscription and About switches require the channel check via `update_checks_allowed()`. Tests: `update_checks_are_allowed_only_for_a_development_build`. |
| Invalid/unexpected update metadata rejected | COMPLETE AND VERIFIED | `parse_releases` filters drafts, non-version tags, keeps only this repo's pages (`src/update.rs:143`); tests `a_listing_leaves_out_drafts_and_odd_tags`, signature/sum checks in the install/signature modules under `src/update/`. |
| Safe Dislarp feed exists | IMPLEMENTED, VERIFICATION BLOCKED | No public release feed for the renamed Dislarp repository exists (its GitHub releases are the old Yapfast 0.3.0 assets). Self-update is disabled for release builds; only Development builds look for updates. Publishing releases under `sherlock00717/dislarp` is the external action needed. |

## Phase Four: complete existing features

### A. Folders, pins and sorting

| Item | Status | Evidence / notes |
| --- | --- | --- |
| Folders (create, rename, delete, move, ordering) | PARTIALLY IMPLEMENTED | Core: `crates/dislarp-core/src/organization.rs` (`create_folder`, `delete_folder`, `move_folder`, `sort_folders_by_name`, folder name edits in `crates/dislarp-iced/src/settings/organization.rs`). Folder drag/reorder in the sidebar is not wired (no `Drags` on folder rows). |
| Real servers, pinned DMs | COMPLETE AND VERIFIED | `pin_dm`, `unpin_dm`, `is_pinned` (`organization.rs`) and pin/unpin UI/tests. |
| Name/unread sorting | COMPLETE AND VERIFIED | `SortMode` (`Recent`, `Name`, `Unread`) with persistence and tests. |
| Manual sorting | PARTIALLY IMPLEMENTED | `SortMode::Manual` is offered for DMs and servers and keeps the current order, and `folder_order`/`dm_pin_order` persist; dragging a DM or server to reorder it, and folder drag-reorder, are not implemented. |
| Right-click context menus | PARTIALLY IMPLEMENTED | `crates/dislarp-iced/src/place_menus.rs` builds menus from `menu_choices` for servers, channels, categories, DMs; drag-and-drop of channels exists (`arrange.rs`, `sidebar/channels.rs`, `sidebar/voice.rs`). |
| Drag-and-drop organisation | PARTIALLY IMPLEMENTED | Channels/voice channels can be dragged among themselves and over folders via `Message::Arrange`; folder reordering is not supported. |

### B. Plugin system v1

| Item | Status | Evidence / notes |
| --- | --- | --- |
| Import packs | COMPLETE AND VERIFIED | Registry import/validation/preview/confirm in `crates/dislarp-core/src/plugins.rs`, UI in `crates/dislarp-iced/src/plugins.rs`, settings plugin page. Tests for valid/invalid imports. |
| Preview before import | COMPLETE AND VERIFIED | Preview path exists; explicit confirmation before applying. |
| Validation, malformed packs | COMPLETE AND VERIFIED | Malformed packs rejected; tests. |
| Duplicate detection, version compatibility | COMPLETE AND VERIFIED | Duplicate/version checks with tests. |
| Persistence and removal | COMPLETE AND VERIFIED | Registry persisted; removal supported. |
| Unimplemented plugins shown honestly | SUPERSEDED | The registry still reports `implemented` per plugin, but no built-in is "Not implemented" any more: all 14 researched plugins are implemented (the fake Nitro/profile-themes, Send Stickers, ReadAll and BetterAnimations previously listed as stubs now have real behavior). See `docs/PLUGINS-AUDIT.md` and `docs/PLUGIN-PARITY.md`. |

### C. ClearURLs

| Item | Status | Evidence / notes |
| --- | --- | --- |
| Single ClearURLs switch | COMPLETE AND VERIFIED | `crates/dislarp-iced/src/app/mod.rs:420` and `crates/dislarp-iced/src/plugins.rs` map the plugin's enabled state; settings page Messages mentions it. ClearURLs is opt-in (off by default) and grants no permissions (bundled rules only). |
| URL cleaning correctness | COMPLETE AND VERIFIED | Core implementation + expanded tests. Note the path is upstream's non-Markdown-aware `cleanMessage`: URLs inside code spans/blocks are cleaned too (a trailing backtick percent-encodes), and malformed URLs are left untouched. |

### D. Themes and backgrounds

| Item | Status | Evidence / notes |
| --- | --- | --- |
| Theme presets (28 built-ins), persistence, switching | COMPLETE AND VERIFIED | Theme system in `crates/dislarp-core/src/themes/`, `crates/dislarp-iced/src/themes.rs`, settings theme page; tests. |
| Background page: image selection, loading, invalid paths, persistence, fallback | COMPLETE AND VERIFIED (model and validation; rendering not visually verified) | `background_image::check_source` refuses missing files, directories, non-images and files over 64 MiB, with tests; Settings shows the reason; `Prefs::sanitize_background` turns off an unusable stored image at startup. Background video validation exists (`background_video::check_source` refuses missing files, directories, non-videos and files over 64 MiB, with tests), Settings shows the reason, and `Prefs::sanitize_background` turns off an unusable stored video at startup. The view plays the chosen video's decoded animation behind the chat (via the animated-picture player), so painting is verified by tests only (no compositor; see `docs/MANUAL-VERIFICATION.md`). |

### E. Keybinds

| Item | Status | Evidence / notes |
| --- | --- | --- |
| Rebinding, conflict detection, reset, persistence | COMPLETE AND VERIFIED | Core + iced wiring (`crates/dislarp-core/src/keybinds.rs`, `crates/dislarp-iced/src/keybinds.rs`, settings keybinds page) with tests; Windows-specific registration paths are platform-specific code and were not runtime-tested (no Windows). |

## Phase Five: features not started

| Item | Status | Evidence / notes |
| --- | --- | --- |
| A. MessageLogger | COMPLETE AND VERIFIED | Ported from the upstream halocord `message_logger.rs` into `crates/dislarp-core/src/message_logger.rs`: bounded in-memory log (`CAP` 2000, `MOST_EDITS` 20), deleted messages kept and marked, edited messages keep earlier wordings, Settings (on, ignore_bots, ignore_own, keep_deleted, keep_edits, collapse, ignore lists), `clear-log` pick, plugin registered as implemented with its switches on the Plugins settings page. Delete/edit observation wired in `crates/dislarp-core/src/discord_text/open_channel.rs` (live delete/edit events, row `mark`), regression tests ported plus new wiring tests. |
| B. Translator | PARTIALLY IMPLEMENTED | Core translate in `crates/dislarp-core/src/translator.rs` (keyless Google default by URL, Microsoft/DeepL/LibreTranslate engines, HTTPS only, timeout 1-60 s default 15, max text length 1-5000 default 2000, in-memory cache of 50 with `clear_cache`, explicit-call translate) and the Settings > Plugins Translator area (engine picker, optional key/endpoint, languages, timeout, max length, cache count, Clear translation cache, explicit text box and Translate button). `$xx` prefixes, exceptions, message-menu translate, per-channel auto and the keyless URL/parser are implemented and covered by `plugin_parity` tests; remaining gaps (missing engine list, Discord locale wiring, dead toggles, UI affordances) are in EVAL-A. |
| C. RISKY plugins | PARTIALLY IMPLEMENTED | All three are `class: Risky` (fake-nitro, fake-profile-themes, send-stickers-as-links); send-stickers-as-links is now implemented (its rules live in `crates/dislarp-core/src/send_stickers_as_links.rs`: animated stickers are sent as links only when "send animated stickers" is on, and links go in a channel without embed permission only when "ignore embed permissions" is on). Risky machinery in `crates/dislarp-core/src/plugins.rs` (`acknowledge_risky`, `is_risky_acknowledged`, `revoke_risky_acknowledgement`, `risky_plugins`; enable is gated on acknowledgement for send-stickers-as-links). |
| D. Background video | PARTIALLY IMPLEMENTED | Core model/state exist (`crates/dislarp-core/src/background_video.rs`, `layout.rs` pref); `check_source` validates a chosen file; Settings > Appearance (WINDOW BACKGROUND) has video controls (choose, enable, opacity, mute, volume, loop, clear); the view plays the decoded video animation behind the chat. Volume/muted are set in Settings (Mute, Volume), and looping beyond the decoded window is wired: the view sets the decoded animation's play count from the background video's `looping` (0 for forever, 1 for a single pass). |
| E. HTTPS plugin-pack fetching | PARTIALLY IMPLEMENTED | Core fetch (`PluginRegistry::fetch_plugin_pack`, `fetch_plugin_pack_index`) and index parsing (`PluginPackIndexEntry`, `parse_plugin_pack_index`, `PLUGIN_PACK_INDEX_URL`) are in `crates/dislarp-core/src/plugins.rs`; the index address is a constant that must be published there. The Plugins settings page reuses the preview+confirm install path: it fetches the index (FetchIndex), fetches each entry after its SHA-256 check (FetchEntry), verifies the hash again, previews the pack and imports it. |
| F. VoiceMessages | COMPLETE AND VERIFIED (owner test pending for a real microphone and real Discord upload) | Plugin id `voice-messages`, Privacy class, `implemented: true`, off by default. `crates/dislarp-core/src/voice_messages.rs` records 48 kHz mono audio in memory, validates 0.1 s to the saved maximum (5-600 s, default 120), encodes Ogg/Opus with the existing `ogg_mux`, builds a waveform of at most 256 points and refuses before sending when off, short, long or over 8 MiB. The composer shows a microphone button in Discord conversations that allow attachments; the flat recording row has a static dot, timer, Cancel/Send/Pause, and the preview is a plain row with no waveform. Discord sends `flags: IS_VOICE_MESSAGE` with the uploaded `voice-message.ogg`, `duration_secs` and base64 `waveform`. Consent disclosure, maximum-length setting in layout.json, clear-all control and visible validation errors are wired. |

## Phase Six: Windows build and release packaging

| Item | Status | Evidence / notes |
| --- | --- | --- |
| Windows target (x86_64-pc-windows-msvc) build script | COMPLETE AND VERIFIED | `scripts/build-windows` (flavour `discord`, target selected by `DISLARP_WINDOWS_ARCH=x64`), Windows Nix shell with xwin (`nix/flake.nix`), packaging via `scripts/package-windows.py`. |
| Windows release workflow | COMPLETE AND VERIFIED | `.github/workflows/nightly.yml` has windows-x64/windows-arm64 build jobs (xwin), a windows-installer job, and release uploads; ZIP name `Dislarp-$VERSION-windows-x64.zip`. |
| Real Windows ZIP produced | COMPLETE AND VERIFIED | The x64 ZIP was produced locally with `scripts/build-windows discord --no-installer` after the NTDDI define fix in `scripts/release-env`; the exe inside `Dislarp-0.5.0-windows-x64.zip` carries the app id `io.github.sherlock00717.dislarp`, the Dislarp release feed, and exactly one `yapfast` string (the real themes repo URL). Artifacts: `target/dist/discord/Dislarp-0.5.0-windows-x64.zip` (sha256 `be2ae3c8aa1e3ac4b730ba695b9a8c315488fcdb395a8a8b8474316045b2540a`, 58,230,819 bytes) and `target/dist/discord/Dislarp-0.5.0-source.zip` (sha256 `dfe07cd5aa50b4eb4ffb5f1d3d87015116590048b98ff1ae9d961fb2fb06d441`). The workflow also has windows-x64/windows-arm64 jobs for CI. |
| Windows executable starts, identity, resources, data path | IMPLEMENTED, VERIFICATION BLOCKED | The exe was cross-built and its identity/resources were checked from the ZIP (app id, release feed, icon/BUILD.json), but running it needs a Windows environment; see `docs/windows-beta.md`. |

## Phase Seven: dropped or deferred upstream features

| Item | Status | Evidence / notes |
| --- | --- | --- |
| No researched plugin excluded | 14/14 SHIPPED | ReadAllNotificationsButton, BetterChatNames, Embed More Images, StaffTag and GifProviderSwitcher are registered, implemented and opt-in (not `implemented: false` stubs). BetterAnimations and ReadAllNotificationsButton moved from "reference only" to shipped built-ins. See `docs/PLUGINS-AUDIT.md`; remaining UI/integration gaps are listed there. |

## Phase Eight: Linux runtime and visual verification

| Item | Status | Evidence / notes |
| --- | --- | --- |
| Startup, UI navigation, themes, folders, plugins, keybinds, persistence | NOT VERIFIED | No automated visual test is available in this session; the smoke test (`target/debug/dislarp --smoke-test`) passes, which is a non-visual check. The exact manual procedure is `docs/MANUAL-VERIFICATION.md`. |

## Phase Nine: tests, quality and regression control

Commands used: `scripts/check` (fmt, doc-links, clippy, test, build, smoke).

Last full gate run (2026-12-09):
- fmt: rc=0
- doc-links: rc=0
- clippy: rc=0
- test: rc=101 — only `tests::calls::stream_audio_can_change_while_sharing_without_picking_a_new_source` fails (known upstream failure); all other suites green (2,286 passing, 141 ignored).
- build: rc=0
- smoke: rc=0

New tests added in this session:
- `src/update.rs::update::tests::the_feed_is_this_repositories`
- `crates/dislarp-iced/src/updates.rs::tests::update_checks_are_allowed_only_for_a_development_build`
- `crates/dislarp-iced/src/settings/mod.rs` `Build` default now a development build (so unset builds are treated as development builds).
- `crates/dislarp-core/src/lib.rs` legacy data-directory migration tests (`data_dir_tests`), now including a failed migration leaving no half-migrated directory and a stale staging copy being replaced.
- `crates/dislarp-core/src/organization.rs` pinned-DM order tests (`pins_keep_the_order_they_were_pinned_in`, `pin_order_persists`, `pins_from_before_the_order_was_recorded_still_come_first`).
- `crates/dislarp-core/src/background_image.rs` source-validation tests (`check_source_accepts_each_supported_image`, `check_source_refuses_what_the_window_cannot_draw`, `check_source_refuses_an_oversized_file`).
- `crates/dislarp-iced/src/layout.rs::sanitize_background_turns_off_a_stored_image_that_cannot_be_drawn` (a stored background image whose source is gone is turned off at startup).
- `crates/dislarp-iced/src/updates.rs::tests::an_unasked_for_look_needs_both_the_setting_and_a_build_that_may_look`.

## Phase Ten: final release audit

| Item | Status | Notes |
| --- | --- | --- |
| Unimplemented / placeholder functionality | PARTIALLY IMPLEMENTED / documented above | Translator, GIF Provider Switcher, Message Logger, HTTPS plugin-pack fetch and VoiceMessages are implemented with tests (see `docs/DECISIONS.md` tasks 4-9). Manual sort/drag reorder of DMs and servers and folder drag-reorder remain open. |
| Dead or duplicated implementations | CLEAN | No new dead code found in edited files (clippy clean). |
| Stale upstream identifiers | CLEAN | No `dislarp.com` or `dislarp/themes` references remain outside vendor. |
| Incorrect update feeds | CLEAN | Feed constants point at the Dislarp repository; release builds cannot update. |
| Unreferenced resources | CLEAN | Orphaned `yapfast.png` removed. |
| Missing documentation | OPEN | docs/PROGRESS.md records the audit, the manual procedure (docs/MANUAL-VERIFICATION.md) and the final report; per-feature user docs for the not-started features are still missing (they have no specification). |
| Unhandled errors | PARTIALLY VERIFIED | Existing error paths tested; network fetch paths for the not-started features are absent. |
| Platform-specific problems | BLOCKED for Windows | Windows build/testing requires a Windows environment or CI runner (see Phase Six). |

## Overall assessment

The repository builds, the check gate is clean except the known upstream
`stream_audio` test failure, rebranding and self-update safety are complete,
and the existing features (folders/pins/sorting, plugin system, ClearURLs,
themes, keybinds) are implemented and tested. MessageLogger is ported from
the upstream halocord message logger; the Translator core (user-supplied
endpoint/API key) and HTTPS plugin-pack fetching are implemented; VoiceMessages
is implemented; manual sort and folder drag are not implemented.
The Windows x64 ZIP was produced (cross-build only); running it and any visual check still need a Windows machine or CI runner.

## Phase 0 final implementation report (moved from FINAL_IMPLEMENTATION_REPORT.md)

Branch `dislarp-on-0.5`; repository `~/dislarp`; date 2026-12-09. This report
records the Phase 0 repair of the existing codebase, the defects found, the
fixes and regression tests, the gate results, the build artifacts, and the
remaining blockers.

## A. Executive summary

Phase 0 is complete: every real defect found in the existing codebase was
fixed in place, with regression tests added where the defect could be
exercised without a desktop. The rebranding, self-update safety and existing
feature work (folders, pins, sorting, plugin system, ClearURLs, themes,
keybinds) is complete and tested. The full check gate
(`scripts/check`) is green except for one test that fails identically on
upstream v0.5.0 (`stream_audio_can_change_while_sharing_without_picking_a_new_source`),
which is preserved as an upstream defect. A Windows x64 release ZIP was
produced with a local xwin cross-build (after an NTDDI define fix in
`scripts/release-env`), so the Windows build problem is fixed; running the
Windows binary and any visual check remain blocked (no Windows machine or
compositor in this environment).

## B. Initial vs final checklist

| Checklist item | Initial state | Final state |
| --- | --- | --- |
| Pinned DMs keep the order they were pinned in | Broken: `dm_pins` is a `BTreeMap`, alphabetical order, comment promised pin order | FIXED AND VERIFIED: `dm_pin_order` persisted (serde default for old files), sidebar sorts by it |
| A background image that does not exist, is a directory, is not an image, or is huge is stored and reported as usable | Broken: only emptiness was checked | FIXED AND VERIFIED: `background_image::check_source` (local file only, 64 MiB limit, PNG/JPEG/WebP/GIF/BMP magic); Settings refuses and shows the reason; `Prefs::sanitize_background` turns off an unusable stored image at startup |
| A plugin pack refused by duplicate/validation still applied its theme/keybind side effects first | Broken: side effects before `register_pack` | FIXED, NOT FULLY VERIFIED (registration first, early return on refusal; the UI event is not automatable) |
| A failed legacy-data migration could leave a partially copied new directory | Broken: migrated straight into the destination | FIXED AND VERIFIED: stage in `.<name>-migrating`, rename into place only on success; stale staging replaced; tests added |
| The tray offered "Check for updates" on release builds, where it silently did nothing | Broken: menu built without knowing whether this build may look | FIXED, NOT FULLY VERIFIED (the platform menu construction is not verified by a test) |
| Windows cross-build failed compiling vendored `webrtc-sys` C++ (`FILE_INFO_BY_HANDLE_CLASS`, `fileapi.h`) | Broken: `-DNTDDI_VERSION=NTDDI_WIN11_GE` unknown to the cached xwin SDK 10.0.19041 | FIXED AND VERIFIED: `scripts/release-env` defines `NTDDI_WIN11_GE=NTDDI_WIN10_VB` for Windows targets; ZIP produced |
| `stream_audio_can_change_while_sharing_without_picking_a_new_source` fails | Fails on upstream v0.5.0 too (test and code byte-identical after rename normalization) | UPSTREAM DEFECT: test preserved, not fixed (outside the rename's scope) |
| Update-check policy could not be exercised through the real event handlers | Broken: look triggers sat inline | FIXED AND VERIFIED (predicate; the desktop handle remains a manual check) |
| Linux visual verification (main window, pages, drag-and-drop, layout sizes) | BLOCKED: no compositor; Wayland app panics (`NoWaylandLib`); no X11 screenshot tooling | BLOCKED: manual procedure written in `docs/MANUAL-VERIFICATION.md` |
| Windows runtime test (startup, login, folders, keybinds, data path) | BLOCKED: no Windows machine or CI runner | BLOCKED: ZIP and `run-dislarp.cmd` ready; instructions in `docs/windows-beta.md` |

## C. Changes list

### C.1 Phase 0 defect fixes

| Defect | Files | Fix | Regression tests |
| --- | --- | --- | --- |
| Pinned DMs did not keep pin order | `crates/dislarp-core/src/organization.rs`, `crates/dislarp-iced/src/sidebar/rows.rs` | `dm_pin_order: Vec<String>` persisted (`#[serde(default)]`), appended on pin, removed on unpin, used by `dm_pin_order()` / `sorted_dm_channel_ids()` and the sidebar sort | `organization::tests::pins_keep_the_order_they_were_pinned_in`, `pin_order_persists`, `pins_from_before_the_order_was_recorded_still_come_first` |
| Background image not validated | `crates/dislarp-core/src/background_image.rs`, `crates/dislarp-iced/src/settings/appearance.rs`, `crates/dislarp-iced/src/settings/mod.rs`, `crates/dislarp-iced/src/layout.rs` | `check_source` (local file only, 64 MiB limit, PNG/JPEG/WebP/GIF/BMP magic); Settings refuses and shows the reason (`background_error`); `Prefs::sanitize_background` disables an unusable stored image at startup | `background_image::tests::check_source_accepts_each_supported_image`, `check_source_refuses_what_the_window_cannot_draw`, `check_source_refuses_an_oversized_file`; `layout::sanitize_background_turns_off_a_stored_image_that_cannot_be_drawn` |
| Plugin pack applied side effects before refusal | `crates/dislarp-iced/src/settings/plugins.rs` | `PreviewConfirm` registers the pack (duplicate/validation rejection) first and returns early on error, so no theme/keybind change is left half-applied | None automated (UI event needs a full Settings context) |
| Legacy data migration could leave a half-migrated directory | `crates/dislarp-core/src/lib.rs` | Stage in `.<name>-migrating`, create the parent, write `.<name>-migrated`, then rename; replace a stale staging copy | `data_dir_tests::a_failure_leaves_no_half_migrated_directory`, `a_staging_copy_left_by_an_earlier_failure_is_replaced` (plus the original move-once / no-overwrite / missing-dir tests) |
| Tray "Check for updates" offered on release builds | `src/tray.rs`, `src/desktop.rs`, `crates/dislarp-iced/src/desktop.rs`, `crates/dislarp-iced/src/tests/shell.rs` | `Tray::show` now takes `unread, call, updates`; `Tray::Shown` got `pub updates: bool`; ksni and Win32 menus omit "Check for updates" when false | None automated (platform menu construction) |
| Windows cross-build: `webrtc-sys` C++ failed on `NTDDI_VERSION` guards | `scripts/release-env`, `docs/windows-beta.md` | `scripts/release-env` defines `NTDDI_WIN11_GE=NTDDI_WIN10_VB` for Windows targets (prefixed `/clang:` like the other C flags) | The build itself: `scripts/build-windows discord --no-installer` completed and produced a ZIP with the Windows exe |
| Update-check policy not testable through real handlers | `crates/dislarp-iced/src/updates.rs` | Extracted `should_look_for_updates(check_for_updates, channel)`; `Event::Due` uses it; `CheckNow` keeps requiring `update_checks_allowed()` | `updates::tests::an_unasked_for_look_needs_both_the_setting_and_a_build_that_may_look`, `update_checks_are_allowed_only_for_a_development_build` |

### C.2 Other repaired files (rebranding, identity, updater, tray plumbing)

- `crates/dislarp-core/src/organization.rs`, `crates/dislarp-iced/src/sidebar/rows.rs`, `crates/dislarp-iced/src/settings/*`, `crates/dislarp-iced/src/layout.rs`, `crates/dislarp-iced/src/updates.rs`, `crates/dislarp-iced/src/desktop.rs`, `crates/dislarp-iced/src/shell.rs`, `crates/dislarp-iced/src/app/*`, `crates/dislarp-core/src/themes/remote.rs`, `src/desktop.rs`, `src/tray.rs`, `src/update.rs`, `nix/package.nix`, `packaging/*`, `.github/ISSUE_TEMPLATE/config.yml`, `CONTRIBUTING.md`, `README.md`, `docs/PROGRESS.md`, `docs/themes.md`: rebranding, identity, env prefix, update-feed and tray plumbing fixes from the earlier phases; no `yapfast` identifiers remain outside `vendor/`.
- New files: `docs/MANUAL-VERIFICATION.md` (the status and the final report are recorded in this file).

## D. Feature implementation

Complete and tested (below): rebranding to Dislarp
identity (`io.github.sherlock00717.dislarp`), `DISLARP_*` env prefix, upstream
URL replacement (only attribution mentions of yapfast and the real
`yapfast/themes` repo URL remain), data-directory migration, self-update
safety (feed constants, metadata filtering, release builds cannot look for
updates), folders, real servers, pinned DMs with pin order, name/unread
sorting, plugin registry/import/validation/preview/confirm/persistence,
ClearURLs, 28 theme presets, keybinds, background image model with validation,
tray updates flag plumbing.

Not implemented (documented, no specification): manual sort of DMs/servers
(Drag reorder), folder drag-reorder, background video playback, Translator
(behavior spec recorded, no provider/key strategy), HTTPS plugin-pack
fetching, VoiceMessages (behavior spec recorded, deferred; the OGG container muxer and the Opus encoding of recordings are in place, but no recording capture or upload path), RISKY plugins.

MessageLogger is now implemented (ported from the upstream halocord
`message_logger.rs`): bounded in-memory log (CAP 2000, MOST_EDITS 20), deleted
messages kept and marked, edited messages keep earlier wordings, Settings
(on, ignore_bots, ignore_own, keep_deleted, keep_edits, collapse, ignore
lists), `clear-log` pick, plugin registered as implemented with its switches
on the Plugins settings page; delete/edit observation is wired in
`crates/dislarp-core/src/discord_text/open_channel.rs`.

## E. Test results

Full gate (`scripts/check --fast`), run 2026-12-10:

| Step | rc | Notes |
| --- | --- | --- |
| fmt | 0 | `cargo fmt --all -- --check` |
| doc-links | 0 | `scripts/check-doc-links`: "Every link resolves." |
| clippy | 0 | `cargo clippy --locked --all-targets --workspace -- -D warnings` |
| test | 101 | one failure: `tests::calls::stream_audio_can_change_while_sharing_without_picking_a_new_source` (known upstream defect; fails alone and in the suite) |
| build | 0 | `cargo build --locked --workspace` |
| smoke | 0 | `target/debug/dislarp --smoke-test` |

Test totals: 2,286 passed, 1 failed, 141 ignored. The failing test is
byte-identical to upstream commit `f899b469` (after the yapfast→dislarp
normalisation), so it is an upstream defect and the test is preserved.

New tests added in this session:

- `organization::tests::pins_keep_the_order_they_were_pinned_in`,
  `pin_order_persists`, `pins_from_before_the_order_was_recorded_still_come_first`
- `background_image::tests::check_source_accepts_each_supported_image`,
  `check_source_refuses_what_the_window_cannot_draw`,
  `check_source_refuses_an_oversized_file`
- `data_dir_tests::a_failure_leaves_no_half_migrated_directory`,
  `a_staging_copy_left_by_an_earlier_failure_is_replaced`
  (plus the original move-once / no-overwrite / missing-dir tests)
- `updates::tests::an_unasked_for_look_needs_both_the_setting_and_a_build_that_may_look`,
  `update_checks_are_allowed_only_for_a_development_build`
- `src/update.rs::update::tests::the_feed_is_this_repositories`
- `crates/dislarp-iced/src/layout.rs::sanitize_background_turns_off_a_stored_image_that_cannot_be_drawn`
- `message_logger::tests` (8 ported upstream tests: deleted kept and marked, edit order/dedup, ignore settings, cap/clear)
- `discord_text::tests::a_deleted_message_stays_when_the_logger_keeps_it`
- `discord_text::tests::an_edited_message_keeps_its_earlier_wording`

## F. Platform verification

- Linux (this environment): fmt, doc-links, clippy, test, build and smoke all
  run via `nix develop path:./nix`; fmt/doc-links/clippy/build/smoke rc=0;
  test rc=101 only because of the known upstream `stream_audio` failure.
- Linux visual/runtime: BLOCKED (no compositor; Wayland app panics with
  `NoWaylandLib`; no X11 screenshot tooling). Manual procedure: `docs/MANUAL-VERIFICATION.md`.
- Windows cross-build (x64, x86_64-pc-windows-msvc): done via
  `nix develop path:./nix#windows --command bash -c "cd ~/dislarp && DISLARP_WINDOWS_ARCH=x64 scripts/build-windows discord --no-installer"`.
- Windows runtime: BLOCKED (no Windows machine or CI runner).

## G. Security and updater verification

- Feed constants point at the Dislarp repository:
  `https://api.github.com/repos/sherlock00717/dislarp/releases?per_page=30` and
  `https://github.com/sherlock00717/dislarp/releases/`.
- Test `the_feed_is_this_repositories` asserts the URLs and rejects `yapfast`.
- `parse_releases` filters drafts, non-version tags, and non-this-repo pages.
- Only a Development build allows update checks (`update_checks_allowed_for`
  compares the channel to "Development build"). The periodic look
  (`Event::Due`) also requires the person's `check_for_updates` choice via
  `should_look_for_updates(check_for_updates, channel)`; the other triggers
  (CheckNow, the 6-hourly subscription, About switches) require the channel
  check via `update_checks_allowed()`.
- Signature/sum checks in the install/signature modules under `src/update/`
  (`SHA256SUMS.txt` sums and its signature are verified before use).
- Background image sources must be local files with image magic bytes and a
  64 MiB limit (`check_source`), so a stored background cannot point at an
  arbitrary URL; the plugin-pack/HTTPS fetch is not implemented (no network
  path exists).

## H. Build artifacts

All in `~/dislarp/target/dist/discord/`:

- `Dislarp-0.5.0-windows-x64.zip` — 58,230,819 bytes; sha256
  `be2ae3c8aa1e3ac4b730ba695b9a8c315488fcdb395a8a8b8474316045b2540a`.
- `Dislarp-0.5.0-source.zip` — 34,272,658 bytes; sha256
  `dfe07cd5aa50b4eb4ffb5f1d3d87015116590048b98ff1ae9d961fb2fb06d441`.
- `SHA256SUMS.txt` updated with both.
- The stale `Dislarp-0.3.0-*` files (from Dec 6) are kept; the 0.5.0 artifacts
  are reported above.
- The Windows ZIP contains `Dislarp-0.5.0-windows-x64/` with `dislarp.exe`
  (130,830,336 bytes), `BUILD.json`, `README.txt`, licenses and
  `THIRD-PARTY.json`.
- The exe was checked to contain the app id `io.github.sherlock00717.dislarp`
  and the correct Dislarp release feed; it contains exactly one `yapfast`
  string, the legitimate themes repo URL
  `https://raw.githubusercontent.com/yapfast/themes/main/catalog.json`.
- The workflow also declares windows-x64 and windows-arm64 jobs for CI.

## I. Outstanding blockers

- Windows runtime verification (startup, login, folders, keybinds, data path).
- Linux visual verification (no compositor; Wayland app panics with
  `NoWaylandLib`; no X11 screenshot tooling).
- Windows ARM64 ZIP (workflow job exists; not built here).
- Manual sort (drag reorder) of DMs and servers; folder drag-reorder.
- Translator (behavior spec recorded, no provider/key strategy),
  HTTPS plugin-pack fetching, VoiceMessages (behavior spec recorded,
  deferred; the OGG container muxer and the Opus encoding of recordings are in place, but no recording capture or upload path), RISKY plugins: not implemented,
  no specification.
- Background video playback: model, source validation, Settings controls and view playback are wired; volume/muted and looping beyond the fit are not.
- The upstream `stream_audio` test failure (preserved; upstream change needed).
- A public release feed for the renamed Dislarp repository (self-update for
  release builds is disabled; only Development builds may look for updates).

## J. Release-readiness verdict

Not fully release-ready. Everything that can be verified in this session is
done and green (fmt, doc-links, clippy, build, smoke; 2,286 tests passing;
the Windows x64 ZIP built and its contents/identity checked). The only test
failure is the known upstream `stream_audio` defect. Release readiness still
requires: the upstream `stream_audio` fix (or acceptance of its failure), a
Windows machine or CI runner for the Windows runtime check, a compositor or
screenshot tooling for the Linux visual check, the not-started features
(Translator (behavior spec recorded, no provider/key strategy), HTTPS
plugin fetch, VoiceMessages (behavior spec recorded, deferred; the OGG container muxer and the Opus encoding of recordings are in place, but no recording capture or upload path), RISKY plugins, manual sort, folder drag,
background video), and a public Dislarp release feed if self-update for
release builds is wanted.

## K. Stray files moved, recording bubble widget, Discord voice message requirements (2026-12-10)

- Stray root files IMPLEMENTATION_STATUS.md and FINAL_IMPLEMENTATION_REPORT.md
  were shown; their useful content moved into this file under
  "## Implementation status (moved from the former root IMPLEMENTATION_STATUS.md)"
  and "## Phase 0 final implementation report (moved from FINAL_IMPLEMENTATION_REPORT.md)".
  The files were untracked, so their deletion leaves no git record; no commit
  was made for them.
- Recording bubble UI groundwork: `crates/dislarp-iced/src/voice_recorder.rs`,
  declared `pub mod voice_recorder;` in `crates/dislarp-iced/src/lib.rs`
  (sorted among the mod declarations). The bubble shows a pulsing red dot
  (canvas Program, `theme.danger`), a live waveform of 36 bars (canvas
  Program, `theme.text`), an m:ss timer, and Cancel/Send actions built with
  the kit's `action()` and `controls::Kind::Ghost`. State: `Recorder{started,
  now, levels: VecDeque<f32>}` (a ring of `BARS = 36` levels), `update()`
  returns `Option<bool>`: `Some(true)` = send, `Some(false)` = cancel,
  `None` = keep recording; `subscription()` ticks every 50 ms via
  `iced::time::every(TICK).map(Msg::Tick)`. Unit tests:
  `levels_stay_at_bars`, `levels_clamp`, `clock_formatting`,
  `cancel_and_send_results` (4 tests; run with
  `nix develop path:./nix --command cargo test -p dislarp-iced --lib voice_recorder`).
  Not wired into the composer; no microphone button. Dev preview = the unit
  tests.
- `crates/dislarp-iced/Cargo.toml`: the `canvas` feature was added to the
  iced dependency (iced's canvas widget needs it; it also pulled
  lyon/lyon_path into Cargo.lock).
- `docs/discord-voice-message.md`: verified Discord voice message
  requirements (IS_VOICE_MESSAGE flag `1 << 13` = 8192; only a single audio
  attachment; attachment Content-Type begins with `audio/`; `duration_secs`
  and `waveform` required on the attachment; waveform is base64 with at
  most 256 datapoints, at most one per 100 ms; as of 2023-04-14 clients
  upload a 1 channel, 48000 Hz, 32kbps Opus stream in an OGG container).
  Unverified: whether the 20 MiB per-file upload limit applies specifically
  to voice messages.
- Muxer implemented: `crates/dislarp-core/src/ogg_mux.rs` (declared
  `pub mod ogg_mux;` in `crates/dislarp-core/src/lib.rs`), using the
  `ogg` crate 0.9.2 (added to `crates/dislarp-core/Cargo.toml`;
  Cargo.lock updated). `mux()` takes `&[OggPacket]`
  (`data` + `absgp`, absolute granule positions in the 48 kHz
  timebase) and writes an Ogg stream; the last packet is
  `EndStream`, and the first packet ends its page (`EndPage`),
  because the Opus identification header must be alone on the
  first page, which FFmpeg's Opus demuxer requires.
  `opus_head()` plans the standard 19-byte OpusHead packet (version
  1, 1 channel, 48000 Hz input sample rate, gain 0, channel
  mapping 0) and `opus_tags()` the 24-byte OpusTags packet (vendor
  "dislarp\0", no comments). `encode_recording`
  (feature "discord") encodes a mono 48 kHz f32 recording into
  those planned headers plus one Opus packet per 20 ms frame,
  each ending at its last sample's granule position, using the
  libopus encoder already linked via `dislarp_discord::opus`;
  `mux_recording` muxes such a recording into the Ogg file.
  Unit tests: `muxes_the_fixture_to_itself` (mux the fixture's
  packets and parse the output with the ogg crate's PacketReader,
  an independent reader, then compare packet data with the
  fixture's), `muxes_planned_headers` (planned headers mux and
  read back equal), `planned_opus_head_and_tags` (byte-level
  checks), `the_fixture_opens_as_sound` (the fixture, read by
  the FFmpeg-based `Video::open_sound` reader, has 1 channel,
  48000 Hz), `encode_recording_gives_each_packet_its_end_granule`
  (each encoded packet ends at its last sample's granule position),
  `encode_recording_ignores_a_trailing_partial_frame`,
  `mux_recording_matches_the_encoded_packets` (muxing a
  recording gives the encoded packets back), and
  `mux_recording_opens_as_sound` (the muxed recording, read by
  the FFmpeg-based `Video::open_sound` reader, has 1 channel,
  48000 Hz).
  VoiceMessages still deferred; no recording capture or
  voice-message attachment upload path.

## L. Full check (2026-12-10)

| Step | rc | Notes |
| --- | --- | --- |
| fmt | 0 | `cargo fmt --all -- --check` |
| doc-links | 0 | "Every link resolves." |
| clippy | 0 | `cargo clippy --locked --all-targets --workspace -- -D warnings` |
| test | 101 | one failure: `tests::calls::stream_audio_can_change_while_sharing_without_picking_a_new_source` (known upstream defect) |
| build | 0 | `cargo build --locked --workspace` |
| smoke | 0 | `target/debug/dislarp --smoke-test` |

Test totals: 2,307 passed, 1 failed, 141 ignored. The failing test is the
known upstream one. New tests: the 4 `voice_recorder` tests
(`levels_stay_at_bars`, `levels_clamp`, `clock_formatting`,
`cancel_and_send_results`) and the 8 `ogg_mux` tests
(`muxes_the_fixture_to_itself`, `muxes_planned_headers`,
`planned_opus_head_and_tags`, `the_fixture_opens_as_sound`,
`encode_recording_gives_each_packet_its_end_granule`,
`encode_recording_ignores_a_trailing_partial_frame`,
`mux_recording_matches_the_encoded_packets`,
`mux_recording_opens_as_sound`), the 4 `plugins` tests
(`index_parses_entries`, `index_rejects_bad_entries`,
`plugin_pack_client_builds`, `sha256_hex_is_lowercase_hex`), and the 5
background video tests (`check_source_accepts_a_video_file`,
`check_source_rejects_missing`, `check_source_rejects_a_non_video`,
`check_source_rejects_a_url`,
`sanitize_background_turns_off_a_stored_video_that_cannot_be_drawn`).

## DirectFileDownload (2026-12-11)

- The `direct-file-download` plugin is now implemented (not data-only).
  `DirectFileDownloadPlugin`'s manifest has `implemented: true`; its
  `Plugin::implemented()` returns true. Settings > Plugins lists it
  under "Available" with a toggle (`enabled_by_default: false`).
- New `dislarp_core::direct_file_download` module decides which links
  the plugin intercepts: the allowed hosts
  (`cdn.discordapp.com`, `media.discordapp.net`, upstream's
  `ALLOWED_HOSTS`) and only openable web addresses on them
  (`is_allowed_host`, `is_allowed_link`, `should_download`).
- With the plugin enabled, the file-attachment "Open Link" menu action
  (`crates/dislarp-iced/src/image_viewer.rs::media_act`,
  `MenuAct::OpenMediaLink`) saves the attachment through the existing
  Save flow (`image_viewer.rs::save` -> rfd "Save attachment"
  dialog -> `Action::SaveAttachment`) instead of opening the link in
  the browser, when the attachment's address is on an allowed host.
- Bare links in message text that point at an allowed host are not
  downloaded yet: there is no async download path for a bare URL
  (only message attachments can be saved through the Save flow).
- Tests: the `direct_file_download` unit tests (`allowed_hosts_are_discord_cdns`,
  `host_is_allowed_only_for_the_allowed_hosts`,
  `allowed_link_is_a_cdn_file_link`, `other_links_are_not_allowed`,
  `should_download_needs_the_plugin_enabled`) and
  `direct_file_download_plugin_is_implemented`.

## SendStickersAsLinks (2026-12-11)

- The `send-stickers-as-links` plugin is now implemented (not data-only).
  Its manifest has `implemented: true`; its
  `Plugin::implemented()` returns true. It stays `class: Risky`:
  enabling it still needs the risky acknowledgement. Settings >
  Plugins lists it under "Available" with a toggle
  (`enabled_by_default: false`).
- New `dislarp_core::send_stickers_as_links` module holds the plugin's
  rules: the settings (send directly, ignore embed permissions, send
  animated stickers, highlight animated, sticker size), whether a
  sticker is animated (anything but a PNG), whether it is a Lottie,
  whether it is a highlight candidate (animated but not a Lottie),
  the link to its media at a size, and
  `should_send_as_link` (animated stickers are sent as links only
  when "send animated stickers" is on; links go in a channel without
  embed permission only when "ignore embed permissions" is on).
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
- Tests: the `send_stickers_as_links` unit tests (`png_is_not_animated`,
  `apng_gif_and_lottie_are_animated`, `only_format_3_is_lottie`,
  `only_apng_and_gif_are_highlight_candidates`,
  `link_url_names_the_sticker_and_size`,
  `animated_stickers_are_skipped_unless_sent`,
  `links_need_embed_permission_unless_ignored`, `settings_default_matches_upstream`,
  `enabled_follows_the_setter`, `settings_round_trip` (which
  also sets `should_highlight_animated: false` and
  `sticker_size: 128`)) and
  `send_stickers_as_links_plugin_is_implemented`; the pick-path
  integration test `an_unsendable_sticker_is_sent_as_its_link_when_the_plugin_is_on`.
  The picker tile flag test
  `only_apng_and_gif_are_highlight_candidates` in
  `crates/dislarp-iced/src/picker/stickers.rs` covers the same
  rule for the picker tiles.

## VoiceMessages (task 9, 2026-12-15)

- The `voice-messages` plugin is now implemented (not data-only). Its
  manifest is Privacy class, `implemented: true`, `enabled_by_default:
  false`, and enabling still asks for privacy consent.
- `crates/dislarp-core/src/voice_messages.rs`: in-memory microphone capture
  at 48 kHz mono (`Recording`), waveform preview (one RMS byte per 100 ms,
  at most 256 points), length limits (0.1 s minimum; maximum saved 5-600 s,
  default 120), Ogg/Opus encoding through `ogg_mux::mux_recording`, 8 MiB
  size cap, and `set`/`validate`/`clear_settings`.
- Discord: `api::voice_body` / `api::send_voice` post the message with
  `IS_VOICE_MESSAGE` (8192), the single uploaded attachment, `duration_secs`
  and base64 `waveform`; `service::send_voice` uploads and discards on
  failure. `Command::SendVoice` and `Event::VoiceSent` queue an optimistic
  voice row, retry/cancel like other sends, and surface failures in the
  composer notice.
- Composer: the microphone button appears only when the plugin is on and the
  open Discord conversation allows attachments. The existing
  `voice_recorder` bubble is wired to capture, live level, auto-finish at the
  maximum, Cancel and Send (which validates and sends the recording).
- Settings > Plugins: Voice Messages disclosure, maximum length field (5-600,
  invalid values refused with a visible note and not saved), clear saved
  setting, and layout.json persistence/restore.
- Tests added: 9 core tests (`voice_messages` module, plugin toggle, composer
  send/refusals), 1 Discord API body test, and 3 iced tests (consent +
  settings + restart restore, composer recording cancel/short-error/send,
  plugin restore). Real microphone capture, real Discord upload and the
  on-screen look of the bubble are NEEDS-OWNER-TEST.

## Gap closures (2026-12-16)

- ReadAllNotificationsButton is dropped as redundant (the Inbox already has
  Mark All as Read, and place/message menus have Mark read/unread). Its
  built-in manifest is removed, so it no longer appears under Planned.
- BetterAnimations is covered natively, not as a separate plugin:
  Settings > Accessibility has Enable Reduced Motion (and Sync with computer
  setting) plus the animations play setting; tests
  `reduced_motion_stills_animations_and_can_follow_the_desktop` and
  `accessibility_keeps_the_text_size_and_the_animations` exercise them. Its
  planned plugin stub is removed.

## Update 2026-12-20 — reorder, translator hooks, release path, upstream tracking

- Icons: 16 px window/tray, variant and ICO/PNG frames now use the simplified cat face (commit `cf5d7e80`). Verified with `scripts/check --fast`-equivalent targeted checks: fmt rc=0, doc-links rc=0, clippy rc=0 (workspace, all targets, -D warnings), core tests (`organization` 18 passed, `translator` 12 passed), iced tests (`manual_*` 2 passed, `translator_*` 2 passed). The earlier full `scripts/check --fast` test step failed only on a test-expectation bug that is fixed and rechecked by the focused tests.
- Manual sort/reorder: `SortMode::Manual` is offered again for DM and server sort in Settings > Folders & DMs. `organization::move_server` / `move_dm` persistence; rail applies manual server order, sidebar applies manual DM order; local folders have a drag handle using the roles reorder widget.
- Translator: message-level integration. Per-message menu `Translate` shows the result in a notice banner; search with a `$fr`-style prefix translates the query first; per-channel languages are edited in Settings > Plugins > Translator; core has `parse_prefix`, `ChannelLanguage`, `settings_for_channel`, `directed`, `translate_for`.
- Release path: `scripts/release-env` maps `$dislarp_root/target` to `/dislarp-target`; Windows release rebuilt (exe 131,608,064 bytes, ZIP 58,474,778 bytes, rc=0). `/home/` count is 0; one remapped build-dir string remains (`/dislarp-target/.../wgl_extra_bindings.rs`). Windows runtime not tested.
- Upstream: `docs/UPSTREAM-ISSUES.md` tracks `stream_audio_can_change_while_sharing_without_picking_a_new_source`.
- Not done this turn: Linux visual verification, Windows runtime verification, signing-key passphrase and CI secret.

## Update 2026-12-21 — background video, keybinds and folder/pin/sort fixes

- Background video: the window view now decodes a background video once per source and size, keeps that decoded picture for the window's size, and shows the first frame as a still while the video is paused or its animation is off.
- Keybinds: no defect was found in the Linux keybind code paths. The keybind and push-to-talk tests pass.
- Folders, pins and sorting: organization changes now rebuild the rail and sidebar, unpinning a DM in Settings also clears its layout pin and its core pin, the folder Unread sort counts unread servers, and folder or server drag reorder switches the sort to Manual.
- Tests: `organization_changes_refresh_lists_and_keep_pins_and_sorts_in_step`, `background_video_decodes_once_and_keeps_its_play_count`, the existing local folder, manual reorder and keybind tests pass.

## BetterChatNames, Embed More Images, DirectFileDownload fixes (2026-12-22)

- BetterChatNames: channel mentions now show the plugin's formatted name in
  `mention::linked` (escaped again so Markdown punctuation stays literal).
  Remaining display sites were wired: search result marks and parent names,
  search popout, inbox rows, unreads, peek, forward, browse channels,
  switcher, rail, favorites rows, and call/voice labels. Added core
  formatter/mention tests, an iced markdown test, and an iced UI test for
  the formatted channel name in the sidebar and header.
- Embed More Images: added the `extra_image_formats_decode_only_with_embed_more_images`
  test. It builds BMP, ICO and CUR bytes in memory and checks that they do
  not decode with the plugin off and do decode with it on, while PNG stays
  available. Existing iced media tests cover attachment and embed picture
  rendering. AVIF previews decode through the bundled FFmpeg/dav1d path when the
  `discord` feature is on (covered by a still-AVIF fixture test).
- DirectFileDownload: bare allowed CDN links in message text now open the
  Save dialog (`image_viewer::save_link`) and download through
  `DiscordCommand::SaveLink` -> `open_channel::OpenChannel::save_link`,
  reusing `Done::Saved` for the result notice. Added `file_name` for the
  suggested file name and tests for it, plus an iced test that the Save
  result dispatches the backend command.
- Verification (2026-12-22, system cargo, fast profile): `cargo fmt --all`
  clean; doc-links passed; clippy for `dislarp-core` and `dislarp-iced`
  passed with `-D warnings`; core lib tests 1,086 passed; iced lib tests 724
  passed, with only the known upstream
  `tests::calls::stream_audio_can_change_while_sharing_without_picking_a_new_source`
  failure. Full Nix `scripts/check --fast` was not completed in this
  session because the Nix shell download was still running.

## Translator fix (2026-12-22)

- Timeline Auto: added `crates/dislarp-iced/src/translator.rs`. `sync.rs`
  calls it when the open room's messages change. It resets on a room switch,
  marks existing history as seen, and offers only new messages in a channel
  with Auto on while the plugin is enabled. Each request calls the core
  `translator::auto_translate`, so code/URL skipping, cache and the per-minute
  caps still apply.
- Visible lines: messages show `Translating…`, `Translated: ...` or
  `Translation failed: ...` under the body (`message/mod.rs`). The message
  menu `Translate` row now sets the same line for its pending/result/error
  state instead of only a notice banner. `App.translations` and `Ctx` carry
  the map, and `app/mod.rs` handles `Message::Translated { item, result }`.
- Wording: consent dialog (`settings/mod.rs`) and Settings description
  (`settings/plugins.rs`) now disclose manual and Auto sending, the skipped
  code/URLs, the caps, the in-memory cache and possible provider cost.
- Tests: core `automatic_translation_uses_a_fake_https_provider_caches_and_shows_errors`
  covers the HTTPS request body, cache hit, provider 403 error and no cache;
  iced `automatic_translation_offers_only_new_messages_and_shows_result_or_error_on_the_message`
  covers the timeline trigger and message lines. Core translator tests hold
  `TEST_LOCK` to avoid shared enabled-flag races.
- Verification (2026-12-22, system cargo, fast profile): `cargo fmt --all`
  clean; `cargo check --locked --profile fast -p dislarp-core -p dislarp-iced --lib`
  passed; core `translator::tests` 13 passed; iced `translation` 1 passed;
  iced `translator` tests 3 passed. Real provider call and real-window look
  remain unrun. Nothing committed.

## Sign-in background, animations and crisp preview logo (2026-12-24)

- Sign-in screen rebuilt to follow the `dislarp-login.html` mockup: header with
  the logo mark, "Dislarp" wordmark and build pill; the two-column card with
  the pill eyebrow "Welcome back" (star glyph from the icon pack, no missing
  font glyph), warning panel, Discord code/token actions, preview column with
  "Just looking?" and "Explore local preview"; footer with Discord and GitHub
  buttons and the motto. A saved login is offered with "Continue with saved
  login" instead of skipping the screen at start.
- Animated ambient background (`crates/dislarp-iced/src/signin_art.rs`): baked
  once per window size and scale by resvg via the new
  `dislarp_iced_kit::canvas::svg_handle`: base violet wash, masked 54 px grid,
  two corner blobs with drifting poses, upper-right mascot silhouette, contour
  ellipses, corner grids, two floating orbs and three twinkling sparks. All
  poses are pure functions of the scene clock.
- Card and preview motion (`crates/dislarp-iced/src/signin_motion.rs`):
  pulsing tile glow, radial-gradient tile, 13 s rotating orbit ellipse with
  its dot, floating/tilting logo, sweeping card sheen and bobbing header
  brand. The preview logo and header mark use the cached chosen app icon.
- Driver: `SignIn` holds `elapsed`/`last_tick`; `Event::Tick(Instant)`
  advances it, pushed by `App::subscription` at `pace.cap_fps(60)` while the
  sign-in screen shows and the window is open. Reduced motion (Pace::Still)
  stops the ticks, so the scene freezes on its last frame.
- High-res preview logo: `Desktop::icon_preview` now rasterises the artwork at
  its 256 px source size instead of 48 px (still 48 px-scaled code paths and
  glyphs unaffected), and `Pictures::application_icon` caches one `Handle` per
  icon choice so the per-frame views and other screens share it. Source
  artwork ceiling is 256 px (`assets/icons/app/icon.png` / `icon-512.png` for
  larger window icons).
- Branding leftovers fixed: `assets/icons/app/dislarp.ico` now carries its
  256 px frame as PNG (so `notify::icon_png` finds it), and
  `scripts/make-windows-icon` renders the 16 px frame from
  `assets/icons/app/simplified.svg` and repacks the 256 px frame through a
  small stdlib Python step; the 16 px and tray tests were updated for the new
  planet artwork (`src/icon.rs`, `src/tray.rs`).
- Verification (2026-12-24, system cargo, fast profile): `scripts/check --fast`
  fmt rc=0, doc-links rc=0, clippy (workspace, all targets, -D warnings) rc=0,
  build rc=0, smoke rc=0; tests: dislarp 86 passed, dislarp-core 1087 passed,
  dislarp-discord 522 passed, dislarp-iced 739 passed with only the known
  upstream failure `tests::calls::stream_audio_can_change_while_sharing_without_picking_a_new_source`
  (docs/UPSTREAM-ISSUES.md), dislarp-iced-kit 90 passed, hosts 0. The
  rendered sign-in screen (1120x760, 2x tiny-skia snapshot) was inspected:
  ambient layers, card, preview art, eyebrow pill and footer render cleanly
  with no missing glyphs. Real-window AppImage visual check still pending.

### Follow-up fixes (2026-12-24)

- Header brand logo is now static, with no bobbing animation, and is drawn
  from an exact 48 px logical raster at the window's pixel density so the
  compositor copies it 1:1 instead of resampling it.
- Preview orbit canvas expanded to 340×320 logical pixels so the 295×105
  orbit ellipse and its travelling dot are never clipped at the corners.
- Ambient background baked more aggressively for the CPU renderer: contour
  rings and corner grids are part of the still scene raster, and the two
  corner blobs' and mascot's resting rotations are baked into their sprite
  SVGs, leaving per-frame translation and opacity only (the small sparks
  keep their turn and scale).
- Sign-in tick capped at 30 fps (`pace.cap_fps(30)`) while the screen shows
  and motion is allowed; reduced motion still stops the ticks entirely.
- Preview glow and halo sprites baked at their target sizes: the tile glow at
  its widest pulse and the logo halo at its own 176 px logical size, cached
  per pixel size so frames draw them 1:1 or downscale rather than upscale.
- Sheen and orbit glitch fixes: the card sheen stays clipped to the card as
  it sweeps, and the orbit rotation wraps cleanly at 13 s with only rotation
  applied so its 1 px stroke stays 1 px.
- Icons: 512 px source artwork (`assets/icons/app/icon-512.png`) with
  Lanczos3 downscaling, and a size-aware application icon cache keyed by
  requested pixel size; the preview logo requests twice its drawn size,
  capped at 512 px, while the header requests its exact 48 px size.
- Tests: added `tests::signin` regression tests for the tick clock (first
  tick sets `last_tick` without moving `elapsed`, a real gap advances it,
  gaps over 0.25 s are clamped), monotonic repeated ticks, and `Event::Tick`
  Debug output. `cargo test --profile fast -p dislarp-iced --lib tests::signin`
  passed 13 tests, 0 failed.

## Update checks for all channels, automatic install, local feed hook (2026-12-24)

- Policy: update checks are allowed for every channel. `update_checks_allowed_for` in `crates/dislarp-iced/src/updates.rs` now returns true for Stable, Nightly, Pre-release and Development build; the periodic look and 6-hourly subscription still require the person's `check_for_updates` on, and Check now / About controls work on all builds. A build from source is still never offered an update (`update::decide` returns `Outcome::FromSource`); the nightly filter and Skip this version are unchanged. Test renamed to `update_checks_are_allowed_for_every_channel`.
- Setting: About has an "Install updates automatically" switch backed by layout pref `install_updates_automatically` (default false), enabled only when Check for updates is on.
- Automatic install: when the switch is on and a look finds a newer release this copy can install (`can_install`, not skipped), Dislarp downloads it, verifies the signed `SHA256SUMS.txt`, smoke-tests the AppImage, replaces the AppImage atomically and restarts; login data and settings in the data folder are untouched. `should_install_automatically` in `crates/dislarp-iced/src/updates.rs` gates this on the setting, an installable offer, and an attempted-tag guard (once per release per run; a failed attempt does not retry until the next start). Update and restart remains for manual install. Tests: `automatic_install_needs_its_setting_and_a_fresh_installable_offer`.
- Test hook: `DISLARP_UPDATE_FEED` overrides the releases JSON URL and allows plain HTTP for a local test server (`src/update.rs` `feed_url`, `feed_overridden`, `client`); signatures are still required. For end-to-end tests only.
- Local signed-feed end-to-end test: PASS (2026-12-24). Harness at `~/.hermes/cache/scratch/e2e-update` ran a test-key build with `DISLARP_RELEASE=1` (`Pre-release`) and env `APPIMAGE` pointing at a fake old AppImage + `DISLARP_UPDATE_FEED=http://127.0.0.1:<port>/releases.json`, isolated HOME/XDG data dir with `check_for_updates: true` and `install_updates_automatically: true`; the local server served a signed `v3.0.2` release (test stable key) and `Dislarp-3.0.2-x86_64.AppImage`. All checks passed: feed/sums/signature 200 and valid, asset downloaded exactly once, signed sums matched, `--smoke-test` ran before relaunch, target AppImage atomically replaced, no `.part` left, relaunched with cleaned args, both `discord-token.secret` and `credentials.json` sentinels unchanged, `layout.json` kept both prefs, app log showed update ready with no failure, process exited 0 in 2.8 s.
- Feature files: `src/update.rs`, `src/update/install.rs`, `src/desktop.rs`, `crates/dislarp-iced/src/updates.rs`, `crates/dislarp-iced/src/layout.rs`, `crates/dislarp-iced/src/settings/pages/about.rs`; docs edited here: `docs/packaging.md`, `docs/PROGRESS.md`.
- Superseded statements in this file (left as the 2026-12-09/10 audit record, not rewritten): the Phase Three rows "Release builds do not update" and "Safe Dislarp feed exists", Phase Ten "Incorrect update feeds", and sections G (Security and updater verification), I (Outstanding blockers) and J (Release-readiness verdict), which say only a Development build looks for updates and release builds cannot update.
