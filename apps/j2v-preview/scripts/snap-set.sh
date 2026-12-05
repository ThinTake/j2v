#!/usr/bin/env bash
# Renders named j2v-preview fixture scenes in both dark and light themes into $OUT.
#
# Usage:
#   OUT=../../.j2v/preview-snaps scripts/snap-set.sh ready loading error
#   OUT=../../.j2v/preview-snaps TREE=1 SIZE=1120x720 SCALE=2 scripts/snap-set.sh ready
#
# Environment:
#   OUT       Output directory for PNGs (defaults to ../../.j2v/preview-snaps)
#   TREE=1    Also dump the dark-theme element & accessibility tree (<scene>.json)
#   SIZE=WxH  Override window size in logical points (default: 1120x720)
#   SCALE=N   Override pixel scale factor (default: Rune's headless default)
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."

out="${OUT:-../../.j2v/preview-snaps}"
mkdir -p "$out"

if [[ $# -eq 0 ]]; then
  echo "usage: OUT=../../.j2v/preview-snaps $0 <scene> [scene...]" >&2
  exit 2
fi

for scene in "$@"; do
  for theme in dark light; do
    extra=()
    if [[ -n "${TREE:-}" && "$theme" == "dark" ]]; then
      extra+=(--tree "$out/$scene.json")
    fi
    if [[ -n "${SIZE:-}" ]]; then
      extra+=(--size "$SIZE")
    fi
    if [[ -n "${SCALE:-}" ]]; then
      extra+=(--scale "$SCALE")
    fi
    cargo run -q -- \
      --snap "$out/$scene-$theme.png" \
      --scene "$scene" \
      --theme "$theme" \
      "${extra[@]+"${extra[@]}"}"
  done
done

ls -la "$out"
