# Changelog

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
