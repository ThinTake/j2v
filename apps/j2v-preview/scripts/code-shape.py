#!/usr/bin/env python3
"""Enforces source file size caps across j2v-preview Rust source files.

Rules:
  - Source files warn above 800 non-test lines and fail above 1,500 non-test lines
    (inline #[cfg(test)] items in Rust are excluded; test files warn above 1,000 lines).
  - Existing exceptions live in scripts/file-size-exceptions.txt with ceilings that
    only ratchet down.

Usage:
  python3 scripts/code-shape.py [--check] [--warn-only] [--update-exceptions]
"""

from __future__ import annotations

import os
import re
import sys

FILE_WARN = 800
FILE_FAIL = 1500
TEST_WARN = 1000
EXC_PATH = os.path.join("scripts", "file-size-exceptions.txt")

SOURCE_RE = re.compile(r"\.(rs|tsx?|swift)$")
SKIPPED_RE = re.compile(
    r"(^|/)(node_modules|vendor|third_party|target|dist|build|generated|gen|fixtures?)/|"
    r"\.d\.ts$|\.(generated|gen|pb)\.(rs|tsx?|swift)$|_generated\.rs$"
)
TEST_RE = re.compile(
    r"(^|/)(tests?|benches|e2e|__tests__)/|"
    r"(^|/)(ui_)?tests?\.rs$|_tests?\.rs$|\.(test|spec)\.tsx?$"
)
CFG_TEST_RE = re.compile(r"^\s*#\[cfg\(test\)\]")
ATTR_RE = re.compile(r"^\s*#\[")
SEMI_END_RE = re.compile(r";\s*$")


def brace_delta(line: str) -> int:
    s = re.sub(r"\\.", "", line)
    s = re.sub(r'"[^"]*"', "", s)
    s = re.sub(r"'.'", "", s)
    s = re.sub(r"//.*", "", s)
    return s.count("{") - s.count("}")


def measure_lines(path: str, text: str) -> tuple[int, int]:
    lines = [ln.rstrip("\r") for ln in text.split("\n")]
    if lines and lines[-1] == "":
        lines.pop()
    if TEST_RE.search(path):
        return (0, len(lines))
    if not path.endswith(".rs"):
        return (len(lines), 0)

    code, state, depth, cur, largest_test = 0, 0, 0, 0, 0
    for line in lines:
        if state == 0:
            if CFG_TEST_RE.match(line):
                state, cur = 1, 1
            else:
                code += 1
            continue
        cur += 1
        if state == 1:
            if ATTR_RE.match(line):
                continue
            d = brace_delta(line)
            if d > 0 or "{" in line:
                depth = d
                state = 2 if depth > 0 else 0
            elif SEMI_END_RE.search(line):
                state = 0
            if state == 0:
                largest_test = max(largest_test, cur)
                cur = 0
            continue
        depth += brace_delta(line)
        if depth <= 0:
            state = 0
            largest_test = max(largest_test, cur)
            cur = 0
    return (code, max(largest_test, cur))


def load_exceptions(root: str) -> dict[str, int]:
    full = os.path.join(root, EXC_PATH)
    if not os.path.exists(full):
        return {}
    out: dict[str, int] = {}
    with open(full, encoding="utf-8") as f:
        for raw in f:
            cleaned = re.sub(r"#.*", "", raw).strip()
            if not cleaned:
                continue
            parts = cleaned.split()
            if len(parts) >= 2 and parts[1].isdigit():
                out[parts[0]] = int(parts[1])
    return out


def app_sources(root: str) -> list[str]:
    found: list[str] = []
    for sub in ("src", "tests"):
        base = os.path.join(root, sub)
        if not os.path.isdir(base):
            continue
        for dirpath, _, filenames in os.walk(base):
            for name in filenames:
                full = os.path.join(dirpath, name)
                rel = os.path.relpath(full, root).replace("\\", "/")
                if SOURCE_RE.search(rel) and not SKIPPED_RE.search(rel):
                    found.append(rel)
    return sorted(found)


def main() -> int:
    args = set(sys.argv[1:])
    warn_only = "--warn-only" in args
    update = "--update-exceptions" in args
    root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

    exceptions = load_exceptions(root)
    failures: list[tuple[str, int, str]] = []
    warnings: list[tuple[str, int, str]] = []
    measured: dict[str, int] = {}

    for rel in app_sources(root):
        full = os.path.join(root, rel)
        with open(full, encoding="utf-8", errors="replace") as f:
            code_lines, test_lines = measure_lines(rel, f.read())
        measured[rel] = code_lines
        if code_lines > FILE_FAIL:
            ceiling = exceptions.get(rel)
            if ceiling is None or code_lines > ceiling:
                msg = f"exceeds {FILE_FAIL} cap" if ceiling is None else f"exceeds ratcheted ceiling {ceiling}"
                failures.append((rel, code_lines, msg))
        elif code_lines > FILE_WARN:
            warnings.append((rel, code_lines, f"over {FILE_WARN}-line target"))
        if test_lines > TEST_WARN:
            warnings.append((rel, test_lines, f"test block/file over {TEST_WARN} lines"))

    if update:
        new_exc = {}
        for rel, count in sorted(measured.items()):
            if count > FILE_FAIL:
                prev = exceptions.get(rel, count)
                new_exc[rel] = min(prev, count)
        os.makedirs(os.path.dirname(os.path.join(root, EXC_PATH)), exist_ok=True)
        with open(os.path.join(root, EXC_PATH), "w", encoding="utf-8") as f:
            f.write("# Ratcheting file-size ceilings (lines > 1500). Ceilings only go down.\n")
            for rel, ceiling in sorted(new_exc.items()):
                f.write(f"{rel} {ceiling}\n")
        print(f"Updated {EXC_PATH} ({len(new_exc)} entries).")
        return 0

    for rel, count, msg in sorted(warnings, key=lambda x: (-x[1], x[0])):
        print(f"WARN  {count:5d}  {rel} ({msg})")
    for rel, count, msg in sorted(failures, key=lambda x: (-x[1], x[0])):
        print(f"FAIL  {count:5d}  {rel} ({msg})")

    if failures and not warn_only:
        print(f"\ncode-shape: {len(failures)} failure(s), {len(warnings)} warning(s)")
        return 1
    print(f"code-shape: ok ({len(warnings)} warning(s))")
    return 0


if __name__ == "__main__":
    sys.exit(main())
