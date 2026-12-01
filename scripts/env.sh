#!/usr/bin/env bash
# scripts/env.sh — resolve & validate opux paths (Plan Mode Phase 0)
set -euo pipefail

# Load optional config
for f in "${OPUX_ROOT:-}/config/opux.env" "./config/opux.env"; do
  [ -f "$f" ] && source "$f"
done

: "${OPUX_BUILD_DIR:=/home/syamsul_kece/opux-build}"
: "${OPUX_MIN_FREE_GB:=30}"

resolve_project_root() {
  [ -n "${OPUX_PROJECT_DIR:-}" ] && { echo "$OPUX_PROJECT_DIR"; return; }
  local dir="$PWD"
  while [ "$dir" != "/" ]; do
    [ -f "$dir/.opux-root" ] && { echo "$dir"; return; }
    dir="$(dirname "$dir")"
  done
  echo ""
}

OPUX_ROOT="$(resolve_project_root)"
[ -n "$OPUX_ROOT" ] && [ -d "$OPUX_ROOT" ] || { echo "ERROR: project root not found (.opux-root)"; exit 1; }

# Project must be on a mounted (non-root) filesystem (e.g. flashdisk)
proj_mount="$(stat -c %m "$OPUX_ROOT")"
[ "$proj_mount" != "/" ] || { echo "ERROR: project on root fs, expected mounted volume"; exit 1; }
[ -d "$proj_mount" ] || { echo "ERROR: project mount unavailable"; exit 1; }

# Build dir must be exactly the internal location
[ "$OPUX_BUILD_DIR" = "/home/syamsul_kece/opux-build" ] || { echo "ERROR: build dir must be /home/syamsul_kece/opux-build"; exit 1; }
[ -d "$OPUX_BUILD_DIR" ] || { echo "ERROR: build dir missing: $OPUX_BUILD_DIR"; exit 1; }
[ -w "$OPUX_BUILD_DIR" ] || { echo "ERROR: build dir not writable"; exit 1; }

build_mount="$(stat -c %m "$OPUX_BUILD_DIR")"
[ "$build_mount" != "$proj_mount" ] || { echo "ERROR: build dir on same fs as project (flashdisk)"; exit 1; }

avail_kb="$(df -k "$OPUX_BUILD_DIR" | awk 'NR==2{print $4}')"
min_kb=$((OPUX_MIN_FREE_GB * 1024 * 1024))
[ "$avail_kb" -ge "$min_kb" ] || { echo "ERROR: insufficient free space (need ${OPUX_MIN_FREE_GB}GB)"; exit 1; }

# Symlink check (optional: flashdisk may be VFAT without symlink support)
link="$OPUX_ROOT/build"
if [ -L "$link" ]; then
  target="$(readlink -f "$link" 2>/dev/null || readlink "$link")"
  [ "$target" = "$OPUX_BUILD_DIR" ] || { echo "ERROR: build symlink -> $target (expected $OPUX_BUILD_DIR)"; exit 1; }
  echo "symlink OK: build -> $OPUX_BUILD_DIR"
elif [ -e "$link" ]; then
  echo "WARNING: $link exists but is not a symlink (filesystem may not support symlinks). Build dir validated independently."
else
  echo "INFO: no build symlink (filesystem may not support symlinks). Using OPUX_BUILD_DIR."
fi

export OPUX_ROOT OPUX_BUILD="$OPUX_BUILD_DIR"
export OPUX_SRC="$OPUX_ROOT"
export OPUX_CACHE="$OPUX_BUILD/cache"
export OPUX_OUT="$OPUX_BUILD/iso"
echo "opux env OK: root=$OPUX_ROOT build=$OPUX_BUILD"
