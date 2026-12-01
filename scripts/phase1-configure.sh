#!/usr/bin/env bash
# Phase 1: configure debootstrap base in chroot (run with sudo)
set -euo pipefail
BASE="/home/syamsul_kece/opux-build/debootstrap/base"
[ -d "$BASE" ] || { echo "ERROR: base not found"; exit 1; }

mount --bind /proc "$BASE/proc" 2>/dev/null || true
mount --bind /sys  "$BASE/sys"  2>/dev/null || true
mount --bind /dev  "$BASE/dev"  2>/dev/null || true

cleanup() {
  umount "$BASE/dev"  2>/dev/null || true
  umount "$BASE/sys"  2>/dev/null || true
  umount "$BASE/proc" 2>/dev/null || true
}
trap cleanup EXIT

chroot "$BASE" /bin/bash <<'CHROOT_SCRIPT'
set -e
echo "opuxer" > /etc/hostname
printf '127.0.0.1 localhost\n127.0.1.1 opuxer\n::1 localhost ip6-localhost ip6-loopback\n' > /etc/hosts
if ! grep -q "en_US.UTF-8" /etc/locale.gen 2>/dev/null; then
  echo "en_US.UTF-8 UTF-8" >> /etc/locale.gen
fi
locale-gen 2>/dev/null || true
update-locale LANG=en_US.UTF-8 2>/dev/null || true
rm -f /etc/localtime
ln -s /usr/share/zoneinfo/UTC /etc/localtime
apt-get update
apt-get clean
CHROOT_SCRIPT

echo "Phase 1 base configured"
