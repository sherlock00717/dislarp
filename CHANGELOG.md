# Changelog

## Unreleased — plugin rebuild and Wave A (2026-12-25)

### Added

- All 14 built-in plugins shipped and registered as opt-in: ClearURLs, Direct File Download, Message Logger, Voice Messages, Translator, GIF Provider Switcher, Send Stickers As Links, Staff Tag, Embed More Images, Better Chat Names, FakeNitro, Fake Profile Themes, BetterAnimations, and ReadAllNotificationsButton.
- Keyless defaults for the rebuilt plugins; no user-supplied API key or account required (optional overrides only).
- Translator: all 10 engine presets wired, including DeepSeek and OpenAI-compatible engines (key-required); Google remains the keyless default.
- GIF Provider Switcher: provider locale and format are wired into the production picker via `sync_discord_preferences`.
- FakeNitro: send/edit emoji rewrite, sticker send paths (link and APNG-to-GIF upload) and embed-permission confirmation wired alongside receive-side emoji/sticker links.
- Staff Tag: resolver and placements wired for chat, member list, voice list, profile, and popout; native owner crown suppressed.
- Embed More Images: badge setting, badge rendering, and 13-extension handling wired.
- ReadAllNotificationsButton: rail confirm flow and `DeleteRecentMention` wired end to end.
- Plugins: built-in cards open per-plugin settings windows with all their settings; destructive actions confirm first. BetterAnimations' 14 per-surface switches are in Appearance while it is on.
- Translator: engine chooser, Advanced settings, endpoint shown only for LibreTranslate/OpenAI-compatible, key only for non-Google engines; composer Translate and message quick-translate buttons; Copy result.
- GIF Provider Switcher: provider preview stills in tiles, in-picker provider buttons and a provider-aware search placeholder.
- BetterAnimations: general settings in its plugin window and Appearance section, with 14 surface switches; all 14 surfaces are wired to native Dislarp transitions (rail tiles, channel/chat reveals, message rows, tooltips, popouts, context menus, channel list, theme crossfade, settings, modals, backdrop, members/thread sidebars and switch cooldown).
- Settings > Appearance: one background type choice (None, Image or Video); background video is prepared at a bounded size (max 1920 px side, 1920×1080 pixels).
- Auto-update checks are available on every release channel (Stable, Nightly, Pre-release), with minisign verification gating updates before download.

### Changed

- Catppuccin Macchiato is the default theme; Yap is removed from the built-in list. A layout naming `yap` or an unknown id opens Macchiato, while custom themes and package variants with `base: "yap"` keep the old Yap palette.
- Backgrounds use one source at a time: choosing an image clears the video and choosing a video clears the image.
- Keybinds are one Default Shortcuts list over all built-in shortcuts with effective keys, Record/Stop and Reset; the separate default/shortcut lists are gone. Legacy rows still load and Reset clears them.
- Voice Messages defaults to unlimited recording (`0`), with echo cancellation left to the OS/driver rather than a Dislarp capture switch.

### Fixed

- Folder sorting and order: state is normalized on load, duplicate/stale ids are dropped, folder membership follows the manual server order, and Sort by name covers folders, servers and DMs.
- GIF picker: switching provider clears cached categories, results and pictures and refetches instead of showing the old provider's data.

### Tests

- Last recorded full run (reported by implementation agents; not re-run by this docs pass): `dislarp-core --lib` 1216 passed, `dislarp-iced --lib` 782 passed, `plugin_parity` 16/16 passed.

### Known remaining

- BetterAnimations has native consumers for all 14 surfaces; `general.default_duration` and some compatibility flags persist but do not change Dislarp's motion. MessageLogger keeps unused `pick`/`pick_message` helpers.
- Live browser/network download, live FakeNitro APNG download/upload and real-mic/real-upload paths are not exercised in CI.

## 3.0.1-pre — 2026-12-23

Pre-release build after v2.0.1.

### Added

- Plugin registry, startup mapping, settings page, and verified plugin-pack fetch.
- Plugins: Message Logger, Translator, GIF Provider Switcher, Voice Messages, FakeNitro, FakeProfileThemes, SendStickersAsLinks, DirectFileDownload, and ClearURLs.
- Local rail folders, pins, animations, display plugins, and auto-translation core.
- Voice recorder widget and Ogg muxing support.
- Windows installer workflow with Inno Setup and Wine build support.

### Changed

- Per-channel Auto translation now shows results on messages.
- Better Chat Names formatting is used for channel names everywhere.
- Manual reorder, message translator hooks, and release path remap.
- Background image and video sources are validated and rendered.

### Fixed

- Background video decodes once and keeps its paused frame.
- Folder, pin, and sort refresh stay in step.
- Direct File Download saves bare CDN links.
- BMP, ICO, and CUR image decoding covered.
- Translator actions require consent.
- Tray update flag and update-check policy.
- Pinned DMs keep their pinned order.
- Rebrand links and package metadata fixed.

### Docs and build

- Added release records, packaging docs, and a free disk space section.
- Added ignore rules for release outputs and logs.
- Clippy and test fixes.
