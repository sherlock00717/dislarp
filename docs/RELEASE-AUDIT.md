# Release URL, signing-key and icon audit

## Active URLs in scripts, nix, installer and PKGBUILD

A search for `yapfast` in `scripts`, `nix`, `packaging` and `.github`
returns no hits. Active addresses point to Dislarp or to the dependencies
the build uses:

- `packaging/windows/dislarp.iss`: publisher, support and updates URLs are
  `https://github.com/sherlock00717/dislarp` (and `/issues`, `/releases`).
- `packaging/arch/PKGBUILD`: maintainer and `url` are
  `https://github.com/sherlock00717/dislarp`; `source` is
  `git+https://github.com/sherlock00717/dislarp.git#tag=v$pkgver`, plus the
  pinned LiveKit WebRTC archive.
- `nix/flake.nix`: the Windows shell fetches the pinned LiveKit WebRTC
  archive from `github.com/livekit/rust-sdks`; no Yapfast URL is present.

## Signing keys

Finding before this check: `packaging/keys/stable.pub`,
`stable-backup.pub` and `nightly.pub` were byte-identical to
`origin/upstream` (`upstream/main`, the Yapfast fork parent). That reused
Yapfast's keys and was not acceptable.

Fix: all three public keys were replaced with fresh Dislarp minisign keys.
Their public fingerprints in the comment lines are:

- `stable.pub`: `DF6D1FFAAEC4807C`
- `stable-backup.pub`: `10C92A8EBBA3A31E`
- `nightly.pub`: `0C0E141A1B8E26B6`

The matching private keys were written outside the repository to
`~/.minisign/dislarp-stable.key`, `~/.minisign/dislarp-stable-backup.key`
and `~/.minisign/dislarp-nightly.key` (mode 600, folder mode 700). They were
generated without a passphrase because this machine has no interactive
terminal; the owner must protect the stable and backup keys, keep the backup
offline, and put the nightly secret key into the repository's
`NIGHTLY_SIGNING_KEY` secret. `scripts/sign-release` signs with the stable
key (or `DISLARP_SIGNING_KEY` for the backup) and checks against both public
stable keys. The keys in `src/update/testdata` are test-only fixtures and are
not trusted by a release build; only `packaging/keys/*.pub` are compiled in
(`src/update/signature.rs`).

## 16 px icons

Rendered from the source SVGs with `scripts/render-branding.sh` and viewed
at 16x16:

- `assets/branding/variants/*/simplified-16.png`: all seven variants show a
  legible cat face. Each has a rounded head, two pointed ears, two dark eyes
  and a small nose/mouth, in the variant colour (green, brown, gray,
  purple/magenta, blue, pink, orange/brown). This is the art the runtime uses
  for variant icons at small sizes (`src/icon.rs` includes each variant's
  `simplified.svg`).
- `render-16.png` from the full `icon.svg`: a noisy mosaic of purple, cyan
  and magenta pixels; the cat is not recognizable at 16 px.

Fix: the 16 px frames now use the simplified cat face. `src/icon.rs` uses
`simplified.svg` for window and tray icons of 16 px or less (default, theme
and variant icons); `scripts/render-branding.sh` and
`scripts/make-windows-icon` render every 16 px frame from `simplified.svg`.
The seven variants' `render-16.png` and `icon.ico` and
`assets/icons/app/dislarp.ico` were rendered again. The test
`the_16_px_icon_uses_the_simplified_cat_face` passes. A visual check of the
window and tray icons on a real desktop is still listed in
`docs/MANUAL-TEST.md`.

Result: every 16 px frame uses the simplified cat face; larger frames keep
the full art.
