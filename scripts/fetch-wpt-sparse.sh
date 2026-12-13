#!/usr/bin/env bash
# Fetch a shallow sparse checkout of web-platform-tests/wpt for J2V CSS work.
# Usage: fetch-wpt-sparse.sh [WPT_DIR=/tmp/wpt] [PINNED_COMMIT=""]
set -euo pipefail

WPT_DIR="${1:-/tmp/wpt}"
PINNED_COMMIT="${2:-}"

REPO_ROOT="$(cd "$(dirname "$0")/.." && pwd -P)"

# Resolve WPT_DIR to an absolute, normalized path without requiring it to exist.
WPT_DIR_ABS=""
if command -v realpath >/dev/null 2>&1; then
  WPT_DIR_ABS="$(realpath -m "$WPT_DIR" 2>/dev/null || true)"
fi
if [[ -z "$WPT_DIR_ABS" ]]; then
  WPT_DIR_PARENT="$(dirname "$WPT_DIR")"
  WPT_DIR_BASE="$(basename "$WPT_DIR")"
  if [[ "$WPT_DIR_PARENT" == /* ]]; then
    WPT_DIR_ABS="$WPT_DIR_PARENT/$WPT_DIR_BASE"
  else
    WPT_DIR_ABS="$PWD/$WPT_DIR_PARENT/$WPT_DIR_BASE"
  fi
fi

# Never clone WPT inside the J2V repo (or the historical /workspace/j2v path).
case "$WPT_DIR_ABS/" in
  "$REPO_ROOT"/* | "/workspace/j2v"/*)
    echo "error: refusing to use WPT_DIR inside the repo: $WPT_DIR_ABS" >&2
    echo "clone WPT outside the repo instead, e.g. /tmp/wpt" >&2
    exit 1
    ;;
esac

SPARSE_DIRS=(
  css/css-align
  css/css-anchor-position
  css/css-animations
  css/css-backgrounds
  css/css-borders
  css/css-box
  css/css-cascade
  css/css-color
  css/css-conditional
  css/css-contain
  css/css-content
  css/css-counter-styles
  css/css-display
  css/css-flexbox
  css/css-fonts
  css/css-grid
  css/css-images
  css/css-inline
  css/css-lists
  css/css-logical
  css/css-masking
  css/css-multicol
  css/css-overflow
  css/css-position
  css/css-properties-values-api
  css/css-pseudo
  css/css-ruby
  css/css-shapes
  css/css-sizing
  css/css-tables
  css/css-text
  css/css-text-decor
  css/css-transforms
  css/css-transitions
  css/css-ui
  css/css-values
  css/css-variables
  css/css-writing-modes
  css/compositing
  css/filter-effects
  css/motion
  css/selectors
)

if [[ ! -e "$WPT_DIR/.git" ]]; then
  git clone --depth 1 --filter=blob:none --sparse https://github.com/web-platform-tests/wpt.git "$WPT_DIR"
else
  # Existing checkout: refresh shallowly on a best-effort basis.
  git -C "$WPT_DIR" fetch --depth 1 origin >/dev/null 2>&1 || true
fi

git -C "$WPT_DIR" sparse-checkout set "${SPARSE_DIRS[@]}"

if [[ -n "$PINNED_COMMIT" ]]; then
  if ! git -C "$WPT_DIR" fetch --depth 1 origin "$PINNED_COMMIT"; then
    git -C "$WPT_DIR" fetch origin "$PINNED_COMMIT"
  fi
  git -C "$WPT_DIR" checkout --detach "$PINNED_COMMIT"
  # Re-apply sparse checkout in case the pinned commit changed the layout.
  git -C "$WPT_DIR" sparse-checkout set "${SPARSE_DIRS[@]}"
fi

git -C "$WPT_DIR" rev-parse HEAD
