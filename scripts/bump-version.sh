#!/usr/bin/env bash
# ==============================================================================
# Bump the workspace version and re-sync Cargo.lock (Bash / Linux / macOS / WSL)
#
# Updates [workspace.package] version in the root Cargo.toml, then runs
# 'cargo update --workspace' so Cargo.lock agrees with it. Also re-syncs
# the lockfiles of the excluded standalone workspaces (apps/j2v-preview,
# tools/j2v-wpt), which path-depend on workspace crates and go stale on
# every bump. Commit all touched files together afterwards.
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

# 2. Re-sync lockfiles (offline first; a pure version bump needs no network).
# --workspace restricts the update to workspace members, leaving all
# external dependency pins untouched. Root workspace plus the excluded
# standalone workspaces in root Cargo.toml `exclude = [...]`: they have
# their own Cargo.lock but path-depend on workspace crates, so a root-only
# update leaves them stale until the next build rewrites them. Their own
# [package] versions are independent and intentionally not bumped.
command -v cargo >/dev/null 2>&1 || { echo "Error: 'cargo' CLI not found on PATH." >&2; exit 1; }
EXTRA_WORKSPACES=("apps/j2v-preview" "tools/j2v-wpt")
sync_one() {
  local manifest_args=()
  if [[ -n "${1:-}" ]]; then
    [[ -f "$1" ]] || return 0
    manifest_args=(--manifest-path "$1")
  fi
  echo "--> Syncing ${2:-Cargo.lock} ..."
  if ! cargo update "${manifest_args[@]}" --workspace --offline; then
    echo "Offline sync failed, retrying with network ..."
    cargo update "${manifest_args[@]}" --workspace
  fi
  # 3. Verify this lockfile is now in sync (fails if still stale)
  cargo metadata "${manifest_args[@]}" --locked --format-version 1 --no-deps >/dev/null
}
sync_one "" "Cargo.lock"
for ws in "${EXTRA_WORKSPACES[@]}"; do
  sync_one "${ws}/Cargo.toml" "${ws}/Cargo.lock"
done

if command -v git >/dev/null 2>&1; then
  git diff --stat -- Cargo.toml Cargo.lock apps/j2v-preview/Cargo.lock tools/j2v-wpt/Cargo.lock
fi

echo "=========================================================="
echo " [SUCCESS] version ${VERSION} — commit all touched files:"
echo "   git add Cargo.toml Cargo.lock apps/j2v-preview/Cargo.lock tools/j2v-wpt/Cargo.lock && git commit -m \"chore: bump to v${VERSION}\""
echo "=========================================================="
