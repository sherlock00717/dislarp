# Review: dislarp-on-0.5 against the spec

Read-only review. No code, manifest, script or workflow was changed; the only file created is this one.
Everything below is from reading the code and file contents. Where something could not be checked, it is marked UNVERIFIED.

## 1. Rebrand A to Z (Yapfast -> dislarp)

Seen in code:
- The self-update feed points at the renamed repo, not Yapfast: `src/update.rs:22` (`RELEASES` = `https://api.github.com/repos/sherlock00717/dislarp/releases?per_page=30`) and `src/update.rs:25` (`PAGES` = `https://github.com/sherlock00717/dislarp/releases/`).
- The update tests assert the feed contains no "yapfast": `src/update.rs:479-482`.
- The app id `io.github.sherlock00717.dislarp` is present in `nix/appimage.nix`, `nix/package.nix`, `src/desktop_entry.rs`, `src/main.rs`, `crates/dislarp-core/src/session/store.rs`, `crates/dislarp-discord/src/token.rs`.
- The cat artwork hash matches the required value: `assets/branding/source/cat.svg` has SHA-256 `5428a15ba72eb549decb0c2492e5629d99ca1ef0ffcc78fd7cf03763e1d62f60` (checked with sha256sum).

Leftover "yapfast" mentions (grep -ril, non-vendor, non-target):
- Attribution, which the spec allows: `NOTICE:4-5`, `README.md:502`, `crates/dislarp-core/src/themes/remote.rs:27,29` (catalog URL is the real themes repo `yapfast/themes`), `crates/dislarp-core/src/plugins.rs:847` (plugin index URL at `yapfast/plugin-packs`), `docs/themes.md:303`, vendor README references in `docs/voice.md:136,351` and `docs/windows-beta.md:254`.
- Test assertions that reject "yapfast": `src/update.rs:479-482`.
- Comments/history: `docs/PORT-TO-0.5.md:1,3`, `docs/PROGRESS.md:1,3`, `docs/HANDOFF.md:7`, `crates/dislarp-core/src/message_logger.rs:3`.
- Not clearly allowed by the spec's leftover list (LICENSE/copyright, credit lines, credit URLs, vendor/, legacy data-dir migration): `docs/PORT-TO-0.5.md`, `docs/PROGRESS.md`, `docs/HANDOFF.md`, `crates/dislarp-core/src/message_logger.rs:3`.

UNVERIFIED: data dirs, window title, tray, About, notifications, and env vars `DISLARP_*`; I did not check these in this review.

## 2. Icons

Seen in code and files:
- Source cat: `assets/branding/source/cat.svg` (hash verified above).
- Seven variant directories exist: `neon-synthwave`, `sakura-pink`, `mocha`, `aurora-green`, `ocean`, `sunset`, `monochrome` (ls of `assets/branding/variants`).
- For `aurora-green` the files present are `icon.ico`, `icon.svg`, `simplified.svg`, `render-16.png`, `render-32.png`, `render-48.png`, `render-64.png`, `render-128.png`, `render-256.png`, `simplified-16.png`, `simplified-24.png` (find output). The other six variants were listed as directories but their contents were not all enumerated in this review.
- Runtime variant selection: `crates/dislarp-iced/src/settings/desktop_icons.rs:31-39` lists the seven variant names; `src/icon.rs:98-112` include variant `icon.svg`/`simplified.svg` paths.
- UNVERIFIED: the ICO multi-size entries (16-256) were not parsed; the exe icon build-time wiring; the "simplified" 16/24 px files for the other variants.

## 3. Trendy theme presets (7)

Seen in code:
- The seven required presets exist as built-ins with the exact names: `crates/dislarp-core/src/theme.rs:1355` (Neon Synthwave), `:1361` (Sakura Pink), `:1367` (Mocha), `:1373` (Aurora Green), `:1379` (Ocean), `:1385` (Sunset), `:1391` (Monochrome).
- However `BUILT_IN` is declared as `[BuiltIn; 28]` (comment just above the list, `crates/dislarp-core/src/theme.rs:~1349`), so there are additional built-in presets beyond the seven (Yap, Bonfire, Graphite, Lavender, Sakura, Void, ...). Whether extras violate the "7" requirement is a decision for the owner.
- Contrast/readable contrast could not be checked (no run).

## 4. Background image

Seen in code:
- Settings > Background page: `crates/dislarp-iced/src/settings/mod.rs:614` routes `Section::Background` to `self.background_page()`.
- File picker: the `BackgroundImageChoose` handler in `crates/dislarp-iced/src/settings/appearance.rs:362` opens an `rfd::AsyncFileDialog` with image filters (png/jpg/jpeg/webp) (dialog code around lines 365-370).
- Chosen file is validated (`check_source`) and stored in `cx.layout.prefs.background_image` (`appearance.rs:~380-390`).
- Clear: the `BackgroundImageClear` handler sets `cx.layout.prefs.background_image = None` (`crates/dislarp-iced/src/settings/appearance.rs:398-403`).
- Opacity slider: the image opacity slider is at `crates/dislarp-iced/src/settings/appearance.rs:1895`; the video opacity slider is at `:1942`; the `BackgroundImageOpacity` event handler stores the value on the image.
- Live preview: the handlers call `cx.request(Request::Changed(Shown::Theme))`.
- UNVERIFIED: whether a visible "Remove" button exists in the Background page UI (only the code path `BackgroundImageClear` was found).

Note: video support code also exists (video choose dialog at `appearance.rs:~423`, video opacity), although the spec says background video is a later release.

## 5. Rebindable keybinds

Seen in code:
- Action registry: `Action` enum at `crates/dislarp-core/src/keybinds.rs:164`; recorder at `:281-322`.
- Key capture UI: `record_keys` subscription at `crates/dislarp-iced/src/settings/keybinds.rs:978`; keybind page at `:375`; reset button in a keybind row at `:562`.
- Conflict/overlap handling: re-recording a key unbinds the other bindings that used it and shows a warning ("That key was already used by ... and has been unbound."), e.g. `crates/dislarp-iced/src/settings/keybinds.rs:128-145` and `:163-169`.
- Saved in config: keybinds live in `cx.layout.keybinds` / `prefs.default_shortcut_overrides` with save/restore wiring.
- UNVERIFIED: "reset to defaults" for custom keybinds (only a per-row reset button was seen, not a global reset to defaults).

## 6. Server folders, pins and sorting

Seen in code:
- Local folder model: `ServerFolder` struct at `crates/dislarp-core/src/chat.rs:808`; `OrganizationState` holds `folders`, `dm_pins`, `dm_categories` (`crates/dislarp-core/src/organization.rs:47-51`).
- Folder operations: `create_folder` at `crates/dislarp-core/src/organization.rs:85`, `delete_folder` at `:99`; `sort_folders_by_name` at `:159`.
- Sort modes: `SortMode` enum at `crates/dislarp-core/src/organization.rs:39-45` (Recent default, Name, Unread, Manual).
- Pins: `Action::Pin` at `crates/dislarp-core/src/application.rs:4094`, `Action::PinChannel { room, pinned }` at `:4239`; `pin_channel` at `crates/dislarp-core/src/application/places.rs:738`; DM pinning via `pin_dm`.
- Folder reading from the account settings protobuf: `GUILD_FOLDERS` field access at `crates/dislarp-discord/src/settings.rs:53,224`.
- Concern: `crates/dislarp-discord/src/settings.rs:289-336` (`write_server_list`) and `:332` write the `GUILD_FOLDERS` message, and `crates/dislarp-discord/src/service/tracker.rs:1549-1604` read/restore the server list with folders. Whether this counts as "writing Discord's guild_folders" is not settled; the spec requires the folders feature to be LOCAL ONLY. Needs an explicit decision.
- UNVERIFIED: drag servers into folders, reorder, create/rename/color folder UI; manual sort, right-click menus, drag and drop (spec says these are known not done).

## 7. Plugin system v1 (data-only)

Seen in code (`crates/dislarp-core/src/plugins.rs`):
- 256 KiB cap: `MAX_PACK_BYTES: usize = 256 * 1024` at `plugins.rs:17`; size checks for JSON, metadata and bytes at `:383-418`.
- Unknown fields rejected: `#[serde(deny_unknown_fields)]` at `plugins.rs:41`, `:855`, `:900`, `:916`.
- Duplicate plugin ids in a pack rejected: `plugins.rs:319-323`.
- HTTPS only: `fetch_plugin_pack` checks `url.starts_with("https://")` at `plugins.rs:432`; index entries checked at `:883`.
- SHA-256 verification before use: `plugins.rs:426-444`.
- Built-ins take precedence; pack ids cannot shadow them: `plugins.rs:129-130` ("Restore imported packs... Call after register_builtins so built-ins take precedence and pack ids cannot shadow them").
- No execution path found in the plugin code (no wasm/webview/eval/include_str of plugin content; grep found none).
- Online fetch code exists in core (`fetch_plugin_pack`, index fetch at `plugins.rs:426-474`) but no non-test caller was found, so it is not wired to the UI.
- UNVERIFIED: "cannot overwrite built-ins" enforcement details beyond the precedence comment.

## 8. Built-in plugins

Seen in code:
- ClearURLs is present and is the single control for URL cleaning: manifest at `crates/dislarp-core/src/plugins.rs:741` with `enabled_by_default: true` (line 746); `clear_url` at `crates/dislarp-core/src/plugins.rs:1056-1061` uses `crate::links::untracked`, which leaves URLs inside code spans and code blocks alone (`crates/dislarp-core/src/links.rs:35-54`); mapping to the core setting at `crates/dislarp-iced/src/plugins.rs:6-13`; applied at `crates/dislarp-iced/src/app/mod.rs:420`.
- DirectFileDownload and MessageLogger were to be dropped as redundant, but they still exist in the built-in list. Their manifests are at `plugins.rs:563` and `:600`; both are marked `implemented: true` (lines 569 and 606). Read All Notifications Button is at `plugins.rs:795` and is marked `implemented: false` (line 801).
- The other built-in entries and their `implemented` flags: translator (line 750) false (756), send-stickers-as-links (line 759) true (765), voice-messages (line 768) false (774), embed-more-images (line 777) false (783), gif-provider-switcher (line 786) false (792), better-chat-names (line 804) false (810), staff-tag (line 813) false (819).
- Deferred items (Translator, VoiceMessages, Embed More Images, GifProviderSwitcher, Read All Notifications Button, BetterChatNames, StaffTag, SendStickersAsLinks) are marked `implemented: false` except SendStickersAsLinks, which is `implemented: true` (line 765) despite the spec calling it a later release.
- FakeNitro (line 1089) and FakeProfileThemes (line 1099) are marked `implemented: true` (lines 1095 and 1105).
- UNVERIFIED: whether "Not implemented" entries show the expected "Coming soon" state in the Settings > Plugins UI.

## Cross-cutting notes

- `git status` shows many modified files and several untracked source files (e.g. `crates/dislarp-core/src/send_stickers_as_links.rs`, `crates/dislarp-core/src/message_logger.rs`, `crates/dislarp-core/src/voice_recorder.rs`, `crates/dislarp-core/src/ogg_mux.rs`, `crates/dislarp-discord/src/fake_profile_themes.rs`) plus stray untracked entries (`re`, `subprocess`, `sys`). I did not review those files individually in this pass.
- I did not run builds or tests in this review (the task forbids changing files; only read-only inspection was used).
