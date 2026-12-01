#!/usr/bin/env bash
# Phase 2c: install systemd + essentials into rootfs via apt (run with sudo)
set -euo pipefail
BUILD_DIR="/home/syamsul_kece/opux-build"
ROOTFS="$BUILD_DIR/rootfs/opux"
[ -d "$ROOTFS" ] || { echo "ERROR: rootfs missing"; exit 1; }

# mount if needed
for m in proc sys dev; do
  mountpoint -q "$ROOTFS/$m" || mount --bind "/$m" "$ROOTFS/$m" 2>/dev/null || true
done

cleanup() {
  for m in dev sys proc; do umount "$ROOTFS/$m" 2>/dev/null || true; done
}
trap cleanup EXIT

export DEBIAN_FRONTEND=noninteractive
chroot "$ROOTFS" /bin/bash <<'CHROOT_SCRIPT'
set -e
apt-get update
apt-get install -y --no-install-recommends \
  systemd systemd-sysv dbus udev kmod \
  dracut dracut-network \
  coreutils bash util-linux \
  sudo iproute2 iputils-ping \
  openssh-server vim nano \
  locales tzdata ca-certificates
# locale
if ! grep -q "en_US.UTF-8" /etc/locale.gen 2>/dev/null; then
  echo "en_US.UTF-8 UTF-8" >> /etc/locale.gen
fi
locale-gen 2>/dev/null || true
update-locale LANG=en_US.UTF-8 2>/dev/null || true
# hostname
echo "opuxer" > /etc/hostname
# root password for testing (change later)
echo "root:opux" | chpasswd
# enable ssh
systemctl enable ssh 2>/dev/null || true
# fstab (root on /dev/vda1, ext4)
cat > /etc/fstab <<'FSTAB'
/dev/vda1 / ext4 defaults 0 1
FSTAB
apt-get clean
CHROOT_SCRIPT

echo "systemd/essentials installed"
