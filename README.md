<p align="center">
  <img src="px/opux_logo.png" alt="opux logo" width="180" />
</p>

# opux

**opux** is a custom Linux distribution in development, oriented toward software
development and AI/ML development. It is bootstrapped from a minimal Debian base
and is being built incrementally toward a fully independent distribution with
its own package manager (`px`) and repository.

- Default hostname: `opuxer`
- Architecture: `x86_64`
- Kernel: Mainline Linux
- Init: systemd
- Shell: bash
- Package manager: `px` (Rust)
- Filesystem: ext4
- Bootloader: GRUB

## Repository layout

```
opux/
├── README.md
├── .opux-root              # project marker
├── plan/
│   ├── ROADMAP.md          # phases & milestones
│   └── PROJECT_SPECIFICATION.md  # ultimate vision & spec
├── config/
│   └── opux.env.example    # build env config template
├── scripts/                # build & run scripts
│   ├── env.sh              # path resolution & validation
│   ├── phase1-*.sh         # debootstrap base
│   ├── phase2-*.sh         # kernel, systemd, image
│   └── qemu-run.sh         # run opux in QEMU
├── kernel/                 # kernel config (future)
├── packages/               # PXBUILD recipes (future)
├── px/                     # px source (M3.1–M3.3 implemented)
├── installer/              # installer scripts (future)
├── docs/
└── build -> /home/syamsul_kece/opux-build   # symlink (if supported)
```

## Storage architecture

- **Source & Git** live on the project directory (flashdisk or any mount).
- **All build artifacts** (kernel, rootfs, cache, ISO) live in
  `/home/syamsul_kece/opux-build` (internal storage).
- Flashdisk is **not** used as an active build location.
- `scripts/env.sh` resolves and validates paths without hardcoding mount points.

## Prerequisites (host)

- Ubuntu 26.04 (or compatible Debian-based host)
- `sudo` access
- Internet access

## Phase 0 — Environment setup

Install host dependencies:

```bash
sudo apt update
sudo apt install -y qemu-system-x86 nasm cmake build-essential \
  grub-pc-bin grub-common xorriso mtools e2fsprogs zstd debootstrap \
  flex bison libelf-dev bc libssl-dev
```

Install Rust (user-space):

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
source /home/syamsul_kece/.cargo/env
```

Prepare build directory and project structure:

```bash
cd /run/media/syamsul_kece/FLASHDISK/opux
mkdir -p /home/syamsul_kece/opux-build/{toolchains,debootstrap,rootfs,iso,cache,logs,packages-out,repo,px-target,kernel-build,systemd-build,initramfs}
[ -f .opux-root ] || touch .opux-root
mkdir -p config scripts kernel/config packages/base packages/ai packages/desktop px installer docs tests plan
[ -e build ] || ln -s /home/syamsul_kece/opux-build build 2>/dev/null || true
```

Verify environment:

```bash
source scripts/env.sh
qemu-system-x86_64 --version
rustc --version && cargo --version
```

## Phase 1 — Bootstrap base (debootstrap)

```bash
cd /run/media/syamsul_kece/FLASHDISK/opux
sudo bash scripts/phase1-debootstrap.sh stable
sudo bash scripts/phase1-configure.sh
```

Verify:

```bash
BASE=/home/syamsul_kece/opux-build/debootstrap/base
sudo chroot "$BASE" dpkg --print-architecture   # amd64
cat "$BASE/etc/hostname"                        # opuxer
```

## Phase 2 — Kernel, systemd, boot

```bash
cd /run/media/syamsul_kece/FLASHDISK/opux

# 1) Prepare rootfs
sudo bash scripts/phase2-prepare-rootfs.sh

# 2) Build kernel (user, ~30-60 min, -j2)
export CPATH=/tmp/opencode/elfdev/extracted/usr/include:/tmp/opencode/ssldev/extracted/usr/include:/tmp/opencode/ssldev/extracted/usr/include/x86_64-linux-gnu:${CPATH:-}
export LIBRARY_PATH=/tmp/opencode/libelf-link:/tmp/opencode/ssl-link:${LIBRARY_PATH:-}
bash scripts/phase2-kernel-build.sh

# 3) Install systemd + essentials (sudo, network)
sudo bash scripts/phase2-install-systemd.sh

# 4) Generate initramfs (sudo)
sudo bash scripts/phase2-initramfs.sh

# 5) Build bootable disk image (sudo)
sudo bash scripts/phase2-make-disk.sh

# 6) Run in QEMU
bash scripts/qemu-run.sh
# Exit QEMU: Ctrl+A then X
```

Login: `root` / password `opux`.

Verify inside opux:

```bash
hostname                      # opuxer
systemctl is-system-running    # running
uname -r                      # 6.19.14 (own kernel in QEMU)
cat /etc/os-release            # NAME="OPux", ID=opux, ID_LIKE=debian
```

> When booted with `systemd-nspawn`, `uname -r` shows the **host** kernel
> (e.g. Ubuntu 7.0.0-44) because nspawn shares the host kernel. That is expected.

## System identity

The rootfs is branded as OPux while keeping honest Debian ancestry:

```toml
NAME="OPux"
PRETTY_NAME="OPux Linux"
ID=opux
ID_LIKE=debian
VERSION_ID="0.1.0"
VERSION_CODENAME=opux
```

- Identity files: `/etc/os-release`, `/etc/issue`, `/etc/issue.net`, `/etc/motd`,
  `/etc/profile.d/opux.sh`.
- Source of truth: `scripts/phase2-install-systemd.sh` — regenerating the rootfs
  keeps the identity; editing only the rootfs would lose it on rebuild.
- Default target is `multi-user.target` (terminal-only v1). KDE Plasma (Phase 7)
  will switch it back to `graphical.target`.
- `/etc/debian_version` is intentionally kept (bootstrap base = Debian).

## Package manager `px` (M3.1–M3.4 implemented)

Implemented:

- `META.toml` metadata parser and SemVer + epoch + release comparison (M3.1).
- `.px` archive reader: zstd-compressed TAR, streaming, SHA-256 verification,
  path/entry validation (M3.2).
- SQLite repository index (`repo.db`) and `px sync` from a local `file://`
  repository (M3.3).
- Installed-package database library: schema, validation, package/file/dependency
  CRUD, transaction metadata (M3.4). Library only — no `px query` CLI yet.

Source: `px/`. Build with:

```bash
cd px
CARGO_TARGET_DIR=/home/syamsul_kece/opux-build/px-target cargo build --release
```

### `px sync`

```bash
PX_REPO_URL="file:///path/to/repository" px sync
```

- Reads `repo.db` from the repository root and writes a synchronized copy to
  the local repository cache.
- Default repository cache: `/var/cache/px/repo.db` (distinct from the
  installed-package database `/var/lib/px/installed.db`).
- Override the cache with `PX_REPO_CACHE_DB`; override the source with
  `PX_REPO_URL`.
- Sync uses the SQLite backup API (WAL-safe), validates the snapshot, and
  replaces the cache atomically. A failed sync leaves the previous cache intact.
- Only `file://` is supported; HTTP/HTTPS produce an unsupported-scheme error.
- Package installation, removal, upgrade, search, dependency resolution,
  PXBUILD, signing, and HTTP repositories are **not** implemented yet.

See `plan/ROADMAP.md` and `plan/PROJECT_SPECIFICATION.md` for the full scope.

## Documentation

- `plan/ROADMAP.md` — phases, milestones, execution order.
- `plan/PROJECT_SPECIFICATION.md` — ultimate vision, architecture, full spec.
- `docs/px/M3.3_SQLITE_REPOSITORY_INDEX.md` — repository index & `px sync`.
- `docs/px/M3.4_INSTALLED_DATABASE.md` — installed database API & schema.

## Development principles

- Modular architecture, reproducible builds, verifiable implementation.
- Minimal unnecessary dependencies, security-first package management.
- Resource-aware development (host has 7 GB RAM / 175 GB disk).
- Incremental development; each phase has testable acceptance criteria.

## License

TBD.