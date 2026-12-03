#!/usr/bin/env bash
# Phase 2c: install systemd + essentials into rootfs via apt (run with sudo)
set -euo pipefail
BUILD_DIR="/home/syamsul_kece/opux-build"
ROOTFS="$BUILD_DIR/rootfs/opux"
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_DIR="$(dirname "$SCRIPT_DIR")"
ASCII_SRC="$PROJECT_DIR/px/opux_ascii.txt"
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
# opux identity (source of truth for all generated rootfs/ISO images)
cat > /etc/os-release <<'OSRELEASE'
NAME="OPux"
PRETTY_NAME="OPux Linux"
ID=opux
ID_LIKE=debian
VERSION_ID="0.1.0"
VERSION="0.1.0 (opux)"
VERSION_CODENAME=opux
HOME_URL="https://github.com/zyuruEntertainment/opux"
SUPPORT_URL="https://github.com/zyuruEntertainment/opux/issues"
BUG_REPORT_URL="https://github.com/zyuruEntertainment/opux/issues"
OSRELEASE
cat > /etc/issue <<'ISSUE'
OPux Linux 0.1.0 \n \l

ISSUE
cat > /etc/issue.net <<'ISSUE_NET'
OPux Linux 0.1.0
ISSUE_NET
mkdir -p /etc/profile.d
cat > /etc/profile.d/opux.sh <<'OPUX_PROFILE'
export OPUX_NAME="OPux"
export OPUX_VERSION="0.1.0"
export OPUX_CODENAME="opux"
OPUX_PROFILE
# v1 is terminal-only; graphical.target will be enabled with KDE Plasma (Phase 7)
systemctl set-default multi-user.target 2>/dev/null || true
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

# OPux login banner (MOTD): cyan+bold ASCII art + welcome line.
# Source of truth: px/opux_ascii.txt in the project tree.
if [ -f "$ASCII_SRC" ]; then
  install -D -m 0644 "$ASCII_SRC" "$ROOTFS/etc/opux/opux_ascii.txt"
  {
    printf '\033[1;36m'
    # strip leading and trailing blank lines so welcome sits directly under art
    awk 'NF{p=1} p{print}' "$ASCII_SRC" \
      | awk '{a[NR]=$0} END{last=NR; while(last>0 && a[last]=="") last--; for(i=1;i<=last;i++) print a[i]}'
    printf '\033[0m'
    printf 'Welcome to OPux Linux 0.1.0 (opux).\n\n'
  } > "$ROOTFS/etc/motd"
  echo "MOTD generated from $ASCII_SRC"
else
  printf 'Welcome to OPux Linux 0.1.0 (opux).\n\n' > "$ROOTFS/etc/motd"
  echo "WARNING: $ASCII_SRC not found; MOTD uses plain welcome text"
fi

echo "systemd/essentials installed"
