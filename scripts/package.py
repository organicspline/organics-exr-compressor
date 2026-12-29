#!/usr/bin/env python3
"""Puts a finished build into the zip that people download.

    python3 scripts/package.py OUTPUT_FOLDER PROGRAM

macOS: PROGRAM becomes an app with an ad-hoc signature. Windows: the exe stays as it is.
Both get the license texts. Run it on the system that the program is for.
"""

import plistlib
import shutil
import subprocess
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
NAME = "organics-exr-compressor"
TITLE = "Organics EXR Compressor"


def mac_app(folder, program, version):
    app = folder / f"{TITLE}.app"
    contents = app / "Contents"
    (contents / "MacOS").mkdir(parents=True)
    (contents / "Resources").mkdir()
    shutil.copy2(program, contents / "MacOS" / NAME)
    shutil.copy2(ROOT / "assets/icon.icns", contents / "Resources/icon.icns")
    info = {
        "CFBundleIdentifier": "io.github.organicspline.exr-compressor",
        "CFBundleName": TITLE,
        "CFBundleDisplayName": TITLE,
        "CFBundleExecutable": NAME,
        "CFBundleIconFile": "icon",
        "CFBundlePackageType": "APPL",
        # The folder dialog of macOS then speaks the language of the system.
        "CFBundleLocalizations": ["en", "de", "es"],
        "CFBundleDevelopmentRegion": "en",
        "CFBundleInfoDictionaryVersion": "6.0",
        "CFBundleShortVersionString": version,
        "CFBundleVersion": version,
        "LSMinimumSystemVersion": "11.0",
        "LSApplicationCategoryType": "public.app-category.graphics-design",
        "NSHighResolutionCapable": True,
        "NSHumanReadableCopyright": (ROOT / "NOTICE").read_text().splitlines()[1],
    }
    (contents / "Info.plist").write_bytes(plistlib.dumps(info))
    # "-" signs without a certificate. Apple silicon starts nothing without a signature.
    subprocess.run(["codesign", "--force", "--sign", "-", app], check=True)
    subprocess.run(["codesign", "--verify", "--strict", app], check=True)


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    out, program = Path(sys.argv[1]).resolve(), Path(sys.argv[2])
    version = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))["package"]["version"]
    system = {"darwin": "macos", "win32": "windows-x64"}[sys.platform]
    base = f"{NAME}-{version}"
    if (out / base).exists():
        sys.exit(f"{out / base} already exists")
    folder = out / base
    folder.mkdir(parents=True)
    for text in ["LICENSE", "NOTICE", "THIRD_PARTY_NOTICES.md"]:
        shutil.copy2(ROOT / text, folder)
    if system == "macos":
        mac_app(folder, program, version)
    else:
        # The exe must start on a computer without the Visual C++ Redistributable.
        if b"vcruntime" in program.read_bytes().lower():
            sys.exit("The exe needs vcruntime. Was it built without .cargo/config.toml?")
        shutil.copy2(program, folder)
    print(shutil.make_archive(str(out / f"{base}-{system}"), "zip", out, base))


if __name__ == "__main__":
    main()
