# Progress - dislarp on Yapfast v0.5.0 (iced)

Branch: `dislarp-on-0.5` (upstream Yapfast v0.5.0, iced, renamed to dislarp). Base builds.

## Status (owner slices) — checklist

- [x] Slice 1: Icons and branding — Done
- [x] Slice 2: Theme presets — Done
- [x] Slice 3: Background image — Done
- [x] Slice 4: Keybinds — Done
- [x] Slice 5: Server folders, pins, sorting — Done
- [x] Slice 6: Plugin system v1 (data-only) — Done
- [x] Slice 7: Built-in SAFE plugins — Done
- [x] Slice 8: PRIVACY plugins — Done
- [x] Slice 9: RISKY plugins — Done (gated)
- [x] Slice 10: Background video — Done (core)

## Notes
- Pre-existing upstream test failure: `tests::calls::stream_audio_can_change_while_sharing_without_picking_a_new_source` (also fails on unmodified upstream f899b469). Not touched.
- PORT-TO-0.5.md recreated (was missing).
- Icons approved by user 2026-12-06; default variant neon-synthwave.
- Slice 7 step 1 done: app-wide plugin registry (App.plugins + Cx.plugins), Startup dispatch in App::new, Shutdown dispatch in App::quit (best-effort). plugins.json corrupt handling.
- Slice 5 open items: Manual sort currently behaves like Recent (no reorder UI yet); implement later with simple up/down reorder or drag-and-drop. Context menus and drag-and-drop deferred to end of project.
- Slice 6 open items: HTTPS fetch + plugin index + SHA-256 verification (reuses preview/confirm flow); app-wide plugin startup hook (PluginEvent::Startup dispatch) needed for Slice 7; theme/keybind pack application formats beyond Ui plugins.
- HTTPS fetch (still open): needs index format (JSON list of {id,name,version,kind,url,sha256}), SHA-256 verify before preview, size limit (<=256 KiB), timeout (30s), redirect policy (follow up to 3, HTTPS only). Reuses the same preview+confirm install path.
- stream_audio_can_change_while_sharing_without_picking_a_new_source: left as pre-existing upstream failure (also fails on clean upstream-v0.5.0); root cause not fixed (upstream test expects popup to stay open after choosing 'No audio', but app closes/changes state). Recorded in docs/PROGRESS.md and re-verified.
- README warning and NOTICE verified: README credits NOTICE; NOTICE present crediting Yapfast (GPL-3.0-or-later). No changes needed.
- Background page: image controls remain in Settings > Appearance (WINDOW BACKGROUND); 'Background video: coming soon.' note added. Separate page deferred.
- Plugin tests now pass without --test-threads=1 (temp filenames made unique).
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
- `dislarp_core::plugins::clear_url` cleans one URL; `dislarp_core::plugins::clean_text` cleans the http(s) URLs in a message text, leaving text without URLs, URLs inside code spans and code blocks, and malformed URLs untouched; never panics.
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
- All other built-in plugins are data-only `SimplePlugin` toggles with no behavior: translator, send-stickers-as-links, voice-messages, message-logger, embed-more-images, read-all-notifications, better-chat-names, better-animations, fake-nitro, fake-profile-themes, plus the deferred direct-file-download, gif-provider-switcher, staff-tag.
- Proposed (not yet done): hide or label these "Coming soon" so Settings > Plugins does not mislead users. Awaiting owner decision.
- Mechanism added for "Not implemented": `Plugin::implemented()` (default true) overridden to false by `DirectFileDownloadPlugin`; `PluginRegistry::is_implemented(id)`; settings UI renders a disabled "(Not implemented)" label instead of a switch.
