# State report — dislarp (2026-12-23)

**Not ready to ship yet.**
Why: the Windows ZIP is stale, and the app was never run on a real Linux or Windows desktop. The full debug `scripts/check` now passes fmt, doc-links, Clippy, build and smoke; only the known upstream test fails.
Next action: rebuild the Windows ZIP from the final commit and run the owner checks in `docs/MANUAL-TEST.md`.

Read-only report for the feature work. This file is committed with the docs.

## 1. Project brief

- Dislarp is a modified fork of Yapfast on upstream v0.5.0: Rust + iced, a native Discord client. App ID `io.github.sherlock00717.dislarp`.
- Wanted: rebrand to Dislarp, cat icons (7 variants), 7 theme presets and theme packs, background image/video, keybinds, local folders/pins/sorting, plugin system v1, built-in SAFE/PRIVACY/RISKY plugins, Windows release.
- Branch `wip/all-features`; feature commits end at `5615891b` (2026-12-23, "chore: apply small Clippy and test-visibility fixes"), followed by this docs commit.
- Working tree: **clean** after the docs commit; the earlier pending fixes and feature work are committed in task-sized commits.
- Backup bundle `~/dislarp-backup.bundle`: refreshed after the commits with `git bundle create ~/dislarp-backup.bundle --all` (see Final state).
- Honest status: most features are built and covered by unit or headless UI tests. The full debug `scripts/check` passes fmt, doc-links, Clippy, build and smoke; the test step has only the known upstream failure. The Windows ZIP still does not match HEAD, and all real-desktop / real-account / real-provider / real-microphone checks are unrun. The Translator automatic path is wired in the timeline; real provider calls are still unrun.

## 2. Checks (full `scripts/check`, debug)

Command: `scripts/check` in `~/dislarp` (debug profile, committed tree). Log: `~/check-final.log` (background). Step logs in `target/check/`.

| Step | rc | Notes |
| --- | ---: | --- |
| fmt | 0 | `cargo fmt --all -- --check` |
| doc-links | 0 | "Every link resolves." |
| clippy | 0 | `cargo clippy --locked --all-targets --workspace -- -D warnings` |
| test | 101 | 1 failure only: known upstream `stream_audio_can_change_while_sharing_without_picking_a_new_source` |
| build | 0 | `cargo build --locked --workspace` |
| smoke | 0 | `target/debug/dislarp --smoke-test` |

Overall: `FAILED: test`; `FINAL_RC=1`. Clippy now passes with 0 errors in the workspace with `-D warnings` (the three earlier `dislarp-iced` errors are fixed).

Test counts (per binary, from `target/check/test.log`):

| Binary | passed | failed | ignored |
| --- | ---: | ---: | ---: |
| dislarp (src/main.rs) | 86 | 0 | 4 |
| dislarp-core | 1087 | 0 | 36 |
| dislarp-discord | 522 | 0 | 2 |
| dislarp-discord test bins (fake_commands, fake_env, fake_interactions, fake_server, server_parse) | 0 | 0 | 100 |
| dislarp-iced | 725 | 1 | 0 |
| **Total** | **2420** | **1** | **142** |

Failing test: `tests::calls::stream_audio_can_change_while_sharing_without_picking_a_new_source` (`crates/dislarp-iced/src/tests/calls.rs:1389`, assertion `left == right` failed, `left: None`). This is the known upstream failure (`docs/UPSTREAM-ISSUES.md`).

Compare with the last state report: 2411 passed, 1 failed, 142 ignored. Now: 2420 passed (+9), 1 failed (same known one), 142 ignored.

Prior check on the R1-R7 commit `6afeae9d`: `~/mission-a1-check.log` (2026-12-20 05:56) **failed**:
- clippy rc=101: `crates/dislarp-core/src/organization.rs:168` `ToOwned::to_owned()` inefficiency (fixed and committed).
- test rc=101: 2410 passed, **2 failed**, 142 ignored. Besides the known `stream_audio` failure: `tests::menus::a_servers_menu_shows_and_changes_its_notifications` (expected the new `"Create local folder"` row; fixed and committed).

`scripts/check --matrix` was not run for this report.

## 3. Feature ledger

One status per row. Evidence is a test name, commit, file:line, or command output. Nothing below is marked WORKS unless it was run in this report's check or cited from a test.

| Feature | Status | Evidence |
| --- | --- | --- |
| Rebrand to dislarp (app ID, env vars, URLs, README, NOTICE) | WORKS | App ID `io.github.sherlock00717.dislarp` (prior audit, `docs/STATE-REPORT.md` history); update feed `src/update.rs:22,25` with tests `src/update.rs:480,482` asserting no "yapfast"; theme catalog `crates/dislarp-core/src/themes/remote.rs:30` (test :546); plugin index `crates/dislarp-core/src/plugins.rs:958` (test :1624); README warning `README.md:37-40`; NOTICE credits `NOTICE:4-30`. Leftover: one code comment `crates/dislarp-core/src/message_logger.rs:3` says "what Yapfast had already seen"; other matches are credits/tests/docs. All pass in the current test run. |
| Cat icons and 7 variants (16 px, window and tray) | NEEDS MY TEST | 7 variants in `assets/branding/variants/{aurora-green,mocha,monochrome,neon-synthwave,ocean,sakura-pink,sunset}`; `assets/icons/app/{icon.svg,dislarp.ico}`; test `src/icon.rs:555` `the_16_px_icon_uses_the_simplified_cat_face` passes (window and tray 16 px use `simplified.svg`). How it looks in the real window and tray is only owner-confirmable (`docs/MANUAL-TEST.md` §7, §6-Windows). |
| 7 theme presets and custom theme packs | WORKS | Presets at `crates/dislarp-core/src/theme.rs:1350-1395` (neon-synthwave, sakura-pink, mocha, aurora-green, ocean, sunset, monochrome); custom themes/packs: headless UI tests `a_custom_theme_is_made_edited_and_deleted_in_themes`, `a_custom_theme_is_exported_from_the_editor_and_imported_by_another_install`, `an_installed_theme_applies_and_turns_off_from_themes`, `package_lifecycle_refreshes_without_losing_preferences` pass; plugin system theme pack path in `crates/dislarp-iced/src/settings/plugins.rs:647,1016`. Real look is in the visual check row. |
| Background image | WORKS | `crates/dislarp-core/src/background_image.rs:18`; tests `check_source_accepts_each_supported_image`, `check_source_refuses_what_the_window_cannot_draw`, `check_source_refuses_an_oversized_file`, `persists_and_loads` pass. |
| Background video | PARTIAL | `crates/dislarp-core/src/background_video.rs:51,89`; tests `check_source_*`, `plays`, `animation_plays_only_while_focused_and_not_minimized`, `loop_plays_follows_looping`, `background_video_decodes_once_and_keeps_its_play_count` pass. The view now keeps one decoded picture per source and size, holds the first frame while paused, and reuses the player while playing. Missing: real playback/pause-on-focus-loss/minimize/static-fallback exercised in a window and CPU measured (`docs/MANUAL-TEST.md` §1). |
| Keybinds | PARTIAL | `crates/dislarp-core/src/keybinds.rs`, `crates/dislarp-iced/src/keybinds.rs`; tests `a_combination_needs_its_keys_held_together_and_either_ctrl`, `recording_takes_the_keys_held_together_once_they_come_up`, `push_to_talk_holds_while_other_keys_go_down_too`, `a_single_key_saves_as_before_and_a_combination_as_its_last_key_with_others`, plus Linux portal/X11 tests pass. Missing: Windows-safe format and global capture confirmed on Windows (`docs/MANUAL-TEST.md` Windows). |
| Folders, pins and sorting (drag and drop, right-click menus, Manual sort, folder reorder) | PARTIAL | Core `crates/dislarp-core/src/organization.rs:100,304,406,428,474`; rail drag/drop `crates/dislarp-iced/src/rail.rs:471,528,856`; menus `crates/dislarp-iced/src/place_menus.rs:241,310,332`; settings reorder `crates/dislarp-iced/src/settings/organization.rs:244,395,409,427`; tests `local_folders_show_on_rail_follow_sort_and_menus_offer_local_actions`, `local_folder_and_pin_actions_stay_local_and_never_change_discord_folders`, `manual_sort_is_offered_with_reorder`, `manual_reorder_moves_servers_and_dms`, `a_server_inside_a_folder_takes_a_drop_above_or_below_not_a_new_member`, `organization_changes_refresh_lists_and_keep_pins_and_sorts_in_step`, 22 `organization::tests::*` pass. The view rebuilds lists on organization changes, unpinning in Settings clears the core pin too, the folder Unread sort counts unread, and folder/server drag reorder switches the sort to Manual. Missing: real-window drag/drop visual check; headless screenshots not run (`docs/MISSION.md` R1/R2: INCOMPLETE). |
| Plugin system v1 (import, preview, confirm, remove, online fetch) | WORKS | `crates/dislarp-core/src/plugins.rs:382` `import_pack_str`, `:397` `import_pack_file`, `:413` `import_pack_bytes`, `:428` `fetch_plugin_pack`, `:445` `fetch_plugin_pack_entry`, `:457` `fetch_plugin_pack_index`, `:535` `verify_pack_sha256`, `:366` `unregister_pack`; tests `import_pack_from_bare_array`, `import_pack_from_bytes`, `remove_pack_works_packs_only`, `the_repository_plugin_pack_index_is_valid`, `sha256_hex_is_lowercase_hex`, `corrupt_plugins_json_falls_back_and_renames`; headless UI test `online_pack_fetch_verifies_sha_before_preview_and_needs_confirm` and `theme_marketplace_shows_404_and_offline_notices` pass. Live network download not run by owner yet. |
| ClearURLs | WORKS | Manifest `crates/dislarp-core/src/plugins.rs:897` (enabled by default); tests `plugins::tests::clean_text_*`, `clear_url_*`, `strip_tracking_follows_plugin_state`, `application::tests::composer::strip_tracking_driven_by_clear_urls_plugin_state` pass. |
| BetterAnimations (animation speed and Reduce Motion) | WORKS | No plugin entry (removed); native Settings: `crates/dislarp-iced/src/layout.rs:480`, `settings/pages/accessibility.rs:67-161`; tests `reduced_motion_stills_animations_and_can_follow_the_desktop`, `accessibility_keeps_the_text_size_and_the_animations`, `appearance_animations_speed_and_reduce_motion_persist_and_follow_os`, `theme_effects::tests::performance_and_reduce_motion_gate_effect_animation` pass. OS "Sync with computer setting" implementation `src/motion.rs` (Linux portal, Windows setting) is not visually confirmed. |
| BetterChatNames | WORKS | Formatter `crates/dislarp-core/src/chat_names.rs:24,34`; tests `chat_names::tests::formats_dashes_underscores_and_capitals`, `disabled_keeps_the_real_name`, `mention::tests::a_channels_mention_opens_it_and_shows_its_escaped_name`, iced `markdown::tests::better_chat_names_formats_channel_mentions`, `tests::settings::better_chat_names_formats_the_open_channel_and_its_sidebar_name` pass. Wired at header, sidebar/favorites, search results/popout, timeline, composer placeholder, channel mentions, inbox, unreads, peek, forward, browse channels, switcher, rail, call/voice labels; NOTICE credit added. Missing: real-window visual check only. |
| Embed More Images | PARTIAL | Gate `crates/dislarp-core/src/extra_images.rs`; decoder gate `crates/dislarp-core/src/chat.rs:5495-5520`; fixture test `chat::tests::extra_image_formats_decode_only_with_embed_more_images` covers BMP, ICO and CUR (CUR = ICO type 2 patched to type 1) with the plugin off and on; existing iced media tests cover attachment/embed picture rendering. Always on: JPEG/JFIF, PNG, GIF, WebP, APNG. Missing: AVIF decoder (needs the native `dav1d`/`avif-native` dependency and a licence decision); real-window visual check. |
| StaffTag | BUILT BUT UNPROVEN | `crates/dislarp-core/src/staff_tag.rs` (`is_staff`), `crates/dislarp-core/src/application/members.rs:348` `author_is_staff`, chip at `crates/dislarp-iced/src/message/mod.rs:1440-1444`; unit test `staff_tag::tests::staff_bits_cover_the_four_permissions_only` passes. Missing: fake-Discord test with roles changing/cache missing, iced UI test; never seen in a timeline (`docs/MISSION.md` R6). |
| GifProviderSwitcher | NEEDS MY TEST | Core `crates/dislarp-core/src/gif_provider.rs:149,219,438`; picker calls it at `crates/dislarp-core/src/discord_text/gifs.rs:23-40`; 11 `gif_provider::tests::*` pass; headless UI test `gif_provider_switcher_consent_saved_settings_and_visible_errors` passes. Real Tenor/Giphy API call and GIF picking need owner network test (`docs/MANUAL-TEST.md` §3). |
| DirectFileDownload | WORKS | `crates/dislarp-core/src/direct_file_download.rs` with `file_name`; tests `allowed_hosts_are_discord_cdns`, `allowed_link_is_a_cdn_file_link`, `should_download_needs_the_plugin_enabled`, `names_the_file_from_the_links_path` pass. Both the attachment Open Link action (`crates/dislarp-iced/src/image_viewer.rs:635`) and bare allowed links in message text (`links.rs::follow_link`) open the Save dialog and download through `DiscordCommand::SaveLink` -> `Discord::download_now`; iced test `saving_a_web_link_asks_the_backend_to_download_it` passes. Missing: live network download in a real window only. |
| ReadAllNotificationsButton | NOT BUILT | Dropped as redundant: the Inbox already has Mark All as Read and place/message menus have Mark read/unread (`docs/PROGRESS.md` "Gap closures (2026-12-16)"). Manifest removed. |
| MessageLogger | WORKS | `crates/dislarp-core/src/message_logger.rs`; tests `message_logger::tests::*` (8: keep deletes/edits, ignore lists, cap/clear, off keeps nothing) and `privacy_plugin_enable_asks_for_consent_and_clear_empties_the_log` pass. In-memory only; real Discord delete/edit events not run by owner. |
| Translator (manual and automatic) | WORKS | Core `crates/dislarp-core/src/translator.rs` (`parse_prefix`, `settings_for_channel`, `directed`, `translate`, `translate_for`, `auto_target`, `auto_text`, `auto_translate`) with 13 tests, including `automatic_translation_uses_a_fake_https_provider_caches_and_shows_errors`. Timeline Auto is wired in `crates/dislarp-iced/src/translator.rs`, called from `sync.rs`; only new messages in the open channel with Auto on are offered, and existing history is skipped. Results and errors show under each message in `message/mod.rs`; the message menu `Translate` row sets the same pending/result/error line (`menus.rs`). Iced tests `automatic_translation_offers_only_new_messages_and_shows_result_or_error_on_the_message`, `translator_plugin_consent_saved_settings_and_visible_errors`, `translator_does_not_translate_without_consent` pass. Consent text (`settings/mod.rs`) and Settings description now describe manual and Auto sending, caps, skipped code/URLs and provider cost. Real provider call and real-window look need owner test. |
| FakeNitro | WORKS | Plugin `crates/dislarp-core/src/plugins.rs:1202-1211`; override tests `fake_nitro_plugins_toggle_override`, `risky_overrides_need_enabled_and_acknowledged`; consulted across Nitro gates (`docs/HANDOFF.md`). RISKY gate tested. Real Discord effect needs owner test; account-ban risk if enabled. |
| FakeProfileThemes | WORKS | Plugin `crates/dislarp-core/src/plugins.rs:1212-1221`; same tests as FakeNitro; bio 3y3 encode/decode `crates/dislarp-discord/src/fake_profile_themes.rs`. RISKY gate tested. Real Discord effect needs owner test. |
| SendStickersAsLinks | WORKS | Rules `crates/dislarp-core/src/send_stickers_as_links.rs` (tests: `should_send_as_link` guards, `link_url_names_the_sticker_and_size`, `settings_round_trip`); pick path `crates/dislarp-core/src/application/stickers.rs:649`; integration test `application::tests::pickers::an_unsendable_sticker_is_sent_as_its_link_when_the_plugin_is_on` passes; embed-permission test `crates/dislarp-discord/src/ready.rs:2604`; settings page toggles/slider `settings/plugins.rs:1499-1533`; headless test `send_stickers_switches_survive_a_restart`. Real Discord send needs owner test. |
| VoiceMessages (recorder, Ogg/Opus, upload) | NEEDS MY TEST | Recorder `crates/dislarp-iced/src/voice_recorder.rs`, composer `composer.rs:270-271,925`; Ogg/Opus `crates/dislarp-core/src/ogg_mux.rs`; core tests `voice_messages::tests::*` (8, incl. `prepared_ogg_is_readable_by_an_independent_reader`, `prepare_encodes_ogg_and_base64_waveform`), composer tests `voice_messages_are_encoded_sent_and_refused_clearly`, iced tests `voice_messages_consent_settings_and_visible_errors`, `voice_message_button_is_hidden_without_attach_permission`, `voice_message_button_records_cancels_and_sends_in_the_composer` pass. Real microphone capture and real Discord upload need owner test (`docs/MANUAL-TEST.md` §2). |
| RISKY plugins gate (SendStickersAsLinks, FakeNitro, FakeProfileThemes) | WORKS | All three off by default: `crates/dislarp-core/src/plugins.rs:911,1208,1218` (`enabled_by_default: false`); warning dialog `settings/mod.rs:769-788` ("This plugin is risky...", Cancel / Enable anyway); enable path checks acknowledgement `settings/plugins.rs:143-144,199`; tests `risky_plugin_enable_asks_with_a_warning_dialog`, `plugins::tests::risky_overrides_need_enabled_and_acknowledged` pass. |
| Settings > Plugins controls — any dead toggle? | WORKS | No toggle that does nothing found in code: every built-in toggle enables/disables the plugin and re-applies module flags (`settings/plugins.rs:154-170`); SendStickersAsLinks and Translator sub-controls have handlers (`plugins.rs:485-492`, `1288`); send/risky/privacy dialogs wired. `docs/PLUGINS-AUDIT.md` is updated; only Staff Tag remains Planned, and Embed More Images, Better Chat Names and Direct File Download have toggles. The Translator "Auto" toggle now drives automatic translation for new messages in that channel (see Translator row). |

### Separate (non-feature) statuses

| Item | Status | Evidence |
| --- | --- | --- |
| Linux visual verification | NEEDS MY TEST | Not run (no compositor session here). Click paths in `docs/MANUAL-TEST.md` §7. |
| Windows runtime verification | NEEDS MY TEST | Windows exe is cross-built only; no Windows machine here. `docs/MANUAL-TEST.md` Windows. |
| Windows ZIP built from final commit | PARTIAL | ZIP exists but was built from `f4751d4d`; HEAD is `c795131b` (see §6). |
| Signing-key passphrase | NEEDS MY TEST | Private keys in `~/.minisign/dislarp-*.key` have no passphrase (non-interactive). `docs/RELEASE.md` "Add a passphrase". Nightly workflow uses `minisign -S -W`, which cannot unlock a passphrase-protected key. |
| Remaining build-dir string in Windows exe | PARTIAL | `/dislarp-target/x86_64-pc-windows-msvc/release/build/glutin_wgl_sys/.../wgl_extra_bindings.rs` still present per `docs/RELEASE.md` (home path gone). |

## 4. What is left of the plan

Ordered by what should be done first. Effort: S = small, M = medium, L = large.

1. **DONE** — Clippy and pending fixes committed: `organization.rs` `clone_into` and `sidebar/mod.rs` test-only export (`5615891b`), `rail.rs` `sort_by_key` and the other folder fixes (`ccf9b7bf`), `settings/plugins.rs` redundant clone (`dfb912a0`), and `tests/menus.rs` expected row (`ccf9b7bf`).
2. **DONE** — Full debug `scripts/check` re-run on the committed tree: fmt, doc-links, Clippy, build and smoke rc=0; test rc=101 with only the known `stream_audio` failure; 2,420 passed, 1 failed, 142 ignored.
3. **DONE** — Refresh `docs/PLUGINS-AUDIT.md` (now only Staff Tag is Planned) and record the dropped-items evidence (R9) in `docs/PROGRESS.md`.
4. **M** — R1/R2 visual proof: exercise rail/folder drag-and-drop, right-click menus, Manual sort and folder reorder in a real window or run the headless screenshots; capture screenshots.
5. **DONE — R7 Translator wired.** Per-channel Auto now calls `translator::auto_translate` for new messages in the open channel (`crates/dislarp-iced/src/translator.rs`, called from `sync.rs`), results and errors show under messages, a fake HTTPS provider core test covers request/cache/error, and the consent and Settings wording now describe manual and Auto sending and provider cost.
6. **DONE** — R4 BetterChatNames: name draw sites and channel mentions audited; core, iced markdown and UI tests added.
7. **PARTIAL** — R5 Embed More Images: BMP/ICO/CUR fixture tests added and rendering covered by existing media tests; AVIF still needs the native `dav1d` dependency and a licence decision.
8. **M** — R6 StaffTag: add a fake-Discord integration test with roles changing / cache missing and an iced UI test.
9. **DONE** — DirectFileDownload: bare allowed CDN links in message text now use the Save dialog and backend download, like the attachment Open Link menu path.
10. **S** — R3 animation audit: write the list of upstream animation `file:line` gated by reduced motion; confirm animation speed and Reduce Motion visually.
11. **M (owner)** — Run `docs/MANUAL-TEST.md` on Linux: window/tray icons, theme marketplace, Settings > Plugins controls, background video, drag/drop, reduced motion.
12. **M (owner)** — Run `docs/MANUAL-TEST.md` on Windows: runtime, keybinds, icons, voice microphone, downloads, plugins page.
13. **S (owner)** — Signing keys: add passphrases with `minisign -C` for stable and stable-backup, fix the nightly workflow (`-W` cannot unlock a passphrase), set `NIGHTLY_SIGNING_KEY` repository secret, keep an offline backup of the private keys.
14. **M** — Remove the remaining build-dir string from the Windows exe (currently only home and `target` are remapped to `/dislarp-target` by `scripts/release-env`; the `glutin_wgl_sys` `out/wgl_extra_bindings.rs` path is still visible).
15. **M** — Rebuild the Windows ZIP from the final commit; re-check `strings` (no `/home/`, no build dir), SHA-256, ZIP size, and confirm runtime window/tray icon files for Windows: `assets/icons/app/dislarp.ico` is embedded in `dislarp.exe` through `packaging/windows/dislarp.rc:3`; the ZIP has no separate app icon image entries (`docs/RELEASE.md`).
16. **S** — Final docs and bundle: update `docs/PROGRESS.md`, `docs/HANDOFF.md`, `docs/MISSION.md` ledger R0-R11, this report, and recreate `~/dislarp-backup.bundle`.

## 5. Top risks (worst first)

1. **RESOLVED — Full check passes except the known upstream test.** Committed tree: fmt, doc-links, Clippy, build and smoke rc=0; test rc=101 only on known `stream_audio`, with 2,420 passed and 1 failed. User impact: the release gate is limited to the known upstream failure. Fix: keep tracking the upstream test.
2. **HIGH — Windows ZIP does not match HEAD.** ZIP built from `f4751d4d` (2026-12-20); feature commits end at `5615891b`. It misses the R1-R7 work and the 2026-12-21/22/23 fixes. User impact: shipped binary lacks the recent features and fixes. Fix: rebuild the ZIP from the final commit and update `docs/RELEASE.md`.
3. **HIGH — Never run on a real desktop.** No Linux visual run and no Windows runtime run. User impact: window/tray icons, drag/drop, tray, dialogs, background video could be broken or ugly and nobody saw it. Fix: owner runs `docs/MANUAL-TEST.md` on Linux and Windows.
4. **HIGH — Account-ban risk from RISKY plugins.** `SendStickersAsLinks`, `FakeNitro`, `FakeProfileThemes` can break Discord's Terms of Service; enabling can lead to suspension or ban. Mitigation that exists: all three off by default (`plugins.rs:911,1208,1218`), warning dialog `settings/mod.rs:769-788`, test `risky_plugin_enable_asks_with_a_warning_dialog`. User impact: account loss if enabled. Fix: keep off by default; never enable on a real account without accepting the risk.
5. **MEDIUM — Provider API keys stored in plain text in `layout.json`.** Translator endpoint/key and GIF provider key are saved "on this device" in `layout.json` (`settings/plugins.rs:1184` text; `crates/dislarp-iced/src/layout.rs:182,184` fields). User impact: a copied/shared `layout.json` or a local reader leaks the keys. Fix: store keys in the OS keyring or state clearly that `layout.json` is secret, and restrict file permissions.
6. **DONE — Translator Auto disclosure fixed.** The timeline trigger is wired and the consent dialog and Settings description now say that Auto is off by default, sends only new messages in a channel with Auto on, skips code blocks and URLs, enforces the per-minute caps, and that the provider may charge.
7. **MEDIUM — Signing keys have no passphrase; nightly signing would break with one.** Private keys in `~/.minisign/dislarp-*.key` generated without a passphrase; `.github/workflows/nightly.yml` signs with `minisign -S -W` ("no password prompt"). User impact: key theft gives an attacker the power to sign malicious updates; adding a passphrase naively breaks nightly releases. Fix: owner sets passphrases, adapts the workflow, adds the `NIGHTLY_SIGNING_KEY` secret, keeps an offline backup.
8. **MEDIUM — Build-dir path string in Windows exe.** `/dislarp-target/x86_64-pc-windows-msvc/release/build/glutin_wgl_sys/.../wgl_extra_bindings.rs` appears in `strings` (`docs/RELEASE.md`). User impact: leaks build-machine layout details; no `/home/` path remains. Fix: remap/strip the build dir at link time and re-check.
9. **DONE — Plugin audit doc refreshed.** `docs/PLUGINS-AUDIT.md` now lists Embed More Images, Better Chat Names and Direct File Download controls, and only Staff Tag under Planned.
10. **LOW — Known upstream test failure stays red.** `tests::calls::stream_audio_can_change_while_sharing_without_picking_a_new_source` fails on unmodified upstream too (`crates/dislarp-iced/src/tests/calls.rs:1389`; tracked in `docs/UPSTREAM-ISSUES.md`). User impact: `scripts/check` can never be fully green until upstream fixes it or the test is fixed locally. Fix: keep tracking; optionally fix the test/app behaviour in a separate commit.

Also noted, below top 10: one leftover upstream name comment (`crates/dislarp-core/src/message_logger.rs:3`); `files` missing for `dislarp-core` binary test? No. Data loss: legacy data-dir migration is best-effort (`docs/STATE-REPORT.md` prior), not re-checked this turn. No crash found in changed code; build and smoke pass.

Commit note: `6afeae9d` bundles several tasks (local rail folders, pins, animations, display plugins, auto-translate core; 27 files, +1872/-59). The full check does **not** pass on it (`~/mission-a1-check.log`: clippy rc=101, test rc=101 with `stream_audio` plus `tests::menus::a_servers_menu_shows_and_changes_its_notifications`, 2410 passed / 2 failed / 142 ignored).

## 6. Windows ZIP

- Path: `~/dislarp/target/dist/discord/Dislarp-0.5.0-windows-x64.zip` (also `~/dislarp/target/dist/discord/Dislarp-0.5.0-source.zip`).
- Size: 58,474,602 bytes (55.8 MiB).
- SHA-256: `ffe2a238a1e637af80c021c9da7a44a1b264bae2c7da12b7329416a56da9bcb9` (checked with `sha256sum`; matches `target/dist/discord/SHA256SUMS.txt`).
- Commit it was built from: `f4751d4d8bc1e844cf8e5e66cfcb94bd1a624352` (`docs/RELEASE.md`; `BUILD.json` in the ZIP has no commit field). Exe: `target/x86_64-pc-windows-msvc/release/dislarp.exe`, 131,608,576 bytes, SHA-256 `1541bcdefce9cac8eb2d9e882d13119a21427c4e67e6561e6bf97cd0388d37a0`.
- Matches HEAD? **No.** Feature commits end at `5615891b`; the ZIP is older than the R1-R7 work and the 2026-12-21/22/23 fixes. Source ZIP SHA-256 `29f2cda8d92f461c86851749ed1360844c7d01b481399968f80e6ceafcb96079`.
- Contents: `dislarp.exe`, `BUILD.json`, `README.txt`, `LICENSE.txt`, `SOURCE.txt`, `THIRD-PARTY.json`, `run-dislarp.cmd`, `licenses/` (1,047 entries). No separate app icon image entries; the icon is embedded in `dislarp.exe`. No `docs/` entries.

## 7. Counts and honest percentage

Features (24 rows in the ledger):
- WORKS: 15
- NEEDS MY TEST: 3 (icons, GifProviderSwitcher, VoiceMessages)
- BUILT BUT UNPROVEN: 1 (StaffTag)
- PARTIAL: 4 (background video, keybinds, folders/pins/sorting, Embed More Images)
- NOT BUILT: 1 (ReadAllNotificationsButton — dropped on purpose)
- BROKEN: 0

Separate release/verification items (5): NEEDS MY TEST 3 (Linux visual, Windows runtime, signing passphrase), PARTIAL 2 (Windows ZIP from final commit, build-dir string).

- **Built: about 89%.** All 24 features are specified; code exists for 23 of 24. 19 features are complete by their definition; 4 have code but named gaps (Embed More Images AVIF, background video/real-window checks, keybinds Windows, folders/pins visual): (19 + 4×0.6) / 24 = 89.2% ≈ 89%.
- **Ready to ship: about 20%.** Why: the Windows ZIP is stale and never run on Windows; Linux visual checks and all real-account/provider/microphone checks are unrun; signing keys have no passphrase. What is ready: the working tree is committed and clean, the full check passes fmt/doc-links/Clippy/build/smoke and tests, and the only test failure is the known upstream one.

## Final state

- `git status --short` after the final docs commit: empty. `git log --oneline -10` shows the task commits listed in the session report.
- Backup: `~/dislarp-backup.bundle` recreated with `git bundle create ~/dislarp-backup.bundle --all`.
