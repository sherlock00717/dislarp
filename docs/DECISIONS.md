# Decisions

Decisions already made for completing dislarp. When a task is ambiguous, the
smallest change that fits these decisions is taken and logged in the task
log below.

## Fixed decisions

- Folders, pins and sorting are LOCAL ONLY: never write Discord's
  `guild_folders` or any Discord setting from dislarp's folder code.
  Upstream's own "file server into a Discord folder" action stays as is; make
  sure the two cannot be confused.
- ClearURLs is the single control for URL cleaning (opt-in, off by default;
  the bundled rules engine cleans code spans too, like upstream's non-Markdown-aware
  `cleanMessage`).
- RISKY plugins (FakeNitro, FakeProfileThemes, SendStickersAsLinks): off by
  default, explicit opt-in, a warning dialog before enabling that states the
  Discord policy risk and possible account consequences, never activated
  silently.
- PRIVACY plugins (MessageLogger, Translator, GifProviderSwitcher, VoiceMessages): opt-in,
  local-only where possible, consent dialog before any content leaves the
  machine, retention and size limits, a clear-all button, a disclosure of what
  is stored or sent. No user API key is required: built-in public client keys
  (Tenor/Giphy) and keyless Google are compiled in, and a user-supplied key or
  endpoint is optional/advanced-only.
- Plugins never execute downloaded code. Online pack fetch: HTTPS only, plugin
  index, SHA-256 verified BEFORE parsing, size and timeout limits, preview with
  permissions, explicit confirm, no auto-update.
- The app must never update itself from Yapfast. Credit links to Yapfast stay;
  ACTIVE ones (fetching code, themes, releases, bug reports) must point at
  sherlock00717/dislarp or be disabled. If dislarp has no releases yet, disable
  update checks in release builds.
- README warns that third-party Discord clients may violate Discord's terms.
  NOTICE credits Yapfast, adryd, thororen and other plugin authors.
- Settings > Plugins must never show a toggle that does nothing.

## Status words

- DONE-VERIFIED: automated checks plus the app started and the feature
  exercised headless or via the fake-Discord harness.
- NEEDS-OWNER-TEST: cannot be proven here (real Windows, real Discord login,
  how it looks).
- BLOCKED: with evidence.

## Known upstream test

`tests::calls::stream_audio_can_change_while_sharing_without_picking_a_new_source`
fails on upstream v0.5.0 too. It is not a regression and does not block a task.

## Task log

### Task 1 — Folders, pins and sorting are local only

Status: DONE-VERIFIED

What was found:
- Local organization state lives in `crates/dislarp-core/src/organization.rs`
  (`OrganizationState`) and is saved in the local `layout.json`
  (`crates/dislarp-iced/src/layout.rs:168`).
- `crates/dislarp-iced/src/settings/organization.rs` changes only that local
  state and dispatches `Action::SetPinned` (local pinned DMs). It never calls
  `Action::FileServer` or any Discord settings command.
- Discord's own server folder drag on the rail (`crates/dislarp-iced/src/rail.rs:877`)
  calls `Action::FileServer` and writes `guild_folders` through
  `crates/dislarp-discord/src/settings.rs`. This is upstream's action, kept as
  decided.

What was changed:
- `crates/dislarp-iced/src/settings/organization.rs`: the Folders & DMs page
  now states that its folders and pins are local only and never sent to
  Discord, and that folders in the server rail are Discord's own and are
  changed by dragging servers there.
- Test added in `crates/dislarp-iced/src/tests/settings.rs`:
  `local_folder_and_pin_actions_stay_local_and_never_change_discord_folders`.
  It creates a local folder, adds a preview server to it, pins a DM, checks
  that Discord's server folders and order are unchanged, that the local state
  is saved in `layout.json`, that it comes back after a restart, and that the
  page shows the separation text.

Verification: see the command output in the task report.

### Task 2 — ClearURLs is the single URL-cleaning control

Status: DONE-VERIFIED (already implemented; checked, no code change needed)

Checked:
- `clear-urls` was `enabled_by_default: true` at the time of this check
  (`plugins.rs`); it is now opt-in (`enabled_by_default: false`, recorded by
  `clear_urls_default_is_opt_in` and `manifests_match_upstream_metadata`).
- The only cleaning path is `application::compose::outgoing_body`
  (`crates/dislarp-core/src/application/compose.rs:216`) calling
  `links::without_tracking`, which is `clear_urls().clean_message` — the
  non-Markdown-aware path, so URLs inside code spans and blocks are cleaned too
  (a trailing backtick is percent-encoded, an upstream quirk).
- Settings > Messages shows only a pointer to Settings > Plugins
  (`crates/dislarp-iced/src/settings/pages/messages.rs:91`); the old switch is
  gone.
- The Plugins toggle dispatches `Action::StripTracking` and startup maps the
  saved plugin state to the core setting (`crates/dislarp-iced/src/app/mod.rs:423`).
- Tests pass: `strip_tracking_driven_by_clear_urls_plugin_state` (core) and the
  six plugin mapping/persistence tests (iced).

### Task 3 — RISKY plugins: off by default, warning dialog before enabling

Status: DONE-VERIFIED

What was wrong:
- FakeNitro and FakeProfileThemes were `class: Safe`, so no acknowledgement was
  needed to enable them. Only SendStickersAsLinks was `Risky`.
- The Plugins page turned a plugin on at once; the only "dialog" was a text
  line and a failed enable.
- After a restart the fake-Nitro overrides were not rebuilt from the saved
  plugin state (only ClearURLs and SendStickersAsLinks were mapped at startup).

What was changed:
- `crates/dislarp-core/src/plugins.rs`: FakeNitro and FakeProfileThemes
  manifests are `PluginClass::Risky`; all three risky plugins are off by
  default and `PluginRegistry::enable` refuses them without acknowledgement.
- `crates/dislarp-iced/src/settings/plugins.rs` and `settings/mod.rs`: the
  Plugins toggle for an unacknowledged risky plugin opens a modal warning
  dialog: "This plugin is risky. It may break Discord's Terms of Service.
  Discord can suspend, disable or ban your account. Use it only if you accept
  that risk." Cancel leaves the plugin off; Enable anyway acknowledges, saves,
  and enables it.
- `crates/dislarp-iced/src/plugins.rs` and `app/mod.rs`: startup applies the
  fake-Nitro and FakeProfileThemes overrides only when their plugin is saved
  as on AND acknowledged; SendStickersAsLinks uses the same rule.
- Tests: core `risky_plugins_listed`, `fake_nitro_plugins_toggle_override`;
  iced `risky_overrides_need_enabled_and_acknowledged` and
  `risky_plugin_enable_asks_with_a_warning_dialog` (dialog text, Cancel,
  Enable anyway, save, restart). All pass.

### Task 4 — PRIVACY plugins: consent, disclosure, limits, clear-all, saved switches

Status: DONE-VERIFIED

What was wrong:
- Message Logger could be turned on with no consent dialog and no disclosed
  limits; its ignore-bots/ignore-own switches and ignore lists could not be set.
- Message Logger's switches and Send Stickers As Links' switches were only in
  memory, so a restart lost them while the plugin toggle stayed on.
- Turning Send Stickers As Links on in the UI did not set its runtime flag
  until the next restart.

What was changed:
- `crates/dislarp-iced/src/settings/plugins.rs` and `settings/mod.rs`: enabling
  a Privacy-class plugin opens a consent dialog. For Message Logger it states
  that deleted messages and earlier edits stay in memory on this device only,
  nothing is sent to Discord, and the limits are 2000 messages with 20 earlier
  wordings each, until Dislarp closes or the log is cleared. Cancel leaves it
  off; Enable turns it on.
- The Message Logger section of the Plugins page now shows the disclosure and
  current kept count, switches for Ignore bots and Ignore your own messages,
  ID fields for ignored people, channels and servers, and a Clear kept
  messages button with a visible result note.
- `crates/dislarp-core/src/message_logger.rs`: `Settings` is Serialize and
  Deserialize. `crates/dislarp-iced/src/layout.rs` keeps `message_logger` and
  `send_stickers_as_links` settings in `layout.json`.
- `crates/dislarp-iced/src/plugins.rs` (`apply_saved_plugin_settings`), called
  from `app/mod.rs` at startup, restores both; the logger's `on` follows the
  saved plugin state. Message Logger and Send Stickers As Links switches save
  on every change. Enabling or disabling Send Stickers As Links syncs its
  runtime flag at once.
- Tests: `privacy_plugin_enable_asks_for_consent_and_clear_empties_the_log`,
  `send_stickers_switches_survive_a_restart`,
  `saved_plugin_settings_restore_with_plugin_state`. All pass.

Remaining in the PRIVACY decision: Translator and Gif Provider Switcher are
still unimplemented and shown under Planned with no toggle (no dead control).
They need a provider/key design and consent-before-send flow; see next tasks.

### Task 5 — active upstream URLs point at dislarp (or are disabled)

Status: DONE-VERIFIED (code and tests; publishing the files is an owner action)

Checked:
- Self-update feed and pages already point at `sherlock00717/dislarp`
  (`src/update.rs:22,25`), and only a Development build looks for updates
  (`crates/dislarp-iced/src/updates.rs:40-46`). Release builds do not.
- Bug tracker, issue template, packaging URLs, About GitHub/website and README
  links already point at `sherlock00717/dislarp`. Yapfast links left are
  credits (NOTICE, About credit, opening note) and vendor README references.
- Two active fetches still pointed at Yapfast: the theme catalog
  (`crates/dislarp-core/src/themes/remote.rs:29`) and the plugin-pack index
  (`crates/dislarp-core/src/plugins.rs:846`).

What was changed:
- `CATALOG_URL` is now
  `https://raw.githubusercontent.com/sherlock00717/dislarp/main/themes/catalog.json`.
- `PLUGIN_PACK_INDEX_URL` is now
  `https://raw.githubusercontent.com/sherlock00717/dislarp/main/plugin-packs/index.json`.
- `docs/themes.md` points theme submissions at `themes/catalog.json` in
  `sherlock00717/dislarp`.
- Tests added: `the_catalog_comes_from_the_dislarp_repository` and
  `plugin_index_comes_from_the_dislarp_repository` (both check the Dislarp
  prefix and that `yapfast` is absent). They pass.

Owner action (NEEDS-OWNER-TEST): the two JSON files do not exist in the
Dislarp repository yet. Until they are published, the marketplace and online
plugin-pack fetch show their existing fetch error, never fetch from Yapfast.

## Full gate after tasks 1-5 (debug `scripts/check`)

- fmt: rc=0
- doc-links: rc=0
- clippy: rc=0
- test: rc=101, only the known upstream test
  `tests::calls::stream_audio_can_change_while_sharing_without_picking_a_new_source`
  fails. Totals: 2342 passed, 1 failed, 141 ignored (was 2334 passed before
  these tasks: +8 tests).
- build: rc=0
- smoke: rc=0

Still open (next tasks):
- Gif Provider Switcher is still unimplemented (Planned list, no toggle). It
  needs its provider/key design and the consent-before-send flow.
- Online plugin-pack fetch is implemented in core but not wired to the New
  Plugins page; install still goes through file/paste preview and confirm.
- Visual appearance of the new dialogs and Messages page was exercised through
  the headless simulator only; how it looks on screen is NEEDS-OWNER-TEST.

### Task 6 — Translator PRIVACY plugin

Status: DONE-VERIFIED (code and tests; real provider call is
NEEDS-OWNER-TEST because no network service or key is used here)

Checked upstream first: no translation feature exists in the tree (only
unrelated geometry `translation` terms and the unimplemented `translator`
manifest in `crates/dislarp-core/src/plugins.rs`). A small core module was
added following the Message Logger / Send Stickers patterns.

What was changed:
- `crates/dislarp-core/src/translator.rs`: user-supplied `Settings` (endpoint,
  API key, source/target language, timeout 1-60 s default 15, max text length
  1-5000 chars default 2000), enabled flag off by default, validation,
  length check, LibreTranslate-style JSON body, response parsing with service
  errors, one HTTPS-only client (at most 3 redirects, configured timeout,
  response capped at 64 KiB), bounded in-memory cache (50 entries) with
  `clear_cache`, and `translate` which only runs on explicit call. No key or
  endpoint is built in. `validate`/`check_length` run before any request.
- Core plugin: new `TranslatorPlugin` (Privacy class, Network + Storage
  permissions, off by default, implemented), registered in
  `register_builtins`; removed the old unimplemented manifest so the plugin
  total stays 14 and no dead toggle exists.
- `crates/dislarp-iced/src/layout.rs`: `translator` settings saved in
  `layout.json` and restored at startup by `apply_saved_plugin_settings`.
- `crates/dislarp-iced/src/plugins.rs`: `translator_from_plugins` syncs the
  runtime flag when the plugin is toggled or consent accepted.
- `settings/mod.rs`: the existing privacy consent dialog now has Translator
  disclosure: only text the person explicitly translates, source/target
  language and API key go to the HTTPS endpoint they set; nothing is
  automatic; cache is in memory at most 50 entries; no built-in key/endpoint.
- `settings/plugins.rs`: Translator area with endpoint, API key, languages,
  timeout and max length fields, cache count and Clear translation cache,
  an explicit text box and Translate button, visible error and result lines.
  Invalid numeric input shows a visible note and is not saved.
- Tests added: 9 core `translator::tests` (defaults off, missing endpoint/key,
  missing languages, timeout/length limits, empty text, request body, response
  and HTTP error parsing, cache cap + clear, translate fails before any
  request) plus `translator_plugin_is_implemented_and_off_by_default`,
  `translator_settings_and_enabled_state_restore`, and
  `translator_plugin_consent_saved_settings_and_visible_errors` (cancel leaves
  off, consent text, enable, missing endpoint/key errors, fields saved to
  layout.json with the user's key, invalid timeout note, clear cache, restart
  restore). All pass.

Judgement calls:
- Provider protocol is LibreTranslate-compatible JSON POST (`q`, `source`,
  `target`, `format`, `api_key`) since the repo has no translation provider
  convention; endpoint must start with `https://`.
- The API key is shown as a plain field because iced's text input has no
  password mode; the label says it is saved on this device.
- Enabling the plugin is consent-gated but does not itself send anything.
  While the plugin is off, the translate box and button are not shown; the
  page says "Enable the Translator plugin to translate messages." instead, so
  a disabled plugin has no action that can send text.
- The cache lives only in memory and is cleared on restart; the disclosure
  and cache count state this.
- Real translation through a live provider endpoint and how the section looks
  on screen are NEEDS-OWNER-TEST.

## Full gate after task 6 (debug `scripts/check`)

- fmt: rc=0
- doc-links: rc=0
- clippy: rc=0
- test: rc=101, only the known upstream test
  `tests::calls::stream_audio_can_change_while_sharing_without_picking_a_new_source`
  fails. Totals: 2354 passed, 1 failed, 141 ignored (was 2342 passed before
  task 6: +12 tests).
- build: rc=0
- smoke: rc=0

The first full run also hit a race in `organization::tests::pin_order_persists`:
three persistence tests shared one temp file name. They now use separate
names per test (`61dceee9`), and the re-run passed.

### Task 7 — GIF Provider Switcher PRIVACY plugin

Status: DONE-VERIFIED (code and tests; real Tenor/Giphy calls are
NEEDS-OWNER-TEST because no provider key or service is used here)

What was found:
- The manifest `gif-provider-switcher` existed as an unimplemented Planned
  entry (class Safe, Network, no toggle). The GIF picker always asked
  Discord's `/gifs/*` proxy (`crates/dislarp-discord/src/api.rs`).
- Upstream had no provider-choice code; media hosts for Tenor and Giphy were
  already allowed for picture downloads (`provider_media`).

What was changed:
- `crates/dislarp-core/src/gif_provider.rs` (new): provider choice
  (Discord default, Tenor, Giphy), the person's own API key, timeout 1-60 s
  (default 15), query length limit 100 characters, result limit 20, response
  cap 256 KiB. Builds HTTPS request URLs for Tenor v1 and Giphy v1
  search/trending (key and query percent-encoded), parses their answers into
  the picker's GIFs (non-HTTPS and incomplete entries skipped), reports
  provider error messages, refuses before any request when the plugin is off
  or settings/query are invalid, and never includes the API key in an error.
  No keys or endpoints with keys are built in.
- Core plugin: new `GifProviderSwitcherPlugin` (Privacy class, Network +
  Storage permissions, off by default, implemented), registered in
  `register_builtins`; removed the old unimplemented manifest so the plugin
  total stays 14 and no dead toggle exists.
- `crates/dislarp-core/src/discord_text/gifs.rs`: when the plugin is on and a
  provider other than Discord is chosen, `GifCategories`, `Gifs` (search and
  trending) and suggestions are answered by the chosen provider without
  asking Discord; suggestions come back empty and `GifPicked` is not sent to
  Discord. With the plugin off or set to Discord, the path is unchanged.
- `crates/dislarp-iced/src/layout.rs`: `gif_provider` settings saved in
  `layout.json` and restored at startup by `apply_saved_plugin_settings`.
- `crates/dislarp-iced/src/plugins.rs`: `gif_provider_from_plugins` syncs the
  runtime flag when the plugin is toggled or consent accepted.
- `settings/mod.rs`: privacy consent dialog now has GIF Provider Switcher
  disclosure: search words and the person's API key go to the chosen provider
  over HTTPS; Discord does not get those searches; choice and key are saved
  in layout.json; results stay in memory until the picker closes; no key is
  built in.
- `settings/plugins.rs`: GIF Provider Switcher area with Use Discord / Use
  Tenor / Use Giphy buttons, current provider line, API key field (saved on
  this device), timeout field, and Clear saved GIF provider (resets choice,
  key and timeout to defaults). Missing key gives a visible note when a
  provider is chosen; an invalid timeout shows a visible note and is not
  saved.
- Tests added: 8 core `gif_provider::tests` (defaults and off, provider ids,
  missing key/timeout errors, query length, request URLs with encoded key and
  query for both providers, refused Discord/query/long inputs, Tenor parsing,
  Giphy parsing, response and provider error parsing, search refused before
  network when off/unconfigured, active only when on and not Discord) plus
  `gif_provider_switcher_plugin_is_implemented_and_off_by_default`,
  `gif_provider_settings_and_enabled_state_restore`, and
  `gif_provider_switcher_consent_saved_settings_and_visible_errors` (cancel
  leaves off, consent text, enable, missing Tenor key note, key saved to
  layout.json, Giphy and Discord choices, invalid timeout note, clear resets
  saved settings, restart restore). All pass.

Judgement calls:
- Provider protocol: Tenor v1 (`api.tenor.com/v1/search` and `/trending`) and
  Giphy v1 (`api.giphy.com/v1/gifs/search` and `/trending`), as the deferred
  notes named those services. Both need the person's own key.
- The plugin is class Privacy now because it can send search words and a key
  to a third-party service; enabling is consent-gated and still off by
  default. Choosing Discord needs no key and makes no provider request.
- Suggestions and pick reporting are not sent to Discord while a third-party
  provider is active. Discord account favourites stay Discord's own feature.
- Provider choice/key/timeout are saved in layout.json like the Translator's.
  "Clear saved GIF provider" is the clear-all control; GIF results are held
  only by the picker in memory until it closes.
- Real searches through Tenor and Giphy with an owner key and how the section
  looks on screen are NEEDS-OWNER-TEST.

## Full gate after task 7 (debug `scripts/check`)

- fmt: rc=0
- doc-links: rc=0
- clippy: rc=0
- test: rc=101, only the known upstream test
  `tests::calls::stream_audio_can_change_while_sharing_without_picking_a_new_source`
  fails. Totals: 2368 passed, 1 failed, 141 ignored (was 2354 passed before
  task 7: +14 tests).
- build: rc=0
- smoke: rc=0

The first full run failed clippy on a redundant clone in a test
(`gif_provider.rs:760`). It was removed and the gate re-run passed clippy.

### Task 8 — Online plugin-pack fetch on the Plugins page

Status: DONE-VERIFIED (code and tests; a real download from the published
index is NEEDS-OWNER-TEST because the index files are not published yet)

What was found:
- Core already had HTTPS-only index fetch, pack fetch with optional SHA-256
  check, timeout and size limits, and an index parser. None of it was wired
  to the Plugins page, so online packs could only be installed by file or
  pasted JSON.
- `fetch_plugin_pack_entry` accepted an index entry without a SHA-256, which
  did not meet the decision that the hash is verified before parsing.

What was changed:
- `crates/dislarp-core/src/plugins.rs`: new pure `verify_pack_sha256(url,
  bytes, expected)` used by `fetch_plugin_pack`; `fetch_plugin_pack_entry`
  now refuses an entry with no SHA-256 before any request, and still checks
  the hash before returning bytes. Tests added:
  `pack_sha256_is_checked_without_parsing` (match, mismatch, no expected) and
  `online_pack_fetch_requires_sha256_and_https_before_network` (no hash and
  non-HTTPS URL fail before network).
- `crates/dislarp-iced/src/settings/mod.rs`: `plugins` module is
  `pub(crate)` for the settings test; new state `plugin_index_entries`,
  `plugin_index_loading`, `plugin_index_error`.
- `crates/dislarp-iced/src/settings/plugins.rs`: Online packs section on the
  Plugins page: "Load online packs" fetches the index over HTTPS; each entry
  shows name/version/kind/id, its SHA-256 (or "none (fetch refused)") and a
  Fetch button; a failed index fetch or pack fetch shows its error; Fetch
  refuses an entry without a hash before any request; a fetched pack's bytes
  are size-capped, hash-checked again before parsing, parsed, and shown in
  the existing Preview card (with permissions and hash) for explicit
  Install; nothing installs or updates automatically.
- Test added in `crates/dislarp-iced/src/tests/settings.rs`:
  `online_pack_fetch_verifies_sha_before_preview_and_needs_confirm`. It
  checks the section and disclosure text, a visible index error, index
  entries and hashes, refusal of a hash-less entry before any request, a
  verified pack shown in Preview with its permissions and no install before
  Install, a mismatched download refused before parsing with no preview, and
  Install registering the pack and its manifest. Passes.

Judgement calls:
- Only the index path requires a SHA-256; the generic core helpers keep an
  optional hash for other callers, but the UI refuses hash-less index entries.
- A verified online pack is held only in the existing preview state until
  Install; its verified hash is copied into the pack's preview hash so the
  card shows what was checked.
- Real index and pack downloads from `sherlock00717/dislarp` remain
  NEEDS-OWNER-TEST until the owner publishes `plugin-packs/index.json` and the
  packs it names. Online pack installs still never execute downloaded code.

## Full gate after task 8 (debug `scripts/check`)

- fmt: rc=0
- doc-links: rc=0
- clippy: rc=0
- test: rc=101, only the known upstream test
  `tests::calls::stream_audio_can_change_while_sharing_without_picking_a_new_source`
  fails. Totals: 2371 passed, 1 failed, 141 ignored (was 2368 passed before
  task 8: +3 tests).
- build: rc=0
- smoke: rc=0

The first full run failed clippy on an assigning clone in
`settings/plugins.rs` (fixed to a move). The second failed the existing
Translator settings test because the taller Plugins page pushed its error line
below the test window; that test now sets a 3400 px test window.

## Task 9 — Voice Messages

Status: DONE-VERIFIED (code and tests; a real microphone capture and a
real Discord upload are NEEDS-OWNER-TEST because no device or
credentials are used here)

What was found:
- The `voice-messages` manifest was an unimplemented Planned entry
  (class PRIVACY, off by default). The Ogg container muxer and the
  Discord voice message format (the `IS_VOICE_MESSAGE` flag, one
  attachment with `duration_secs` and a base64 `waveform`) were in
  the tree, but there was no recording capture, no send path, no
  plugin behaviour, no settings or UI.

What was changed:
- `crates/dislarp-core/src/voice_messages.rs` (new): in-memory
  microphone capture at 48 kHz mono (`Recording`, 20 ms reads, live
  level, stops at a maximum or on drop), the saved settings (maximum
  length, default 120, valid 5-600 s, `set`/`validate`/
  `clear_settings`), the waveform preview (one RMS byte per 100 ms,
  at most 256 points) and `prepare`, which requires the plugin on,
  valid settings, at least 0.1 s of audio and at most the saved
  maximum, encodes Ogg/Opus with `ogg_mux::mux_recording`, and
  refuses above the 8 MiB cap.
- Core plugin: new `VoiceMessagesPlugin` (Privacy class, Network +
  Storage permissions, off by default, implemented), registered in
  `register_builtins`; the old unimplemented manifest was removed,
  so the plugin total stays 14.
- `crates/dislarp-discord/src/api.rs`: `IS_VOICE_MESSAGE` (8192)
  and `voice_body`, which builds the message with no content, the
  flag (plus `@silent`'s 4096 when silent) and one attachment with
  the uploaded filename, `duration_secs` and the base64
  waveform; `Api::send_voice` posts it to
  `/channels/{channel}/messages`, refusing a length that isn't a
  positive finite number and a waveform outside 1 to 256 points.
- `crates/dislarp-discord/src/service.rs`: `Discord::send_voice`
  uploads the Ogg/Opus recording as `voice-message.ogg` and then
  sends it, and throws the upload away if the send fails.
- Core chat: `Command::SendVoice { room, ogg, duration_ms,
  waveform, silent }` and `Event::VoiceSent { room, result }`; the
  command routes like `Send` (Discord only, retry/cancel like other
  sends) and the event reports the result, with failures
  surfaced in the composer's notice.
- `crates/dislarp-core/src/discord_text/open_channel.rs`:
  `OpenChannel::send_voice` queues a voice pending (validating the
  Ogg, the duration and the waveform), uploads and sends it in
  the background, and shows the recording as one attachment and a
  voice message in the optimistic row.
- Application: `Action::SendVoice(Vec<f32>)` and
  `Action::Notice`, and `Application::send_voice`, which refuses
  while the plugin is off, when no Discord conversation is chosen,
  when the room can't take attachments, while a send is in flight,
  when slowmode holds, and before encoding when the recording is
  too short or too long for the saved maximum.
- Composer (iced): the microphone button in the composer row, shown
  only when the plugin is on and the open Discord conversation
  allows attachments; it starts a capture with the chosen
  microphone and the saved maximum, and the existing
  voice-recording bubble shows the live level, the timer, Cancel
  (discard) and Send (finish and send); the recording finishes by
  itself at the maximum.
- Settings: the Voice Messages disclosure in the privacy consent
  dialog and on the Plugins page, a maximum length field (5-600,
  invalid values refused with a visible note and not saved), a
  clear control, and `layout.voice_messages` persistence and
  restore.
- Tests added: 9 core tests (the `voice_messages` module tests,
  `voice_messages_plugin_is_implemented_and_toggles_the_module`,
  and `voice_messages_are_encoded_sent_and_refused_clearly`),
  1 Discord API test
  (`a_voice_message_names_its_flag_duration_and_waveform`), and 3
  iced tests (`voice_messages_consent_settings_and_visible_errors`,
  `voice_message_button_records_cancels_and_sends_in_the_composer`,
  and `voice_messages_settings_and_enabled_state_restore`). All
  pass.

Judgement calls:
- Discord is the only network target; the recording stays in
  memory until Send, and Cancel or closing the recording
  discards it.
- The 8 MiB Ogg cap is below Discord's default 20 MiB so an
  oversized recording is refused before upload.
- The microphone button needs the open Discord conversation to
  allow attachments, like a send.
- Real microphone capture and a real Discord upload are
  NEEDS-OWNER-TEST.

### Task 10 — Docs/NOTICE accuracy pass for plugin state (2026-12-25)

Status: DONE (docs only; no source touched, builds/tests not re-run)

What was changed:
- `NOTICE`: states that the only bundled upstream plugin data file is the
  ClearURLs Rules database, verified byte-identical to upstream `data.min.json`
  (SHA-256 a5caba92…; 206 providers / 733 rules), notes the rules database is
  LGPL-3.0 and that its license text is not yet copied under `assets/licenses/`,
  and points to `docs/PLUGINS-AUDIT.md` for partial-coverage gaps. Embed More
  Images wording made consistent (`Studied, not copied`).
- `docs/PLUGINS-AUDIT.md`: rechecked 2026-12-25; test-state block records core
  lib 1216 / iced lib 782 / workspace green at last check as reported, not
  re-run; FakeNitro APNG upload and embed-permission modal marked in progress
  at the time (superseded by Task 11: both landed).
- `docs/PLUGIN-PARITY.md`: stale cells updated (Voice 0 = unlimited, echo
  OS-provided; Translator locale wired; GIF sync wired; SendStickers notices;
  StaffTag placements; Embed More Images badge; FakeNitro send paths + in
  progress items; MessageLogger/BetterAnimations gaps; ReadAll confirm/delete).
- `docs/HANDOFF.md` / `docs/PROGRESS.md`: counts updated to 1216/782; wording
  no longer claims a test run by this pass; workspace total left as "green at
  last check".
- `docs/PLUGINS-UX.md`: added post-audit fixes note; snapshot left historical.

Verification: `python3 scripts/check-doc-links` -> "Every link resolves." (rc=0).
Note: `crates/dislarp-core/src/links.rs` comment calls the ClearURLs Rules data
GPL-3.0-or-later; upstream repository metadata says LGPL-3.0 (source comment
not edited; out of docs scope).

## Full gate after task 9 (debug `scripts/check`)

- fmt: rc=0
- doc-links: rc=0
- clippy: rc=0
- test: rc=101, only the known upstream test
  `tests::calls::stream_audio_can_change_while_sharing_without_picking_a_new_source`
  fails. Totals: 2384 passed, 1 failed, 141 ignored (was 2371
  passed before task 9: +13 tests).
- build: rc=0
- smoke: rc=0

### Task 11 — Wave A docs cleanup (2026-12-25)

Status: DONE (docs only; no source edits, builds or tests run)

Decisions recorded:
- Catppuccin Macchiato is the default theme. Yap is out of `BUILT_IN` and the
  picker; a layout naming `yap` or an unknown id resolves to Macchiato, while
  custom themes and package variants with `base: "yap"` keep the retired Yap
  palette internally.
- `Prefs` keeps one background source (`BackgroundType` None/Image/Video);
  `background_image::exclusive` and `Prefs::normalize_background` clear the
  other slot. Background video preparation is capped at 1920 px on a side and
  1920×1080 pixels.
- Settings > Plugins cards open per-plugin settings windows; every plugin's
  settings live there, and destructive actions confirm first.
- Keybinds use one Default Shortcuts list over `Shortcut::ALL` with effective
  keys, Record/Stop and Reset; legacy `shortcut_keybinds` rows stay readable
  and Reset clears them.
- FakeNitro APNG stickers use the APNG-to-GIF upload path when Attach Files and
  upload room allow. The embed-permission check is a held send plus composer
  notice, confirmed by sending the same body again (no separate modal).
- BetterAnimations has native consumers for all 14 surfaces.
- Organization state is normalized on load; folder membership follows the
  manual server order; sort-by-name covers folders, servers and DMs.

Docs edited: `docs/themes.md`, `docs/PLUGINS-AUDIT.md`,
`docs/PLUGIN-PARITY.md`, `docs/HANDOFF.md`, `docs/PROGRESS.md`,
`docs/PLUGINS-UX.md`, `docs/DECISIONS.md`, `CHANGELOG.md`, `README.md`
(NOTICE already matched the shipped attribution and needed no edit).

Verification: `python3 scripts/check-doc-links` -> "Every link resolves."
(rc=0).
