#!/usr/bin/env bash
# Phase 2b: build mainline kernel (run as normal user, no sudo)
set -euo pipefail
source "$(dirname "$0")/env.sh"

KVER="${KVER:-6.19.14}"
BUILD="$OPUX_BUILD/kernel-build"
SRC="$BUILD/linux-$KVER"
ROOTFS="$OPUX_BUILD/rootfs/opux"
ARCHIVE="$BUILD/linux-$KVER.tar.xz"
URL="https://cdn.kernel.org/pub/linux/kernel/v6.x/linux-$KVER.tar.xz"

[ -d "$ROOTFS" ] || { echo "ERROR: rootfs missing; run phase2-prepare-rootfs.sh first"; exit 1; }

mkdir -p "$BUILD"
if [ ! -f "$SRC/.config" ]; then
  if [ ! -f "$ARCHIVE" ]; then
    echo "Downloading kernel $KVER..."
    wget -O "$ARCHIVE" "$URL"
  fi
  echo "Extracting..."
  tar -xf "$ARCHIVE" -C "$BUILD"
fi

cd "$SRC"

# Base config
make defconfig

# Disable WERROR (GCC 15 promotes new warnings to errors)
sed -i 's/^CONFIG_WERROR=y/# CONFIG_WERROR is not set/' .config

cfg() { ./scripts/config --enable "$1" 2>/dev/null || true; }
cfg CONFIG_EXT4_FS
cfg CONFIG_EXT4_FS_POSIX_ACL
cfg CONFIG_VIRTIO
cfg CONFIG_VIRTIO_BLK
cfg CONFIG_VIRTIO_NET
cfg CONFIG_VIRTIO_CONSOLE
cfg CONFIG_VIRTIO_PCI
cfg CONFIG_9P_FS
cfg CONFIG_NET_9P
cfg CONFIG_NET_9P_VIRTIO
cfg CONFIG_SERIAL_8250
cfg CONFIG_SERIAL_8250_CONSOLE
cfg CONFIG_DEVTMPFS
cfg CONFIG_DEVTMPFS_MOUNT
cfg CONFIG_TMPFS
cfg CONFIG_PROC_FS
cfg CONFIG_SYSFS
cfg CONFIG_BLK_DEV_INITRD
cfg CONFIG_RD_GZIP
cfg CONFIG_RD_ZSTD
cfg CONFIG_OVERLAY_FS
cfg CONFIG_CGROUPS
cfg CONFIG_INOTIFY_USER
cfg CONFIG_SIGNALFD
cfg CONFIG_TIMERFD
cfg CONFIG_EPOLL
cfg CONFIG_FHANDLE
make olddefconfig < /dev/null

NPROC="$(nproc)"
JOBS=2
echo "Building kernel with -j$JOBS (nproc=$NPROC)..."
make -j"$JOBS" KCFLAGS="-Wno-error=unterminated-string-initialization" bzImage modules

echo "Installing modules into rootfs..."
make modules_install INSTALL_MOD_PATH="$ROOTFS"

echo "Copying kernel & map..."
mkdir -p "$ROOTFS/boot"
cp -f "arch/x86/boot/bzImage" "$ROOTFS/boot/vmlinuz-$KVER"
cp -f "System.map" "$ROOTFS/boot/System.map-$KVER"
ln -sf "vmlinuz-$KVER" "$ROOTFS/boot/vmlinuz"

echo "Kernel build done: $KVER"
