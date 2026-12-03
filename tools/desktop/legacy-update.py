"""Build transition archives consumed by Windows launchers through v0.1.18."""

import argparse
import copy
from pathlib import Path
from zipfile import ZipFile

MEMBERS = {"Aardvarkland.exe", "Aardvarkland-Launcher.exe", "VERSION.txt", "LICENSE.txt", "START-HERE.txt"}


def make_archive(directory, suffix):
    source = directory / f"Aardvarkland-Anthill-Windows{suffix}.zip"
    target = directory / f"Aardvarkland-Demo-Windows{suffix}.zip"
    staged = target.with_suffix(".tmp")
    with ZipFile(source) as game:
        if len(game.infolist()) != len(MEMBERS) or set(game.namelist()) != MEMBERS:
            raise ValueError(f"Unexpected Windows package contents: {source.name}")
        if game.read("VERSION.txt").strip() != b"v0.1.19":
            raise ValueError("This bridge is for the v0.1.19 release")
        try:
            with ZipFile(staged, "w") as out:
                for original in game.infolist():
                    info = copy.copy(original)
                    if info.filename == "VERSION.txt":
                        info.filename = "DEMO-VERSION.txt"
                    out.writestr(info, game.read(original))
            staged.replace(target)
        finally:
            staged.unlink(missing_ok=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    args = parser.parse_args()
    for suffix in ("", "-x86", "-arm64", "-win7-x86", "-win7-x64"):
        make_archive(args.directory, suffix)
