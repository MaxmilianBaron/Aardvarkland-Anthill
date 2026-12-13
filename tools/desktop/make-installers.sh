#!/bin/sh
set -eu
# Run with Python 3.11+ and i686 MinGW-w64 (MSVCRT); input is the verified package directory.
dist=$(realpath "$1")
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
python3 tools/desktop/prepare-installers.py "$dist" --header "$work/setup-payloads.h"
i686-w64-mingw32-windres -i assets/anthill.rc -O coff -o "$work/icon.o"
i686-w64-mingw32-gcc -Os -static -municode -mwindows -Wall -Werror -I"$work" tools/desktop/windows-bootstrap.c "$work/icon.o" \
    -lwinhttp -ladvapi32 -lcomctl32 -lshell32 -lole32 -luuid -luser32 \
    -Wl,--major-subsystem-version,6,--minor-subsystem-version,1 -s -o "$dist/Aardvarkland-Anthill-Setup.exe"
python3 tools/desktop/check-pe.py "$dist/Aardvarkland-Anthill-Setup.exe" x86 --win7
