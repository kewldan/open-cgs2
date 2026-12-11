#!/bin/sh
# Builds the kernel's Bluetooth stack as modules for the CGS2's own kernel (Rockchip 4.19.232),
# in an arm64 Docker container: bluetooth.ko, hci_vhci.ko (the controller `plug bridge` feeds), rfcomm.ko and
# hidp.ko. The CGS2 kernel checks only the version string of a module, so modules built from
# Rockchip's tree with the device's own config (/proc/config.gz) load into it.
#
#   scripts/build-bt-modules.sh KERNEL_TREE DEVICE_CONFIG [OUT_DIR, default dist/bt]
#
# KERNEL_TREE: https://github.com/rockchip-linux/kernel, branch develop-4.19 (a sparse checkout of
# the Kconfig files, Makefiles, arch/arm64, include, scripts, tools/include, kernel, lib and the
# two Bluetooth directories is enough). DEVICE_CONFIG: `adb shell zcat /proc/config.gz`.
# scripts/bundle.sh puts the modules in the bundle when they are in dist/bt.
set -eu
tree=$(cd "$1" && pwd)
config=$(cd "$(dirname "$2")" && pwd)/$(basename "$2")
out=$(mkdir -p "${3:-dist/bt}" && cd "${3:-dist/bt}" && pwd)
docker run --rm --platform linux/arm64 -v "$tree:/src" -v "$config:/device.config:ro" -v "$out:/out" \
  debian:bookworm sh -euc '
    apt-get update -qq >/dev/null && apt-get install -qq -y --no-install-recommends gcc libc6-dev make bc bison flex libssl-dev kmod python-is-python3 >/dev/null
    mkdir -p /build && cp /device.config /build/.config
    cd /src
    k="make -s O=/build ARCH=arm64 -j$(nproc)"
    s="scripts/config --file /build/.config"
    # The device has no version suffix; GCC plugins change nothing a module depends on here.
    $s -d LOCALVERSION_AUTO -d GCC_PLUGINS
    $s -m BT -e BT_BREDR -e BT_LE -m BT_RFCOMM -e BT_RFCOMM_TTY -m BT_HIDP -m BT_HCIVHCI \
       -d BT_HS -d BT_LEDS -d BT_DEBUGFS -d BT_SELFTEST -d BT_BNEP -d BT_CMTP -d BT_HCIBTUSB \
       -d BT_HCIUART -d BT_HCIBTSDIO -d BT_MRVL -d BT_ATH3K -d BT_WILINK -d BT_RTKBTUSB
    $k olddefconfig
    touch /build/.scmversion
    $k modules_prepare
    # Only the Bluetooth directories, not the whole kernel. Their objects land in the tree.
    $k M=/src/net/bluetooth modules
    $k M=/src/drivers/bluetooth KBUILD_EXTRA_SYMBOLS=/src/net/bluetooth/Module.symvers modules
    find /src/net/bluetooth /src/drivers/bluetooth -name "*.ko" -exec cp {} /out/ \;
    strip --strip-debug /out/*.ko
    for m in /out/*.ko; do echo "$(basename $m): $(modinfo -F vermagic $m)"; done
  '
