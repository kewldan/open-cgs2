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
cargo build --release --target aarch64-unknown-linux-musl -p panel -p plug -p sensord -p stockui -p voice
(cd adbd-auth && cargo build --release --target aarch64-unknown-linux-musl)
rm -rf dist/device
mkdir -p dist
cp -r device dist/device
for b in panel plug sensord stockui voice; do cp target/aarch64-unknown-linux-musl/release/$b dist/device/open-cgs2/; done
cp adbd-auth/target/aarch64-unknown-linux-musl/release/libadbd_auth.so dist/device/open-cgs2/adbd-auth.so
# Bluetooth modules for the device's kernel, if scripts/build-bt-modules.sh has built them.
if ls dist/bt/*.ko >/dev/null 2>&1; then
  mkdir -p dist/device/open-cgs2/bt && cp dist/bt/*.ko dist/device/open-cgs2/bt/
fi
# What voice recognizes speech with, if scripts/voice-model.sh has fetched it.
if [ -f dist/voice/en-ru-uk.tzf ]; then
  mkdir -p dist/device/open-cgs2/voice-model
  cp dist/voice/en-ru-uk.tzf dist/voice/silero_vad.onnx dist/device/open-cgs2/voice-model/
fi
# What it answers aloud with, if scripts/voice-speech.sh has built it.
if [ -x dist/speech/say ]; then cp -r dist/speech dist/device/open-cgs2/speech; fi
echo "$OPEN_CGS2_VERSION" > dist/device/open-cgs2/VERSION
# The release the device updates itself from (update.sh), "OWNER/REPO TAG", when CI builds one.
if [ -n "${UPDATE_FROM:-}" ]; then echo "$UPDATE_FROM" > dist/device/open-cgs2/UPDATE_FROM; fi
rm -f dist/bundle.tar
tar -C dist/device -cf dist/bundle.tar .
# The stock screen, from a copy of the stock app pulled from your own device: its files are
# Qingping's, so they come from there and not from this repository. Without it the device's updater
# unpacks the screen from the app on the device itself.
STOCK_APP=${STOCK_APP:-../stock/QingSnow2App}
if [ -f "$STOCK_APP" ]; then
  cargo run -q --release -p stockui -- "$STOCK_APP" --tar dist/bundle.tar --prefix ./open-cgs2/ui/stock/ \
    --url file:///opt/open-cgs2/ui/stock/
else
  echo "no stock app at $STOCK_APP: the bundle has our screen only"
fi
echo "dist/bundle.tar ($OPEN_CGS2_VERSION)"
