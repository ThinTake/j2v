#!/usr/bin/env bash
set -e
cd "$(dirname "$0")/.."

echo "==> Checking docs & skill integrity (pre-build)..."
python3 scripts/check-docs.py

echo "==> Building j2v-cli..."
cargo build -p j2v-cli

echo "==> Running workspace tests..."
cargo test --workspace

echo "==> Validating example projects corpus..."
for f in examples/*.json; do
  [ -f "$f" ] || continue
  echo "Checking $f..."
  ./target/debug/j2v validate "$f" --json \
    | jq -e '.errors | length == 0' >/dev/null \
    || { echo "VALIDATE ERRORS in $f"; exit 1; }
  ./target/debug/j2v duration "$f" > /dev/null \
    || { echo "DURATION RESOLVE FAIL in $f"; exit 1; }
done

echo "==> All selfchecks passed!"
