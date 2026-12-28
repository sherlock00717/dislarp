# <img src="assets/icons/app/icon.svg" width="52" height="52" alt="Dislarp icon"> Dislarp

**A native Discord client for Windows and Linux.** Chat, voice, video and screen sharing in one Rust window, with no embedded browser.

[![Current pre-release](https://img.shields.io/github/v/release/sherlock00717/dislarp?include_prereleases&label=pre-release&color=f0b232)](https://github.com/sherlock00717/dislarp/releases/tag/v3.1.0-pre)
[![License](https://img.shields.io/github/license/sherlock00717/dislarp?color=blue)](LICENSE)

[Download](#download) · [Features](#features) · [Plugins](#built-in-plugins) · [Documentation](#building-and-documentation) · [Community](#community-and-support)

## Overview

Dislarp talks to Discord directly and draws its interface with [iced](https://iced.rs). There is no Electron shell, no Chromium and no web wrapper: the message list, voice engine, media pipeline and settings are native code.

Sign-in uses a QR code scanned from Discord's mobile app, so your password never passes through Dislarp. Accounts are linked without a Dislarp account or service in the middle.

On the reference machine used for the October 2026 measurements, Dislarp used **24 MB of RAM while idle** and opened in **0.14 s**. The same machine measured 724 MB idle for Vesktop, an Electron-based Discord client, and Discord's own desktop app took 8 s to show the message view. See the [measurement notes](docs/measurements/README.md) for hardware, workloads and method.

## A look inside

<table>
  <tr>
    <td width="50%"><img src="assets/images/features/voice.webp" alt="A voice channel with participants, cameras and a Go Live stream"></td>
    <td width="50%"><img src="assets/images/features/gif-picker.webp" alt="The GIF picker open on its saved favorites"></td>
  </tr>
  <tr>
    <td>Voice channels, calls, cameras and Go Live.</td>
    <td>A GIF picker that opens on locally saved favorites.</td>
  </tr>
  <tr>
    <td><img src="assets/images/features/forum.webp" alt="A forum shown as cards beside an open post"></td>
    <td><img src="assets/images/features/themes.webp" alt="The same channel shown in several built-in themes"></td>
  </tr>
  <tr>
    <td>Forums as browsable cards, with posts open beside the list.</td>
    <td>Themes change the whole window immediately.</td>
  </tr>
</table>

## Features

- **Messaging:** Send, reply, edit, react, pin, forward, mark unread, copy links and attach files. Markdown, embeds, custom emoji, stickers, spoilers and voice messages are supported, along with bot buttons, dropdowns and forms, and slash commands with autocomplete. Start threads from messages or read them beside their channel, and search a server using Discord's filters.
- **Forums, polls and favorites:** Browse forum posts as cards with tags and previews, create posts and open them beside the list. Vote in polls, create your own and end them early. Discord's Favorites, including categories and order, appear in the server rail and stay in sync with your Discord account.
- **Calls and streaming:** Join voice channels and DM calls with mute, deafen, per-person volume, noise suppression, echo removal, a tunable voice gate and push-to-talk. Go live, watch multiple streams at once, use your camera and the soundboard, and keep a call connected while reading other channels. Keybinds for mute, deafen and push-to-mute work from any application.
- **Servers and moderation:** Server Settings covers roles, emoji, stickers, bans, the audit log and the pages your permissions allow. Create and edit channels, categories, invites and roles; change nicknames, time out, kick and ban; move, server-mute and server-deafen people in voice; open scheduled events and manage your server profile.
- **Friends, profiles and accounts:** Manage friend requests, nicknames, notes and custom statuses; block, ignore and review message requests. Profiles show badges, server tags, avatar decorations, nameplates, name styles, effects and frames, plus Rich Presence, Spotify listening and detected games. Link several Discord accounts and switch between them from the account card.
- **Notifications and sounds:** Notification behavior follows Discord's own settings, including per-channel, per-category and per-server muting. The inbox collects unread channels and recent mentions, and six soft sound sets cover joins, leaves, mutes and messages.
- **Personalization:** Twenty-seven built-in themes, with Catppuccin Macchiato as the default. Build custom themes in a live editor, add an image or video background, change keybinds, and enable the built-in plugins you want one at a time.

### Not in this release

- Activities.
- Creating and editing server folders. Existing folders still appear.
- In-app captcha solving. When Discord challenges a link or join, Dislarp opens the challenge in your browser.
- macOS builds.
- Vencord and BetterDiscord plugins, which need a JavaScript runtime. Dislarp's own plugins are native.
- Matrix support. It remains available in source builds, while official release builds are Discord-only.

## Built-in plugins

Fourteen optional plugins ship inside Dislarp and are enabled individually under **Settings → Plugins**:

**ClearURLs**, **Direct File Download**, **Message Logger**, **Voice Messages**, **Translator**, **GIF Provider Switcher**, **Send Stickers As Links**, **Staff Tag**, **Embed More Images**, **Better Chat Names**, **FakeNitro**, **Fake Profile Themes**, **BetterAnimations** and **ReadAllNotificationsButton**.

They are native implementations, not Vencord or BetterDiscord extensions. Google translation works without a key; other translation engines ask for your own API credentials.

## Download

The current pre-release is **Dislarp 3.1.007 prebuild hotfix** ([`v3.1.0-pre`](https://github.com/sherlock00717/dislarp/releases/tag/v3.1.0-pre)). It ships for Windows x64 and Linux x86_64. Every file is also listed on the [release page](https://github.com/sherlock00717/dislarp/releases/tag/v3.1.0-pre) with SHA-256 checksums and a minisign signature.

| Platform | Package | Install |
| --- | --- | --- |
| Windows 10/11 x64 | [`Dislarp-3.1.0-pre-windows-x64-setup.exe`](https://github.com/sherlock00717/dislarp/releases/download/v3.1.0-pre/Dislarp-3.1.0-pre-windows-x64-setup.exe) | Run the installer. It installs for the current user without an administrator prompt. Until the installer is code-signed, SmartScreen may ask you to choose **More info → Run anyway**. |
| Windows x64, portable | [`Dislarp-3.1.0-pre-windows-x64.zip`](https://github.com/sherlock00717/dislarp/releases/download/v3.1.0-pre/Dislarp-3.1.0-pre-windows-x64.zip) | Extract the ZIP and run `dislarp.exe`. |
| Linux x86_64 | [`Dislarp-3.1.0-pre-x86_64.AppImage`](https://github.com/sherlock00717/dislarp/releases/download/v3.1.0-pre/Dislarp-3.1.0-pre-x86_64.AppImage) | Needs glibc 2.39 or newer. Make it executable and run it; it adds itself to the app menu. |
| Arch Linux | [`dislarp-3.1.0pre-1-x86_64.pkg.tar.zst`](https://github.com/sherlock00717/dislarp/releases/download/v3.1.0-pre/dislarp-3.1.0pre-1-x86_64.pkg.tar.zst) | `sudo pacman -U ./dislarp-3.1.0pre-1-x86_64.pkg.tar.zst` |
| Debian / Ubuntu | [`dislarp_3.1.0.pre_amd64.deb`](https://github.com/sherlock00717/dislarp/releases/download/v3.1.0-pre/dislarp_3.1.0.pre_amd64.deb) | `sudo apt install ./dislarp_3.1.0.pre_amd64.deb` |
| Fedora / openSUSE | [`dislarp-3.1.0.pre-1.x86_64.rpm`](https://github.com/sherlock00717/dislarp/releases/download/v3.1.0-pre/dislarp-3.1.0.pre-1.x86_64.rpm) | `sudo dnf install ./dislarp-3.1.0.pre-1.x86_64.rpm` |

With Nix, build the tagged release directly:

```sh
nix profile add github:sherlock00717/dislarp/v3.1.0-pre#dislarp
```

The Nix install compiles from source and can take several minutes.

### First launch

Scan the QR code with Discord on your phone under **Settings → Scan QR Code** and approve the login there. On Windows, the installer also enables start-at-login and keeps Dislarp in the tray so messages and calls arrive; both can be changed later in **Settings → Advanced** or during installation.

### Updates and other builds

Turn on **Check for updates** under **Settings → About**. The Windows installer build and the AppImage can download and install signed updates with **Update and restart**; updates are accepted only when signed with Dislarp's minisign key. Portable ZIPs and distro packages are updated through their own install path.

Development builds are published on the [releases page](https://github.com/sherlock00717/dislarp/releases) as pre-releases. The exact architectures and packages in each build are listed on its release page; the current 3.1.007 release is x64/x86_64 only. ARM64 builds appear when the nightly workflow publishes them.

## Privacy and account safety

Dislarp has no backend service of its own. Messages travel between your computer and Discord.

- Login tokens stay in your operating system's credential store and are sent only to Discord. Unlinking deletes the stored token and signs out the session created by the QR code.
- Dislarp sends no analytics or crash reports. If you enable update checks, it makes one request to GitHub that contains no account information.
- Images and GIFs load from the hosts they are served from, such as Discord or Tenor.
- Dislarp is an unofficial third-party client. Discord's Terms of Service prohibit third-party clients and automated or self-bot accounts, so use is at your own risk. The client performs only actions you trigger and respects the same rate limits as Discord's own apps. If losing your account would be unacceptable, do not use a third-party client. The app repeats this warning before QR sign-in.

## Building and documentation

Windows builds require Visual Studio C++ build tools, a Windows SDK, LLVM/Clang and NASM. Linux uses the pinned Nix environment, or rustup with the packages listed in the Arch PKGBUILD. Start with [Building](docs/building.md); contribution checks and commit conventions are in [Contributing](CONTRIBUTING.md).

| Document | Contents |
| --- | --- |
| [Building](docs/building.md) | Toolchains, Cargo features, checks and release builds |
| [Contributing](CONTRIBUTING.md) | Pull request requirements, tests, memory checks and style |
| [Architecture](docs/architecture.md) | How `dislarp-core` and the window fit together |
| [Discord](docs/discord/README.md) | Feature coverage, the Discord plan and the fake test server |
| [Voice](docs/voice.md) | Calls, audio devices and processing |
| [Measurements](docs/measurements/README.md) | How memory, CPU and startup numbers are measured |
| [Development](docs/development.md) | Preview mode, local test services and voice tests |
| [Windows](docs/windows-beta.md) | Packaging, installer details and Windows checks |

## Community and support

Dislarp is a beta used daily by its author, but rough edges remain. Report bugs or request features on [GitHub Issues](https://github.com/sherlock00717/dislarp/issues), or join the [Dislarp Discord server](https://discord.gg/9sBGzAZxe) to ask questions and follow development.

## License

Dislarp is free software licensed under the [GNU General Public License](LICENSE), version 3 or later. See [NOTICE](NOTICE) for third-party components and credited plugin authors. Builds with Matrix also include MatrixRTC libraries under the AGPL.

Dislarp is not affiliated with or endorsed by Discord Inc. Discord is a trademark of Discord Inc.
