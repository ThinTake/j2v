#!/usr/bin/env python3
"""Verify J2V documentation and agent skill integrity.

Checks:
  1. Zero hardcoded file:/// URIs or personal local paths in Markdown files.
  2. Zero broken relative Markdown links across root docs, docs/, and skills/.
  3. Byte-identical parity between docs/agent/ sources and skills/ copies.
  4. Every docs/agent/extensions/*.md file is registered in extension catalogs.
"""

from __future__ import annotations

import filecmp
import os
import re
import sys

REPO_ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SKIP_DIRS = {".git", "target", "node_modules", "vendor", ".j2v", "dist"}

SKILL_PAIRS = [
    ("docs/agent/SKILL.md", "skills/j2v-video/SKILL.md"),
    ("docs/agent/image-projects.md", "skills/j2v-image/SKILL.md"),
    ("docs/agent/server-video-author.md", "skills/j2v-server-video-author/SKILL.md"),
    ("docs/agent/rhai-templates.md", "skills/j2v-rhai-templates/SKILL.md"),
]

LINK_RE = re.compile(r"\[[^\]]+\]\(([^)#\s]+)")
FENCE_RE = re.compile(r"```[\s\S]*?```")
INLINE_CODE_RE = re.compile(r"`[^`\n]+`")
FILE_URI_RE = re.compile(r"file:///[^\s\)]+")
PERSONAL_PATH_RE = re.compile(r"C:\\Users\\(?!<user>|<User>|user\\)[A-Za-z0-9_.-]+\\")


def iter_markdown_files() -> list[str]:
    files: list[str] = []
    for dirpath, dirnames, filenames in os.walk(REPO_ROOT):
        dirnames[:] = sorted(d for d in dirnames if d not in SKIP_DIRS)
        for fn in sorted(filenames):
            if fn.endswith(".md"):
                files.append(os.path.join(dirpath, fn))
    return files


def check_links_and_paths(md_files: list[str], errors: list[str]) -> None:
    for path in md_files:
        rel = os.path.relpath(path, REPO_ROOT).replace("\\", "/")
        with open(path, "r", encoding="utf-8", errors="replace") as f:
            text = f.read()

        for hit in FILE_URI_RE.findall(text):
            errors.append(f"[file-uri] {rel}: {hit}")

        for hit in PERSONAL_PATH_RE.findall(text):
            errors.append(f"[personal-path] {rel}: {hit}")

        # Only enforce relative link checks on maintained docs & skills
        if not (
            rel in {"README.md", "AGENTS.md", "CONFIG.md", "DEPLOYMENT.md"}
            or rel.startswith(("docs/", "skills/"))
        ):
            continue
        if rel.startswith("docs/plans/"):
            continue

        stripped = INLINE_CODE_RE.sub("", FENCE_RE.sub("", text))
        for m in LINK_RE.finditer(stripped):
            target = m.group(1)
            if target.startswith(("http://", "https://", "mailto:", "file://", "#")):
                continue
            resolved = os.path.normpath(os.path.join(os.path.dirname(path), target))
            if not os.path.exists(resolved):
                errors.append(f"[broken-link] {rel} -> {target}")


def check_skill_parity(errors: list[str]) -> None:
    for src_rel, dst_rel in SKILL_PAIRS:
        src = os.path.join(REPO_ROOT, src_rel)
        dst = os.path.join(REPO_ROOT, dst_rel)
        if not os.path.exists(src):
            errors.append(f"[skill-parity] missing source: {src_rel}")
            continue
        if not os.path.exists(dst):
            errors.append(f"[skill-parity] missing generated copy: {dst_rel}")
            continue
        if not filecmp.cmp(src, dst, shallow=False):
            errors.append(
                f"[skill-parity] drift between {src_rel} and {dst_rel} "
                "(run `j2v skill install --skill all --force`)"
            )

    ext_src_dir = os.path.join(REPO_ROOT, "docs/agent/extensions")
    ext_dst_dir = os.path.join(REPO_ROOT, "skills/j2v-video/extensions")
    ext_src = sorted(f for f in os.listdir(ext_src_dir) if f.endswith(".md"))
    ext_dst = sorted(f for f in os.listdir(ext_dst_dir) if f.endswith(".md"))
    if ext_src != ext_dst:
        errors.append(
            f"[extension-parity] file set mismatch: docs={ext_src} vs skills={ext_dst}"
        )
    for fn in sorted(set(ext_src) & set(ext_dst)):
        if not filecmp.cmp(
            os.path.join(ext_src_dir, fn),
            os.path.join(ext_dst_dir, fn),
            shallow=False,
        ):
            errors.append(
                f"[extension-parity] drift in extensions/{fn} "
                "(run `j2v skill install --skill all --force`)"
            )


def check_extension_catalogs(errors: list[str]) -> None:
    ext_dir = os.path.join(REPO_ROOT, "docs/agent/extensions")
    stems = sorted(
        f[:-3]
        for f in os.listdir(ext_dir)
        if f.endswith(".md") and f.lower() != "readme.md"
    )
    catalogs = [
        "docs/agent/extensions/README.md",
        "docs/agent/README.md",
        "docs/agent/SKILL.md",
        "docs/agent/spec.md",
        "docs/agent/server-video-author.md",
    ]
    for cat_rel in catalogs:
        with open(os.path.join(REPO_ROOT, cat_rel), "r", encoding="utf-8") as f:
            body = f.read()
        for stem in stems:
            if stem not in body:
                errors.append(
                    f"[extension-catalog] '{stem}' missing from {cat_rel}"
                )


def main() -> int:
    errors: list[str] = []
    md_files = iter_markdown_files()
    check_links_and_paths(md_files, errors)
    check_skill_parity(errors)
    check_extension_catalogs(errors)

    if errors:
        print(f"Doc integrity check failed ({len(errors)} issue(s)):", file=sys.stderr)
        for err in errors:
            print(f"  - {err}", file=sys.stderr)
        return 1

    print(f"Doc integrity check passed ({len(md_files)} markdown files checked).")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
