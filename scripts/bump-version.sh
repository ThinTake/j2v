#!/usr/bin/env bash
# ==============================================================================
# Bump the workspace version and re-sync Cargo.lock (Bash / Linux / macOS / WSL)
#
# Updates [workspace.package] version in the root Cargo.toml, then runs
# 'cargo update --workspace' so Cargo.lock agrees with it. Commit both files
# together afterwards.
#
# This is required because scripts/docker-push.sh derives the image tag from
# Cargo.toml while the Dockerfile builds with '--locked', which refuses to
# build when Cargo.lock is stale. Always bump via this script instead of
# editing Cargo.toml by hand.
#
#   ./scripts/bump-version.sh 0.1.2
# ==============================================================================
set -euo pipefail

if [[ $# -ne 1 || "$1" == "-h" || "$1" == "--help" ]]; then
  echo "Usage: ./scripts/bump-version.sh <version>"
  echo "  version: semver, e.g. 0.1.2"
  exit 1
fi
VERSION="$1"

if ! [[ "${VERSION}" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.\-]+)?(\+[0-9A-Za-z.\-]+)?$ ]]; then
  echo "Error: invalid version '${VERSION}'. Expected semver, e.g. 0.1.2" >&2
  exit 1
fi

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"
cd "${REPO_ROOT}"

# 1. Update the version under [workspace.package] only (dependency versions
# below it stay untouched). Works on GNU and BSD sed.
sed -i -E "/^\[workspace\.package\]/,/^\[/ s/^(version *= *\").*(\".*)$/\1${VERSION}\2/" Cargo.toml
echo "Cargo.toml version -> ${VERSION}"

# 2. Re-sync Cargo.lock (offline first; a pure version bump needs no network).
# --workspace restricts the update to workspace members, leaving all
# external dependency pins untouched.
command -v cargo >/dev/null 2>&1 || { echo "Error: 'cargo' CLI not found on PATH." >&2; exit 1; }
echo "--> Syncing Cargo.lock ..."
if ! cargo update --workspace --offline; then
  echo "Offline sync failed, retrying with network ..."
  cargo update --workspace
fi

# 3. Verify the lockfile is now in sync (fails if still stale)
cargo metadata --locked --format-version 1 --no-deps >/dev/null

if command -v git >/dev/null 2>&1; then
  git diff --stat -- Cargo.toml Cargo.lock
fi

echo "=========================================================="
echo " [SUCCESS] version ${VERSION} — commit both files:"
echo "   git add Cargo.toml Cargo.lock && git commit -m \"chore: bump to v${VERSION}\""
echo "=========================================================="
