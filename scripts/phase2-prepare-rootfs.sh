#!/usr/bin/env bash
# Phase 2a: prepare opux rootfs from debootstrap base (run with sudo)
set -euo pipefail
BUILD_DIR="/home/syamsul_kece/opux-build"
BASE="$BUILD_DIR/debootstrap/base"
ROOTFS="$BUILD_DIR/rootfs/opux"

[ -d "$BASE" ] || { echo "ERROR: base missing"; exit 1; }

if [ -d "$ROOTFS" ] && [ "$(ls -A "$ROOTFS" 2>/dev/null)" ]; then
  echo "ERROR: $ROOTFS already populated. Remove manually to re-run."
  exit 1
fi
mkdir -p "$ROOTFS"

echo "Copying base -> rootfs/opux (sudo)..."
cp -a "$BASE/." "$ROOTFS/"
chown -R "$(id -u syamsul_kece 2>/dev/null || echo 1000):$(id -g syamsul_kece 2>/dev/null || echo 1000)" "$ROOTFS" 2>/dev/null || true
# keep root-owned critical dirs as root
chown root:root "$ROOTFS/root" 2>/dev/null || true
chmod 700 "$ROOTFS/root" 2>/dev/null || true

echo "Mounting proc/sys/dev..."
mount --bind /proc "$ROOTFS/proc" 2>/dev/null || true
mount --bind /sys  "$ROOTFS/sys"  2>/dev/null || true
mount --bind /dev  "$ROOTFS/dev"  2>/dev/null || true

echo "Rootfs prepared at $ROOTFS"
