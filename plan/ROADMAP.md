# ROADMAP — OS "opux"

> Distro Linux custom (independen, dikembangkan bertahap) berbasis bootstrap Debian,
> dioptimalkan untuk pemrograman AI, x86_64, systemd, package manager `px`.
> v1: terminal-only. Desktop KDE Plasma menyusul.

---

## 0. Ringkasan Keputusan

| Komponen | Keputusan |
|---|---|
| Nama OS | opux |
| Hostname default | opuxer |
| Arsitektur | x86_64 |
| Kernel | Mainline Linux (konfigurasi kustom) |
| Init | systemd |
| Shell default | bash |
| Package manager | px (Rust, format `.px`, repo sendiri) |
| Filesystem | ext4 |
| Bootloader | GRUB |
| Initramfs | dracut |
| Desktop v1 | Terminal-only |
| File manager awal | Midnight Commander (mc) |
| Installer awal | dialog / whiptail |
| Virtualisasi dev | QEMU (x86_64) |
| Bootstrap | Debian debootstrap minimal (hanya fondasi awal) |
| Bahasa | C, Assembly, C++, Rust (px & tooling) |
| AI stack v1 | Python + pip/uv, PyTorch/TF/JAX (CPU), Ollama, llama.cpp, vLLM |
| GPU | CPU-only dulu |

Catatan: opux adalah distro independen yang sedang dikembangkan. Debian hanya digunakan sebagai bootstrap awal; repository dan paket opux sendiri akan dibangun pada Phase 4.

---

## 1. Arsitektur Penyimpanan

### 1.1 Prinsip
- **Source code & Git repository** berada di project dir (flashdisk atau lokasi lain).
- **Seluruh hasil build** (kompilasi, temporary, cache, rootfs, kernel build, ISO) berada di penyimpanan internal `/home/syamsul_kece/opux-build`.
- Flashdisk **tidak** digunakan sebagai lokasi build aktif.
- **Jangan mengasumsikan mount point selalu sama.** Gunakan konfigurasi + validasi.

### 1.2 Mekanisme konfigurasi lokasi

File `config/opux.env.example` (di project):

```bash
# Override lokasi project (opsional). Default: auto-detect via marker .opux-root
# OPUX_PROJECT_DIR="/run/media/syamsul_kece/FLASHDISK/opux"

# Lokasi build (wajib di penyimpanan internal)
OPUX_BUILD_DIR="/home/syamsul_kece/opux-build"

# Minimum free space (GB) yang harus tersedia di build dir
OPUX_MIN_FREE_GB=30
```

Skrip `scripts/env.sh`:
1. Cari root project dengan menelusuri ke atas dari `$PWD` mencari marker `.opux-root`. Jika tidak ketemu, pakai `$OPUX_PROJECT_DIR`.
2. Validasi `OPUX_BUILD_DIR`:
   - direktori ada & writable,
   - **bukan** berada di filesystem yang sama dengan project dir (cek `df` / `stat -c %m`),
   - free space >= `OPUX_MIN_FREE_GB`.
3. Ekspor variabel: `OPUX_ROOT`, `OPUX_BUILD`, `OPUX_SRC`, `OPUX_CACHE`, `OPUX_OUT`.
4. Cetak peringatan jika mount point berbeda dari default yang diharapkan (tidak fatal).

### 1.3 Symbolic link

```
$OPUX_ROOT/build  ->  $OPUX_BUILD_DIR   (mis. /home/syamsul_kece/opux-build)
```

Pembuatan (sekali, oleh user, tanpa sudo):
```bash
mkdir -p /home/syamsul_kece/opux-build
cd "$OPUX_ROOT"
[ -e build ] || ln -s /home/syamsul_kece/opux-build build
```

Aturan:
- Jika `build` sudah ada (file/dir/symlink), **jangan overwrite**; laporkan.
- Jangan hapus atau pindahkan data project yang sudah ada.
- Semua skrip build menggunakan `$OPUX_BUILD`, bukan path hardcoded.

### 1.4 Pemetaan direktori

```
opux/ (project, flashdisk/any mount)
├── .opux-root
├── plan/ROADMAP.md
├── config/opux.env.example
├── scripts/
│   ├── env.sh
│   ├── qemu-run.sh
│   ├── build-image.sh
│   └── ...
├── kernel/config/
├── packages/              # resep PXBUILD
│   ├── base/
│   ├── ai/
│   └── desktop/
├── px/                    # source px (Rust)
├── installer/
├── docs/
├── tests/
└── build -> /home/.../opux-build   (symlink)

opux-build/ (internal storage only)
├── toolchains/
├── debootstrap/
│   ├── base/              # hasil debootstrap
│   └── work/
├── kernel-build/
├── systemd-build/
├── rootfs/
│   ├── base/
│   └── opux/
├── px-target/
├── packages-out/          # .px hasil build
├── repo/                  # repository opux
├── iso/
├── cache/
└── logs/
```

---

## 2. Diagram Alur Bootstrap

```
[Host: Ubuntu 26.04]
   |
   v
[Phase 0] Install tools (QEMU, nasm, cmake, rust, grub, dracut)
   + validasi QEMU boot test image
   |
   v
[Phase 1] debootstrap minimal Debian -> build/debootstrap/base
   |  (bootstrap only; bukan distro final)
   v
[Phase 2] Build mainline kernel + systemd + dracut initramfs
   |  install ke rootfs -> build/rootfs/opux
   v
[Phase 2] Konfigurasi boot: GRUB, fstab (ext4), hostname=opuxer, user
   |
   v
[Phase 3] Build px (Rust) -> install ke rootfs
   |
   v
[Phase 4] Package base system sebagai .px -> repo opux
   |
   v
[Phase 5] Build ISO + installer terminal (dialog/whiptail)
   |
   v
[QEMU test: boot, install ke disk virtual, login]
   |
   v
[Phase 6] AI programming stack
   |
   v
[Phase 7] KDE Plasma
   |
   v
[Phase 8] GPU acceleration
   |
   v
[Phase 9] Release & dokumentasi
```

---

## 3. Diagram Hubungan px dengan Repository opux

```
Developer menulis resep PXBUILD
        |
        v
   px build  --->  menghasilkan .px (zstd tar + META.toml)
        |
        v
   px repo-add  --->  Repository opux (repo.db + file .px)
        |                (lokal: file://  atau remote: http://)
        v
   Klien: px sync  (unduh repo.db)
        |
        v
   px install <pkg>
        - resolve dependensi
        - unduh .px
        - verifikasi checksum
        - ekstrak ke /
        - jalankan pre/post install scripts
        |
        v
   Sistem terpasang
```

Format `.px`:
```
pkg-<name>-<version>.px  (zstd tar)
├── META.toml   # name, version, epoch, release, arch, desc, url, license
│               # depends[], makedepends[], provides[], conflicts[], replaces[]
│               # files: [{path, sha256, mode}]
│               # scripts: pre_install, post_install, pre_remove, post_remove
└── data/       # tree file yang di-install ke /
```

Perintah px (MVP): `sync, search, install, remove, upgrade, query, build, repo-add`.

---

## 4. Roadmap Phase

### Phase 0 — Environment & Validasi QEMU

- **Tujuan:** host siap mem-build & boot image di QEMU.
- **Pekerjaan teknis:**
  - Install paket: `qemu-system-x86`, `nasm`, `cmake`, `build-essential`, `grub-pc-bin`, `grub-common`, `xorriso`, `mtools`, `e2fsprogs`, `zstd`.
  - Install Rust via rustup (user-space).
  - Buat struktur direktori + symlink `build`.
  - Buat skrip `scripts/env.sh` dan `scripts/qemu-run.sh`.
  - Verifikasi QEMU boot test image.
- **Struktur direktori:** seperti §1.4.
- **Dependency:** Ubuntu 26.04, internet, sudo (oleh user).
- **Estimasi storage:** 3–5 GB.
- **Resource:** RAM 1–2 GB, CPU 2 core, disk low.
- **Risiko:** sudo butuh password interaktif; mount point flashdisk berubah.
- **Kriteria keberhasilan:** `qemu-system-x86_64 --version` tersedia; QEMU boot test image.
- **Pengujian:** boot image uji (mis. Ubuntu cloud image) di QEMU; cek serial console.

### Phase 1 — Bootstrap Base via debootstrap

- **Tujuan:** buat rootfs minimal Debian sebagai bootstrap awal (bukan distro final).
- **Pekerjaan teknis:**
  - `debootstrap` (stable) ke `build/debootstrap/base`.
  - chroot: set locale, timezone, hostname, user, apt.
  - Bersihkan cache apt.
- **Struktur:** `build/debootstrap/{base,work}`.
- **Dependency:** Phase 0, `debootstrap`, `qemu-user-static` (opsional, arch sama).
- **Estimasi storage:** 2–3 GB.
- **Resource:** RAM 1–2 GB, CPU 2 core.
- **Risiko:** jaringan; versi paket.
- **Kriteria keberhasilan:** chroot masuk, `apt` berfungsi, bash prompt.
- **Pengujian:** `chroot ... /bin/bash`, `dpkg --print-architecture`.

### Phase 2 — Kernel, systemd, rootfs, Boot

- **Tujuan:** build mainline kernel + systemd + dracut, rakit rootfs opux, boot di QEMU.
- **Pekerjaan teknis:**
  - Download kernel source; konfigurasi kustom (virtio, ext4, 9p, serial console); build.
  - Build/install systemd + dependensi ke rootfs.
  - Buat initramfs dengan dracut.
  - Gabungkan ke `build/rootfs/opux`.
  - Konfigurasi GRUB, fstab (ext4), hostname `opuxer`.
- **Struktur:** `build/{kernel-build,systemd-build,rootfs/opux,initramfs}`.
- **Dependency:** Phase 1, `build-essential`, `libelf-dev`, `bc`, `flex`, `bison`.
- **Estimasi storage:** 15–20 GB.
- **Resource:** RAM 4–6 GB (build kernel `-j4`; gunakan `-j2` jika RAM terbatas), CPU 4 core.
- **Risiko:** OOM, konfigurasi kernel kurang driver, dependensi systemd.
- **Kriteria keberhasilan:** QEMU boot ke multi-user target, login, `systemctl` aktif.
- **Pengujian:** boot QEMU, `systemctl is-system-running`, cek journal.

> **Status identitas (setelah baseline boot):** rootfs sudah diberi identitas OPux
> (`/etc/os-release`, `/etc/issue`, `/etc/issue.net`, `/etc/motd`,
> `/etc/profile.d/opux.sh`) dengan `ID=opux`, `ID_LIKE=debian`, `VERSION_ID=0.1.0`.
> Default target diset `multi-user.target` untuk v1 terminal-only. Sumber
> kebenaran ada di `scripts/phase2-install-systemd.sh` agar identitas tidak hilang
> saat rootfs dibuat ulang. `/etc/debian_version` tetap dipertahankan sebagai
> jejak bootstrap Debian.

### Phase 3 — Package Manager px

> **Status (M3.1–M3.3 selesai):** crate `px`, metadata parser + version comparison,
> `.px` archive reader, SQLite repository index, dan `px sync` (`file://`) sudah
> diimplementasikan dan diuji. Masih tertunda: `search`, `install`, `remove`,
> `upgrade`, `query`, dependency resolver, PXBUILD, dan `repo-add`. Jangan
> menganggap Phase 3 selesai sebelum command-command tersebut tersedia.

- **Tujuan:** implementasi px (Rust): install/remove/upgrade/sync/build.
- **Pekerjaan teknis:**
  - Proyek Rust di `px/`.
  - Definisikan format `.px` dan `META.toml`.
  - Index repo (SQLite), resolver dependensi.
  - CLI: sync, search, install, remove, upgrade, query, build, repo-add.
  - Build statis; install ke rootfs.
- **Struktur:** `px/src`, `build/px-target`.
- **Dependency:** Phase 2, Rust toolchain.
- **Estimasi storage:** 5 GB.
- **Resource:** RAM 2–4 GB (cargo), CPU 4 core.
- **Risiko:** desain format berubah; resolver kompleks.
- **Kriteria keberhasilan:** `px install/remove` bekerja di opux.
- **Pengujian:** unit test + integrasi di QEMU.

### Phase 4 — Repository Resmi & Paket Dasar

- **Tujuan:** paketkan base system sebagai `.px`, host repo opux.
- **Pekerjaan teknis:**
  - Tulis resep `PXBUILD` untuk paket base.
  - Build `.px`, `repo-add` ke `build/repo`.
  - Sync & install di sistem.
- **Struktur:** `packages/base/`, `build/repo/`, `build/packages-out/`.
- **Dependency:** Phase 3.
- **Estimasi storage:** 10–15 GB.
- **Resource:** RAM/CPU sedang.
- **Risiko:** memaketkan semua base deps besar; mulai dari subset.
- **Kriteria keberhasilan:** `px sync` + `px install` paket inti.
- **Pengujian:** siklus install/remove di QEMU.

### Phase 5 — ISO Bootable & Installer Terminal

- **Tujuan:** ISO bootable + installer dialog/whiptail.
- **Pekerjaan teknis:**
  - Skrip pembuatan ISO (`grub-mkrescue`).
  - Installer: partisi ext4, install base, set hostname, user, GRUB.
- **Struktur:** `installer/`, `build/iso/`.
- **Dependency:** Phase 4.
- **Estimasi storage:** 5 GB.
- **Resource:** RAM/CPU rendah.
- **Risiko:** bug installer (aman di QEMU).
- **Kriteria keberhasilan:** ISO boot di QEMU, install ke disk, reboot berhasil.
- **Pengujian:** alur install penuh di QEMU.

### Phase 6 — AI Programming Stack

- **Tujuan:** Python + ML + LLM tooling.
- **Pekerjaan teknis:**
  - Resep paket: `python`, `uv`, `pytorch-cpu`, `tensorflow-cpu`, `jax-cpu`, `ollama`, `llama.cpp`, `vllm`.
  - Metapackage `opux-ai`.
- **Struktur:** `packages/ai/`.
- **Dependency:** Phase 5 (atau 4).
- **Estimasi storage:** 20–40 GB.
- **Resource:** RAM 4 GB (build llama.cpp), CPU sedang.
- **Risiko:** wheel besar, jaringan, konflik versi.
- **Kriteria keberhasilan:** `import torch` & `ollama run` berjalan.
- **Pengujian:** smoke test di QEMU.

### Phase 7 — KDE Plasma

- **Tujuan:** desktop environment.
- **Pekerjaan teknis:**
  - Paketkan Plasma + deps, SDDM, PipeWire, fonts, tema.
- **Struktur:** `packages/desktop/`.
- **Dependency:** Phase 5.
- **Estimasi storage:** 30–40 GB.
- **Resource:** build berat; gunakan `-j2`.
- **Risiko:** waktu build lama; dependensi.
- **Kriteria keberhasilan:** boot ke Plasma di QEMU.
- **Pengujian:** sesi GUI.

### Phase 8 — GPU Acceleration

- **Tujuan:** driver NVIDIA/AMD + CUDA/ROCm.
- **Pekerjaan teknis:**
  - Paket driver/toolkit; wheel GPU.
- **Dependency:** Phase 7 (atau 6).
- **Estimasi storage:** 15 GB.
- **Resource:** sedang.
- **Risiko:** lisensi driver proprietary; pengujian butuh GPU fisik (QEMU passthrough opsional).
- **Kriteria keberhasilan:** `nvidia-smi` / `rocminfo` di hardware nyata.

### Phase 9 — Release & Dokumentasi

- **Tujuan:** polish, dokumen, rilis ISO, repo publik.
- **Dependency:** Phase 5+.
- **Estimasi storage:** minimal.
- **Kriteria keberhasilan:** artefak rilis publik tersedia.

---

## 5. Roadmap Milestone

| Milestone | Phase | Target |
|---|---|---|
| M0: Host siap & QEMU boot | 0 | environment tervalidasi |
| M1: Base rootfs chroot | 1 | debootstrap berfungsi |
| M2: Boot ke shell systemd | 2 | multi-user target |
| M3: px berfungsi | 3 | install/remove paket |
| M4: Repo opux berfungsi | 4 | sync + install core |
| M5: ISO installable | 5 | install ke disk virtual |
| M6: AI stack jalan | 6 | torch + ollama |
| M7: Desktop Plasma | 7 | sesi GUI |
| M8: GPU support | 8 | driver + toolkit |
| M9: Rilis publik | 9 | ISO + repo publik |

---

## 6. Estimasi Resource Kumulatif

| Phase | Disk (GB) | RAM puncak (GB) | CPU |
|---|---|---|---|
| 0 | 3–5 | 2 | 2 |
| 1 | 2–3 | 2 | 2 |
| 2 | 15–20 | 6 | 4 |
| 3 | 5 | 4 | 4 |
| 4 | 10–15 | 3 | 2 |
| 5 | 5 | 2 | 2 |
| 6 | 20–40 | 4 | 4 |
| 7 | 30–40 | 6 | 4 (pakai -j2) |
| 8 | 15 | 4 | 4 |
| 9 | 2 | 2 | 2 |

Puncak kumulatif ~100–120 GB, masih di bawah 175 GB internal. Monitor disk; bersihkan cache build bila perlu. Hindari `-j` tinggi saat RAM terbatas.

---

## 7. Phase 0 — Daftar Pekerjaan Siap Dieksekusi (setelah persetujuan)

> Jangan jalankan sebelum planning disetujui. Semua perintah yang butuh sudo dijalankan oleh user.

1. Buat direktori build internal:
   ```bash
   mkdir -p /home/syamsul_kece/opux-build/{toolchains,debootstrap,rootfs,iso,cache,logs}
   ```
2. Inisialisasi marker & struktur project (tanpa menghapus data existing):
   ```bash
   cd /run/media/syamsul_kece/FLASHDISK/opux
   [ -f .opux-root ] || touch .opux-root
   mkdir -p plan config scripts kernel/config packages/base packages/ai packages/desktop px installer docs tests
   ```
3. Buat symlink (jika belum ada):
   ```bash
   [ -e build ] || ln -s /home/syamsul_kece/opux-build build
   ```
4. Install paket host (user, sudo):
   ```bash
   sudo apt update
   sudo apt install -y qemu-system-x86 nasm cmake build-essential \
     grub-pc-bin grub-common xorriso mtools e2fsprogs zstd debootstrap
   ```
5. Install Rust (user-space):
   ```bash
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
   ```
6. Inisialisasi git (jika belum):
   ```bash
   git init
   ```
7. Buat `scripts/env.sh` (resolusi path + validasi) dan `config/opux.env.example`.
8. Verifikasi:
   ```bash
   source scripts/env.sh
   qemu-system-x86_64 --version
   rustc --version
   ```

---

## 8. Aturan Pengerjaan (ringkas)

- Saat ini hanya revisi planning; jangan install/build/ubah sistem.
- Jangan hapus file; jangan eksekusi sudo.
- px belum diimplementasikan sampai Phase 3.
- Jangan klaim opux independen sepenuhnya sebelum repo & paket sendiri tercapai (Phase 4).
- Semua artefak build di `/home`, bukan flashdisk.
- Path tidak di-hardcode; gunakan `scripts/env.sh`.

---

*File ini disimpan di Plan Mode. Setelah disetujui, salin ke `plan/ROADMAP.md` di project dan mulai Phase 0.*