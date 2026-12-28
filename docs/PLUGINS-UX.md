# Built-in plugins — UX friction audit and friendlier design

Status: read-only audit of `Settings > Plugins` (`crates/dislarp-iced/src/settings/plugins.rs`),
the privacy/risky dialogs (`crates/dislarp-iced/src/settings/mod.rs`), the core plugin modules,
and the specs in `scratch/plugins/spec/`. No source edits. Line numbers are as of this audit and
will shift once the UI rewrite lands. Audit date 2026-12-24, updated for the 14-plugin build:
ReadAllNotificationsButton and BetterAnimations are shipped built-ins (previously "Planned"), and
ClearURLs is opt-in (off by default) with its privacy-confirm dispatch fixed.

> Historical snapshot: many UX gaps listed below were addressed in the 14-plugin
> build; see `docs/PLUGINS-AUDIT.md` for the current per-plugin status and
> remaining gaps.
>
> Post-audit fixes (rechecked 2026-12-25, docs only; no builds or tests run):
> Settings > Plugins now lists built-in cards and clicking one opens that
> plugin's own settings window with its Enabled switch and all its settings
> (BetterAnimations' per-surface switches are in Appearance);
> destructive actions confirm first. Translator's window has an engine chooser,
> an Advanced settings button, endpoint shown only for LibreTranslate and
> OpenAI-compatible engines, a key field only for non-Google engines, and
> composer Translate / message quick-translate buttons; its translate box has a
> Copy button. GIF tiles show the provider preview still when offered and a
> provider change (settings or in-picker buttons) invalidates cached categories,
> results and pictures. FakeNitro's APNG sticker upload path (download,
> APNG-to-GIF, staged attachment) and embed-permission hold + notice are wired;
> the old "confirmation modal" is a held send with a composer notice, and
> sending the same body again confirms. BetterAnimations has native consumers for
> all 14 surfaces, with general controls in its plugin window and in Appearance's section plus 14
> surface switches. ReadAllNotificationsButton rail confirm and
> `DeleteRecentMention` are wired end to end; Staff Tag voice list and Embed
> More Images badge are wired; Voice Messages accepts 0 = unlimited by default
> and echo cancellation is OS/driver-provided. The per-plugin friction notes
> below are historical unless also listed in `docs/PLUGINS-AUDIT.md`.

## 0. What the user saw at audit time (historical)

One flat column: title, one sentence, "Online packs" + "Import a pack" (file path, JSON paste,
preview, Install), then "Available" = 14 rows of `switch(name)` with description
`v1.0.0 · permissions: Network, Storage` (raw Rust enum `Debug`), then per-plugin bespoke blocks
for every plugin, then "Installed packs".

Manifests (`crates/dislarp-core/src/plugins.rs`) carry no description, author, or settings
schema, so no card can say what a plugin does. That is the root cause of most friction below.

Core has already moved to original-compatible defaults (Translator: Google keyless default,
`Engine::ALL`, configurable `prefixes`/`exceptions`; GIF: Tenor default, built-in keys,
`validate()` always `Ok`). The settings UI and both privacy dialogs still describe the old
"bring your own key and endpoint" model, so the UI actively contradicts the code.

## 1. Per-plugin friction audit

Severity: **H** = blocks a first-time user or loses data; **M** = confusing; **L** = polish.

### 1.1 Cross-cutting (all 14)
| # | Friction | Where | Sev |
|---|---|---|---|
| A1 | No description, author, or tag on any card; user must know Vencord/BD plugin names | `plugins.rs:1084-1107`; manifest `plugins.rs:42-51` | H |
| A2 | Permissions shown as `Network, Storage, Ui` or `[Network]` with no explanation | `plugins.rs:1043,1086` | M |
| A3 | Card description is `v1.0.0 · permissions: …`; no one-line "what it does" | `plugins.rs:1087-1095` | H |
| A4 | `plugin_note` is one shared string rendered in four different plugin blocks, so a note from Translator can appear under Voice Messages, and stale notes survive toggle changes | `settings/mod.rs:288`; `plugins.rs:1186,1389,1473,1514` | M |
| A5 | Errors surface in three different places (`plugin_note`, `plugin_import_error`, `plugin_translate_error`) with no field association | `plugins.rs:160,253,296,801` | M |
| A6 | No confirm/undo on any destructive button: Clear kept messages, Clear translation cache, Clear saved GIF provider (also wipes provider choice), Clear voice settings, Remove channel (without confirm), Remove pack (drops applied theme/keybinds) | `plugins.rs:1179-1185,1275-1281,1466-1472,1507-1513,1297-1301,1593-1595` | H |
| A7 | Buttons are never disabled: Translate is clickable with empty text, "Use Tenor" clickable when already selected, Install clickable in preview with no feedback after success (preview just clears) | `plugins.rs:1368-1374,1420-1438,1060-1071` | M |
| A8 | No install success state; after Install the preview disappears and nothing says "installed" | `plugins.rs:745` | L |
| A9 | "Planned" lists 0 items today but is a dead-end pattern when non-empty: names, no reason, no date | `plugins.rs:1571-1583` | L |
| A10 | Online packs + import occupy the top of the page before the built-ins; first-time user sees pack plumbing before any plugin | `plugins.rs:844-1072` | M |
| A11 | Layout: single column, rows with `button + Fill text_input + button`, long 12px paragraphs, no wrap on narrow windows; no grouping/search | `plugins.rs:900-930,1602` | M |
| A12 | Preview shows `permissions: [Network, Storage]` (`{:?}` of `Vec`) and kind as `Theme`/`Keybinds`/`Plugin` with no sentence | `plugins.rs:880,1043` | L |

### 1.2 Direct File Download — Safe, off, no settings
- **Required setup:** none; works with toggle. **Friction:** A1/A2 only. Manifest permissions
  `Network, Storage` though the feature is a local Save flow — wording should say "saves the
  file you clicked". Label "Direct File Download" hides that it changes the link click.
- **Original:** opt-in, no settings, no key.

### 1.3 Message Logger — Privacy, off, 5 switches + 3 ID fields + clear
- **Required setup:** none.
- **H** `ignore_bots` default is `false` on fresh enable (`message_logger.rs:37-47`,
  `plugins.rs on_enable 636-640` sets only `on`); original defaults `true`. Users log bots
  unlike the original.
- **H** No confirm on "Clear kept messages" (2000 kept messages, memory-only, gone).
- **M** Switches all say description "Message Logger" (`plugins.rs:1153`); "Collapse kept deleted
  messages" has no example and no default-explanation.
- **M** Ignore fields are raw comma-separated ID text inputs labelled "Ignored people (IDs)"
  with no helper ("Right-click a user → Copy ID") and no chip/list rendering; invalid junk is
  silently accepted and never matches.
- **M** No per-channel/per-message clear (original has Clear Message History + Clear Message Log);
  "Clear kept messages" is all-or-nothing.
- **M** "Kept now: N" only updates when the page rebuilds; no live count.
- **L** `on` is stored twice (plugin flag and `settings.on`); copy says "in memory on this device
  only" which is good.

### 1.4 Translator — Privacy, off, largest block
- **H (primary): stale required-setup UI.** Core is keyless-Google by default
  (`translator.rs:3,179-236,756-783`), but the card still leads with
  `Endpoint URL (https://...)` and `API key (saved on this device)` (`plugins.rs:1207-1240`),
  and the copy says "sends … to the HTTPS endpoint you set … and your API key"
  (`plugins.rs:1202`; same in `settings/mod.rs:851`). The user is told to find a key/endpoint
  for a plugin that needs neither. Nothing in the UI lets them pick the engine at all.
- **H** No `prefixes` or `exceptions` editor even though core stores them
  (`translator.rs:317-320`) and outgoing `$xx` only matches the configured table
  (`send_prefix`, `translator.rs:553-569`). Users cannot add `$it` or a second prefix.
- **M** "Source language (or auto)" / "Target language" accept free text; unsupported codes only
  fail on Translate with "Set a supported target language first." (`translator.rs:769-771`).
  No language list, no example, no `$discord`/"my Discord language" option shown.
- **M** `max_chars` and `timeout_secs` (advanced) sit in the main flow.
- **M** "Translate a message" test box is below 8 fields + cache + channel table; hidden deep.
- **M** Per-channel rows show `src -> target (channel_id)` with a `channel id` the user cannot
  discover in-app.
- **M** No confirm on "Clear translation cache" or "Remove" channel; "Remove" is 11px, right
  next to the 11px "Auto" toggle — easy misclick.
- **L** Copy promises "cache holds at most 50 texts" and "10 messages/5000 chars per minute" —
  accurate but walls of text; split into "How it works" one-liners.
- **L** After Translate, result is a single `Translation: …` line with no copy button and no
  source label.

### 1.5 GIF Provider Switcher — Privacy, off
- **H (primary): stale key requirement.** UI says "No API key is built in; you supply your own"
  and shows a required-looking shared `GIF provider API key` field and timeout
  (`plugins.rs:1405,1440-1465`; `settings/mod.rs:853`). Core has built-in Tenor/Giphy keys,
  `validate()` always `Ok`, `api_key` empty means built-in (`gif_provider.rs:6,114-121,192-196`).
  The key field does nothing unless a user-supplied key is actually preferred — and if the
  build ignores it, it is a lie.
- **H** Default is Tenor in core (`gif_provider.rs:114-121`) but UI copy still frames "Discord"
  as the baseline and never says the switch already works after enabling; provider buttons are
  labelled "Use Discord / Use Tenor / Use Giphy" with no "current" indicator (only a text line).
- **M** Third choice naming: original is **Klipy**, Dislarp says "Discord". Label should be
  "Discord (default)" and explain, not imply parity.
- **M** Timeout field is an invented knob in the main flow.
- **M** "Clear saved GIF provider" silently resets provider to default and wipes any custom key.
- **L** No in-picker provider switch (original has a select in the picker header).

### 1.6 Voice Messages — Privacy, off
- **Required setup:** none. **Friction:**
- **M** `Maximum voice message seconds (5-600)` raw text field in main flow; default 120 is fine,
  but label reads like a validation spec.
- **M** No confirm for "Clear saved voice message settings" (small).
- **M** Missing noise-suppression / echo-cancellation switches that original defaults to `true`
  (feature gap, but the card silently diverges).
- **L** Copy over-explains memory-only audio; keep a short privacy line + "How it works".

### 1.7 Send Stickers As Links — Risky, off
- **Required setup:** risky acknowledgement. **Friction:**
- **M** Toggle triggers the generic risky dialog; copy is about ToS/ban only, not what this
  specific plugin does to your messages ("links will not turn into images when embed permission
  is missing"). Dialog never names the concrete side effect.
- **M** Four switches with no helper text; "Send links directly" / "Ignore embed permissions" are
  only understandable if you read the upstream code.
- **M** Sticker size is a continuous 80–160 slider while original snaps to 80/100/128/160; no ticks,
  no current value shown.
- **M** No toast/reason when a sticker is skipped (animated off, missing embed permission).
- **L** Risky class + `enabled_by_default: false` is correct; confirm should still mention it.

### 1.8 Embed More Images — Safe, off, no settings
- A1/A2. Permissions say `Network` though decode is local. Original setting
  `enableFormatExtension` (extension badge, on by default) missing; no settings UI. Card cannot
  explain that remote AVIF already works.

### 1.9 Better Chat Names — Safe, off, no settings
- Original defaults `capitalise=true`, `removeDashes=true`, `removeEmojis=false`, default
  `capitalOverrides = "and, or, of, the, for, to, at, a, FAQ, VC, GitHub"`. Dislarp has no
  settings and does not implement the overrides, so "Cats And Dogs" ≠ original "Cats and Dogs".
  No UI or copy acknowledges any of the five options.

### 1.10 Staff Tag — Safe, off, no settings
- Card says nothing; implementation is a hardcoded "STAFF" chip vs original crown icon and
  13 tag types / 5 places / 6 custom titles. Users will enable it and conclude the plugin is
  broken. Either label the subset explicitly ("shows a STAFF badge") or mark as partial.

### 1.11 FakeNitro / Fake Profile Themes — Risky, off, no settings
- Original has 11 FakeNitro settings; FakeProfileThemes needs a 3y3 picker + "Copy 3y3" affordance.
  In Dislarp the only control is all-or-nothing, and FakeProfileThemes cannot set a theme from the
  UI. Risky dialog is generic (ToS/ban) and never says "only affects this client; your friends
  see no change".

### 1.12 ClearURLs — Privacy, opt-in (off by default)
- **Fixed since this audit's snapshot:** the default is now off (opt-in, like upstream), the
  manifest grants no permissions (bundled rules only; nothing is fetched or stored), and the
  privacy-confirm path dispatches `Action::StripTracking(true)` (EVAL-A confirmed). The
  "Default is on" and "no offline note" bullets below are historical.
- **M** No rule-list setting or offline note; user cannot see where rules come from (the rules
  are bundled in `crates/dislarp-core/src/clear_urls_rules.json`; the manifest says so).

### 1.13 ReadAllNotificationsButton — Safe, opt-in
- **Shipped this wave** (was "Planned"/reference only). Rail tile, right-click 5-item menu,
  Mentions Clear button, blacklist input, scope switches, batch flags and confirm overlay exist;
  core `select`/`left_click`/blacklist/`clear_start`/schedule/mention-id tests pass.
- **Fixed in 3.1.007 prebuild hotfix** — the audit findings below no longer hold: the rail
  confirm handles the left-click batch, labels match the settings, and the tile dims to
  "Nothing unread" when there is nothing to read. The notes remain as the audit snapshot.
- **M** Rail confirm is broken when `confirmClear=true` (EVAL-D: `Event::ReadAllConfirm` sees
  `pending=None` and does nothing), and `Application` has no `delete_recent_mention` handler, so
  DELETE end-to-end is unverified. Both are iced/application-side; outside this audit's scope.
- **M** Labels are misleading: "Left-click reads all servers" (default is unread only) and
  "Include muted servers" (batch_muted switches to all servers). Blacklist is a comma text field
  rather than a guild picker. Menu labels are hard-coded English. Tile stays visible with nothing
  to act on and gives no feedback.

### 1.14 BetterAnimations — Safe, opt-in
- **Shipped this wave** (was "Planned"/reference only). 14 surfaces, 15 presets, per-phase
  configs, easing/clamping, accordion pacing, controller/cooldown and off-fallback are implemented
  and covered by `plugin_parity::better_animations_surfaces_presets_defaults_and_aliases`; the
  Plugins page shows general switches (cooldown, default duration) and 14 surface toggles, with
  persistence through layout.
- **M** `general.default_duration` is stored but never used (resolvers use pack durations, so the
  control does not change current animations, and choices stop at 1000 ms vs the 5000 cap);
  `quick_preview`, `disable_hints`, `preload_layers`, `suppress_errors` and
  `prioritize_animation_smoothness` are persisted but have no runtime consumers. No per-surface
  animation/easing picker. All 14 surfaces have native consumers.
- **L** The plugin link in the UI points at BetterDiscordAddons rather than okdevme/BetterAnimations.

## 2. Friendlier design

### 2.1 Card anatomy (all plugins)
```
[ Name ...................... ( o ) ]        <- switch is the only primary action
 one-line description (13px)
 "Off" / "On" state; when Off, never show settings
 [ How it works ▸ ] [ Privacy ▸ ]           <- collapsed disclosures
 settings (only when On)
```
- The card must render the plugin's `description` from the manifest (add to
  `PluginManifest`) — never a permissions dump.
- Permissions render as chips with tooltips, in plain words:
  `Network` → "Uses the internet"; `Storage` → "Saves settings on this device";
  `Ui` → "Changes how messages look"; `Pack` → "Imported pack".
- Version moves to the tooltip of the name or the details disclosure, not the card body.
- Cards are grouped: **On** first, then **Ready to turn on** (off, no setup), then
  **Planned / partial**. Within a group keep registry order.
- "Advanced" disclosure is the only place for engine, endpoint, key, timeout, max length,
  max chars, provider timeout, sticker size, prefix tables, ignore-ID lists.

### 2.2 Zero-setup rule
For every plugin whose original needs no key/endpoint (all of them, per spec), enabling must
produce a working feature with no further input. This is now true in core for Translator
(Google) and GIF (built-in Tenor/Giphy) — the UI must stop asking. If a value is genuinely
optional, its field lives under Advanced and its label ends in "(optional)".

### 2.3 Enable = consent dispatch
- Toggling a Privacy plugin on opens the consent dialog once; confirming must (a) enable,
  (b) dispatch every startup action (ClearURLs → `StripTracking(true)`), (c) remember
  acknowledgement per plugin like Risky, (d) show a toast "Translator on".
- Toggling a Risky plugin on opens a dialog tailored to that plugin: what changes in your
  messages, that it is client-local, plus the ToS line. "Enable anyway" stays Danger.
- Disabling never asks.

### 2.4 Consent copy (replace the four paragraphs in `settings/mod.rs:845-860`)
Pattern: one sentence what leaves the device, one sentence what stays local, one line cost.
- Translator: "Sends the text you ask to translate to Google's translation service (no account
  or key needed). Nothing is translated unless you press Translate, use the message menu, a
  `$xx` prefix, or turn on Auto for a channel. Auto is off by default and capped at 10
  messages / 5000 characters per minute."
- GIF: "Sends your GIF search words to Tenor (built in) instead of Discord. Your choice is
  saved on this device; results stay in memory."
- Message Logger: keep; it is right.
- Voice: keep; shorten to two sentences.
- ClearURLs: "Removes tracking parameters from links before you copy or open them. No message
  text is sent anywhere."

### 2.5 Empty and error states
- Empty "Translate a message" → placeholder "e.g. Bonjour le monde" and the button disabled
  until non-empty.
- No configured channels → "No channels yet. Add one with a channel ID (right-click a channel
  → Copy ID)."
- Per-field error under the field (red 12px), not in `plugin_note`. Split `plugin_note` into
  per-plugin `note: HashMap<&'static str, String>` so stale notes cannot leak (A4).
- Translate failure: keep the provider's message but prefix with the action ("Couldn't
  translate: …") and offer "Retry".
- Translate success: result box with a Copy button.

### 2.6 Destructive actions
- Clear kept messages → inline confirm row ("Clear 142 kept messages? [Clear] [Cancel]").
- Clear translation cache / voice settings / GIF settings / Remove channel / Remove pack →
  either a confirm or an Undo toast for 5 s. Removing a pack must say it also removes the
  theme/keybinds it applied.
- Remove pack keeps a confirm; "Remove" is a Ghost button, Danger only in the confirm.

### 2.7 Explanatory examples
- Prefix editor row: `$fr → French (fr)` with hint "Type `$fr Bonjour` to send a translation
  to French. Prefixes work even when a channel has no auto language." Add/remove rows; no raw
  JSON.
- Exceptions: `!` "Messages starting with this are never translated."
- Ignore lists: multi-line IDs with "Copy ID" hint; chips with × per ID; ignore junk with a
  small error.
- Language fields: dropdown of `translator::LANGUAGES` plus "My Discord language"; show code
  next to name. Source gets "Detect automatically".
- Engine: radio list from `Engine::ALL` using `Engine::label()`; Google is preselected and
  marked "recommended, no key"; choosing LibreTranslate reveals Endpoint (+ optional key)
  only then. Timeout and Max characters stay under Advanced.

### 2.8 Mobile / compact
- Wrap the card header: switch row full width, description below; never rely on a single row.
- Replace `row![button, Fill text_input, button]` in the import section with stacked controls.
- Long explanations go in disclosures, default collapsed; body text 13px, muted 12px.
- Move "Online packs" / "Import a pack" to a collapsed "More packs" section at the bottom.

## 3. Exact change list

`crates/dislarp-core/src/plugins.rs`
1. Add `description: String` (required), optional `authors: Vec<String>`, `tags: Vec<String>`,
   `partial: bool` to `PluginManifest` (line 42-51); fill for all 14:
   - direct-file-download: "Saves file attachments straight to disk instead of opening them in the browser." tags Storage, Files.
   - message-logger: "Keeps deleted messages and earlier edits visible in this client." tags Chat, Privacy.
   - translator: "Translates messages on demand, or automatically in channels you choose." tags Chat, Language.
   - gif-provider-switcher: "Use Tenor or Giphy for the GIF picker instead of Discord's default." tags Media.
   - voice-messages: "Record and send voice messages from your microphone." tags Voice.
   - fake-nitro: "Lets this client use Nitro-only features locally; other people see no difference." partial true.
   - fake-profile-themes: "Lets you set a profile theme without Nitro; visible only in this client." partial true (no editor yet).
   - clear-urls: "Removes tracking parameters from links." tags Links.
   - send-stickers-as-links: "Sends stickers as image links so they work without permission." tags Chat, Emotes.
   - embed-more-images: "Shows images in more places and formats." tags Media.
   - better-chat-names: "Reads server nicknames more naturally (capitalisation, separators)." tags Chat.
   - staff-tag: "Shows a staff badge next to staff names." partial true.
2. `clear-urls` manifest line 903: `enabled_by_default: false` (original opt-in), or keep on
   and say so on the card ("On by default"). Prefer off to match original.
3. `message_logger.rs:37-47` `Settings::OFF`: `ignore_bots: true` (original default).
4. `FakeNitro`/`FakeProfileThemes` manifests 1203-1220: `partial: true`.

`crates/dislarp-iced/src/settings/plugins.rs`
5. Replace lines 1084-1569 per-plugin bespoke blocks with a `plugin_card(manifest, on, body)`
   helper; drop the `if m.id == "…"` chain. Each body = the plugin's settings fn with the
   structure in §2.1. Delete permission text from 1086-1095.
6. Add disclosure state (`plugin_show: HashMap<String, Disclosure>` in `Settings` around
   `settings/mod.rs:270-293`) for How it works / Privacy / Advanced / More packs.
7. Translator body (1191-1393): remove endpoint/api_key from the visible flow (move under
   Advanced, only for `Engine::LibreTranslate`); add engine radio using
   `translator::Engine::ALL`, `.label()`, `.id()`; source/target as language pickers; add
   prefixes + exceptions editors calling a new `TranslatorField` variant (`"prefixes"`,
   `"exceptions"`) with `translator::Prefix` rows; replace `settings/mod.rs:851` and
   `plugins.rs:1202` copy with the keyless text; rename "Max text characters (1-5000)" to
   "Longest text to translate (max characters)" under Advanced; "Translate a message" box
   moved to the top of the On-body; disable Translate while input is empty; add Copy button.
   Update channel hint to explain "Copy Channel ID".
8. GIF body (1394-1477): delete the API key field and the timeout field from main flow (move to
   Advanced, key as "(optional) your own key"); replace 1405 copy with built-in-key wording;
   add current-provider marker on the Use … buttons and disable the active one; label third
   option "Discord (default)".
9. Message Logger body (1110-1190): add confirm row for Clear (new `Event::ClearMessageLoggerConfirm` /
   `Cancel`); change ignore fields to chips or a textarea with hint; pass per-plugin note.
10. Voice (1478-1518): move max duration under Advanced; label "Longest voice message (seconds),
    default 120"; confirm or undo on Clear.
11. Send Stickers (1519-1568): add per-switch one-line helpers; snap the slider to
    80/100/128/160 with markers and a value label; add a line "When a sticker can't be sent as a
    link, a short note explains why."
12. Destructive events (233-236, 328-332, 439-446, 477-484, 387-395, 752-782): add confirm
    state or an Undo snapshot; RemovePack must list the applied theme/keybinds in the confirm.
13. `PrivacyConfirm` (176-195): dispatch the same startup actions as `Toggle` by factoring a
    `plugins_after_enable(cx, id)` helper that both paths call (fixes the ClearURLs bug), and
    record an ack flag so re-enable does not re-prompt.
14. Replace `plugin_note` rendering at 1186, 1389, 1473, 1514 with a per-plugin note map.
15. `RiskyConfirm` dialog (mod.rs:797-843): take the manifest description + side-effect line
    ("Stickers you send become image links. Missing embed permission disables the image.").
16. Preview (937-1071): render permissions via a `permission_label()` helper (no `{:?}`), show
    `installed` success state, disable Install while an install is applying.
17. Move Online packs + Import (844-934) into a collapsed "More packs" disclosure below
    "Available"; put Installed packs before Planned.
18. Remove the "Planned" heading when empty; when non-empty label it "Coming later" with a
    one-line "These are not available yet."

`crates/dislarp-iced/src/settings/mod.rs`
19. Lines 845-895: per-plugin consent copy per §2.4; factor the four hardcoded ID strings here
    and the duplicates in plugins.rs into `plugin_privacy_copy(id)` in core so they cannot drift.
20. Layout: cards inside a `column(...).max_width(720)` or a responsive container; no fixed
    single-row button groups (see §2.8).

## 4. Proposed test assertions

- `plugins.rs` core: every built-in manifest has non-empty `description`; `clear-urls` is
  `enabled_by_default == false`; `message_logger::Settings::OFF.ignore_bots == true`.
- `crates/dislarp-iced/src/tests/settings.rs` (extend existing plugin tests):
  - enabling Translator, then pressing Translate with default settings, makes a keyless
    request (no `api_key` field, endpoint = google translate_a) and never shows an endpoint/key
    input in the On-body unless engine is LibreTranslate.
  - default `translator::settings().engine == Engine::Google`, `.endpoint == ""`,
    `.api_key == ""`; the UI's Advanced disclosure is closed initially.
  - `GifProviderUse("tenor")` with empty `api_key` succeeds (`validate` Ok) and the card never
    contains the text "supply your own" or "API key is required".
  - `Event::Toggle("clear-urls", true)` → PrivacyConfirm sets `strip_tracking`/`StripTracking`
    true (assert action dispatched or state read back); re-enable after disable also sets it.
  - Disabling then re-enabling a Privacy plugin never shows its settings block while off.
  - Clearing Message Logger requires confirm: first click leaves `message_logger::len()`
    unchanged; confirm clears it; a per-plugin note map means a Translator note is not rendered
    in the Voice Messages card.
  - Translate button with empty input is disabled (no pending task).
  - Removing a channel/clearing a list does not raise without a confirm when a confirm is
    required.
  - Permission rendering: card description contains no "Network"/"Storage"/"Ui" raw tokens;
    a `permission_label(Network)` test returns the plain phrase.
  - Preview of a theme/keybind pack shows the friendly permission labels and not `[Network]`.
  - The consent text function for translator contains "Google" and "no account or key" and does
    not contain "your API key"; gif copy contains "Tenor" and not "your own API key".
  - Snapshot-ish assertion: for each plugin id, the rendered body when on and when off both
    exist; off body has no `text_input`.
  - Sticker size slider values are in `[80, 100, 128, 160]` after snapping.

## 5. Cross-plugin consistency standard

- **Card:** name + switch on one row; one-line description; state; disclosures; settings only
  when on. Same padding, 720px max width, 13px body / 12px muted.
- **Descriptions:** present-tense, second person, ≤90 chars, no jargon, no version, no
  permissions; "what it does", not "what it is".
- **Permissions:** always chips with plain-language tooltips; identical wording everywhere
  (cards, preview, dialogs).
- **Defaults:** any plugin with an original gets the original's default; where Dislarp
  deliberately differs, the card says so in one line ("On by default", "Discord default").
  Never show a required field for a value the original does not need.
- **Opt-in vs on:** off by default unless the original is on; `enabled_by_default` in the
  manifest is the single source of truth, and the UI states it.
- **Consent:** Privacy/Risky consent copy comes from one function per plugin id, shared by the
  dialog and the card; each ack is remembered; confirm performs the same dispatch as a normal
  enable; cancel changes nothing.
- **Advanced:** everything optional lives under a collapsed "Advanced" disclosure with
  "(optional)" on any field that can stay empty.
- **Destructive:** Danger only in the confirm; every irreversible action has confirm or undo;
  copy names what is lost ("Clear 142 kept messages").
- **Errors:** under the field, sentence case, say what to do next, no raw enum or provider
  debug text; successes get a one-line confirmation.

## 6. Remaining places a user is still forced to enter a key or endpoint

> Historical audit finding. The Translator and GIF windows now hide endpoint
> and key fields unless the chosen engine needs them (Translator Advanced
> settings); see the current-state note at the top and
> `docs/PLUGINS-AUDIT.md`.

1. `crates/dislarp-iced/src/settings/plugins.rs:1207-1227` — Translator's visible
   `Endpoint URL (https://...)` and `API key (saved on this device)` fields, for a core default
   that needs neither.
2. `crates/dislarp-iced/src/settings/plugins.rs:1210` / `settings/mod.rs:851` — the consent and
   card copy "the HTTPS endpoint you set … your API key … No key or endpoint is built in; you
   supply your own." forces the mental model even after fields are hidden.
3. `crates/dislarp-iced/src/settings/plugins.rs:1440-1452` and `1405` / `settings/mod.rs:853` —
   GIF provider key field and "No API key is built in; you supply your own" (Tenor/Giphy keys
   are built in; `validate` no longer requires one).
4. `crates/dislarp-core/src/translator.rs:760` — LibreTranslate-only "Set a translation endpoint
   first." is correct but must only be reachable when the user chose LibreTranslate; elsewhere
   it should never surface.
5. `crates/dislarp-iced/src/plugins.rs:268,304` and core tests — test fixtures still assume
   `api_key: "user-supplied-key"`; tests that lock "missing key" behavior should be rescoped to
   LibreTranslate/own-key mode so nobody reintroduces the prompt.
6. `docs/PLUGINS-AUDIT.md` and any user docs still saying keys are required should be updated
   with the UI change (not part of this file).

No other plugin (Direct File Download, Message Logger, Voice Messages, Send Stickers, Embed
More Images, Better Chat Names, Staff Tag, FakeNitro, Fake Profile Themes, ClearURLs) asks for a
key or endpoint in the UI today.
