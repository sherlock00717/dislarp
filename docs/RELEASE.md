# Release record — Windows x64 ZIP (2026-12-20)

Built from commit `f4751d4d8bc1e844cf8e5e66cfcb94bd1a624352` on branch
`wip/all-features`, with a clean tree (`git status --short` was empty before
and after the build) and no edits during the build.

Command (background, log in `/home/sherlock/dislarp-win-build.log`):

```bash
nix develop path:./nix#windows --command scripts/build-windows discord --no-installer
```

Result: `RC:0`; `Finished release profile in 4m 47s`; packaged 55.8 MiB.
(`scripts/build-windows` sets `DISLARP_RELEASE=1` and sources
`scripts/release-env`, which maps `$HOME=/home`, `$CARGO_HOME=/cargo`,
`$dislarp_root=/dislarp` and `$dislarp_root/target=/dislarp-target`.)

## Artifacts

| File | Size (bytes) | SHA-256 |
| --- | ---: | --- |
| `target/x86_64-pc-windows-msvc/release/dislarp.exe` | 131,608,576 | `1541bcdefce9cac8eb2d9e882d13119a21427c4e67e6561e6bf97cd0388d37a0` |
| `target/dist/discord/Dislarp-0.5.0-windows-x64.zip` | 58,474,602 | `ffe2a238a1e637af80c021c9da7a44a1b264bae2c7da12b7329416a56da9bcb9` |

`BUILD.json` inside the ZIP (version 0.5.0, flavour discord,
x86_64-pc-windows-msvc, rustc 1.100.1) records the exe SHA-256 above and does
not contain a commit field; the commit is `f4751d4d8bc1e844cf8e5e66cfcb94bd1a624352`.
Related: `Dislarp-0.5.0-source.zip` SHA-256
`29f2cda8d92f461c86851749ed1360844c7d01b481399968f80e6ceafcb96079`.

## ZIP contents (`unzip -l`, 1,047 files)

- `Dislarp-0.5.0-windows-x64/dislarp.exe` — 131,608,576 bytes
- `Dislarp-0.5.0-windows-x64/BUILD.json` — 854 bytes
- `Dislarp-0.5.0-windows-x64/README.txt` — 1,585 bytes
- `Dislarp-0.5.0-windows-x64/LICENSE.txt` — 35,149 bytes
- `Dislarp-0.5.0-windows-x64/SOURCE.txt` — 326 bytes
- `Dislarp-0.5.0-windows-x64/THIRD-PARTY.json` — 208,197 bytes
- `Dislarp-0.5.0-windows-x64/run-dislarp.cmd` — 111 bytes
- `Dislarp-0.5.0-windows-x64/licenses/...` — 1,040 license files
- **Icons:** no app icon image entries (`.ico`, `.png`, `.svg` from the app)
  in the ZIP; the app icon is embedded in `dislarp.exe`. The only
  icon-named entries are license files:
  `licenses/icons/ATTRIBUTION.md`, `licenses/icons/LICENSE`,
  `licenses/cursor-icon-1.2.0/...`.
- **Docs:** no `docs/` entries in the ZIP; only the top-level `README.txt`
  and `LICENSE.txt`, plus 27 `.md`/license files under `licenses/`.

## Path strings in `dislarp.exe` (`strings -a`)

| Pattern | Matches | Note |
| --- | ---: | --- |
| `/home/` | 0 | no home path |
| `/home/sherlock` | 0 | no user home path |
| `/home/sherlock/dislarp` (repo path) | 0 | no checkout path |
| `sherlock` | 8 | all are the public `sherlock00717` GitHub handle / app id, not a file path |
| `/nix/store` | 1 | part of the package-store-name detection string containing `/nix/store/Nix/`, not a path |
| `target/x86_64-pc-windows-msvc` | 1 | inside the remapped build-dir string below |
| `dislarp-target` | 1 | remapped target-dir string |
| `wgl_extra_bindings` | 1 | same build-dir string |

Remaining build-dir string:

```text
/dislarp-target/x86_64-pc-windows-msvc/release/build/glutin_wgl_sys/fc2639cc783976e0/out/wgl_extra_bindings.rs
```

The checkout path is gone; the target directory is remapped to
`/dislarp-target/...` and is still visible. Windows runtime was not tested
(no Windows machine here).

## Signing keys

- Public keys tracked in the repository (fingerprints in comment lines):
  `packaging/keys/stable.pub` (`DF6D1FFAAEC4807C`),
  `packaging/keys/stable-backup.pub` (`10C92A8EBBA3A31E`),
  `packaging/keys/nightly.pub` (`0C0E141A1B8E26B6`).
- The real private keys are outside the repository at
  `~/.minisign/dislarp-stable.key`, `~/.minisign/dislarp-stable-backup.key`
  and `~/.minisign/dislarp-nightly.key` (mode 600). They were not read,
  printed or changed for this record.
- `git ls-files` matches for key-like names: only
  `src/update/testdata/nightly.key` and `src/update/testdata/stable.key`.
  These are test-only fixtures (`src/update/testdata/sign`, used by
  `src/update/signature.rs` tests); release builds trust only
  `packaging/keys/*.pub`.
- `.gitignore` has no `.key` or `minisign` entries; private keys never sit
  inside the repository.
- ZIP check: no private key or `.key` files. The only key-like match from
  `unzip -l | grep -iE '\.key|private|minisign|secret'` is
  `Dislarp-0.5.0-windows-x64/licenses/minisign-verify-0.3.0/0-LICENSE`
  (a license text for the dependency).

### Add a passphrase (owner, interactive terminal, do not log it)

`minisign -C` changes the password of a secret key. Run it yourself in a
terminal; do not pass the passphrase on the command line or store it in a
file in the repository:

```bash
minisign -C -s ~/.minisign/dislarp-stable.key
minisign -C -s ~/.minisign/dislarp-stable-backup.key
```

(For an empty old password, press Enter, then type the new passphrase twice.)
Check that the key still signs and verifies:

```bash
printf 'passphrase check\n' > /tmp/dislarp-sign-check.txt
minisign -S -s ~/.minisign/dislarp-stable.key -m /tmp/dislarp-sign-check.txt
minisign -V -p packaging/keys/stable.pub -m /tmp/dislarp-sign-check.txt
rm -f /tmp/dislarp-sign-check.txt /tmp/dislarp-sign-check.txt.minisig
```

Nightly key: `.github/workflows/nightly.yml` runs
`minisign -S -W -s "$key"`, where `-W` means "no password prompt". It cannot
unlock a key that has a passphrase. Before adding a passphrase to
`~/.minisign/dislarp-nightly.key`, either change the workflow so the signing
step receives the passphrase on a tty (minisign asks interactively), or keep
the nightly key without a passphrase as the workflow comment says ("The key
has no password: the secret is what guards it") and protect the
`NIGHTLY_SIGNING_KEY` repository/environment secret. Never put the
passphrase or key in the repository.

### Offline backup of the private keys (owner)

1. Use an encrypted offline medium (for example an encrypted USB drive) and
   copy the three private keys with their permissions:
   ```bash
   umask 077
   cp -p ~/.minisign/dislarp-stable.key ~/.minisign/dislarp-stable-backup.key \
         ~/.minisign/dislarp-nightly.key /path/to/offline/medium/
   sync
   sha256sum ~/.minisign/dislarp-*.key /path/to/offline/medium/dislarp-*.key
   ```
   The sums for each key must match.
2. Keep the passphrase in a separate place from the backup (password manager
   or paper in a safe), not on the same medium.
3. Restore check on another machine: copy the key to `~/.minisign/` (mode
   600), then sign and verify a temp file with the matching tracked public
   key (`packaging/keys/stable-backup.pub` for the backup key).
4. Store the backup offline; do not commit any private key.

## Branding contact sheet

`assets/branding/contact-sheet.png` shows the 7 icon variants
(neon-synthwave, sakura-pink, mocha, aurora-green, ocean, sunset, monochrome)
at 16, 32 and 256 px.

## Free disk space

Step 2 commands (they freed about 195 G):

```bash
rm -rf ~/dislarp/target/debug ~/dislarp/target/fast ~/dislarp/target/x86_64-pc-windows-msvc
find ~/dislarp/target -type d -name incremental -prune -exec rm -rf {} \;
rm -f ~/check-*.log ~/mission-*.log $(find ~ -maxdepth 1 -name '*build*.log' -mtime +7) ~/dirty-changes.patch ~/dirty-status.txt
rm -rf /tmp/wine-test /tmp/wine-e2e /tmp/appimage_extracted_ccbc98418d74eadc97a83a50a42abf13 /tmp/nix-develop-* /tmp/nix-shell.*
```

Step 3 command (it freed 7.0 GiB):

```bash
nix-collect-garbage -d
```

Kept: `~/.cache/cargo` (absent), `~/.cache/cargo-xwin` (999 M, kept because under 5 G), and `~/dislarp/.local/windows/skia-static-production` (550 M, kept because under 10 G).
