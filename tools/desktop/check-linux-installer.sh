#!/bin/bash
set -euo pipefail
# The genuine release installer verifies the downloaded bytes; only the HTTP transport is replaced here.
out=$1
testroot=$(mktemp -d); trap 'rm -rf "$testroot"' EXIT
mkdir -p "$testroot/tools" "$testroot/player home"
cat > "$testroot/tools/curl" <<'SH'
#!/bin/sh
while [ "$1" != "--output" ]; do shift; done
dest=$2; url=$3
cp "$ANTHILL_TEST_FILES/${url##*/}" "$dest"
SH
chmod 755 "$testroot/tools/curl"
export PATH="$testroot/tools:$PATH" HOME="$testroot/player home" ANTHILL_TEST_FILES="$out"
installer="$out/Aardvarkland-Anthill-Linux.sh"
sh "$installer" --portable
game="$HOME/.local/bin/aardvarkland-anthill"
export AARDVARKLAND_SAVE_DIR="$HOME/.local/share/aardvarkland-anthill"
"$game" --check-save
profile="$HOME/.local/share/aardvarkland-anthill/campaign-v1.txt"
before=$(sha256sum "$profile")
sh "$installer" --portable
test "$before" = "$(sha256sum "$profile")"
mkdir "$testroot/corrupt"
echo truncated > "$testroot/corrupt/Anthill-Linux-x64.tar.gz"
if ANTHILL_TEST_FILES="$testroot/corrupt" sh "$installer" --portable; then exit 1; fi
"$game" --check-combat
sh "$installer" --uninstall
test ! -e "$game"
test "$before" = "$(sha256sum "$profile")"
