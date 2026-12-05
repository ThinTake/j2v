#!/usr/bin/env bash
# Renders named Rune fixture scenes in both dark and light themes into $OUT.
#
# Usage:
#   OUT=/tmp/opencode/snaps scripts/snap-set.sh home settings
#   OUT=/tmp/opencode/snaps TREE=1 SIZE=980x1400 scripts/snap-set.sh settings
#
# Environment:
#   OUT       Required output directory for PNGs (and optional JSON trees)
#   BIN       Cargo bin target name (optional; uses default package binary if unset)
#   TREE=1    Also dump the dark-theme element & accessibility tree (<scene>.json)
#   SIZE=WxH  Override window size in logical points (adds -custom suffix)
#   SCALE=N   Override pixel scale factor (default: Rune's headless default)
set -euo pipefail

out="${OUT:?set OUT=/path/to/output/dir}"
mkdir -p "$out"

if [[ $# -eq 0 ]]; then
  echo "usage: OUT=/tmp/opencode/snaps $0 <scene> [scene...]" >&2
  exit 2
fi

bin_args=()
if [[ -n "${BIN:-}" ]]; then
  bin_args=(--bin "$BIN")
fi

for scene in "$@"; do
  for theme in dark light; do
    extra=()
    suffix=""
    if [[ -n "${TREE:-}" && "$theme" == "dark" ]]; then
      extra+=(--tree "$out/$scene.json")
    fi
    if [[ -n "${SIZE:-}" ]]; then
      extra+=(--size "$SIZE")
      suffix="-custom"
    fi
    if [[ -n "${SCALE:-}" ]]; then
      extra+=(--scale "$SCALE")
    fi
    cargo run -q "${bin_args[@]}" -- \
      --snap "$out/$scene$suffix-$theme.png" \
      --scene "$scene" \
      --theme "$theme" \
      "${extra[@]+"${extra[@]}"}"
  done
done

ls -la "$out"
