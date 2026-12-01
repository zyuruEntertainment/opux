#!/usr/bin/env bash
# Boot opux disk image in QEMU
source "$(dirname "$0")/env.sh"
IMG="${1:-$OPUX_BUILD/iso/opux-disk.img}"
[ -f "$IMG" ] || { echo "ERROR: image not found: $IMG"; exit 1; }

exec qemu-system-x86_64 \
  -m 2048 -smp 2 \
  -drive "file=$IMG,format=raw,if=virtio" \
  -serial mon:stdio -nographic \
  -netdev user,id=net0 -device virtio-net-pci,netdev=net0
