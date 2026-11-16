#!/usr/bin/env python3
"""Icon pack synchronizer for J2V.

Vendored, pinned, deterministic icon packs (no network at build/render time).

Modes:
  python scripts/icons/sync.py                regenerate + write (bootstrap by default)
  python scripts/icons/sync.py --full         full git sparse-checkout of all packs
  python scripts/icons/sync.py --check        regenerate to temp, compare sha256, exit 1 on drift
  python scripts/icons/sync.py --set lucide   only sync one set (bootstrap mode)
  python scripts/icons/sync.py --update-pins  resolve floating tags to concrete refs

Bootstrap mode (default) fetches a curated subset via raw.githubusercontent URLs
using stdlib only -- fast, no git required. Full mode does a git sparse checkout
per scripts/icons/versions.json (requires git + network).

Output (committed):
  crates/j2v-icons/data/icons.pack
  crates/j2v-icons/data/meta.tsv
  crates/j2v-icons/data/manifest.json
  crates/j2v-icons/data/LICENSES.md
"""

import argparse
import hashlib
import json
import os
import re
import shutil
import struct
import subprocess
import sys
import tempfile
import urllib.request

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
ICON_DIR = os.path.join(ROOT, "scripts", "icons")
DATA_DIR = os.path.join(ROOT, "crates", "j2v-icons", "data")

# ---------------------------------------------------------------------------
# Canonical ordering (must match crates/j2v-icons/src/pack.rs + lib.rs)
# ---------------------------------------------------------------------------
SETS = ["lucide", "tabler", "simple", "material"]
SET_TITLES = {
    "lucide": "Lucide",
    "tabler": "Tabler Icons",
    "simple": "Simple Icons",
    "material": "Material Symbols",
}
SET_LICENSES = {
    "lucide": "ISC",
    "tabler": "MIT",
    "simple": "CC0-1.0",
    "material": "Apache-2.0",
}
# Global variant ids (must match Rust).
VARIANTS = ["outline", "filled", "brand", "outlined", "rounded", "sharp"]
SET_VARIANTS = {
    "lucide": ["outline"],
    "tabler": ["outline", "filled"],
    "simple": ["brand"],
    "material": ["outlined", "rounded", "sharp"],
}
SET_DEFAULT_VARIANT = {
    "lucide": "outline",
    "tabler": "outline",
    "simple": "brand",
    "material": "outlined",
}
VIEWBOXES = ["0 0 24 24", "0 -960 960 960", "0 0 960 960"]

STYLE_STROKE = 0
STYLE_FILL = 1

SET_ALIASES = {
    "md": "material",
    "material-symbols": "material",
    "materialdesign": "material",
    "material-symbols-outlined": "material",
    "si": "simple",
    "simpleicons": "simple",
    "brands": "simple",
    "tabler-icons": "tabler",
    "lucide-icons": "lucide",
}
VARIANT_ALIASES = {
    "outlined": "outlined",
    "outline": "outline",
    "regular": "outline",
    "fill": "filled",
    "filled": "filled",
    "solid": "filled",
    "round": "rounded",
    "rounded": "rounded",
    "sharp": "sharp",
    "brand": "brand",
    "brands": "brand",
}


def normalize_name(name):
    # Split camelCase (ArrowBack -> Arrow-Back), then kebab-case.
    out = []
    prev_lower_or_digit = False
    for c in name.strip():
        if c.isupper() and prev_lower_or_digit:
            out.append("-")
        out.append(c)
        prev_lower_or_digit = c.islower() or c.isdigit()
    n = "".join(out).lower()
    n = n.replace("_", "-").replace(" ", "-").replace("/", "-")
    if n.endswith(".svg"):
        n = n[:-4]
    n = re.sub(r"-+", "-", n).strip("-")
    return n


def split_set_prefix(name):
    """Split 'set:name' shorthand. Returns (set_or_None, name)."""
    if ":" in name:
        maybe_set, rest = name.split(":", 1)
        key = maybe_set.strip().lower().replace("_", "-")
        canonical = SET_ALIASES.get(key, key)
        if canonical in SETS:
            return canonical, rest.strip()
    return None, name


# ---------------------------------------------------------------------------
# SVG helpers
# ---------------------------------------------------------------------------
SVG_OPEN_RE = re.compile(r"<svg\b[^>]*>", re.IGNORECASE | re.DOTALL)
VIEWBOX_RE = re.compile(r'viewBox\s*=\s*["\']([^"\']+)["\']', re.IGNORECASE)
TITLE_RE = re.compile(r"<title>.*?</title>", re.IGNORECASE | re.DOTALL)
COMMENT_RE = re.compile(r"<!--(.*?)-->", re.DOTALL)
TAGS_RE = re.compile(r"tags:\s*\[(.*?)\]", re.DOTALL)


def extract_body(svg_text):
    """Return (inner_markup, viewbox). Strips wrapper, title, comments."""
    m = SVG_OPEN_RE.search(svg_text)
    if not m:
        raise ValueError("no <svg> wrapper found")
    open_tag = m.group(0)
    vb = VIEWBOX_RE.search(open_tag)
    viewbox = vb.group(1).strip() if vb else "0 0 24 24"
    # normalize whitespace inside viewbox
    viewbox = re.sub(r"\s+", " ", viewbox)
    inner = svg_text[m.end():]
    # strip trailing </svg>
    close = inner.rfind("</svg>")
    if close != -1:
        inner = inner[:close]
    inner = TITLE_RE.sub("", inner)
    inner = COMMENT_RE.sub("", inner)
    inner = inner.strip()
    # collapse runs of whitespace between tags (keep path data intact)
    inner = re.sub(r">\s+<", "><", inner)
    inner = re.sub(r"[ \t]{2,}", " ", inner)
    return inner, viewbox


def detect_style(inner, open_tag, default):
    ot = open_tag.lower()
    if 'fill="currentcolor"' in ot or "fill='currentcolor'" in ot:
        return STYLE_FILL
    if 'fill="none"' in ot or "fill='none'" in ot:
        return STYLE_STROKE
    return default


def fetch_text(url, timeout=30):
    req = urllib.request.Request(url, headers={"User-Agent": "J2V-icon-sync/1.0"})
    with urllib.request.urlopen(req, timeout=timeout) as r:
        return r.read().decode("utf-8", errors="replace")


def parse_slugs_md(text):
    """Parse simple-icons slugs.md table into {title: slug}."""
    out = {}
    for line in text.splitlines():
        line = line.strip()
        if not line.startswith("|") or ":---" in line:
            continue
        parts = [p.strip().strip("`").strip() for p in line.strip("|").split("|")]
        if len(parts) >= 2 and parts[0] and parts[1] and parts[0] != "Brand name":
            out[parts[0]] = parts[1]
    return out


def simple_hex_by_slug(json_data, title_to_slug):
    """Join simple-icons.json (title-keyed, no slugs) to filename slugs.

    Returns {slug: (HEX, [aka,...])}. Falls back to normalized-title match
    when slugs.md is unavailable (covers single-word brands like github).
    """
    if isinstance(json_data, list):
        arr = json_data
    elif isinstance(json_data, dict):
        arr = json_data.get("icons", [])
    else:
        arr = []
    by_title = {}
    for entry in arr:
        title = entry.get("title", "")
        hexv = entry.get("hex", "")
        aliases = entry.get("aliases", {})
        aka = aliases.get("aka", []) if isinstance(aliases, dict) else []
        if title and hexv:
            by_title[title] = ("#" + hexv.upper(), [normalize_name(a) for a in aka][:6])
    out = {}
    for title, (hexv, aka) in by_title.items():
        slug = title_to_slug.get(title)
        if slug:
            out[slug] = (hexv, aka)
        elif normalize_name(title) and " " not in title.strip():
            # Single-token titles usually equal the filename slug.
            out[normalize_name(title)] = (hexv, aka)
    return out


# ---------------------------------------------------------------------------
# Bootstrap curated lists
# ---------------------------------------------------------------------------
LUCIDE_NAMES = [
    "terminal", "play", "pause", "heart", "star", "search", "menu", "x",
    "check", "plus", "minus", "arrow-left", "arrow-right", "chevron-down",
    "chevron-up", "chevron-left", "chevron-right", "settings", "house",
    "user", "bell", "clock", "calendar", "download", "upload", "trash-2",
    "pencil", "image", "mic", "video", "audio-lines", "code", "rocket",
    "sparkles", "zap", "globe", "mail", "send", "volume-2", "volume-x",
    "log-in", "log-out", "git-branch", "cpu", "database", "wifi",
    "camera", "film", "book", "heart-handshake", "shield", "lock",
    "lock-open", "eye", "eye-off", "copy", "scissors", "save", "folder",
    "file", "file-text", "external-link", "link", "share-2",
]

TABLER_OUTLINE_NAMES = [
    "brand-github", "player-play", "heart", "star", "search", "menu-2",
    "x", "check", "plus", "arrow-left", "arrow-right", "settings",
    "home", "user", "bell", "clock", "calendar", "download", "upload",
    "trash", "pencil", "photo", "microphone", "video", "music", "code",
    "rocket", "sparkles", "globe", "mail", "send", "volume", "volume-3",
    "login", "logout", "brand-youtube", "brand-twitter", "brand-instagram",
    "brand-linkedin", "brand-facebook", "brand-discord", "camera", "movie",
    "book", "shield", "lock", "eye", "eye-off", "copy", "scissors",
    "device-floppy", "folder", "file", "file-text", "external-link",
    "link", "share-2", "player-pause", "player-stop", "volume-off",
]

TABLER_FILLED_NAMES = [
    "brand-github", "player-play", "heart", "star", "settings",
    "home", "user", "bell", "clock", "circle-check", "player-pause",
    "brand-youtube", "brand-facebook", "brand-instagram",
]

SIMPLE_SLUGS = [
    "github", "youtube", "x", "instagram", "linkedin", "facebook",
    "discord", "gmail", "googlemaps", "spotify", "netflix", "apple",
    "windows11", "android", "linux", "python", "rust", "javascript",
    "typescript", "react", "nodedotjs", "docker", "kubernetes",
    "githubactions", "gitlab", "stackoverflow", "reddit", "medium",
    "devdotto", "figma", "notion", "slack", "zoom", "twitch",
    "tiktok", "whatsapp", "telegram",
]

MATERIAL_NAMES = [
    "terminal", "play_arrow", "pause", "search", "menu", "home",
    "settings", "favorite", "star", "check", "close", "arrow_back",
    "arrow_forward", "add", "delete", "play_circle", "pause_circle",
    "volume_up", "volume_off", "mic", "videocam", "photo", "image",
    "music_note", "code", "rocket_launch", "auto_awesome", "public",
    "mail", "send", "login", "logout", "download", "upload",
    "delete_forever", "edit", "folder", "description", "open_in_new",
    "link", "share", "lock", "lock_open", "visibility",
    "visibility_off", "content_copy", "save", "photo_camera", "movie",
]

MATERIAL_VARIANT_DIRS = {
    "outlined": "materialsymbolsoutlined",
    "rounded": "materialsymbolsrounded",
    "sharp": "materialsymbolssharp",
}


def bootstrap_icons(wanted_set=None):
    icons = []  # (set, variant, name, style, viewbox, body, brand_hex_or_None, aliases[])
    counts = {}

    def add(icon):
        icons.append(icon)
        counts[icon[0]] = counts.get(icon[0], 0) + 1

    # --- Lucide ---
    if wanted_set is None or wanted_set == "lucide":
        for name in LUCIDE_NAMES:
            url = f"https://raw.githubusercontent.com/lucide-icons/lucide/main/icons/{name}.svg"
            try:
                text = fetch_text(url)
                body, vb = extract_body(text)
                add(("lucide", "outline", normalize_name(name), STYLE_STROKE, vb, body, None, []))
            except Exception as e:
                print(f"  [lucide] skip {name}: {e}", file=sys.stderr)

    # --- Tabler outline + filled ---
    if wanted_set is None or wanted_set == "tabler":
        for name in TABLER_OUTLINE_NAMES:
            url = f"https://raw.githubusercontent.com/tabler/tabler-icons/main/icons/outline/{name}.svg"
            try:
                text = fetch_text(url)
                # parse tags comment for aliases
                aliases = []
                cm = COMMENT_RE.search(text)
                if cm:
                    tm = TAGS_RE.search(cm.group(1))
                    if tm:
                        for t in tm.group(1).split(","):
                            t = t.strip().strip('"').strip("'")
                            if t:
                                aliases.append(normalize_name(t))
                body, vb = extract_body(text)
                add(("tabler", "outline", normalize_name(name), STYLE_STROKE, vb, body, None, aliases[:8]))
            except Exception as e:
                print(f"  [tabler:outline] skip {name}: {e}", file=sys.stderr)
        for name in TABLER_FILLED_NAMES:
            url = f"https://raw.githubusercontent.com/tabler/tabler-icons/main/icons/filled/{name}.svg"
            try:
                text = fetch_text(url)
                body, vb = extract_body(text)
                add(("tabler", "filled", normalize_name(name), STYLE_FILL, vb, body, None, []))
            except Exception as e:
                print(f"  [tabler:filled] skip {name}: {e}", file=sys.stderr)

    # --- Simple Icons (fetch brand hex map once) ---
    if wanted_set is None or wanted_set == "simple":
        hex_map = {}
        try:
            j = fetch_text("https://raw.githubusercontent.com/simple-icons/simple-icons/develop/data/simple-icons.json")
            data = json.loads(j)
            try:
                slugs_text = fetch_text("https://raw.githubusercontent.com/simple-icons/simple-icons/develop/slugs.md")
                title_to_slug = parse_slugs_md(slugs_text)
            except Exception as se:
                print(f"  [simple] slugs.md fetch failed ({se}); using title fallback", file=sys.stderr)
                title_to_slug = {}
            hex_map = simple_hex_by_slug(data, title_to_slug)
        except Exception as e:
            print(f"  [simple] hex map fetch failed: {e}", file=sys.stderr)
        for slug in SIMPLE_SLUGS:
            url = f"https://raw.githubusercontent.com/simple-icons/simple-icons/develop/icons/{slug}.svg"
            try:
                text = fetch_text(url)
                body, vb = extract_body(text)
                brand, aka = hex_map.get(slug, (None, []))
                add(("simple", "brand", normalize_name(slug), STYLE_FILL, vb, body, brand, aka))
            except Exception as e:
                print(f"  [simple] skip {slug}: {e}", file=sys.stderr)

    # --- Material Symbols (all three variants) ---
    if wanted_set is None or wanted_set == "material":
        for variant in ["outlined", "rounded", "sharp"]:
            d = MATERIAL_VARIANT_DIRS[variant]
            for name in MATERIAL_NAMES:
                url = f"https://raw.githubusercontent.com/google/material-design-icons/master/symbols/web/{name}/{d}/{name}_24px.svg"
                try:
                    text = fetch_text(url)
                    body, vb = extract_body(text)
                    add(("material", variant, normalize_name(name), STYLE_FILL, vb, body, None, []))
                except Exception as e:
                    print(f"  [material:{variant}] skip {name}: {e}", file=sys.stderr)

    return icons


# ---------------------------------------------------------------------------
# Full sync via git sparse checkout
# ---------------------------------------------------------------------------
def run(cmd, cwd=None):
    print("  $ " + " ".join(cmd))
    subprocess.run(cmd, cwd=cwd, check=True)


def full_sync_icons(versions, wanted_set=None):
    tmp = tempfile.mkdtemp(prefix="j2v-icons-")
    icons = []
    head_shas = {}
    try:
        for set_id in SETS:
            if wanted_set is not None and wanted_set != set_id:
                continue
            cfg = versions[set_id]
            repo = cfg["repo"]
            ref = cfg.get("ref", "main")
            subdirs = cfg.get("subdirs", [])
            patterns = cfg.get("patterns", [])
            dest = os.path.join(tmp, set_id)
            os.makedirs(dest, exist_ok=True)
            run(["git", "clone", "--filter=blob:none", "--sparse", "--depth", "1",
                 "--branch", ref, repo, dest])
            if patterns:
                # Non-cone patterns (e.g. only *_24px.svg) keep huge trees
                # like Material Symbols affordable to fetch.
                run(["git", "sparse-checkout", "set", "--no-cone"] + patterns, cwd=dest)
            else:
                run(["git", "sparse-checkout", "set"] + subdirs, cwd=dest)
            try:
                sha = subprocess.run(
                    ["git", "rev-parse", "HEAD"], cwd=dest,
                    capture_output=True, text=True, check=True, timeout=60,
                ).stdout.strip()
                head_shas[set_id] = sha
            except Exception as e:
                print(f"  [{set_id}] rev-parse failed: {e}", file=sys.stderr)
            icons.extend(normalize_checkout(set_id, dest, versions))
    finally:
        shutil.rmtree(tmp, ignore_errors=True)
    return icons, head_shas


def normalize_checkout(set_id, dest, versions):
    out = []
    if set_id == "lucide":
        d = os.path.join(dest, "icons")
        for fn in sorted(os.listdir(d)):
            if not fn.endswith(".svg"):
                continue
            name = normalize_name(fn[:-4])
            with open(os.path.join(d, fn), encoding="utf-8", errors="replace") as f:
                text = f.read()
            try:
                body, vb = extract_body(text)
            except ValueError:
                continue
            out.append((set_id, "outline", name, STYLE_STROKE, vb, body, None, []))
    elif set_id == "tabler":
        for variant, sub in [("outline", "icons/outline"), ("filled", "icons/filled")]:
            d = os.path.join(dest, *sub.split("/"))
            if not os.path.isdir(d):
                continue
            style = STYLE_STROKE if variant == "outline" else STYLE_FILL
            for fn in sorted(os.listdir(d)):
                if not fn.endswith(".svg"):
                    continue
                name = normalize_name(fn[:-4])
                with open(os.path.join(d, fn), encoding="utf-8", errors="replace") as f:
                    text = f.read()
                aliases = []
                cm = COMMENT_RE.search(text)
                if cm:
                    tm = TAGS_RE.search(cm.group(1))
                    if tm:
                        for t in tm.group(1).split(","):
                            t = t.strip().strip('"').strip("'")
                            if t:
                                aliases.append(normalize_name(t))
                try:
                    body, vb = extract_body(text)
                except ValueError:
                    continue
                out.append((set_id, variant, name, style, vb, body, None, aliases[:8]))
    elif set_id == "simple":
        hex_map = {}
        jpath = os.path.join(dest, "data", "simple-icons.json")
        if os.path.isfile(jpath):
            with open(jpath, encoding="utf-8") as f:
                data = json.load(f)
            title_to_slug = {}
            spath = os.path.join(dest, "slugs.md")
            if os.path.isfile(spath):
                with open(spath, encoding="utf-8") as f:
                    title_to_slug = parse_slugs_md(f.read())
            hex_map = simple_hex_by_slug(data, title_to_slug)
        d = os.path.join(dest, "icons")
        for fn in sorted(os.listdir(d)):
            if not fn.endswith(".svg"):
                continue
            slug = fn[:-4]
            with open(os.path.join(d, fn), encoding="utf-8", errors="replace") as f:
                text = f.read()
            try:
                body, vb = extract_body(text)
            except ValueError:
                continue
            brand, aka = hex_map.get(slug, (None, []))
            out.append((set_id, "brand", normalize_name(slug), STYLE_FILL, vb, body, brand, aka))
    elif set_id == "material":
        web = os.path.join(dest, "symbols", "web")
        if not os.path.isdir(web):
            return out
        for icon_name in sorted(os.listdir(web)):
            idir = os.path.join(web, icon_name)
            if not os.path.isdir(idir):
                continue
            for variant in ["outlined", "rounded", "sharp"]:
                vdir = os.path.join(idir, MATERIAL_VARIANT_DIRS[variant])
                if not os.path.isdir(vdir):
                    continue
                for fn in sorted(os.listdir(vdir)):
                    if not fn.endswith("_24px.svg"):
                        continue
                    with open(os.path.join(vdir, fn), encoding="utf-8", errors="replace") as f:
                        text = f.read()
                    try:
                        body, vb = extract_body(text)
                    except ValueError:
                        continue
                    out.append((set_id, variant, normalize_name(icon_name), STYLE_FILL, vb, body, None, []))
                    break  # one file per variant
    return out


# ---------------------------------------------------------------------------
# Pack writer (J2VI v1)
# ---------------------------------------------------------------------------
MAGIC = b"J2VI"
VERSION = 1


def build_pack(icon_rows, synonym_map):
    """icon_rows: list of (set, variant, name, style, viewbox, body, brand_hex, aliases)."""
    # Dedupe by (set, variant, name), last wins.
    dedup = {}
    for r in icon_rows:
        dedup[(r[0], r[1], r[2])] = r
    rows = sorted(dedup.values(), key=lambda r: (SETS.index(r[0]), VARIANTS.index(r[1]), r[2]))

    set_ids = {s: i for i, s in enumerate(SETS)}
    var_ids = {v: i for i, v in enumerate(VARIANTS)}
    vb_ids = {v: i for i, v in enumerate(VIEWBOXES)}

    strings = bytearray()
    str_off = {}  # text -> (off, len)

    def intern(text):
        if text in str_off:
            return str_off[text]
        b = text.encode("utf-8")
        off = len(strings)
        strings.extend(b)
        str_off[text] = (off, len(b))
        return (off, len(b))

    records = []
    for (s, v, name, style, vb, body, brand, _aliases) in rows:
        if vb not in vb_ids:
            # Unknown viewBox: fold to closest (24px default).
            vb = "0 0 24 24"
        name_off, name_len = intern(name)
        body_off = None  # filled later (bodies are separate section)
        brand_rgb = 0
        if brand:
            h = brand.lstrip("#")
            try:
                brand_rgb = int(h[:6], 16) & 0xFFFFFF
                if brand_rgb == 0:
                    brand_rgb = 1  # reserve 0 = none
            except ValueError:
                brand_rgb = 0
        records.append({
            "set": set_ids[s], "variant": var_ids[v], "style": style,
            "viewbox": vb_ids[vb], "name": name,
            "name_off": name_off, "name_len": name_len,
            "body": body, "brand": brand_rgb,
        })

    # Bodies section (concatenated, in record order).
    bodies = bytearray()
    for rec in records:
        b = rec["body"].encode("utf-8")
        rec["body_off"] = len(bodies)
        rec["body_len"] = len(b)
        bodies.extend(b)

    # Aliases: upstream tags (weight 64) + synonyms.json (weight 255).
    alias_rows = []  # (alias_text, icon_index, weight)
    name_to_idx = {(r[0], r[1], r[2]): i for i, r in enumerate(rows)}
    for i, r in enumerate(rows):
        _s, _v, _n, _st, _vb, _body, _brand, aliases = r
        for a in aliases:
            a = normalize_name(a)
            if a and a != r[2]:
                alias_rows.append((a, i, 64))
    for set_id, mapping in synonym_map.items():
        if set_id not in SETS:
            continue
        for alias_text, target in mapping.items():
            a = normalize_name(alias_text)
            t = normalize_name(target)
            # resolve target within the same set (any variant)
            hit = None
            for v in SET_VARIANTS[set_id]:
                if (set_id, v, t) in name_to_idx:
                    hit = name_to_idx[(set_id, v, t)]
                    break
            if hit is not None and a:
                alias_rows.append((a, hit, 255))
    # Sort + dedupe (keep highest weight).
    best = {}
    for a, idx, w in alias_rows:
        if a not in best or best[a][1] < w:
            best[a] = (idx, w)
    alias_list = sorted(best.items(), key=lambda kv: kv[0])

    alias_offs = {}
    for a, (idx, w) in alias_list:
        alias_offs[a] = intern(a)

    # Layout: header(44) + viewboxes + strings + index + aliases + bodies
    vb_blob = bytearray()
    for vb in VIEWBOXES:
        b = vb.encode("utf-8")
        vb_blob.append(len(b))
        vb_blob.extend(b)

    # Icon record: 24 bytes "<BBBBIHIHII" =
    # set u8, variant u8, style u8, viewbox u8, name_off u32, name_len u16,
    # body_off u32, body_len u16, brand_rgb u32, flags u32.
    index_blob = bytearray()
    for rec in records:
        if rec["name_len"] > 0xFFFF or rec["body_len"] > 0xFFFF:
            raise ValueError(f"record too large: {rec['name']} ({rec['body_len']} bytes)")
        index_blob.extend(struct.pack(
            "<BBBBIHIHII",
            rec["set"], rec["variant"], rec["style"], rec["viewbox"],
            rec["name_off"], rec["name_len"] & 0xFFFF,
            rec["body_off"], rec["body_len"] & 0xFFFF,
            rec["brand"], 0,
        ))

    # Alias record: 12 bytes "<IHIBB" = alias_off u32, alias_len u16,
    # icon_index u32, weight u8, reserved u8.
    alias_blob = bytearray()
    for a, (idx, w) in alias_list:
        off, ln = alias_offs[a]
        alias_blob.extend(struct.pack("<IHIBB", off, ln & 0xFFFF, idx, w, 0))

    header_len = 44
    vb_off = header_len
    strings_off = vb_off + len(vb_blob)
    index_off = strings_off + len(strings)
    alias_off = index_off + len(index_blob)
    body_off = alias_off + len(alias_blob)
    total_len = body_off + len(bodies)

    header = bytearray()
    header.extend(MAGIC)
    header.extend(struct.pack("<H", VERSION))
    header.extend(struct.pack("<H", 0))  # flags (bit0 = aliases present)
    header[6] |= 0x01 if alias_list else 0x00
    header.extend(struct.pack("<H", len(SETS)))
    header.extend(struct.pack("<H", len(VARIANTS)))
    header.extend(struct.pack("<I", len(records)))
    header.extend(struct.pack("<I", len(alias_list)))
    header.extend(struct.pack("<I", len(VIEWBOXES)))
    header.extend(struct.pack("<I", strings_off))
    header.extend(struct.pack("<I", index_off))
    header.extend(struct.pack("<I", alias_off))
    header.extend(struct.pack("<I", body_off))
    header.extend(struct.pack("<I", total_len))
    assert len(header) == 44, len(header)

    pack = bytes(header + vb_blob + bytes(strings) + bytes(index_blob) + bytes(alias_blob) + bytes(bodies))
    assert len(pack) == total_len
    return pack, rows, alias_list


def write_outputs(pack, rows, alias_list, source_label, head_shas=None):
    head_shas = head_shas or {}
    os.makedirs(DATA_DIR, exist_ok=True)
    pack_path = os.path.join(DATA_DIR, "icons.pack")
    with open(pack_path, "wb") as f:
        f.write(pack)
    sha = hashlib.sha256(pack).hexdigest()

    # meta.tsv
    with open(os.path.join(ICON_DIR, "versions.json"), encoding="utf-8") as f:
        versions = json.load(f)
    with open(os.path.join(DATA_DIR, "meta.tsv"), "w", encoding="utf-8", newline="\n") as f:
        f.write("# set\ttitle\tlicense\tdefault_variant\tvariants\tupstream_ref\n")
        for s in SETS:
            cfg = versions.get(s, {})
            ref = cfg.get("ref", "?")
            f.write(f"{s}\t{SET_TITLES[s]}\t{SET_LICENSES[s]}\t{SET_DEFAULT_VARIANT[s]}\t{','.join(SET_VARIANTS[s])}\t{ref}\n")

    # manifest.json
    per_set = {s: 0 for s in SETS}
    for r in rows:
        per_set[r[0]] += 1
    manifest = {
        "format": 1,
        "source": source_label,
        "sha256": sha,
        "bytes": len(pack),
        "sets": {
            s: {
                "title": SET_TITLES[s],
                "license": SET_LICENSES[s],
                "icons": per_set[s],
                "variants": SET_VARIANTS[s],
                "defaultVariant": SET_DEFAULT_VARIANT[s],
                "upstreamRef": versions.get(s, {}).get("ref", "?"),
                "upstreamSha": head_shas.get(s, ""),
            }
            for s in SETS
        },
        "totalIcons": len(rows),
        "totalAliases": len(alias_list),
    }
    with open(os.path.join(DATA_DIR, "manifest.json"), "w", encoding="utf-8", newline="\n") as f:
        json.dump(manifest, f, indent=2, sort_keys=True)
        f.write("\n")

    # LICENSES.md
    lic = """# Icon pack licenses

Vendored upstream artwork. License texts live in `data/licenses/`.

| Set | Upstream | License | Notes |
|---|---|---|---|
| Lucide | https://github.com/lucide-icons/lucide | ISC | Permissive; attribution required. |
| Tabler Icons | https://github.com/tabler/tabler-icons | MIT | Permissive; attribution required. |
| Simple Icons | https://github.com/simple-icons/simple-icons | CC0-1.0 | Files are CC0 but **brand logos remain trademarks** — do not imply endorsement. |
| Material Symbols | https://github.com/google/material-design-icons | Apache-2.0 | Includes NOTICE obligations. |

Regenerate with `python scripts/icons/sync.py`. Never fetch at build or render time.
"""
    with open(os.path.join(DATA_DIR, "LICENSES.md"), "w", encoding="utf-8", newline="\n") as f:
        f.write(lic)
    return sha, len(pack)


LICENSE_TEXTS = {
    "ISC": "ISC License\n\nCopyright (c) Lucide Contributors.\n\nPermission to use, copy, modify, and/or distribute this software for any purpose with or without fee is hereby granted.\n",
    "MIT": "MIT License\n\nCopyright (c) Tabler Icons Contributors.\n\nPermission is hereby granted, free of charge, to any person obtaining a copy of this software...\n",
    "CC0-1.0": "CC0 1.0 Universal -- Simple Icons files are dedicated to the public domain. Brand trademarks are NOT covered.\n",
    "Apache-2.0": "Apache License 2.0 -- Material Symbols by Google. See https://www.apache.org/licenses/LICENSE-2.0\n",
}


def write_license_texts():
    lic_dir = os.path.join(DATA_DIR, "licenses")
    os.makedirs(lic_dir, exist_ok=True)
    for set_id, lic in [("lucide", "ISC"), ("tabler", "MIT"), ("simple", "CC0-1.0"), ("material", "Apache-2.0")]:
        p = os.path.join(lic_dir, f"{set_id}-{lic}.txt")
        if not os.path.isfile(p):
            with open(p, "w", encoding="utf-8", newline="\n") as f:
                f.write(LICENSE_TEXTS[lic])


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--full", action="store_true", help="full git sparse-checkout (slow, large)")
    ap.add_argument("--check", action="store_true", help="drift check only (bootstrap scope)")
    ap.add_argument("--set", dest="only_set", default=None, choices=SETS)
    ap.add_argument("--update-pins", action="store_true")
    args = ap.parse_args()

    with open(os.path.join(ICON_DIR, "versions.json"), encoding="utf-8") as f:
        versions = json.load(f)

    syn_path = os.path.join(ICON_DIR, "synonyms.json")
    synonyms = {}
    if os.path.isfile(syn_path):
        with open(syn_path, encoding="utf-8") as f:
            synonyms = json.load(f)

    if args.update_pins:
        # Resolve floating tags to concrete SHAs (best effort).
        for set_id in SETS:
            cfg = versions.get(set_id, {})
            repo = cfg.get("repo")
            ref = cfg.get("ref")
            if not repo or not ref:
                continue
            try:
                out = subprocess.run(
                    ["git", "ls-remote", repo, ref],
                    capture_output=True, text=True, check=True, timeout=60,
                ).stdout.strip().split()
                if out:
                    print(f"{set_id}: {ref} -> {out[0]}")
            except Exception as e:
                print(f"{set_id}: pin lookup failed: {e}", file=sys.stderr)
        return 0

    if args.full:
        print("Full sync via git sparse checkout ...")
        icons, head_shas = full_sync_icons(versions, args.only_set)
        label = "full" + (f":{args.only_set}" if args.only_set else "")
    else:
        print("Bootstrap sync via raw URLs ...")
        icons = bootstrap_icons(args.only_set)
        head_shas = {}
        label = "bootstrap" + (f":{args.only_set}" if args.only_set else "")

    if not icons:
        print("No icons collected -- aborting.", file=sys.stderr)
        return 2
    print(f"Collected {len(icons)} icon rows.")
    pack, rows, alias_list = build_pack(icons, synonyms)

    if args.check:
        manifest_path = os.path.join(DATA_DIR, "manifest.json")
        if not os.path.isfile(manifest_path):
            print("No manifest.json -- drift (missing).", file=sys.stderr)
            return 1
        with open(manifest_path, encoding="utf-8") as f:
            manifest = json.load(f)
        want = manifest.get("sha256", "")
        got = hashlib.sha256(pack).hexdigest()
        if want != got:
            print(f"Drift: manifest {want[:12]} != regenerated {got[:12]}", file=sys.stderr)
            return 1
        print(f"OK: {len(rows)} icons, sha {got[:12]}")
        return 0

    if args.only_set:
        print("--set is a filter for iteration; refusing to overwrite the full pack.", file=sys.stderr)
        print("Run without --set to regenerate everything.", file=sys.stderr)
        return 2

    sha, size = write_outputs(pack, rows, alias_list, label, head_shas)
    write_license_texts()
    with open(os.path.join(DATA_DIR, "manifest.json"), encoding="utf-8") as f:
        manifest = json.load(f)
    print(f"Wrote {len(rows)} icons ({size} bytes, sha {sha[:12]}) from {label}.")
    for s in SETS:
        print(f"  {s}: {manifest['sets'][s]['icons']}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
