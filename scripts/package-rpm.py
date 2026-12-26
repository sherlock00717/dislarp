#!/usr/bin/env python3
"""Package the Linux release for RPM-based distributions: the AppImage's
binary, desktop file, icons, metainfo and notices as a .rpm. Fedora, openSUSE
and their derivatives install it. Run it after scripts/build-appimage, or name
an AppImage: `scripts/package-rpm [APPIMAGE]`. The package goes beside the
AppImage and into its SHA256SUMS.txt.

scripts/package-rpm runs it with rpmbuild and cpio from the development shell's
nixpkgs.
"""

import argparse
import datetime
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

# The spec's %files, as the AppDir lays them out.
FILES = (
    "/usr/bin/dislarp",
    "/usr/share/applications/io.github.sherlock00717.dislarp.desktop",
    "/usr/share/icons/hicolor/scalable/apps/io.github.sherlock00717.dislarp.svg",
    "/usr/share/metainfo/io.github.sherlock00717.dislarp.metainfo.xml",
    "/usr/share/doc/dislarp",
)
DAYS = ("Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun")
MONTHS = (
    "Jan",
    "Feb",
    "Mar",
    "Apr",
    "May",
    "Jun",
    "Jul",
    "Aug",
    "Sep",
    "Oct",
    "Nov",
    "Dec",
)


def changelog_date(moment):
    """rpm's changelog dates are English whatever the locale, as
    `rpm --changelog` prints them: `Sat Dec 26 2026`."""
    return f"{DAYS[moment.weekday()]} {MONTHS[moment.month - 1]} {moment.day} {moment.year}"


def spec(version, architecture, moment):
    files = "\n".join(FILES)
    return f"""\
# The binary is the AppImage's, built by nix/appimage.nix; nothing is built or
# stripped here.
%global debug_package %{{nil}}
%global __os_install_post %{{nil}}

Name: dislarp
Version: {packaging_version(version)}
Release: 1
Summary: {SUMMARY}
License: GPL-3.0-or-later
URL: {HOMEPAGE}
BuildArch: {architecture}

%description
{DESCRIPTION}

%install
mkdir -p "%{{buildroot}}"
cp -a "%{{dislarp_appdir}}/usr" "%{{buildroot}}/"

%files
{files}

%changelog
* {changelog_date(moment)} {MAINTAINER} - {packaging_version(version)}-1
- Release {version}
"""


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "appimage", nargs="?", type=Path, help="default: the AppImage of Cargo.toml's version"
    )
    args = parser.parse_args()
    appimage, version, architecture = release_appimage(args.appimage)
    if architecture not in ("x86_64", "aarch64"):
        raise SystemExit(f"no RPM architecture for {architecture}")
    output = appimage.parent
    moment = datetime.datetime.now()

    with tempfile.TemporaryDirectory(prefix="dislarp-rpm-") as temporary:
        temporary = Path(temporary)
        appdir = unpack_appimage(appimage, temporary / "appimage")
        install_tree(appdir / "usr")
        topdir = temporary / "rpmbuild"
        for directory in ("BUILD", "RPMS", "SOURCES", "SPECS", "SRPMS"):
            (topdir / directory).mkdir(parents=True)
        written = topdir / "SPECS/dislarp.spec"
        written.write_text(spec(version, architecture, moment), encoding="utf-8")

        subprocess.run(
            [
                "rpmbuild",
                "-bb",
                "--define",
                f"_topdir {topdir}",
                "--define",
                f"dislarp_appdir {appdir}",
                str(written),
            ],
            check=True,
            timeout=900,
        )
        built = next((topdir / "RPMS").glob(f"*/dislarp-{packaging_version(version)}-1.*.rpm"))
        package = output / built.name
        # What the package installs must run: unpack it as rpm would and smoke
        # test the binary, the way package-linux.py tests the AppImage.
        installed = temporary / "installed"
        installed.mkdir()
        with subprocess.Popen(["rpm2cpio", built], stdout=subprocess.PIPE) as archive:
            subprocess.run(
                ["cpio", "-idmu", "--quiet"],
                stdin=archive.stdout,
                cwd=installed,
                check=True,
                timeout=600,
            )
        subprocess.run([installed / "usr/bin/dislarp", "--smoke-test"], check=True, timeout=300)
        shutil.move(built, package)

    update_checksums(output, [package])
    print(f"Packaged {package} ({package.stat().st_size / 1024 / 1024:.1f} MiB)")


if __name__ == "__main__":
    main()
