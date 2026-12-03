"""Pin release assets into the Linux installer and the Windows downloader header."""
import argparse
import hashlib
import pathlib
import re

parser = argparse.ArgumentParser()
parser.add_argument("directory", type=pathlib.Path)
parser.add_argument("--header", type=pathlib.Path, required=True)
args = parser.parse_args()
out = args.directory
tag = "v" + re.search(r'^version = "([0-9]+\.[0-9]+\.[0-9]+)"', pathlib.Path("Cargo.toml").read_text(), re.M)[1]

def digest(path):
    with path.open("rb") as fp:
        return hashlib.file_digest(fp, "sha256").hexdigest()

header = ["#pragma once", "typedef struct { const wchar_t *name; DWORD size; BYTE sha256[32]; } Payload;",
          f'static const wchar_t *release_tag = L"{tag}";']
for arch in ["x86", "x64", "arm64", "win7-x86", "win7-x64"]:
    file = out / f"Anthill-Setup-{arch}.exe"
    sha = ", ".join(f"0x{x:02x}" for x in bytes.fromhex(digest(file)))
    header.append(f'static const Payload payload_{arch.replace("-", "_")} = {{L"{file.name}", {file.stat().st_size}, {{{sha}}}}};')
args.header.parent.mkdir(parents=True, exist_ok=True)
args.header.write_text("\n".join(header) + "\n", encoding="utf-8", newline="\n")
hashes = []
for arch in ["x86", "x64", "arm64", "armhf"]:
    for kind in ["deb", "rpm", "tar.gz"]:
        file = out / f"Anthill-Linux-{arch}.{kind}"
        hashes.append(f'    {file.name}) digest={digest(file)};;')
script = pathlib.Path("tools/desktop/linux-installer.sh.in").read_text(encoding="utf-8")
installer = out / "Aardvarkland-Anthill-Linux.sh"
installer.write_text(script.replace("@TAG@", tag).replace("@HASHES@", "\n".join(hashes)), encoding="utf-8", newline="\n")
installer.chmod(0o755)
