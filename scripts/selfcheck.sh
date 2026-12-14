#!/usr/bin/env bash
set -e
cd "$(dirname "$0")/.."

echo "==> Checking docs & skill integrity (pre-build)..."
python3 scripts/check-docs.py

echo "==> Building j2v-cli..."
cargo build -p j2v-cli

TARGET_DIR="${CARGO_TARGET_DIR:-target}"
if [ -x "$TARGET_DIR/debug/j2v.exe" ]; then
  J2V_BIN="$TARGET_DIR/debug/j2v.exe"
else
  J2V_BIN="$TARGET_DIR/debug/j2v"
fi

check_no_errors() {
  if command -v jq >/dev/null 2>&1; then
    jq -e '.errors | length == 0' >/dev/null
  else
    python3 -c 'import json, sys; data = json.load(sys.stdin); sys.exit(0 if len(data.get("errors", [])) == 0 else 1)'
  fi
}

echo "==> Running workspace tests..."
cargo test --workspace

echo "==> Validating example projects corpus..."
ALIGN_MODE="${J2V_ALIGN_MODE:-estimate}"
for f in examples/*.json; do
  [ -f "$f" ] || continue
  echo "Checking $f..."
  "$J2V_BIN" validate "$f" --align-mode "$ALIGN_MODE" --json \
    | check_no_errors \
    || { echo "VALIDATE ERRORS in $f"; exit 1; }
  "$J2V_BIN" duration "$f" --align-mode "$ALIGN_MODE" > /dev/null \
    || { echo "DURATION RESOLVE FAIL in $f"; exit 1; }
done

echo "==> All selfchecks passed!"
