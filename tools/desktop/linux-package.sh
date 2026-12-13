#!/bin/sh
set -eu
# Usage: linux-package.sh GAME-BINARY OUTPUT DIRECTORY-ARCH DEBIAN-ARCH RPM-ARCH
game=$(realpath "$1"); out=$(realpath -m "$2"); arch=$3; deb=$4; rpm=$5
version=$(sed -n 's/^version = "\([0-9.]*\)"/\1/p' Cargo.toml)
mkdir -p "$out"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
root=$tmp/root
name=aardvarkland-anthill
install -Dm755 "$game" "$root/usr/lib/$name/aardvarkland"
mkdir -p "$root/usr/bin" "$root/usr/share/applications" "$root/usr/share/icons/hicolor/256x256/apps"
ln -s "../lib/$name/aardvarkland" "$root/usr/bin/$name"
install -Dm644 LICENSE.txt "$root/usr/share/doc/$name/copyright"
python3 tools/desktop/icon.py "$root/usr/share/icons/hicolor/256x256/apps/$name.png"
cat > "$root/usr/share/applications/$name.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Aardvarkland: Anthill
Exec=$name
Icon=$name
Terminal=false
Categories=Game;ActionGame;
StartupWMClass=Aardvarkland
EOF
# The archive also works on distributions without an RPM/DEB package manager.
tar czf "$out/Anthill-Linux-$arch.tar.gz" -C "$root" usr
mkdir "$root/DEBIAN"
# Debian supplies tar and gzip as Essential host tools, including on multiarch systems.
cat > "$root/DEBIAN/control" <<EOF
Package: $name
Version: $version
Architecture: $deb
Maintainer: Aardvarkland <281639680+MaxmilianBaron@users.noreply.github.com>
Description: Aardvarkland Anthill single-player retro FPS
Section: games
Priority: optional
Depends: libc6 (>= 2.31), libx11-6, libasound2 | libasound2t64, curl, ca-certificates, openssl
EOF
dpkg-deb --build --root-owner-group "$root" "$out/Anthill-Linux-$arch.deb"
# rpmbuild generates the shared-library dependencies from the native executable.
mkdir -p "$tmp/rpmbuild"
cat > "$tmp/game.spec" <<EOF
Name: $name
Version: $version
Release: 1
Summary: Aardvarkland Anthill single-player retro FPS
License: LicenseRef-Aardvarkland
Requires: /usr/bin/curl, /usr/bin/openssl, /usr/bin/tar, gzip, ca-certificates
%description
Explore seven maps beneath Libertaria.
%install
mkdir -p %{buildroot}
cp -a "$root/usr" %{buildroot}/usr
%files
/usr/bin/$name
/usr/lib/$name
/usr/share/applications/$name.desktop
/usr/share/icons/hicolor/256x256/apps/$name.png
/usr/share/doc/$name
EOF
rpmbuild --define "_topdir $tmp/rpmbuild" --define "__os_install_post %{nil}" --target "$rpm" -bb "$tmp/game.spec" >/dev/null
cp "$tmp"/rpmbuild/RPMS/*/*.rpm "$out/Anthill-Linux-$arch.rpm"
