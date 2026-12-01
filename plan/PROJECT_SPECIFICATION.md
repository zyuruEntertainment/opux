# opux — Master Project Specification

> **Status:** Living document — evolves with the project.
> **Audience:** All opux contributors and future maintainers.
> **Companion:** `plan/ROADMAP.md` (phases & milestones). This document defines the *destination*; the roadmap defines the *journey*.

---

## 1. Project Identity

| Field | Value |
|---|---|
| Project name | opux |
| Default hostname | opuxer |
| Architecture | x86_64 |
| Base | Linux |
| Initial bootstrap | Debian debootstrap minimal |
| Kernel | Mainline Linux |
| Init system | systemd |
| Default shell | bash |
| Package manager | px (custom, written in Rust) |
| Filesystem | ext4 |
| Bootloader | GRUB |
| Initramfs | dracut |

### 1.1 Independence statement

Debian is used **only** as the initial bootstrap foundation (Phase 1). opux is being developed as an independent Linux distribution with its own identity, repository, package manager (`px`), configuration, and tooling. opux must not be described as a fully independent distribution until its own repository and package set are established (target: Phase 4). Until then, opux is an independent distribution *in development*.

---

## 2. Ultimate Vision

opux is a Linux operating system oriented toward:

- Software development
- AI and machine learning development
- Programming environments
- System customization
- Independent package management
- Terminal productivity
- Desktop computing

The long-term goal is for opux to become a usable local operating system for software and AI development, installable from a bootable ISO, with its own package repository and tooling.

### 2.1 Success definition (ultimate)

opux is considered to have reached its ultimate vision when:

1. A user can install opux from a bootable ISO onto real hardware.
2. The installed system boots reliably into a working environment.
3. The `px` package manager can install, remove, upgrade, and verify packages from the official opux repository.
4. A developer can compile C, C++, Rust, and Python projects out of the box.
5. An AI practitioner can run PyTorch, TensorFlow, JAX, and local LLM inference (Ollama/llama.cpp) locally.
6. The KDE Plasma desktop is available and usable.
7. GPU acceleration (NVIDIA/AMD) is supported.

---

## 3. Core System

### 3.1 Kernel

- Mainline Linux kernel.
- Custom kernel configuration tailored for opux (virtio, ext4, 9p, serial console, etc.).
- x86_64 support.
- SMP (multi-core) support.
- ext4 support.
- VirtIO support (for VM development).
- Hardware driver support (phased).
- Kernel module management (`kmod`, `modprobe`).

### 3.2 Init System

- systemd.
- Service management (`systemctl`).
- Boot target management (multi-user, graphical).
- Logging (journald).
- Device management (udev).
- Network service integration.

### 3.3 Boot System

- GRUB bootloader.
- dracut initramfs generation.
- Bootable ISO generation.
- UEFI support (planned).
- Boot diagnostics (serial console, kernel logs).

### 3.4 Filesystem

- ext4 as the primary filesystem.
- Standard Linux directory hierarchy (FHS).
- Mount management (`fstab`, `mount`).
- Storage management (partitioning, formatting).

---

## 4. Package Manager: px

`px` is the core component and primary identity of opux.

### 4.1 Target features (full roadmap)

- Install
- Remove
- Upgrade
- Sync repository
- Search
- Package information
- Installed package query
- Dependency resolution
- Version management
- Package conflict detection
- SHA-256 integrity verification
- Transaction management
- Rollback
- Local repository
- Remote repository
- Package build system (PXBUILD)
- Package signing
- Package verification

### 4.2 Package format

- Extension: `.px`
- Compression: zstd-compressed tar
- Contents:
  - `META.toml` — package metadata
  - `data/` — file tree installed to `/`

`META.toml` fields:

```toml
name = "example"
version = "1.0.0"
epoch = 0
release = 1
arch = "x86_64"
description = "..."
url = "..."
license = "..."
depends = ["libc", "zlib"]
makedepends = []
provides = []
conflicts = []
replaces = []
files = [{ path = "/usr/bin/example", sha256 = "...", mode = "0755" }]
# scripts
pre_install = ""
post_install = ""
pre_remove = ""
post_remove = ""
```

### 4.3 Repository

- Metadata index: SQLite (`repo.db`).
- Package storage: `.px` files served over HTTP or `file://`.
- Operations: sync, search, install, remove, upgrade, query, build, repo-add.

### 4.4 Feature roadmap for px

| Stage | Features |
|---|---|
| MVP (v1) | sync, search, install, remove, upgrade, query, info |
| Phase 4 | PXBUILD recipes, package base system, official repo |
| Future | signing, verification, rollback, advanced dependency resolution, conflict detection |

Advanced features (signing, rollback, advanced resolver) are **not** available in v1. Do not claim otherwise.

### 4.5 Architecture diagram

```mermaid
flowchart LR
    Dev[Developer writes PXBUILD] --> Build[px build]
    Build --> Pkg[.px package]
    Pkg --> RepoAdd[px repo-add]
    RepoAdd --> Repo[(Repository: repo.db + .px files)]
    Repo -->|HTTP / file://| Client
    Client --> Sync[px sync]
    Sync --> Install[px install]
    Install --> Resolve[Resolve deps]
    Resolve --> Download[Download .px]
    Download --> Verify[SHA-256 verify]
    Verify --> Extract[Extract to /]
    Extract --> Scripts[Run pre/post scripts]
    Scripts --> System[Installed system]
```

---

## 5. Terminal Environment

- bash (default shell)
- Coreutils
- Util-linux
- Vim
- Nano
- tmux
- htop
- Midnight Commander (initial file manager)
- opux-fm (custom TUI file manager, future development)
- Man pages
- Shell configuration (profile, rc files)

---

## 6. Developer Environment

### 6.1 Toolchain

- GCC
- G++
- Clang
- CMake
- Make
- NASM
- Rust toolchain (rustc, cargo)
- Python
- pip
- uv
- Git
- OpenSSH
- Development libraries (libc headers, etc.)

### 6.2 Primary languages

- C
- C++
- Rust
- Python
- Assembly

---

## 7. AI & Machine Learning Environment

opux targets local AI/ML development.

### 7.1 Python ecosystem

- Python
- uv
- NumPy
- Pandas
- SciPy
- Scikit-learn
- Jupyter
- Transformers

### 7.2 Machine learning

- PyTorch (CPU)
- TensorFlow (CPU)
- JAX (CPU)

### 7.3 Local LLM

- Ollama
- llama.cpp
- Model management
- Local inference

### 7.4 Advanced AI (future)

- vLLM
- GPU acceleration
- CUDA
- ROCm

### 7.5 Separation principle

CPU-only is the initial target. GPU acceleration is a future feature. AI/ML frameworks are **not** mandatory dependencies of the base system; they are provided as optional packages/metapackages (e.g., `opux-ai`).

---

## 8. Networking

- DHCP client
- systemd-networkd
- Network diagnostics (ping, traceroute, etc.)
- OpenSSH client
- OpenSSH server
- DNS configuration
- Network interface management (iproute2)

---

## 9. User & Security Management

- User creation / deletion
- Group management
- Permission management
- sudo
- Root account management
- Package integrity verification (SHA-256)
- Repository trust management
- Package signatures (future)
- Secure installation transactions

---

## 10. Desktop Environment

v1 is terminal-only.

Future target:

- KDE Plasma
- Wayland
- Xorg compatibility
- SDDM (display manager)
- PipeWire (audio)
- Desktop themes
- Font management
- Desktop utilities

---

## 11. Hardware & GPU

- x86_64 processors
- Multi-core CPU
- RAM management
- Storage devices
- USB devices
- VirtIO virtual hardware
- NVIDIA GPU (future)
- AMD GPU (future)
- CPU-only fallback

GPU acceleration is a future feature, not a requirement for initial installation.

---

## 12. Installer & Distribution

- Bootable ISO
- Live environment (planned)
- CLI installer (dialog/whiptail)
- Partition management
- ext4 formatting
- Bootloader installation (GRUB)
- User configuration
- Hostname configuration (`opuxer`)
- Timezone and locale
- Network configuration
- GUI installer (future)

---

## 13. Repository Ecosystem

- Official opux repository
- Package metadata (SQLite index)
- Package version management
- Package mirrors (future)
- Repository synchronization (`px sync`)
- Repository integrity (checksums)
- Package publishing tools (`px repo-add`, `px build`)

---

## 14. Project Development Architecture

- Project source and Git repository: flashdisk (or any mount point).
- Build environment: `/home/syamsul_kece/opux-build` (internal storage).
- Build directory access: symbolic link `opux/build -> /home/syamsul_kece/opux-build` (where filesystem supports symlinks; VFAT does not — env.sh handles this).
- All build artifacts, kernel compilation, rootfs, cache, and ISO output reside in internal storage.

### 14.1 Path resolution

`scripts/env.sh` resolves project root via `.opux-root` marker and validates build directory location. No hardcoded mount points.

---

## 15. Release Targets

| Target | Description | Acceptance criteria |
|---|---|---|
| Initial bootable system | QEMU boots to shell | Login prompt, systemd running |
| Terminal-only opux | Installable base system | ISO installs to disk, boots, login works |
| px package manager | Working package manager | install/remove/upgrade/sync on opux |
| Official package repository | Hosted repo | `px sync` + `px install` core packages |
| Installable opux ISO | Bootable ISO | Full install flow in QEMU |
| AI development environment | Python + ML + LLM | `import torch`, `ollama run` work |
| KDE Plasma desktop | GUI session | Boot to Plasma in QEMU |
| GPU acceleration | NVIDIA/AMD | Driver + toolkit functional |
| Stable public release | Published artifacts | ISO + repo publicly available |

---

## 16. Non-Goals (initial phase)

- Mobile operating system
- ARM support in initial versions
- Custom kernel from scratch (we use mainline Linux)
- Custom programming language
- Mandatory cloud AI
- Mandatory GPU
- GUI desktop in v1

These may be reconsidered in future development.

---

## 17. Development Principles

1. Modular architecture.
2. Reproducible builds.
3. Verifiable implementation.
4. Minimal unnecessary dependencies.
5. Security-first package management.
6. Resource-aware development.
7. Backward compatibility.
8. Clear documentation.
9. Automated testing.
10. Incremental development.

---

## 18. Relationship with ROADMAP.md

- `PROJECT_SPECIFICATION.md` defines the **ultimate goal and full specification**.
- `ROADMAP.md` defines the **phases and execution order** to reach it.
- The two must not contradict. If a conflict arises, the specification takes precedence for *what*; the roadmap for *when*.
- Undecided items are marked **TBD**. No new technical decisions should be made without basis.

---

## 19. Acceptance Criteria (by subsystem)

| Subsystem | Acceptance criteria |
|---|---|
| Kernel | Boots in QEMU, modules load, no panic |
| Init (systemd) | `systemctl is-system-running` → running |
| Boot (GRUB) | ISO boots, GRUB menu appears, kernel loads |
| Filesystem (ext4) | Root mounted rw, fsck clean |
| px (MVP) | install/remove/upgrade/sync/query work |
| Terminal env | bash, coreutils, vim, mc available |
| Developer env | gcc, g++, rustc, python, git work |
| AI env | torch import, ollama run succeed |
| Networking | DHCP obtains IP, SSH works |
| User/security | sudo works, root password set |
| Desktop | Plasma session starts (future) |
| GPU | nvidia-smi/rocminfo work (future) |
| Installer | Full install flow completes in QEMU |
| Repository | `px sync` downloads index, install succeeds |

---

## 20. Version & Status Tracking

| Phase | Status |
|---|---|
| Phase 0 — Environment & QEMU | ✅ Complete |
| Phase 1 — debootstrap base | ✅ Complete |
| Phase 2 — Kernel, systemd, boot | ✅ Complete |
| Phase 3 — px package manager | 🔄 Planned |
| Phase 4 — Repository & base packages | 📋 Planned |
| Phase 5 — ISO & installer | 📋 Planned |
| Phase 6 — AI stack | 📋 Planned |
| Phase 7 — KDE Plasma | 📋 Planned |
| Phase 8 — GPU | 📋 Planned |
| Phase 9 — Release & docs | 📋 Planned |

---

*Document created under Plan Mode. To place in project at `plan/PROJECT_SPECIFICATION.md`, switch to Build agent and copy from `/home/syamsul_kece/.opencode/plan/PROJECT_SPECIFICATION.md`.*