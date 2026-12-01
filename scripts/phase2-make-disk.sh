#!/usr/bin/env bash
# Phase 2e: build bootable raw disk image from rootfs (run with sudo)
set -euo pipefail
BUILD_DIR="/home/syamsul_kece/opux-build"
ROOTFS="$BUILD_DIR/rootfs/opux"
OUT="$BUILD_DIR/iso/opux-disk.img"
SIZE_MB="${SIZE_MB:-4096}"

[ -d "$ROOTFS" ] || { echo "ERROR: rootfs missing"; exit 1; }
[ -d "$ROOTFS/lib/modules" ] && [ "$(ls -A "$ROOTFS/lib/modules")" ] || { echo "ERROR: no kernel modules in rootfs; run phase2-kernel-build.sh first"; exit 1; }

# cleanup previous
if [ -f "$OUT" ]; then
  echo "Removing previous image..."
  rm -f "$OUT"
fi

echo "Creating ${SIZE_MB}MB image..."
truncate -s "${SIZE_MB}M" "$OUT"

echo "Partitioning..."
echo "type=83, bootable" | sfdisk "$OUT" >/dev/null 2>&1

LOOP=$(losetup -f --show -P "$OUT")
echo "Loop device: $LOOP"
PART="${LOOP}p1"

cleanup() {
  sync
  umount "$MNT" 2>/dev/null || true
  losetup -d "$LOOP" 2>/dev/null || true
}
trap cleanup EXIT

MNT=$(mktemp -d)
mkfs.ext4 -L opux-root -F "$PART"
mount "$PART" "$MNT"

echo "Copying rootfs..."
cp -a "$ROOTFS/." "$MNT/"

# grub.cfg
mkdir -p "$MNT/boot/grub"
KVER=$(ls "$MNT/lib/modules" | sort -V | tail -1)
cat > "$MNT/boot/grub/grub.cfg" <<GRUBCFG
set timeout=3
set default=0
menuentry "opux" {
  linux /boot/vmlinuz-$KVER root=/dev/vda1 rw console=ttyS0,115200 console=tty0
  initrd /boot/initrd.img-$KVER
}
GRUBCFG

echo "Installing GRUB..."
grub-install --target=i386-pc --boot-directory="$MNT/boot" "$LOOP" 2>&1 | tail -5

sync
# Make image accessible to the invoking user (created via sudo)
chown "$(id -u "${SUDO_USER:-$USER}"):$(id -g "${SUDO_USER:-$USER}")" "$OUT" 2>/dev/null || true
chmod 644 "$OUT"
echo "Disk image ready: $OUT"
ls -lh "$OUT"
