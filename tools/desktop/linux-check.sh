#!/bin/bash
set -euo pipefail
arch=$1
triplet= ; extra=()
case "$arch" in
 x64) target=x86_64-unknown-linux-gnu; deb=amd64; rpm=x86_64 ;;
 arm64) target=aarch64-unknown-linux-gnu; deb=arm64; rpm=aarch64 ;;
 x86) target=i686-unknown-linux-gnu; deb=i386; rpm=i686; triplet=i686-linux-gnu ;;
 armhf) target=armv7-unknown-linux-gnueabihf; deb=armhf; rpm=armv7hl; triplet=arm-linux-gnueabihf ;;
 *) exit 2 ;;
esac
if [[ -n "$triplet" ]]; then
    dpkg --add-architecture "$deb"
    extra+=("gcc-$triplet")
fi
export DEBIAN_FRONTEND=noninteractive
# Pin the signed package index and its files to the same glibc 2.31 build baseline.
echo 'deb [check-valid-until=no] https://archive.debian.org/debian bullseye main' > /etc/apt/sources.list
echo 'deb [check-valid-until=no] https://archive.debian.org/debian-security bullseye-security main' >> /etc/apt/sources.list
echo 'Acquire::https::CaInfo "/tmp/host-ca.pem"; Acquire::Retries "3";' > /etc/apt/apt.conf.d/98-build-snapshot
apt-get update -qq
apt-get install -y -qq --no-install-recommends ca-certificates curl openssl gcc libc6-dev "libc6-dev:$deb" xauth xvfb xdotool \
    "libx11-dev:$deb" "libasound2-dev:$deb" rpm dpkg-dev python3 file "${extra[@]}"
if [[ -n "$triplet" ]]; then
    export CC="$triplet-gcc"
    key="CARGO_TARGET_${target^^}_LINKER"
    export "${key//-/_}=$CC"
fi
if [[ "$arch" == armhf ]]; then
    apt-get install -y -qq qemu-user >/dev/null
    export CARGO_TARGET_ARMV7_UNKNOWN_LINUX_GNUEABIHF_RUNNER=qemu-arm
fi
curl --fail --silent --show-error --proto '=https' --tlsv1.2 https://sh.rustup.rs -o /tmp/rustup.sh
sh /tmp/rustup.sh -y --profile minimal --default-toolchain 1.100.1 --target "$target"
source "$HOME/.cargo/env"
export ANTHILL_DESKTOP_UPDATES=1
export RUSTFLAGS="--remap-path-prefix=$PWD=."
cargo test --release --locked --offline --target "$target" --bin aardvarkland
cargo build --release --locked --offline --target "$target" --bin aardvarkland
game="$PWD/target/$target/release/aardvarkland"
export AARDVARKLAND_SAVE_DIR="$(mktemp -d)/profile"
run=()
if [[ "$arch" == armhf ]]; then run=(qemu-arm); fi
for check in check check-run check-combat check-sectors; do "${run[@]}" "$game" "--$check"; done
if [[ "$arch" != armhf ]]; then "$game" --check-save; fi
xvfb-run -a "${run[@]}" "$game" --check-window
echo 'pcm.!default { type null }' > "$HOME/.asoundrc"
"${run[@]}" "$game" --check-audio
if [[ "$arch" != armhf ]]; then xvfb-run -a sh tools/desktop/linux-menu-check.sh "$game"; fi
sh tools/desktop/linux-package.sh "$game" dist "$arch" "$deb" "$rpm"
if [[ "$arch" != armhf ]]; then
    ANTHILL_TEST_PACKAGE="$PWD/dist/Anthill-Linux-$arch.tar.gz" ANTHILL_TEST_BINARY="$game" \
        cargo test --release --locked --offline --target "$target" --bin aardvarkland signed_package_roundtrip -- --ignored --nocapture
fi
dpkg -i "dist/Anthill-Linux-$arch.deb"
"${run[@]}" /usr/bin/aardvarkland-anthill --check-run
dpkg --remove aardvarkland-anthill
rpm -qp --requires "dist/Anthill-Linux-$arch.rpm"
