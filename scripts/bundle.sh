#!/bin/bash
# Builds the device binaries (aarch64, static musl) and packs them with the scripts and the screen
# into dist/bundle.tar, the files the installer puts on a device (see installer/build.rs).
# Needs rustup with the aarch64-unknown-linux-musl target, and clang and llvm-ar for the C parts
# of ring (TLS); runs on Linux, macOS (Homebrew's llvm) or WSL.
set -euo pipefail
cd "$(dirname "$0")/.."
export OPEN_CGS2_VERSION=${OPEN_CGS2_VERSION:-dev}
export CC_aarch64_unknown_linux_musl=${CC_aarch64_unknown_linux_musl:-clang}
export CFLAGS_aarch64_unknown_linux_musl=${CFLAGS_aarch64_unknown_linux_musl:---target=aarch64-unknown-linux-musl}
export AR_aarch64_unknown_linux_musl=${AR_aarch64_unknown_linux_musl:-llvm-ar}
cargo build --release --target aarch64-unknown-linux-musl -p panel -p sensord
(cd adbd-auth && cargo build --release --target aarch64-unknown-linux-musl)
rm -rf dist/device
mkdir -p dist
cp -r device dist/device
cp target/aarch64-unknown-linux-musl/release/panel target/aarch64-unknown-linux-musl/release/sensord dist/device/open-cgs2/
cp adbd-auth/target/aarch64-unknown-linux-musl/release/libadbd_auth.so dist/device/open-cgs2/adbd-auth.so
echo "$OPEN_CGS2_VERSION" > dist/device/open-cgs2/VERSION
tar -C dist/device -cf dist/bundle.tar .
echo "dist/bundle.tar ($OPEN_CGS2_VERSION)"
