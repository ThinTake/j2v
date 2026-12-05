# Project Setup, Pinning, Cargo Profiles & Tooling

Reference for bootstrapping a new `anomalyco/rune` desktop application or hardening an existing one for fast, deterministic AI-agent development.

---

## 1. Scaffolding & Pinning `anomalyco/rune`

Install `rune-cli` to scaffold new apps and validate pins without custom scripts:

```sh
cargo install --git https://github.com/anomalyco/rune rune-cli
rune new my-app          # scaffolds pinned rev, [patch.crates-io], rune.toml, hot profile
rune doctor              # verifies rustc, platform deps, dx hot-patch status, and pins
rune check --pins-only   # verifies rev alignment across Cargo.toml and Cargo.lock
```

### Linux System Dependencies
- **Debian/Ubuntu:** `sudo apt-get install libxkbcommon-dev libwayland-dev libxkbcommon-x11-0 mesa-vulkan-drivers`
- **Fedora:** `sudo dnf install libxkbcommon-devel wayland-devel`
- **Arch:** `sudo pacman -S libxkbcommon wayland`

### Mandatory `[patch.crates-io]` Alignment
Cargo never inherits `[patch.crates-io]` from a git dependency. Copy every patch from `anomalyco/rune`'s root `Cargo.toml` into your workspace root `Cargo.toml` at the **exact same git URL and `rev`** as your `rune` dependencies:

```toml
[workspace.dependencies]
rune = { git = "https://github.com/anomalyco/rune", rev = "<RUNE_DEV_REV>" }
rune-kit = { git = "https://github.com/anomalyco/rune", rev = "<RUNE_DEV_REV>" }
rune-theme-opencode = { git = "https://github.com/anomalyco/rune", rev = "<RUNE_DEV_REV>" }
rune-motion = { git = "https://github.com/anomalyco/rune", rev = "<RUNE_DEV_REV>" }
# Optional companions at the exact same rev:
# rune-knobs, rune-register, rune-i18n, rune-notify, rune-mac, rune-mermaid, rune-fx, rune-perf

[patch.crates-io]
winit = { git = "https://github.com/anomalyco/rune", rev = "<RUNE_DEV_REV>" }
sctk-adwaita = { git = "https://github.com/anomalyco/rune", rev = "<RUNE_DEV_REV>" }
parley_engine = { git = "https://github.com/anomalyco/rune", rev = "<RUNE_DEV_REV>" }
wgpu-hal = { git = "https://github.com/anomalyco/rune", rev = "<RUNE_DEV_REV>" }
naga = { git = "https://github.com/anomalyco/rune", rev = "<RUNE_DEV_REV>" }
accesskit_windows = { git = "https://github.com/anomalyco/rune", rev = "<RUNE_DEV_REV>" }
accesskit_macos = { git = "https://github.com/anomalyco/rune", rev = "<RUNE_DEV_REV>" }
accesskit_atspi_common = { git = "https://github.com/anomalyco/rune", rev = "<RUNE_DEV_REV>" }
accesskit_unix = { git = "https://github.com/anomalyco/rune", rev = "<RUNE_DEV_REV>" }
```

When bumping Rune:
1. Check `git show <new-rev>:Cargo.toml` in `anomalyco/rune` for any added or removed `[patch.crates-io]` crates.
2. Update every Rune dependency and patch line together in a dedicated commit/PR.
3. Run `cargo check --workspace` and verify **zero** `Patch ... was not used in the crate graph` warnings.
4. Report Rune framework bugs upstream rather than adding brittle workarounds in app code.

---

## 2. Recommended Workspace Layout

Start lean and split `features/*` leaf crates as features grow:

```text
my-app/
├── AGENTS.md                   # <80 lines: commands, map, invariants, doc pointers
├── ARCHITECTURE.md             # Crate DAG, kernel registration, "which file do I touch?"
├── Cargo.toml                  # Workspace, Rune rev + patches, fast profiles, [workspace.lints]
├── clippy.toml                 # Disallowed non-deterministic methods
├── .cargo/config.toml          # git-fetch-with-cli, Windows +crt-static, platform flags
├── .config/nextest.toml        # Per-test timeouts & GPU test-group throttling
├── docs/
│   └── design-system.md        # Tokens, 4 pt scale, concentric radii, typography, copy
├── scripts/
│   ├── check                   # Single local verification command
│   ├── code-shape.py           # 800 warn / 1,500 cap ratcheting line check
│   ├── file-size-exceptions.txt
│   └── snap-set.sh             # Light + dark headless --snap + --tree helper
├── crates/
│   ├── app-core/               # #![forbid(unsafe_code)], zero Rune deps: domain, machines, persistence
│   ├── app-ui/                 # #![forbid(unsafe_code)]: Paint tokens, METRICS, DialogSize, widgets
│   └── app-kernel/             # #![forbid(unsafe_code)]: StateSlots, OverlayDispatcher, Commands, Scheduler
├── features/                   # Decoupled leaf feature crates (zero cross-feature deps, &mut dyn *Host)
└── apps/
    └── desktop/                # Thin Rune shell (main.rs, AppSpec, OS hosts, SCENES, headless tests)
```

---

## 3. Cargo Profiles & Workspace Lints (`Cargo.toml`)

Full debug info on dependencies inflates `target/` to ~15–20 GB per worktree and slows link times. Line tables keep readable backtraces while selective `-O3` keeps Rune's renderer and text shaping snappy in debug builds:

```toml
[workspace]
resolver = "3"
members = [
  "crates/app-core",
  "crates/app-ui",
  "crates/app-kernel",
  "apps/desktop",
]

[workspace.package]
edition = "2024"

[profile.dev]
debug = "line-tables-only"

[profile.dev.package."*"]
debug = false
opt-level = 1

# Keep frame-hot rendering, shaping, and image crates smooth in debug runs
[profile.dev.package.rune]
opt-level = 3
[profile.dev.package.rune-text]
opt-level = 3
[profile.dev.package.rune-image]
opt-level = 3
[profile.dev.package.parley_engine]
opt-level = 3
[profile.dev.package.image]
opt-level = 3
[profile.dev.package.flate2]
opt-level = 3

# Fastest local edit-compile-run loop
[profile.dev-fast]
inherits = "dev"
debug = 0
codegen-units = 64

# Fast optimized build for local release/perf testing
[profile.release-quick]
inherits = "release"
lto = false
codegen-units = 16
incremental = false

# Profiling symbols without fat-LTO build cost
[profile.perf]
inherits = "release-quick"
debug = 1

[profile.release]
lto = "thin"       # use "fat" + codegen-units = 1 for final shipped binaries
strip = true
incremental = false

[workspace.lints.rust]
unsafe_op_in_unsafe_fn = "deny"
unused_must_use = "deny"
unsafe_code = "warn"

[workspace.lints.clippy]
await_holding_lock = "deny"
await_holding_refcell_ref = "deny"
dbg_macro = "deny"
disallowed_methods = "warn"
disallowed_types = "deny"
let_underscore_must_use = "warn"
todo = "warn"
undocumented_unsafe_blocks = "warn"
```

Every workspace member opts into `[workspace.lints]` with:
```toml
[lints]
workspace = true
```

---

## 4. Hermeticity & Fast Toolchain Config

### `clippy.toml`
Block non-deterministic host calls across UI and feature crates so `--snap`, virtual clocks, fixture runs, and tests never leak real wall time, user env vars, or external browser launches:

```toml
allow-unwrap-in-tests = true
allow-expect-in-tests = true
allow-panic-in-tests = true
allow-dbg-in-tests = true

disallowed-methods = [
  { path = "std::env::var", reason = "read env once at startup and pass via AppEnv / Config" },
  { path = "std::time::SystemTime::now", reason = "use AppEnv::now_ms() or an injected clock for deterministic fixtures and tests" },
  { path = "rune::Tx::open_url", reason = "route through AppEnv::open_url so headless tests record links instead of launching a browser" },
]
```

### Repo `.cargo/config.toml`
Keep repo `.cargo/config.toml` focused on portable build correctness; put personal fast linkers (`lld`/`wild`/`lld-link`) and `sccache` in `~/.cargo/config.toml`:

```toml
[net]
git-fetch-with-cli = true

[target.'cfg(all(windows, target_env = "msvc"))']
rustflags = ["-C", "target-feature=+crt-static", "-C", "link-arg=/NODEFAULTLIB:libucrt.lib", "-C", "link-arg=/DEFAULTLIB:ucrt.lib"]

[env]
MACOSX_DEPLOYMENT_TARGET = "13.0"
```

### `.config/nextest.toml`
Prevents hung UI/async tests from stalling an agent run and bounds parallel GPU/offscreen contexts:

```toml
[profile.default]
slow-timeout = { period = "15s", terminate-after = 2 }
status-level = "slow"
final-status-level = "fail"
failure-output = "final"
fail-fast = false

[test-groups]
gpu = { max-threads = 2 }

[[profile.default.overrides]]
filter = "test(/scene|golden|ui::/)"
test-group = "gpu"
slow-timeout = { period = "30s", terminate-after = 2 }

[profile.ci]
slow-timeout = { period = "60s", terminate-after = 2 }
failure-output = "immediate-final"
```

---

## 5. Unified Local Check Script (`scripts/check`)

Give agents one memorable command with distinct exit codes so failures are immediately actionable:

```bash
#!/usr/bin/env bash
# Unified local verification loop:
#   scripts/check              fmt, code-shape, clippy (-D warnings), all tests
#   scripts/check ui::         fmt, code-shape, then matching nextest cases only
# Exit codes: 10 fmt, 11 clippy, 12 tests, 13 code-shape
set -uo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

stage() { printf '\n==> %s\n' "$1"; }

stage "fmt"
cargo fmt --all --check || exit 10

stage "code-shape"
python3 scripts/code-shape.py --check || exit 13

if [[ $# -eq 0 ]]; then
    stage "clippy"
    cargo clippy --locked --workspace --all-targets -- -D warnings || exit 11
fi

if command -v cargo-nextest >/dev/null 2>&1; then
    stage "test (nextest${1:+: $*})"
    cargo nextest run --locked --workspace --no-tests=warn "$@" || exit 12
else
    stage "test (cargo test${1:+: $*})"
    cargo test --locked --workspace -- "$@" || exit 12
fi
```

Make it executable (`chmod +x scripts/check`) and pair it with `scripts/code-shape.py` and `scripts/snap-set.sh` from this skill's `scripts/` directory.
