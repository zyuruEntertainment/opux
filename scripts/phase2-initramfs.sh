#!/usr/bin/env bash
# Phase 2d: generate initramfs with dracut (run with sudo)
set -euo pipefail
BUILD_DIR="/home/syamsul_kece/opux-build"
ROOTFS="$BUILD_DIR/rootfs/opux"
[ -d "$ROOTFS" ] || { echo "ERROR: rootfs missing"; exit 1; }

KVER="${KVER:-$(ls "$ROOTFS/lib/modules" | sort -V | tail -1)}"
[ -n "$KVER" ] || { echo "ERROR: no kernel modules found"; exit 1; }
echo "Generating initramfs for $KVER"

for m in proc sys dev; do
  mountpoint -q "$ROOTFS/$m" || mount --bind "/$m" "$ROOTFS/$m" 2>/dev/null || true
done
cleanup() { for m in dev sys proc; do umount "$ROOTFS/$m" 2>/dev/null || true; done; }
trap cleanup EXIT

chroot "$ROOTFS" dracut --force --no-hostonly \
  --add-drivers "virtio_blk virtio_pci virtio_net ext4 9p" \
  "/boot/initrd.img-$KVER" "$KVER"

echo "initramfs generated: /boot/initrd.img-$KVER"
ls -lh "$ROOTFS/boot/"
