#!/usr/bin/env python3
"""Package the Linux release for Debian and its derivatives: the AppImage's
binary, desktop file, icons, metainfo and notices as a .deb. Run it after
scripts/build-appimage, or name an AppImage: `scripts/package-deb [APPIMAGE]`.
The package goes beside the AppImage and into its SHA256SUMS.txt.

scripts/package-deb runs it with dpkg-deb from the development shell's nixpkgs.
"""

import argparse
import hashlib
import shutil
import subprocess
import tempfile
from pathlib import Path

from release_package import (
    DESCRIPTION,
    HOMEPAGE,
    MAINTAINER,
    SUMMARY,
    install_tree,
    packaging_version,
    release_appimage,
    unpack_appimage,
    update_checksums,
)

# Debian's name for each architecture the release builds for.
ARCHITECTURES = {"x86_64": "amd64", "aarch64": "arm64"}
# What the binary links, as packaging/arch/PKGBUILD's depends names it, and the
# libraries it loads at runtime. libc6's floor is the one nix/appimage.nix
# builds against. libglib2.0-0t64 and libasound2t64 are Debian 13's and
# Ubuntu 24.04's names for the time_t-transition packages; Debian 12 has
# libglib2.0-0 and libasound2.
DEPENDS = (
    "libc6 (>= 2.39), libgcc-s1, libstdc++6, libglib2.0-0t64 | libglib2.0-0, "
    "libpulse0, libasound2t64 | libasound2, libwayland-client0, libxkbcommon0, "
    "libx11-6, libxcb1, libxcursor1, libxi6, libxkbcommon-x11-0, hicolor-icon-theme"
)
# The GPU, screen-sharing and encoding libraries the binary loads at runtime
# (packaging/arch/PKGBUILD's optdepends). It runs without them.
RECOMMENDS = (
    "libvulkan1, libegl1, pipewire, libdrm2, libgbm1, libxcomposite1, "
    "libxdamage1, libxext6, libxfixes3, libxrandr2, libva2, mesa-vulkan-drivers"
)
COPYRIGHT = """\
Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/
Upstream-Name: Dislarp
Source: https://github.com/sherlock00717/dislarp

Files: *
Copyright: Dislarp contributors
License: GPL-3.0-or-later

License: GPL-3.0-or-later
 On Debian systems, the complete text of the GNU General Public License
 version 3 can be found in "/usr/share/common-licenses/GPL-3".
"""


def md5sums(root):
    """DEBIAN/md5sums: the MD5 of every file the package installs, each path
    relative to / as dpkg -V reads them; DEBIAN/ is the control area, not
    installed, and symlinks and directories are left out."""
    lines = []
    for path in sorted(root.rglob("*")):
        relative = path.relative_to(root)
        if relative.parts[0] == "DEBIAN" or path.is_symlink() or not path.is_file():
            continue
        with path.open("rb") as stream:
            sums = hashlib.file_digest(stream, "md5").hexdigest()
        lines.append(f"{sums}  {relative.as_posix()}")
    return "\n".join(lines) + "\n"


def installed_size(root):
    """Installed-Size in KiB, as du -k counts: a file rounded up to a KiB and
    never under 4, a directory 4, a symlink 1."""
    total = 0
    for path in root.rglob("*"):
        if path.is_symlink():
            total += 1
        elif path.is_dir():
            total += 4
        else:
            total += max(4, -(-path.stat().st_size // 1024))
    return total


def control_file(version, architecture, root):
    extended = "".join(
        f" {line}\n" if line else " .\n" for line in DESCRIPTION.splitlines()
    )
    return (
        "Package: dislarp\n"
        f"Version: {packaging_version(version)}\n"
        f"Architecture: {ARCHITECTURES[architecture]}\n"
        f"Maintainer: {MAINTAINER}\n"
        f"Installed-Size: {installed_size(root / 'usr')}\n"
        f"Depends: {DEPENDS}\n"
        f"Recommends: {RECOMMENDS}\n"
        "Section: net\n"
        "Priority: optional\n"
        f"Homepage: {HOMEPAGE}\n"
        f"Description: {SUMMARY}\n{extended}"
    )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "appimage",
        nargs="?",
        type=Path,
        help="default: the AppImage of Cargo.toml's version",
    )
    args = parser.parse_args()
    appimage, version, architecture = release_appimage(args.appimage)
    output = appimage.parent
    package = output / f"dislarp_{packaging_version(version)}_{ARCHITECTURES[architecture]}.deb"

    with tempfile.TemporaryDirectory(prefix="dislarp-deb-") as temporary:
        temporary = Path(temporary)
        appdir = unpack_appimage(appimage, temporary)
        root = temporary / "package"
        (root / "DEBIAN").mkdir(parents=True)
        shutil.copytree(appdir / "usr", root / "usr", symlinks=True)
        # A distribution reads its notices from copyright, beside the LICENSE
        # the other packages carry.
        (root / "usr/share/doc/dislarp/copyright").write_text(COPYRIGHT, encoding="utf-8")
        install_tree(root / "usr")
        (root / "DEBIAN/control").write_text(
            control_file(version, architecture, root), encoding="utf-8"
        )
        (root / "DEBIAN/md5sums").write_text(md5sums(root), encoding="utf-8")

        # dpkg-deb takes the ownership from --root-owner-group, so the package
        # is root's wherever it is built.
        built = temporary / package.name
        subprocess.run(
            ["dpkg-deb", "--root-owner-group", "--build", root, built],
            check=True,
            timeout=600,
        )
        # What the package installs must run: unpack it as dpkg would and smoke
        # test the binary, the way package-linux.py tests the AppImage.
        installed = temporary / "installed"
        subprocess.run(["dpkg-deb", "--extract", built, installed], check=True, timeout=600)
        subprocess.run([installed / "usr/bin/dislarp", "--smoke-test"], check=True, timeout=300)
        shutil.move(built, package)

    update_checksums(output, [package])
    print(f"Packaged {package} ({package.stat().st_size / 1024 / 1024:.1f} MiB)")


if __name__ == "__main__":
    main()
