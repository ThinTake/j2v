# J2V Helper Scripts Guide

Small, single-purpose scripts in [`scripts/`](.) that automate the repetitive
parts of building, verifying, packaging, and shipping J2V. Every script has a
Bash (`.sh`, Linux/macOS/WSL) and — where it makes sense on Windows — a
PowerShell (`.ps1`) twin with the same flags and behavior.

| Script | Purpose | Platforms |
|--------|---------|-----------|
| [`package.sh` / `package.ps1`](#packaging--packagesh--packageps1) | Compile binaries + assemble a portable ZIP/tarball in `dist/` | `.sh`: Linux/macOS/WSL · `.ps1`: Windows |
| [`generate-third-party-licenses.py`](#third-party-licenses--generate-third-party-licensespy) | Inspect `cargo metadata` and generate standard `THIRD_PARTY_LICENSES.md` | Python 3 (Cross-platform) |
| [`selfcheck.sh`](#verification--selfchecksh) | Build `j2v-cli`, run workspace tests, validate every `examples/*.json` | Linux/macOS/WSL (Bash) |
| [`docker-push.sh` / `docker-push.ps1`](#docker--docker-pushsh--docker-pushps1) | Build the production image and push it to a custom registry | Both |
| [`bump-version.sh` / `bump-version.ps1`](#release--bump-versionsh--bump-versionps1) | Bump workspace version + re-sync `Cargo.lock` | Both |

All Bash scripts use `set -euo pipefail` (fail fast); all PowerShell scripts
use `$ErrorActionPreference = "Stop"`. Run them from anywhere — each script
resolves the repository root from its own location. Every script supports
`-h` / `--help`.

---

## Packaging — `package.sh` / `package.ps1`

Compiles `j2v-cli`, `j2v-server`, the standalone desktop live-preview app
(`apps/j2v-preview`), and the dynamic extensions (`j2v-math`, `j2v-3d`), then
assembles a self-contained folder with the binaries, `extensions/`, bundled
fonts, docs, curated examples, and a generated `QUICKSTART.md`. Compresses to
`.zip` (Windows) or `.tar.gz` (Unix) unless told otherwise.

**Prerequisites:** Rust toolchain (`cargo`), `strip` (optional, release only),
`zip`/`tar` handled by the OS.

```bash
# Unix: full release package -> dist/j2v-v0.1.0-linux-x64.tar.gz
./scripts/package.sh

# Skip rebuilding, package existing target/ artifacts
./scripts/package.sh --skip-build

# Dev-profile package, folder only (no archive), custom output dir
./scripts/package.sh --profile dev --no-zip --output-dir out

# Cross-compile package for a target triple
./scripts/package.sh --target aarch64-unknown-linux-gnu
```

```powershell
# Windows: full release package -> dist\j2v-v0.1.0-windows-x64.zip
.\scripts\package.ps1

# Skip rebuilding, folder only
.\scripts\package.ps1 -SkipBuild -NoZip -OutputDir out
```

| Flag | Default | Meaning |
|------|---------|---------|
| `--profile <release\|dev>` / `-Profile` | `release` | Cargo build profile |
| `--skip-build` / `-SkipBuild` | off | Package existing `target/` artifacts without rebuilding |
| `--no-zip` / `-NoZip` | off | Assemble the folder only, skip archive creation |
| `--output-dir <path>` / `-OutputDir` | `dist` | Destination for the package folder + archive |
| `--target <triple>` / `-Target` | host | Rust target triple for cross-compilation |

> **Windows note:** `package.ps1` sets short `CARGO_TARGET_DIR` /
> `CARGO_HOME` paths (`C:\rust\...`) when available, to avoid `MAX_PATH`
> (260-char) failures in deep dependency trees (Skia, HarfBuzz, WGPU).

---

## Third-Party Licenses — `generate-third-party-licenses.py`

Inspects `cargo metadata` across all workspace crates and generates a comprehensive,
standardized `THIRD_PARTY_LICENSES.md` file. It automatically catalogs all ~850 direct
and transitive Rust dependencies, documents MPL-2.0 weak copyleft notices & source
availability (Symphonia, LightningCSS), includes Google Skia & FreeType attributions,
Kiss3d vendored BSD notices, bundled OFL fonts, icon pack terms, and AI model terms.

Called automatically by `package.sh` and `package.ps1` during distribution packaging.

**Prerequisites:** Python 3.

```bash
# Generate / refresh repo-level THIRD_PARTY_LICENSES.md
python scripts/generate-third-party-licenses.py

# Check if THIRD_PARTY_LICENSES.md is up to date (for CI)
python scripts/generate-third-party-licenses.py --check

# Output to a custom path
python scripts/generate-third-party-licenses.py --output dist/THIRD_PARTY_LICENSES.md
```

---

## Verification — `selfcheck.sh`

End-to-end sanity check for the working tree. It builds `j2v-cli`, runs
`cargo test --workspace`, then validates and resolves the duration of every
`examples/*.json` project.

**Prerequisites:** Bash, Rust toolchain, `jq`.

```bash
./scripts/selfcheck.sh
# ==> Building j2v-cli...
# ==> Running workspace tests...
# ==> Validating example projects corpus...
# ==> All selfchecks passed!
```

Use it before committing or after touching `j2v-types` / `j2v-timeline`
grammar, layout, or animation code — it catches corpus regressions that unit
tests miss.

---

## Docker — `docker-push.sh` / `docker-push.ps1`

Builds the production image from the root `Dockerfile` (`j2v` + `j2v-server`
+ RaTeX/3D extensions on `debian-slim` with FFmpeg, healthcheck on
`/health`) and pushes it to your own registry. The tag defaults to the
workspace version (`v0.1.0`), and `:latest` is also tagged + pushed unless
disabled.

**Prerequisites:** Docker CLI (and `buildx` for multi-arch). Log in first —
the scripts never handle credentials:

```bash
# GitHub Container Registry (use a PAT with write:packages)
echo "$CR_PAT" | docker login ghcr.io -u <github-user> --password-stdin

# Docker Hub
docker login -u <dockerhub-user>

# Private registry (Coolify / Dokploy / self-hosted)
docker login registry.example.com -u <user>
```

```bash
# Unix: build + push j2v-server to GHCR
./scripts/docker-push.sh --registry ghcr.io/hardik-choudhary

# Local build only (no registry, no push)
./scripts/docker-push.sh --no-push

# Custom image name, tag, and Dockerfile
./scripts/docker-push.sh --registry registry.example.com \
  --image j2v --tag v0.1.0-oidc --dockerfile Dockerfile

# Multi-arch (amd64 + arm64) straight to the registry
./scripts/docker-push.sh --registry ghcr.io/hardik-choudhary \
  --platform linux/amd64,linux/arm64
```

```powershell
# Windows equivalents
.\scripts\docker-push.ps1 -Registry ghcr.io/hardik-choudhary
.\scripts\docker-push.ps1 -NoPush
.\scripts\docker-push.ps1 -Registry registry.example.com -Image j2v -Tag v0.1.0-oidc
```

| Flag | Env var | Default | Meaning |
|------|---------|---------|---------|
| `--registry <host[/owner]>` / `-Registry` | `J2V_DOCKER_REGISTRY` | *(empty)* | Target registry. Empty = local image only (`--no-push` required to skip push errors) |
| `--image <name>` / `-Image` | `J2V_DOCKER_IMAGE` | `j2v-server` | Image name |
| `--tag <tag>` / `-Tag` | `J2V_DOCKER_TAG` | `v<Cargo.toml version>` | Image tag |
| `--no-push` / `-NoPush` | — | off | Build only, do not push |
| `--no-latest` / `-NoLatest` | — | off | Do not tag/push `:latest` |
| `--platform <list>` / `-Platform` | `J2V_DOCKER_PLATFORM` | host | e.g. `linux/amd64,linux/arm64`. A comma list uses `docker buildx build --push` and therefore requires pushing |
| `--dockerfile <path>` / `-Dockerfile` | — | `Dockerfile` | Dockerfile to build |
| `--jobs <n>` / `-Jobs` | `J2V_DOCKER_JOBS` | `4` | Parallel cargo jobs inside the build (`CARGO_BUILD_JOBS`). Lower to `2` if the build OOMs |
| `--registry-cache` / `-RegistryCache` | — | off | Share layer cache via `<repo>:buildcache` (registry `cache-from`/`cache-to`). Requires a registry; for CI / other machines |

**Build caching:** the first build is cold (expect ~10–18 min — Skia uses a
prebuilt binary on Linux, the rest compiles ~870 crates). Repeat builds reuse
the BuildKit Cargo + target caches, so only changed crates recompile. Do not
run `docker builder prune` if you want fast rebuilds — it wipes these caches
(keep ~20 GB free for them). `arm64` on a non-ARM host builds under QEMU
(5–10x slower): build `amd64` locally, `arm64` on native hardware or CI.

**Using the pushed image** (e.g. in Coolify/Dokploy, replace the local
`build:` service with the registry image):

```yaml
services:
  j2v-server:
    image: ghcr.io/hardik-choudhary/j2v-server:v0.1.0
    # ... keep the environment: and volumes: from docker-compose.yml
```

Full server configuration (OIDC, env vars, volumes) is documented in
`DEPLOYMENT.md` and `docs/how-to/configure-oidc-pocket-id.md`.

---

## Release — `bump-version.sh` / `bump-version.ps1`

Bumps `[workspace.package] version` in the root `Cargo.toml`, then runs
`cargo update --workspace` (offline first, network fallback) so `Cargo.lock`
stays in sync. Verifies the result with `cargo metadata --locked` and prints
the `git add` / `commit` to run next.

Always bump via this script instead of editing `Cargo.toml` by hand:
`docker-push` derives the image tag from `Cargo.toml`, while the Dockerfile
builds with `--locked` and refuses to build on a stale lockfile. Commit both
files together (`git add Cargo.toml Cargo.lock`).

```bash
./scripts/bump-version.sh 0.1.2
```

```powershell
.\scripts\bump-version.ps1 0.1.2
```

---

## Conventions for new scripts

- One job per script; Bash + PowerShell twins when Windows users need it.
- Flags with `env` fallbacks, prefixed `J2V_` (see table above for naming).
- `--help` / comment-based help (`<# .SYNOPSIS #>` in PowerShell).
- Never embed secrets — read them from the environment or rely on prior
  `docker login` / `cargo login` state.
- Resolve the repo root from the script location (`$PSScriptRoot/..`,
  `$(dirname "${BASH_SOURCE[0]}")/..`) so scripts work from any CWD.
