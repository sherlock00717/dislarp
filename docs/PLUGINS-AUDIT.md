# Built-in plugin rebuild status audit

Status: **supersedes the previous Settings > Plugins control inventory.**
Audited against the current `wip/all-features` working tree on 2026-12-24 and
rechecked on 2026-12-25. Other agents are editing plugin source in the same
working tree while this file is updated; rows describe what the source did at
the last check and label unfinished work as in progress. The parity target is
in `docs/PLUGIN-PARITY.md`. This file records what shipped, what the tests
cover, and which UI/integration gaps remain. It does not claim full behavioural
parity: several plugins are partial by design (documented per row), and the
authoritative upstream specs live in `scratch/plugins/spec/` (not checked into
the repository).

## Test state (last recorded, 2026-12-25)

Reported at the last full check of this working tree, not re-run by the docs
pass that edited this file:

- `cargo test -p dislarp-core --lib`: 1216 passed, 0 failed (36 ignored).
- `cargo test --profile fast -p dislarp-iced --lib`: 782 passed, 0 failed.
- Workspace tests: green at last check (exact total not re-recorded here).
- `cargo test -p dislarp-core --lib plugin_parity::`: 16/16 passed.

Re-run the commands in `docs/HANDOFF.md` before relying on these numbers.

## Truthfulness note

- `implemented: true` is a host flag, not evidence of parity; see the status
  column and the parity suite.
- The previous control-by-control audit described pre-rebuild UI (mandatory
  translator endpoint/key fields, provider key fields) and is superseded.
- Never mark a plugin complete here until its spec's behavior, defaults, UI and
  tests have landed and been checked; use `docs/PLUGIN-PARITY.md` for the
  concise target table.

## References

Research specs (2026-12-24, not checked into the repository):

- `clearurls_directfiledownload.md`
- `messagelogger_voicemessages.md`
- `gifpro_translator.md`
- `sendstickers_stafftag.md`
- `embedmore_readall.md`
- `fakenitro_fakeprofilethemes.md`
- `betteranimations_betterchatnames.md`

Also relevant: `docs/PLUGINS-UX.md` (UX friction audit), `NOTICE` (attribution),
`docs/PLUGIN-PARITY.md` (targets and current status).

## Current rebuild status — all 14 built-ins shipped

Owner: plugin polish wave. All rows are registered, implemented and opt-in;
`plugins::manifests_match_upstream_metadata` and the 16 `plugin_parity` tests
pass at the last recorded run. Status describes what the current source
actually does; gaps are the remaining work, not reasons the plugin is missing.

Settings > Plugins lists the implemented built-ins as cards: name, class,
description, author and plain-language permissions, with the enable switch
beside the card. Clicking a card opens that plugin's own settings window over
the page; the window carries the plugin's Enabled switch and all its settings
listed below (BetterAnimations' per-surface switches live in Appearance while
it is on). Destructive actions ask for confirmation first. Imported
packs sit below the built-ins, with the Online packs and Import a pack section
further down.

| Plugin | Spec | Current status (source-verified) | Remaining follow-ups |
| --- | --- | --- | --- |
| ClearURLs | `clearurls_directfiledownload.md` §1, §3 | Bundled rules engine (206 providers/733 rules, `urlPattern`/`rules`/`rawRules`/`exceptions`), opt-in, no Network permission, send+edit path in `application/compose.rs`, privacy-confirm dispatch fixed | Bundled snapshot is static (no live rule updates); no rule-list UI |
| Direct File Download | `clearurls_directfiledownload.md` §2, §4 | HTTPS-only/lowercased allowlist, streaming download to Downloads, `Content-Disposition`/safe names, browser fallback, click surfaces wired; `plugin_parity` passes | Live browser/network download not exercised in CI |
| Message Logger | `messagelogger_voicemessages.md` §1, §4 | Bounded in-memory log (2000/20), deleted/edit history, ignore switches and ID lists, clear action, modal edit-history UI, attachment diffs; per-channel and per-message clear wired with confirm | Unused `pick`/`pick_message` helpers remain |
| Voice Messages | `messagelogger_voicemessages.md` §2, §4 | 48 kHz in-memory recording, 0.1-600 s (0 = unlimited by default, as upstream), Ogg/Opus mux, Discord waveform payload, composer mic, consent, reply wiring | Real-mic and real-upload owner test; echo cancellation is OS/driver-provided and not a Dislarp capture switch |
| Translator | `gifpro_translator.md` §2 | Keyless Google default (URL/parser/`$xx`/prefixes/exceptions/cache tested), all 10 engine presets incl. DeepSeek/OpenAI-compatible (key-required), message-menu/selection UI, incoming auto, composer Translate and message quick-translate buttons, and `$discord` follows the client locale (wired). Per-plugin settings window: engine chooser, languages, quote/spoiler/show-original/per-chat switches, limits, prefixes, exceptions, cache, per-channel languages and a translate box with Copy. Advanced settings shows endpoint only for LibreTranslate/OpenAI-compatible and API key only for non-Google engines | Engine calls beyond Google are mock-tested rather than live-tested with keys |
| GIF Provider Switcher | `gifpro_translator.md` §1 | Built-in Tenor/Giphy keys, Tenor default, `validate()` always Ok, URL/suggestion/category/register-share builders, in-picker provider buttons and provider-aware search placeholder, `sync_discord_preferences` wires locale/format into production, fixture parsing tests. Tiles prefer the provider's preview still and fall back to the animated source; changing provider (settings or picker) invalidates cached categories/results/pictures and refetches. The plugin window has provider choice, optional Tenor/Giphy keys and timeout | Per-provider key override is optional only; no live provider network test in CI |
| Send Stickers As Links | `sendstickers_stafftag.md` §1, §3 | 2.3.6 manifest; planning, format-aware URL, marker snapping, picker click fix, skip/direct-failure notices, direct send failure fallback, link insertion helper; parity passes | Dislarp's composer has no attached-stickerIds concept, so `composer_sticker_link` remains a parity helper for that upstream path only |
| Staff Tag | `sendstickers_stafftag.md` §2, §3 | 1.7.4; full resolver (owner/group/forum/thread/admin/management), priority, ignore rules, crown/role colors, black font, custom titles, localization; chat, member-list, voice-list, profile and popout placements wired; native owner crown suppressed | No screenshot-based visual test for the crown in the member list |
| Embed More Images | `embedmore_readall.md` §1, §3 | 1.14 manifest, `Ui` only (no Network), 13 extensions, badge setting/UI and attachment badge rendering, query handling, staging/fallback, AVIF preview decode through the bundled FFmpeg/dav1d path; parity passes | Badge verified by core/UI wiring tests rather than a pixel snapshot |
| Better Chat Names | `betteranimations_betterchatnames.md` §3, §4 | 1.9.3; five options, upstream vectors, overrides, restricted-channel gating; window-title formatting follows upstream `document.title` rules in guilds; parity passes | Settings copy rechecked |
| FakeNitro | `fakenitro_fakeprofilethemes.md` §1, §3.3 | 11 settings exact, defaults exact, receive-side emoji/sticker links, send/edit emoji rewrite, sticker send plan with both the link path and the APNG-to-GIF upload path, plan/parse tests, isolated from Fake Profile Themes. APNG stickers download (16 MiB cap), convert to GIF at the chosen size and stage as an attachment, requiring Attach Files and upload room. The embed-permission gate holds a send in a channel without Embed Links, shows the composer notice, and sending the same body again confirms; `disable_embed_permission_check` skips it. All settings are in the plugin window | Live APNG download/upload and stream/high-quality UI coverage remain unexercised in CI |
| Fake Profile Themes | `fakenitro_fakeprofilethemes.md` §2, §3.4 | 3y3 encode/decode, `nitroFirst`, never writes theme_colors to non-Nitro saves; editor/preview/copy UI landed; parity passes | No known functional gaps; visual polish tracked in UI |
| BetterAnimations | `betteranimations_betterchatnames.md` §1, §2 | 14 surfaces/15 presets, per-phase configs, easing/clamping, accordion, controller/cooldown, off-fallback. All 14/14 surfaces have a native consumer (Servers rail reveal, Channels chat/sidebar reveal, Messages rows, Tooltips delay, Popouts, ContextMenu, ChannelList, Layers theme crossfade, Settings, Modals, Backdrop, Members/Thread sidebars, Switch cooldown/chat reveal), using resolved durations/easings where applicable. Settings > Appearance's BetterAnimations section (shown while the plugin is on) has the general controls and 14 surface switches; the plugin window has the general settings including cache user settings and cooldown | `general.default_duration` and some compatibility flags persist for upstream parity but do not change Dislarp's motion; no per-surface animation/easing picker |
| ReadAllNotificationsButton | `embedmore_readall.md` §2, §4 | Scope/select/blacklist/clear-schedule/mention-id tests; rail tile, menu, Mentions X, blacklist/switches; rail confirm and `DeleteRecentMention` wired end to end; labels/blacklist helper clarified; default off | Right-click menu labels are English-only with the rest of the app; no localized strings |

## Not built-in plugins

None: all 14 plugins researched for the rebuild are shipped. BetterAnimations
and ReadAllNotificationsButton moved from "reference only" to shipped built-ins
in this wave; their native substitution (Reduce Motion/animation settings,
Mark All as Read) is not claimed as parity, and the plugins are the shipped
implementation.

## Verification gate before changing a row to complete

1. Behavior and defaults match the named spec, including documented deviations.
2. No user-supplied API key, endpoint, or account is required (advanced
   overrides only).
3. Upstream code/assets are not copied; clean-room status for no-license and
   GPL-2.0 plugins is preserved.
4. Attribution in `NOTICE` matches what shipped.
5. Tests cover the spec's priority behaviors and the affected UI paths.
6. `python3 scripts/check-doc-links` passes.