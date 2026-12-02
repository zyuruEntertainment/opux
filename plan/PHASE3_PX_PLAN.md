# Phase 3 — Technical Plan: Package Manager `px`

> **Status:** Planning (not implemented). Requires approval before Build Mode.
> **Companion:** `plan/ROADMAP.md` (Phase 3), `plan/PROJECT_SPECIFICATION.md` (Section 4).
> **Scope:** MVP only. Advanced features (signing, rollback UI, PXBUILD) are future.

---

## 1. Goals and non-goals

### Goals (MVP)
- `px sync`, `px search`, `px install`, `px remove`, `px upgrade`, `px query`, `px info`.
- Install/remove/upgrade packages from a local (`file://`) repository.
- Dependency resolution (direct deps, version constraints, topological sort, cycle detection).
- SHA-256 integrity verification for packages and index.
- Transactional install with staging and rollback on failure.
- SQLite-backed repository index and installed-package database.
- Path-traversal protection and file-conflict detection.

### Non-goals (MVP)
- Package signing / verification (design hook only).
- PXBUILD / source packaging (Phase 4).
- Virtual provides.
- Advanced resolver (optional deps, alternatives).
- Remote (HTTP) repositories (local only first; HTTP later).
- Installation scripts from packages (explicitly disabled for security).

---

## 2. Architecture

### 2.1 Layered design

```
┌──────────────────────────────────────────────┐
│ CLI (clap)  — argument parsing, output       │
├──────────────────────────────────────────────┤
│ Commands — sync/search/install/remove/...    │
├──────────────────────────────────────────────┤
│ Core — resolver, transaction, config         │
├──────────────────────────────────────────────┤
│ Storage — archive (.px), fsops, repo index   │
├──────────────────────────────────────────────┤
│ Data — SQLite (repo + installed), crypto     │
└──────────────────────────────────────────────┘
```

### 2.2 Module layout (single crate)

```
px/
├── Cargo.toml
├── src/
│   ├── main.rs              # entry point
│   ├── lib.rs               # library root (for tests)
│   ├── cli/
│   │   ├── mod.rs
│   │   ├── sync.rs
│   │   ├── search.rs
│   │   ├── install.rs
│   │   ├── remove.rs
│   │   ├── upgrade.rs
│   │   ├── query.rs
│   │   └── info.rs
│   ├── config.rs            # paths, repo URL, root dir
│   ├── error.rs             # error types
│   ├── package/
│   │   ├── mod.rs
│   │   ├── meta.rs          # META.toml parsing/validation
│   │   ├── version.rs       # SemVer + epoch + release
│   │   └── archive.rs       # .px read/verify
│   ├── repository/
│   │   ├── mod.rs
│   │   ├── index.rs         # SQLite repo index
│   │   └── sync.rs          # sync from source
│   ├── database/
│   │   ├── mod.rs
│   │   ├── schema.rs        # DDL
│   │   ├── installed.rs     # installed packages
│   │   └── files.rs         # installed file tracking
│   ├── resolver/
│   │   ├── mod.rs
│   │   ├── graph.rs         # dependency graph
│   │   └── constraints.rs   # version constraints
│   ├── transaction/
│   │   ├── mod.rs
│   │   ├── journal.rs       # transaction log
│   │   └── staging.rs       # staging dir management
│   ├── fsops/
│   │   ├── mod.rs
│   │   ├── extract.rs       # safe extraction
│   │   └── conflict.rs      # file conflict detection
│   └── crypto/
│       └── sha256.rs
└── tests/
    ├── meta_tests.rs
    ├── version_tests.rs
    ├── resolver_tests.rs
    ├── archive_tests.rs
    ├── conflict_tests.rs
    └── integration/
        └── install_remove.rs
```

### 2.3 Dependencies (Cargo)

| Crate | Purpose |
|---|---|
| `clap` | CLI parsing |
| `toml` | META.toml |
| `serde` / `serde_derive` | serialization |
| `rusqlite` | SQLite (bundled feature) |
| `tar` | tar archive |
| `zstd` | compression |
| `sha2` | SHA-256 |
| `semver` | version comparison (extended with epoch/release) |
| `walkdir` | directory traversal |
| `thiserror` | error types |
| `anyhow` | application errors (CLI layer) |
| `tempfile` | staging |
| `log` / `env_logger` | logging |

Build target: `build/px-target` (set via `CARGO_TARGET_DIR`).

---

## 3. Package format (`.px`)

### 3.1 Outer container

- zstd-compressed tar archive (`.tar.zst`).
- Top-level entries: `META.toml`, `data/`.

### 3.2 META.toml schema

```toml
name = "example"
version = "1.0.0"
epoch = 0
release = 1
arch = "x86_64"
description = "Example package"
url = "https://example.com"
license = "MIT"
depends = ["libc", "zlib>=1.2"]
makedepends = []
provides = []          # reserved (future)
conflicts = []         # reserved (future)
replaces = []          # reserved (future)
files = [
  { path = "/usr/bin/example", sha256 = "...", mode = "0755", size = 1234 },
]
# Scripts are reserved; NOT executed in MVP.
pre_install = ""
post_install = ""
pre_remove = ""
post_remove = ""
```

### 3.3 Validation rules

- `name`: non-empty, lowercase, `[a-z0-9._+-]+`.
- `version`: valid SemVer.
- `epoch`, `release`: non-negative integers.
- `arch`: `x86_64` (or `any`).
- `depends`: each entry parseable as constraint.
- `files`: paths must be absolute, normalized, no `..`, no traversal outside `/`.
- Archive must contain `META.toml` at root and `data/` directory.
- No symlinks in MVP (rejected for safety). (TBD: allow in future with validation.)
- No absolute paths in tar entries outside `data/`.

### 3.4 Integrity

- SHA-256 of the entire `.px` file recorded in repo index.
- Per-file SHA-256 recorded in META and verified on install.
- Mismatch → abort install, rollback.

---

## 4. SQLite schemas

### 4.1 Repository index (`repo.db`)

```sql
CREATE TABLE packages (
  id INTEGER PRIMARY KEY,
  name TEXT NOT NULL,
  version TEXT NOT NULL,
  epoch INTEGER NOT NULL DEFAULT 0,
  release INTEGER NOT NULL DEFAULT 1,
  arch TEXT NOT NULL,
  description TEXT,
  url TEXT,
  license TEXT,
  sha256 TEXT NOT NULL,
  filename TEXT NOT NULL,
  size INTEGER NOT NULL,
  repo_url TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  UNIQUE(name, version, epoch, release, arch)
);

CREATE TABLE package_deps (
  package_id INTEGER NOT NULL REFERENCES packages(id) ON DELETE CASCADE,
  dep_name TEXT NOT NULL,
  constraint TEXT,          -- e.g. ">=1.0", "=", NULL for any
  optional INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE package_files (
  package_id INTEGER NOT NULL REFERENCES packages(id) ON DELETE CASCADE,
  path TEXT NOT NULL,
  sha256 TEXT NOT NULL,
  mode TEXT NOT NULL,
  size INTEGER NOT NULL
);

CREATE INDEX idx_packages_name ON packages(name);
CREATE INDEX idx_deps_name ON package_deps(dep_name);
```

### 4.2 Installed package database (`installed.db`)

Location: `/var/lib/px/installed.db`

```sql
CREATE TABLE installed_packages (
  id INTEGER PRIMARY KEY,
  name TEXT NOT NULL UNIQUE,
  version TEXT NOT NULL,
  epoch INTEGER NOT NULL DEFAULT 0,
  release INTEGER NOT NULL DEFAULT 1,
  arch TEXT NOT NULL,
  description TEXT,
  sha256 TEXT NOT NULL,
  install_date TEXT NOT NULL
);

CREATE TABLE installed_files (
  id INTEGER PRIMARY KEY,
  package_id INTEGER NOT NULL REFERENCES installed_packages(id) ON DELETE CASCADE,
  path TEXT NOT NULL UNIQUE,
  sha256 TEXT NOT NULL,
  mode TEXT NOT NULL,
  size INTEGER NOT NULL,
  is_dir INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE installed_deps (
  package_id INTEGER NOT NULL REFERENCES installed_packages(id) ON DELETE CASCADE,
  dep_name TEXT NOT NULL,
  constraint TEXT
);

CREATE TABLE transactions (
  id INTEGER PRIMARY KEY,
  timestamp TEXT NOT NULL,
  type TEXT NOT NULL,        -- install|remove|upgrade
  status TEXT NOT NULL,      -- pending|committed|rolled_back|failed
  packages TEXT NOT NULL     -- JSON array of package names
);

CREATE TABLE transaction_files (
  id INTEGER PRIMARY KEY,
  transaction_id INTEGER NOT NULL REFERENCES transactions(id) ON DELETE CASCADE,
  path TEXT NOT NULL,
  action TEXT NOT NULL,      -- added|modified|removed
  backup_path TEXT           -- path in staging backup, if applicable
);
```

---

## 5. Dependency resolver

### 5.1 Version comparison

- Format: `epoch:version-release` (epoch defaults 0, release defaults 1).
- Compare epoch first, then SemVer version, then release.
- Use `semver` crate for version, with epoch/release as outer comparison.

### 5.2 Constraint parsing

Supported operators (v1): ``, `=`, `>=`, `<=`, `>`, `<`. (No `~=` or `^` in v1; TBD.)

Examples: `libc`, `zlib>=1.2.0`, `openssl=3.0.0`.

### 5.3 Algorithm

1. Build candidate set: for each dependency name, collect all available packages (repo) plus installed packages satisfying the package's own constraints.
2. For each dependency, select the highest version satisfying the constraint. If none → fail with missing dependency error.
3. Build directed graph: node = package, edge = dependency.
4. Detect cycles (DFS). If cycle → fail.
5. Topological sort (Kahn's algorithm) → install order.
6. Installed packages are considered satisfied if version meets constraint (no reinstall unless upgrade).

### 5.4 Conflict handling (v1)

- If a file to be installed already exists and is owned by another package → fail (no overwrite).
- If owned by the same package (upgrade) → allowed.
- Unowned files (not tracked) → fail unless `--force` (TBD; default fail).

---

## 6. Transaction lifecycle

```
validate → resolve → fetch → verify → stage → begin DB tx
  → install files (backup + write) → update DB → commit → cleanup
  On any failure: rollback (restore backups, revert DB) → mark failed
```

### 6.1 Staging

- Staging root: `/var/lib/px/staging/<txid>/`.
- Each package extracted into `staging/<txid>/<pkg>/data/`.
- Backups of overwritten/removed files stored in `staging/<txid>/backup/`.

### 6.2 Journal

- Transaction row created with status `pending` before file operations.
- Each file operation recorded in `transaction_files`.
- On completion: status `committed`.
- On failure: status `failed` or `rolled_back`.

### 6.3 Recovery

- On startup, if a `pending` transaction exists, px reports it and suggests `px repair` (TBD command) to rollback.
- v1: auto-rollback on next invocation is TBD; minimal: warn and require manual recovery.

### 6.4 Root requirement

- Commands that modify state (`install`, `remove`, `upgrade`, `sync` writing to system) require `uid == 0`.
- Read-only commands (`search`, `info`, `query`) may run as any user.

---

## 7. CLI specification

```
px sync [--repo <URL>] [--dry-run]
px search <query>
px info <package>
px install <pkg>... [--dry-run] [--no-deps]
px remove <pkg>... [--dry-run]
px upgrade [<pkg>...] [--dry-run]
px query [<package>]
px --version
px --help
```

### Exit codes

| Code | Meaning |
|---|---|
| 0 | Success |
| 1 | General error |
| 2 | Usage error |
| 3 | Permission (not root) |
| 4 | Dependency resolution failure |
| 5 | Integrity verification failure |
| 6 | Transaction failure / rollback |

### Output

- Human-readable by default.
- `--quiet` and `--verbose` flags (TBD).

---

## 8. Security model (MVP)

- No installation scripts executed.
- Metadata validated before use.
- No path traversal (reject `..`, absolute escapes, symlinks).
- No overwriting files owned by other packages without explicit policy.
- Root required for mutating operations.
- Dry-run mode available (`--dry-run`).
- SHA-256 verification mandatory; missing/mismatch → abort.

### Future (v2)

- GPG signature verification (design hook: store signature field in META and repo index).
- Sandboxed script execution.
- Repository trust pinning.

---

## 9. Configuration

Config file: `/etc/px/px.conf` (TBD path) or env vars.

```toml
repo_url = "file:///home/syamsul_kece/opux-build/repo"
root_dir = "/"
db_path = "/var/lib/px/installed.db"
repo_db_path = "/var/cache/px/repo.db"
staging_dir = "/var/lib/px/staging"
```

For testing, override via env: `PX_ROOT`, `PX_REPO_URL`, `PX_DB_PATH`.

---

## 10. Testing strategy

### Unit tests
- `meta_tests`: META.toml parsing, validation, rejection of invalid.
- `version_tests`: comparison, epoch, release, constraints.
- `resolver_tests`: topological sort, cycle detection, missing deps, version selection.
- `archive_tests`: .px extraction, traversal rejection, checksum.
- `conflict_tests`: file conflict detection.

### Integration tests
- Local repository with test packages.
- Install → query → remove cycle.
- Upgrade path.
- Rollback on failure (simulated).
- Dry-run (no filesystem changes).

### Fuzz / security tests
- Malformed archives.
- Path traversal attempts (`../`, absolute paths, symlinks).
- Checksum mismatch.
- Concurrent operations (TBD).

### Tooling
- `cargo test`, `cargo clippy`, `cargo fmt --check`.
- CI via GitHub Actions (TBD).

---

## 11. Resource estimates (Phase 3)

| Item | Estimate |
|---|---|
| Rust build (px) | 2–4 GB RAM, ~5 GB disk (target dir) |
| px binary size | ~5–10 MB |
| Installed DB | < 1 MB (small package set) |
| Repo index | scales with package count |
| Staging (during install) | size of package(s) |

Build uses `-j2` to stay within 7 GB RAM.

---

## 12. Milestones (Phase 3)

| Milestone | Deliverable |
|---|---|
| M3.1 | Crate skeleton + metadata parser + version comparison + unit tests |
| M3.2 | `.px` archive reader + SHA-256 + traversal protection |
| M3.3 | SQLite repo index + `px sync` (file://) |
| M3.4 | Installed package DB + file tracking |
| M3.5 | Dependency resolver (topological sort, cycles, constraints) |
| M3.6 | Transaction + staging + rollback |
| M3.7 | CLI: sync, search, info, query, install, remove, upgrade |
| M3.8 | Conflict detection, dry-run, root check |
| M3.9 | Integration tests + install into opux rootfs |
| M3.10 | Documentation + release binary |

---

## 13. Placement in opux

- Binary: `/usr/bin/px` in rootfs (built on host, copied during Phase 4 packaging).
- Build output: `build/px-target` (host).
- Source: `px/` in project (flashdisk).
- Config: `/etc/px/px.conf`.
- Data: `/var/lib/px/`.

---

## 14. Risks and mitigations

| Risk | Mitigation |
|---|---|
| Resolver complexity | Start with direct deps + topological sort; defer advanced features |
| Transaction safety | Staging + journal + rollback; extensive tests |
| SQLite concurrency | Single-writer; lock handling |
| Cross-filesystem (VFAT) | Build on internal storage only; source on flashdisk |
| RAM during build | `-j2`, monitor memory |

---

## 15. Acceptance criteria (Phase 3)

- [ ] `px sync` downloads repo index from `file://` repo.
- [ ] `px search` returns matching packages.
- [ ] `px info` displays package metadata.
- [ ] `px query` lists installed packages.
- [ ] `px install <pkg>` installs package and dependencies.
- [ ] `px remove <pkg>` removes package and tracks files.
- [ ] `px upgrade` upgrades installed packages.
- [ ] SHA-256 mismatch aborts install.
- [ ] Malformed archive / path traversal rejected.
- [ ] File conflict detected.
- [ ] Rollback on failure restores state.
- [ ] Dry-run makes no changes.
- [ ] Non-root cannot mutate system.
- [ ] Unit tests pass (`cargo test`).
- [ ] Binary runs on opux (QEMU).

---

## 16. TBD items

- HTTP repository support (when?).
- Signature format (GPG vs minisign).
- Conflict resolution policy details.
- Concurrent operation locking.
- `px repair` / auto-recovery.
- `--quiet` / `--verbose` output modes.
- Package groups / metapackages (e.g., `opux-ai`).

---

*Planning document. No code implemented. No opux system modified.*