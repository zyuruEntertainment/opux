#!/usr/bin/env bash
# Phase 1: debootstrap minimal base (run with sudo)
set -euo pipefail
BUILD_DIR="/home/syamsul_kece/opux-build"
BASE="$BUILD_DIR/debootstrap/base"
SUITE="${1:-stable}"
MIRROR="${2:-http://deb.debian.org/debian}"

mkdir -p "$BUILD_DIR/debootstrap"
if [ -d "$BASE" ] && [ "$(ls -A "$BASE" 2>/dev/null)" ]; then
  echo "ERROR: $BASE already populated. Remove manually if you want re-run."
  exit 1
fi
mkdir -p "$BASE"

echo "Running debootstrap ($SUITE) -> $BASE"
debootstrap --arch=amd64 --variant=minbase "$SUITE" "$BASE" "$MIRROR"
echo "debootstrap done"
