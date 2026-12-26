---
name: dislarp
description: Dislarp desktop client development rules, UI conventions, build/test/install workflow.
---

# Dislarp project skill

Repo: `/home/sherlock/dislarp` (working branch `wip/all-features`). Read `AGENTS.md` first.

## Build, test, verify

- Fast checks: `cargo check --profile fast -p dislarp-core --lib`, `cargo check --profile fast -p dislarp-iced --lib`, targeted `cargo test --profile fast -p <crate> --lib <filter>`.
- Full gate before shipping: `cargo test --profile fast --workspace`, `cargo clippy --profile fast --workspace --all-targets`, `cargo fmt --check`, `python3 scripts/check-doc-links`.
- Release AppImage: `PATH=/nix/var/nix/profiles/default/bin:$PATH scripts/build-appimage` (15–25 min, run background + notify). Every new source file must be `git add`-ed first; Nix flakes ignore untracked files. Kill running Dislarp first if packaging reports `Text file busy`.
- Install outputs: `~/Applications/Dislarp.AppImage` and `~/.local/bin/dislarp`; launch with `--preview` if the signed-in window restores hidden, get geometry from `hyprctl clients`, screenshot with `WAYLAND_DISPLAY=wayland-1 grim -g "X,Y WxH"`.
- Never ask for or record credentials. Update installs remain minisign-signature-gated; do not push to GitHub without cause.

## UI conventions

- Never style one-off `iced::widget::button(text(...))` buttons in settings pages. Use the shared `crate::controls::action(theme, label, Kind::Primary|Plain|Ghost|Danger|Success, message)` / `form::` helpers so size, font, radius, theme paint and hover match the rest of the UI. Match the Kind used by neighbouring controls; do not use a bare/default iced button.
- Use `form::title`, `form::heading`, `form::note`, `form::group`, `form::card`, `form::beside`, form fields/dropdowns/switches. Keep spacing/padding like adjacent settings pages.
- Plugin settings open from `Settings > Plugins` as per-plugin detail windows (modal/sub-window), not one giant flat page; cards use the same shared controls.
- Built-in themes: default is Catppuccin Macchiato; Yap is removed from the theme list/user default.
- Background image and video are mutually exclusive; only one can be active at once.

## Plugins

- Built-in plugins must be faithful 1:1 behaviour copies of their upstream Vencord/BetterDiscord originals, keyless by default where the original is. Preserve defaults/option labels/edge cases. No dead toggles: every setting needs a production reader; label or remove upstream-compatibility-only options honestly.
- BetterAnimations must actually animate its surfaces (chat/channel open-close, sidebars, messages, menus, tooltips, popouts, settings/modals/backdrop, rail), not just store settings. Use upstream source at `~/.hermes/cache/scratch/plugins/raw/BetterAnimations.plugin.js`.
- No cross-plugin `enabled()` ORs.

## Keybinds

- One consolidated keybind list per category; no duplicate sections for the same actions. Global/custom keybinds stay separate from built-in window shortcuts.
