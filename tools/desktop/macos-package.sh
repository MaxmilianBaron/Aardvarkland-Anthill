#!/bin/sh
set -eu
# Run on a Mac with the two already-tested native game executables.
intel=$1; silicon=$2; out=$3
version=$(sed -n 's/^version = "\([0-9.]*\)"/\1/p' Cargo.toml)
mkdir -p "$out"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
app="$tmp/image/Aardvarkland Anthill.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
python3 tools/desktop/icon.py "$app/Contents/Resources/Anthill.icns"
cp LICENSE.txt "$app/Contents/Resources/LICENSE.txt"
cat > "$app/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleIdentifier</key><string>com.aardvarkland.anthill</string>
<key>CFBundleName</key><string>Aardvarkland Anthill</string>
<key>CFBundleExecutable</key><string>aardvarkland</string>
<key>CFBundleIconFile</key><string>Anthill.icns</string>
<key>CFBundleShortVersionString</key><string>$version</string>
<key>CFBundleVersion</key><string>$version</string>
<key>LSMinimumSystemVersion</key><string>10.13</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
EOF
exe="$app/Contents/MacOS/aardvarkland"
lipo -create "$intel" "$silicon" -output "$exe"
chmod 755 "$exe"
lipo "$exe" -verify_arch x86_64 arm64
codesign --force --sign - "$app"
codesign --verify --strict "$app"
ln -s /Applications "$tmp/image/Applications"
hdiutil create -quiet -fs HFS+ -format UDZO -volname 'Aardvarkland Anthill' -srcfolder "$tmp/image" "$out/Aardvarkland-Anthill-Mac.dmg"
mkdir "$tmp/mounted"
hdiutil attach -quiet -readonly -nobrowse -mountpoint "$tmp/mounted" "$out/Aardvarkland-Anthill-Mac.dmg"
ditto "$tmp/mounted/Aardvarkland Anthill.app" "$tmp/Installed.app"
hdiutil detach -quiet "$tmp/mounted"
codesign --verify --strict "$tmp/Installed.app"
"$tmp/Installed.app/Contents/MacOS/aardvarkland" --check-combat
if [ -n "${4:-}" ]; then cp "$tmp/Installed.app/Contents/MacOS/aardvarkland" "$4"; fi
