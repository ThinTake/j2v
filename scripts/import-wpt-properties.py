#!/usr/bin/env python3
"""Deterministic WPT per-property CSS vector extractor (Python 3 stdlib only).

Reads the two-tier property catalog from
``crates/j2v-types/src/validator/fuzzy.rs`` (KNOWN_CSS_PROPERTIES) and
Sections 0-16 of ``docs/plans/css-checklist.md``, tokenizes upstream WPT
``<script>`` blocks with a small state-machine JS lexer, and emits the
canonical JSON vector files + manifests consumed by the Rust harnesses in
Phases 2-4.  Dynamic JS expressions are never guessed at: the containing
helper call is skipped and counted in ``skipped_dynamic_calls``.
"""

import argparse
import hashlib
import json
import re
import subprocess
import sys
import tempfile
from collections import Counter
from html.parser import HTMLParser
from pathlib import Path

ROW_RE = re.compile(r"^\| [☐☑] \| `([^`]+)`[^|]*\| ([✅⚠️❌🔀 ]+) \|", re.M)

HELPERS = {
    "test_valid_value",
    "test_invalid_value",
    "test_computed_value",
    "assert_inherited",
    "assert_not_inherited",
    "test_interpolation",
}

EXCLUDED_IMPLEMENTED = {"x", "y", "max-lines"}
ADDED_ALIASES = {
    "-webkit-text-stroke",
    "-webkit-text-stroke-color",
    "-webkit-text-stroke-width",
    "grid-gap",
    "grid-row-gap",
    "grid-column-gap",
}

CSS_VECTOR_DIR = Path("crates/j2v-css/tests/wpt_vectors")
ANIMATION_VECTOR_DIR = Path("crates/j2v-animation/tests/wpt_vectors")


class DynamicError(Exception):
    """Raised when a JS expression is not a purely static literal."""


# --------------------------------------------------------------------------
# Property catalog discovery
# --------------------------------------------------------------------------

def camel_to_kebab(name: str) -> str:
    out = []
    for idx, ch in enumerate(name):
        if ch.isupper() and idx > 0:
            out.append("-")
        out.append(ch.lower())
    return "".join(out)


def load_implemented_props(fuzzy_path: Path) -> set:
    text = fuzzy_path.read_text(encoding="utf-8")
    marker = "KNOWN_CSS_PROPERTIES"
    start = text.index(marker)
    end = text.index("];", start)
    names = re.findall(r'"([^"]+)"', text[start:end])
    props = {camel_to_kebab(n) for n in names} - EXCLUDED_IMPLEMENTED
    props |= ADDED_ALIASES
    return props


def load_roadmap_props(checklist_path: Path, implemented_props: set) -> set:
    text = checklist_path.read_text(encoding="utf-8")
    start = text.index("## 0 ·")
    lines = text[start:].splitlines()
    end = len(lines)
    for idx, line in enumerate(lines):
        if idx > 0 and line.startswith("## ") and not re.match(r"^## \d+ ·", line):
            end = idx
            break
    sliced = "\n".join(lines[:end])
    roadmap = set()
    for prop, _status in ROW_RE.findall(sliced):
        prop = prop.strip().lower()
        if prop == "--*":
            continue
        if prop not in implemented_props:
            roadmap.add(prop)
    return roadmap


def load_catalog(repo_root: Path):
    implemented = load_implemented_props(
        repo_root / "crates/j2v-types/src/validator/fuzzy.rs"
    )
    roadmap = load_roadmap_props(repo_root / "scripts/wpt-css-checklist.md", implemented)
    return implemented, roadmap


# --------------------------------------------------------------------------
# JS lexer (state machine: comments, strings, templates, numbers, regexes)
# --------------------------------------------------------------------------

_NUMBER_RE = re.compile(
    r"0[xX][0-9a-fA-F]+|(?:\d+(?:\.\d*)?|\.\d+)(?:[eE][+-]?\d+)?"
)
_IDENT_RE = re.compile(r"[A-Za-z_$][A-Za-z0-9_$]*")
_REGEX_PRECEDERS = {
    "return", "typeof", "case", "delete", "void", "in", "of",
    "new", "yield", "await", "do", "else",
}


def _decode_escape(src: str, i: int):
    """Decode a JS escape at src[i] == '\\\\'. Returns (text, next_index)."""
    i += 1
    if i >= len(src):
        return "\\", i
    ch = src[i]
    simple = {
        "n": "\n", "t": "\t", "r": "\r", "b": "\b", "f": "\f", "v": "\v",
        "'": "'", '"': '"', "\\": "\\", "`": "`", "/": "/", "$": "$",
    }
    if ch in simple:
        return simple[ch], i + 1
    if ch == "\n":
        return "", i + 1
    if ch == "\r":
        nxt = i + 1
        if nxt < len(src) and src[nxt] == "\n":
            nxt += 1
        return "", nxt
    if ch == "0" and not (i + 1 < len(src) and src[i + 1].isdigit()):
        return "\0", i + 1
    if ch == "x":
        hexpart = src[i + 1:i + 3]
        if len(hexpart) == 2 and all(c in "0123456789abcdefABCDEF" for c in hexpart):
            return chr(int(hexpart, 16)), i + 3
        return "x", i + 1
    if ch == "u":
        if i + 1 < len(src) and src[i + 1] == "{":
            close = src.find("}", i + 2)
            if close != -1:
                try:
                    return chr(int(src[i + 2:close], 16)), close + 1
                except ValueError:
                    pass
            return "u", i + 1
        hexpart = src[i + 1:i + 5]
        if len(hexpart) == 4 and all(c in "0123456789abcdefABCDEF" for c in hexpart):
            return chr(int(hexpart, 16)), i + 5
        return "u", i + 1
    return ch, i + 1


def _scan_quoted(src: str, i: int, quote: str):
    """Scan a '...' or \"...\" literal starting at i. Returns (value, next_i)."""
    i += 1
    out = []
    while i < len(src):
        ch = src[i]
        if ch == "\\":
            text, i = _decode_escape(src, i)
            out.append(text)
        elif ch == quote:
            return "".join(out), i + 1
        elif ch == "\n":
            # Unterminated literal: stop at the newline rather than guessing.
            return "".join(out), i
        else:
            out.append(ch)
            i += 1
    return "".join(out), i


def _skip_template_expr(src: str, i: int) -> int:
    """i is just after '${'; return index just after the matching '}'."""
    depth = 1
    while i < len(src):
        ch = src[i]
        if ch == "/" and src.startswith("//", i):
            nl = src.find("\n", i)
            i = len(src) if nl == -1 else nl
        elif ch == "/" and src.startswith("/*", i):
            close = src.find("*/", i + 2)
            i = len(src) if close == -1 else close + 2
        elif ch in ("'", '"'):
            _, i = _scan_quoted(src, i, ch)
        elif ch == "`":
            _, _, i = _scan_template(src, i)
        elif ch == "{":
            depth += 1
            i += 1
        elif ch == "}":
            depth -= 1
            i += 1
            if depth == 0:
                return i
        else:
            i += 1
    return i


def _scan_template(src: str, i: int):
    """Scan a template literal. Returns (value_or_None, is_dynamic, next_i)."""
    i += 1
    out = []
    dynamic = False
    while i < len(src):
        ch = src[i]
        if ch == "\\":
            text, i = _decode_escape(src, i)
            out.append(text)
        elif ch == "`":
            return (None if dynamic else "".join(out)), dynamic, i + 1
        elif ch == "$" and i + 1 < len(src) and src[i + 1] == "{":
            dynamic = True
            i = _skip_template_expr(src, i + 2)
        else:
            out.append(ch)
            i += 1
    return (None if dynamic else "".join(out)), dynamic, i


def _can_start_regex(tokens) -> bool:
    if not tokens:
        return True
    kind, value = tokens[-1]
    if kind == "punct":
        return value not in (")", "]", "}")
    if kind == "ident":
        return value in _REGEX_PRECEDERS
    return False


def _scan_regex(src: str, i: int) -> int:
    """Scan a regex literal starting at '/'; return index after flags."""
    i += 1
    in_class = False
    while i < len(src):
        ch = src[i]
        if ch == "\\":
            i += 2
        elif ch == "[":
            in_class = True
            i += 1
        elif ch == "]":
            in_class = False
            i += 1
        elif ch == "/" and not in_class:
            i += 1
            while i < len(src) and (src[i].isalpha()):
                i += 1
            return i
        elif ch == "\n":
            return i
        else:
            i += 1
    return i


def tokenize_js(src: str):
    tokens = []
    i = 0
    n = len(src)
    while i < n:
        ch = src[i]
        if ch.isspace():
            i += 1
        elif src.startswith("//", i):
            nl = src.find("\n", i)
            i = n if nl == -1 else nl
        elif src.startswith("/*", i):
            close = src.find("*/", i + 2)
            i = n if close == -1 else close + 2
        elif ch in ("'", '"'):
            value, i = _scan_quoted(src, i, ch)
            tokens.append(("string", value))
        elif ch == "`":
            value, dynamic, i = _scan_template(src, i)
            tokens.append(("dynamic", None) if dynamic else ("string", value))
        elif ch == "/" and _can_start_regex(tokens):
            i = _scan_regex(src, i)
            tokens.append(("dynamic", None))
        elif ch.isdigit() or (ch == "." and i + 1 < n and src[i + 1].isdigit()):
            m = _NUMBER_RE.match(src, i)
            raw = m.group(0)
            if raw.lower().startswith("0x"):
                value = int(raw, 16)
            elif any(c in raw for c in ".eE"):
                value = float(raw)
            else:
                value = int(raw)
            i = m.end()
            tokens.append(("number", value))
        elif ch.isalpha() or ch in "_$":
            m = _IDENT_RE.match(src, i)
            tokens.append(("ident", m.group(0)))
            i = m.end()
        else:
            tokens.append(("punct", ch))
            i += 1
    return tokens


# --------------------------------------------------------------------------
# Static-literal evaluation over token slices
# --------------------------------------------------------------------------

_OPENERS = {"(", "[", "{"}
_CLOSERS = {")", "]", "}"}


def _split_top_level(tokens, sep: str):
    parts = []
    depth = 0
    cur = []
    for tok in tokens:
        if tok[0] == "punct" and tok[1] in _OPENERS:
            depth += 1
        elif tok[0] == "punct" and tok[1] in _CLOSERS:
            depth -= 1
        if depth == 0 and tok == ("punct", sep):
            parts.append(cur)
            cur = []
        else:
            cur.append(tok)
    parts.append(cur)
    return parts


def _find_top_level(tokens, target: str) -> int:
    depth = 0
    for idx, tok in enumerate(tokens):
        if tok[0] == "punct" and tok[1] in _OPENERS:
            depth += 1
        elif tok[0] == "punct" and tok[1] in _CLOSERS:
            depth -= 1
        elif depth == 0 and tok == ("punct", target):
            return idx
    return -1


def _is_wrapped(tokens, opener: str, closer: str) -> bool:
    if len(tokens) < 2 or tokens[0] != ("punct", opener) or tokens[-1] != ("punct", closer):
        return False
    depth = 0
    for idx, tok in enumerate(tokens):
        if tok[0] == "punct" and tok[1] in _OPENERS:
            depth += 1
        elif tok[0] == "punct" and tok[1] in _CLOSERS:
            depth -= 1
            if depth == 0:
                return idx == len(tokens) - 1
    return False


def _js_number_to_string(value) -> str:
    if isinstance(value, bool):
        return "true" if value else "false"
    if isinstance(value, int):
        return str(value)
    if isinstance(value, float):
        if value == int(value) and abs(value) < 1e16:
            return str(int(value))
        return repr(value)
    raise DynamicError("not a number")


def to_css_string(value) -> str:
    if isinstance(value, str):
        return value
    if isinstance(value, bool):
        return "true" if value else "false"
    if isinstance(value, (int, float)):
        return _js_number_to_string(value)
    raise DynamicError(f"not a static string: {type(value).__name__}")


def eval_static(tokens):
    """Evaluate a token slice made purely of static literals, else raise."""
    if not tokens:
        raise DynamicError("empty expression")
    while _is_wrapped(tokens, "(", ")"):
        tokens = tokens[1:-1]
        if not tokens:
            raise DynamicError("empty parenthesized expression")
    # Static string concatenation: 'a' + 'b'
    plus_parts = _split_top_level(tokens, "+")
    if len(plus_parts) > 1:
        values = [eval_static(part) for part in plus_parts]
        if all(isinstance(v, str) for v in values):
            return "".join(values)
        if all(isinstance(v, (str, int, float)) and not isinstance(v, bool) for v in values):
            return "".join(to_css_string(v) for v in values)
        raise DynamicError("non-string concatenation")
    # Unary +/- on a numeric literal
    if len(tokens) > 1 and tokens[0] in (("punct", "-"), ("punct", "+")):
        value = eval_static(tokens[1:])
        if isinstance(value, (int, float)) and not isinstance(value, bool):
            return -value if tokens[0][1] == "-" else value
        raise DynamicError("unary sign on non-number")
    if len(tokens) == 1:
        kind, value = tokens[0]
        if kind == "string":
            return value
        if kind == "number":
            return value
        if kind == "ident":
            if value == "true":
                return True
            if value == "false":
                return False
            if value in ("null", "undefined"):
                return None
            raise DynamicError(f"variable: {value}")
        raise DynamicError(f"dynamic token: {kind}")
    if _is_wrapped(tokens, "[", "]"):
        inner = tokens[1:-1]
        if not inner:
            return []
        parts = _split_top_level(inner, ",")
        if parts and not parts[-1]:
            parts.pop()  # trailing comma
        return [eval_static(part) for part in parts]
    if _is_wrapped(tokens, "{", "}"):
        inner = tokens[1:-1]
        result = {}
        if not inner:
            return result
        parts = _split_top_level(inner, ",")
        if parts and not parts[-1]:
            parts.pop()  # trailing comma
        for part in parts:
            colon = _find_top_level(part, ":")
            if colon == -1:
                raise DynamicError("object entry without ':'")
            key_tokens = part[:colon]
            if len(key_tokens) != 1:
                raise DynamicError("non-literal object key")
            kkind, kvalue = key_tokens[0]
            if kkind == "string":
                key = kvalue
            elif kkind == "ident":
                key = kvalue
            else:
                raise DynamicError("non-literal object key")
            result[key] = eval_static(part[colon + 1:])
        return result
    raise DynamicError("unsupported expression shape")


# --------------------------------------------------------------------------
# WPT helper-call extraction
# --------------------------------------------------------------------------

def _find_call_close(tokens, open_idx: int) -> int:
    depth = 0
    for idx in range(open_idx, len(tokens)):
        tok = tokens[idx]
        if tok[0] == "punct" and tok[1] in _OPENERS:
            depth += 1
        elif tok[0] == "punct" and tok[1] in _CLOSERS:
            depth -= 1
            if depth == 0:
                return idx
    return -1


def _eval_required(args, idx):
    if idx >= len(args):
        raise DynamicError("missing argument")
    return eval_static(args[idx])


def _to_expected_list(value):
    if isinstance(value, list):
        return [to_css_string(item) for item in value]
    return [to_css_string(value)]


def _tier_for(prop: str, implemented: set) -> str:
    return "implemented" if prop in implemented else "roadmap"


def build_case(helper: str, args, implemented: set, roadmap: set):
    """Return ('css'|'interp', case_dict_without_id), None if filtered out.

    Raises DynamicError for dynamic/malformed calls (caller counts a skip).
    """
    if not args:
        raise DynamicError("helper called with no arguments")
    if helper == "test_interpolation":
        spec = _eval_required(args, 0)
        if not isinstance(spec, dict):
            raise DynamicError("interpolation spec is not an object")
        if "property" not in spec or "from" not in spec or "to" not in spec:
            raise DynamicError("interpolation spec missing property/from/to")
        prop = to_css_string(spec["property"]).strip().lower()
        if prop not in implemented and prop not in roadmap:
            return None
        expectations_raw = _eval_required(args, 1)
        if not isinstance(expectations_raw, list):
            raise DynamicError("interpolation expectations are not an array")
        underlying = spec.get("underlying")
        underlying_str = None if underlying is None else to_css_string(underlying)
        expectations = []
        for entry in expectations_raw:
            if not isinstance(entry, dict) or "at" not in entry or "expect" not in entry:
                raise DynamicError("malformed interpolation expectation")
            at = entry["at"]
            if isinstance(at, bool):
                raise DynamicError("boolean 'at'")
            if isinstance(at, str):
                try:
                    at = float(at)
                except ValueError as exc:
                    raise DynamicError("non-numeric 'at'") from exc
            if not isinstance(at, (int, float)):
                raise DynamicError("non-numeric 'at'")
            expectations.append({"at": float(at), "expect": to_css_string(entry["expect"])})
        case = {
            "property": prop,
            "tier": _tier_for(prop, implemented),
            "from": to_css_string(spec["from"]),
            "to": to_css_string(spec["to"]),
            "underlying": underlying_str,
            "expectations": expectations,
        }
        return "interp", case

    prop = to_css_string(_eval_required(args, 0)).strip().lower()
    if prop not in implemented and prop not in roadmap:
        return None
    tier = _tier_for(prop, implemented)
    if helper == "test_valid_value":
        value = to_css_string(_eval_required(args, 1))
        expected = _to_expected_list(eval_static(args[2])) if len(args) >= 3 else [value]
        return "css", {"kind": "valid", "property": prop, "tier": tier,
                       "value": value, "expected": expected}
    if helper == "test_invalid_value":
        value = to_css_string(_eval_required(args, 1))
        return "css", {"kind": "invalid", "property": prop, "tier": tier, "value": value}
    if helper == "test_computed_value":
        value = to_css_string(_eval_required(args, 1))
        expected = _to_expected_list(eval_static(args[2])) if len(args) >= 3 else [value]
        return "css", {"kind": "computed", "property": prop, "tier": tier,
                       "value": value, "expected": expected}
    if helper in ("assert_inherited", "assert_not_inherited"):
        initial = to_css_string(_eval_required(args, 1))
        other = to_css_string(_eval_required(args, 2))
        kind = "inherited" if helper == "assert_inherited" else "not_inherited"
        return "css", {"kind": kind, "property": prop, "tier": tier,
                       "initial": initial, "value": other}
    raise DynamicError(f"unknown helper {helper}")


def extract_calls_from_js(src: str, implemented: set, roadmap: set):
    tokens = tokenize_js(src)
    css_cases = []
    interp_cases = []
    skipped_css = 0
    skipped_interp = 0
    i = 0
    while i < len(tokens):
        kind, value = tokens[i]
        if (
            kind == "ident"
            and value in HELPERS
            and i + 1 < len(tokens)
            and tokens[i + 1] == ("punct", "(")
        ):
            close = _find_call_close(tokens, i + 1)
            if close == -1:
                break
            inner = tokens[i + 2:close]
            args = _split_top_level(inner, ",") if inner else []
            if args and not args[-1] and len(args) > 1:
                args.pop()
            try:
                built = build_case(value, args, implemented, roadmap)
            except DynamicError:
                if value == "test_interpolation":
                    skipped_interp += 1
                else:
                    skipped_css += 1
                built = None
            if built is not None:
                bucket, case = built
                if bucket == "interp":
                    interp_cases.append(case)
                else:
                    css_cases.append(case)
            i = close + 1
        else:
            i += 1
    return css_cases, interp_cases, skipped_css, skipped_interp


# --------------------------------------------------------------------------
# HTML extraction
# --------------------------------------------------------------------------

class _ScriptStyleParser(HTMLParser):
    def __init__(self):
        super().__init__(convert_charrefs=False)
        self.scripts = []
        self.styles = []
        self._mode = None
        self._buf = []

    def handle_starttag(self, tag, attrs):
        if tag == "script":
            if any(name.lower() == "src" for name, _ in attrs):
                self._mode = None
            else:
                self._mode = "script"
                self._buf = []
        elif tag == "style":
            self._mode = "style"
            self._buf = []

    def handle_data(self, data):
        if self._mode is not None:
            self._buf.append(data)

    def handle_endtag(self, tag):
        if tag == "script" and self._mode == "script":
            self.scripts.append("".join(self._buf))
            self._mode = None
            self._buf = []
        elif tag == "style" and self._mode == "style":
            self.styles.append("".join(self._buf))
            self._mode = None
            self._buf = []


def extract_from_html(text: str, implemented: set, roadmap: set):
    parser = _ScriptStyleParser()
    parser.feed(text)
    parser.close()
    style_parts = [s.strip() for s in parser.styles if s.strip()]
    setup_css = "\n".join(style_parts) if style_parts else None
    css_cases = []
    interp_cases = []
    skipped_css = 0
    skipped_interp = 0
    for body in parser.scripts:
        c, ic, sc, si = extract_calls_from_js(body, implemented, roadmap)
        css_cases.extend(c)
        interp_cases.extend(ic)
        skipped_css += sc
        skipped_interp += si
    return {
        "setup_css": setup_css,
        "css_cases": css_cases,
        "interp_cases": interp_cases,
        "skipped_css": skipped_css,
        "skipped_interp": skipped_interp,
    }


# --------------------------------------------------------------------------
# Tree extraction / schema output
# --------------------------------------------------------------------------

def wpt_commit_of(wpt_dir: Path) -> str:
    try:
        proc = subprocess.run(
            ["git", "-C", str(wpt_dir), "rev-parse", "HEAD"],
            capture_output=True, text=True, timeout=15, check=False,
        )
    except (OSError, subprocess.SubprocessError):
        return ""
    commit = proc.stdout.strip()
    if proc.returncode == 0 and re.fullmatch(r"[0-9a-f]{40}", commit):
        return commit
    return ""


def module_for_path(rel_posix: str) -> str:
    parts = Path(rel_posix).parts
    if len(parts) >= 2 and parts[0] == "css":
        return parts[1]
    return parts[0] if parts else "unknown"


def _with_id(case, case_id: str):
    ordered = {"id": case_id}
    ordered.update(case)
    return ordered


def extract_tree(wpt_dir: Path, repo_root: Path, catalog=None):
    implemented, roadmap = catalog if catalog is not None else load_catalog(repo_root)
    commit = wpt_commit_of(wpt_dir)
    css_modules = {}
    anim_modules = {}
    html_files = sorted(
        list(wpt_dir.rglob("*.html")) + list(wpt_dir.rglob("*.htm"))
    )
    for path in html_files:
        rel = path.relative_to(wpt_dir).as_posix()
        raw = path.read_bytes()
        sha = hashlib.sha256(raw).hexdigest()
        text = raw.decode("utf-8", errors="replace")
        parsed = extract_from_html(text, implemented, roadmap)
        module = module_for_path(rel)
        if parsed["css_cases"] or parsed["skipped_css"]:
            entry = {
                "wpt_path": rel,
                "source_sha256": sha,
                "setup_css": parsed["setup_css"],
                "skipped_dynamic_calls": parsed["skipped_css"],
                "cases": [
                    _with_id(case, f"{rel}#{idx}")
                    for idx, case in enumerate(parsed["css_cases"])
                ],
            }
            css_modules.setdefault(module, []).append(entry)
        if parsed["interp_cases"] or parsed["skipped_interp"]:
            entry = {
                "wpt_path": rel,
                "source_sha256": sha,
                "setup_css": parsed["setup_css"],
                "skipped_dynamic_calls": parsed["skipped_interp"],
                "cases": [
                    _with_id(case, f"{rel}#{idx}")
                    for idx, case in enumerate(parsed["interp_cases"])
                ],
            }
            anim_modules.setdefault(module, []).append(entry)

    def to_schema(modules):
        return {
            module: {
                "schema_version": 1,
                "wpt_commit": commit,
                "module": module,
                "files": sorted(files, key=lambda f: f["wpt_path"]),
            }
            for module, files in sorted(modules.items())
        }

    return to_schema(css_modules), to_schema(anim_modules), commit


def build_manifest(modules_data: dict, commit: str) -> dict:
    total_files = 0
    implemented_cases = 0
    roadmap_cases = 0
    skipped = 0
    roadmap_props_found = set()
    for module_data in modules_data.values():
        for file_entry in module_data["files"]:
            total_files += 1
            skipped += file_entry.get("skipped_dynamic_calls", 0)
            for case in file_entry["cases"]:
                if case.get("tier") == "roadmap":
                    roadmap_cases += 1
                    roadmap_props_found.add(case["property"])
                else:
                    implemented_cases += 1
    return {
        "schema_version": 1,
        "wpt_commit": commit,
        "modules": [f"{m}.json" for m in sorted(modules_data.keys())],
        "total_files": total_files,
        "implemented_cases": implemented_cases,
        "roadmap_cases": roadmap_cases,
        "skipped_dynamic_calls": skipped,
        "roadmap_properties_found": sorted(roadmap_props_found),
    }


def _write_json(path: Path, payload) -> None:
    text = json.dumps(payload, indent=2, ensure_ascii=False) + "\n"
    with path.open("w", encoding="utf-8", newline="\n") as fh:
        fh.write(text)


def write_tree(modules_data: dict, commit: str, out_dir: Path) -> dict:
    out_dir.mkdir(parents=True, exist_ok=True)
    for module in sorted(modules_data.keys()):
        _write_json(out_dir / f"{module}.json", modules_data[module])
    manifest = build_manifest(modules_data, commit)
    _write_json(out_dir / "manifest.json", manifest)
    return manifest


def _snapshot_tree(root: Path):
    if not root.exists():
        return {}
    snap = {}
    for path in sorted(root.rglob("*")):
        if path.is_file():
            snap[path.relative_to(root).as_posix()] = path.read_bytes()
    return snap


# --------------------------------------------------------------------------
# --audit-coverage
# --------------------------------------------------------------------------

def _load_json(path: Path):
    try:
        return json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return None


def _iter_vector_cases(vec_dir: Path):
    cases = []
    skipped = 0
    if not vec_dir.is_dir():
        return cases, skipped
    for path in sorted(vec_dir.glob("*.json")):
        if path.name == "manifest.json":
            continue
        data = _load_json(path)
        if not isinstance(data, dict):
            continue
        for file_entry in data.get("files", []):
            skipped += int(file_entry.get("skipped_dynamic_calls", 0) or 0)
            cases.extend(file_entry.get("cases", []))
    return cases, skipped


def _parse_xfail(path: Path):
    data = _load_json(path)
    entries = {}
    unimplemented = []
    if not isinstance(data, dict):
        return entries, unimplemented
    raw_entries = data.get("entries", {})
    if isinstance(raw_entries, dict):
        entries = {str(k): v for k, v in raw_entries.items()}
    elif isinstance(raw_entries, list):
        for item in raw_entries:
            if isinstance(item, dict) and "id" in item:
                entries[str(item["id"])] = item
    raw_unimpl = data.get("unimplemented_properties", {})
    if isinstance(raw_unimpl, dict):
        unimplemented = [str(k) for k in raw_unimpl.keys()]
    elif isinstance(raw_unimpl, list):
        unimplemented = [str(x) for x in raw_unimpl]
    return entries, unimplemented


def audit_coverage(repo_root: Path) -> dict:
    implemented, roadmap = load_catalog(repo_root)
    css_cases, css_skipped = _iter_vector_cases(repo_root / CSS_VECTOR_DIR)
    anim_cases, anim_skipped = _iter_vector_cases(repo_root / ANIMATION_VECTOR_DIR)
    all_cases = css_cases + anim_cases
    impl_cases = [c for c in all_cases if c.get("tier") == "implemented"]
    road_cases = [c for c in all_cases if c.get("tier") == "roadmap"]
    covered_impl = sorted({c["property"] for c in impl_cases if "property" in c})
    road_with_vectors = sorted({c["property"] for c in road_cases if "property" in c})

    entries, unimpl1 = _parse_xfail(repo_root / "crates/j2v-css/tests/wpt_xfail.json")
    entries2, unimpl2 = _parse_xfail(
        repo_root / "crates/j2v-animation/tests/wpt_interpolation_xfail.json"
    )
    all_entries = {**entries, **entries2}
    categories = Counter(
        str(v.get("category", "unspecified")) if isinstance(v, dict) else "unspecified"
        for v in all_entries.values()
    )
    unimplemented_props = sorted(set(unimpl1) | set(unimpl2))
    skipped_total = css_skipped + anim_skipped
    active_pass_target = max(0, len(impl_cases) - len(all_entries))

    report = {
        "implemented_props_total": len(implemented),
        "implemented_props_covered": len(covered_impl),
        "implemented_props_uncovered": len(implemented) - len(set(covered_impl) & implemented),
        "extracted": len(impl_cases),
        "implemented_cases": len(impl_cases),
        "xfail_total": len(all_entries),
        "xfail_by_category": dict(sorted(categories.items())),
        "active_pass_target": active_pass_target,
        "skipped_dynamic_calls": skipped_total,
        "roadmap_props_total": len(roadmap),
        "roadmap_props_with_vectors": len(road_with_vectors),
        "roadmap_properties_with_vectors": road_with_vectors,
        "roadmap_cases": len(road_cases),
        "unimplemented_properties": unimplemented_props,
    }

    print("Tier 1 — Implemented Property Conformance:")
    print(f"  implemented_props_total: {report['implemented_props_total']}")
    print(f"  implemented_props_covered: {report['implemented_props_covered']}")
    print(f"  implemented_props_uncovered: {report['implemented_props_uncovered']}")
    print(f"  extracted: {report['extracted']}")
    print(f"  implemented_cases: {report['implemented_cases']}")
    print(f"  xfail: {report['xfail_total']} by_category={report['xfail_by_category']}")
    print(f"  active_pass_target: {report['active_pass_target']}")
    print(f"  skipped_dynamic_calls: {report['skipped_dynamic_calls']}")
    print("Tier 2 — Roadmap Readiness:")
    print(f"  roadmap_props_total: {report['roadmap_props_total']}")
    print(f"  roadmap_props_with_vectors: {report['roadmap_props_with_vectors']}")
    print(f"  roadmap_properties_with_vectors: {report['roadmap_properties_with_vectors']}")
    print(f"  roadmap_cases: {report['roadmap_cases']}")
    print(f"  unimplemented_properties: {len(unimplemented_props)} {unimplemented_props}")
    print(f"  skipped_dynamic_calls: {report['skipped_dynamic_calls']}")
    return report


# --------------------------------------------------------------------------
# --self-test
# --------------------------------------------------------------------------

SYNTHETIC_HTML = r"""
<script src="https://example.invalid/lib.js">test_valid_value("opacity", "src-bogus")</script>
<style>
#container { font-size: 10px; }
</style>
<script>
// test_valid_value("opacity", "line-comment-bogus")
/* test_invalid_value("opacity", "block-comment-bogus") */
test_valid_value("border-radius", "10px");
test_valid_value('color', 'rgb(0, 0, ' + '0)');
test_valid_value("transform", "translate(10px, 20px)");
test_valid_value("content", 'it\'s a "test"');
test_invalid_value("opacity", "not-a-number");
test_computed_value("width", "10px", ["10px", "11px"]);
test_computed_value("height", "2em");
assert_inherited("color", "rgb(0, 0, 0)", "rgb(255, 0, 0)");
assert_not_inherited("position-anchor", "row", "column");
test_valid_value("color", someVariable);
test_valid_value("color", `rgb(${r}, 0, 0)`);
test_valid_value(dynamicProp, "red");
test_invalid_value("opacity", getBogus());
test_interpolation({property: "opacity", from: "0", to: "1"}, [{at: 0, expect: "0"}, {at: 0.5, expect: "0.5"}, {at: 1, expect: "1"}]);
test_interpolation({"property": 'border-radius', from: '0px', to: '10px', underlying: '0px'}, [{at: 0.5, expect: '5px'}]);
test_interpolation({property: "opacity", from: dynamicFrom, to: "1"}, [{at: 0.5, expect: "0.5"}]);
</script>
"""


def _check(condition, message):
    if not condition:
        raise AssertionError(message)


def _snapshot_vectors(repo_root: Path):
    return (
        _snapshot_tree(repo_root / CSS_VECTOR_DIR),
        _snapshot_tree(repo_root / ANIMATION_VECTOR_DIR),
    )


def run_self_test(repo_root: Path) -> int:
    try:
        implemented, roadmap = load_catalog(repo_root)
        _check(len(implemented) >= 200, f"implemented props {len(implemented)} < 200")
        _check(len(roadmap) >= 120, f"roadmap props {len(roadmap)} < 120")
        _check("opacity" in implemented, "opacity should be implemented")
        _check("border-radius" in implemented, "border-radius should be implemented")
        _check("anchor-name" in roadmap, "anchor-name should be roadmap (excluded)")

        parsed = extract_from_html(SYNTHETIC_HTML, implemented, roadmap)
        _check(parsed["setup_css"] is not None and "font-size: 10px" in parsed["setup_css"],
               f"setup_css missing: {parsed['setup_css']!r}")
        _check(len(parsed["css_cases"]) == 9,
               f"expected 9 css cases, got {len(parsed['css_cases'])}: {parsed['css_cases']}")
        _check(len(parsed["interp_cases"]) == 2,
               f"expected 2 interp cases, got {len(parsed['interp_cases'])}")
        _check(parsed["skipped_css"] == 4,
               f"expected 4 skipped css dynamics, got {parsed['skipped_css']}")
        _check(parsed["skipped_interp"] == 1,
               f"expected 1 skipped interp dynamic, got {parsed['skipped_interp']}")

        blob = json.dumps(parsed, ensure_ascii=False)
        for bogus in ("line-comment-bogus", "block-comment-bogus", "src-bogus"):
            _check(bogus not in blob, f"bogus value leaked: {bogus}")

        by_kind_prop = {}
        for case in parsed["css_cases"]:
            by_kind_prop.setdefault((case["kind"], case["property"]), []).append(case)
        _check(by_kind_prop[("valid", "color")][0]["expected"] == ["rgb(0, 0, 0)"],
               "static concat color mismatch")
        _check(by_kind_prop[("valid", "content")][0]["value"] == 'it\'s a "test"',
               f"escaped-quote content mismatch: {by_kind_prop[('valid', 'content')][0]!r}")
        _check(by_kind_prop[("valid", "transform")][0]["value"] == "translate(10px, 20px)",
               "nested parens/comma string mismatch")
        _check(by_kind_prop[("invalid", "opacity")][0]["value"] == "not-a-number",
               "invalid case mismatch")
        _check(by_kind_prop[("computed", "width")][0]["expected"] == ["10px", "11px"],
               "computed list expected mismatch")
        _check(by_kind_prop[("computed", "height")][0]["expected"] == ["2em"],
               "computed default expected mismatch")
        _check(by_kind_prop[("inherited", "color")][0]["initial"] == "rgb(0, 0, 0)"
               and by_kind_prop[("inherited", "color")][0]["value"] == "rgb(255, 0, 0)",
               "inherited case mismatch")
        road_case = by_kind_prop[("not_inherited", "position-anchor")][0]
        _check(road_case["tier"] == "roadmap", "position-anchor must be tier=roadmap")
        _check(road_case["initial"] == "row" and road_case["value"] == "column",
               "not_inherited case mismatch")
        _check(by_kind_prop[("valid", "border-radius")][0]["tier"] == "implemented",
               "border-radius must be tier=implemented")

        interp = {c["property"]: c for c in parsed["interp_cases"]}
        _check(interp["opacity"]["expectations"][1] == {"at": 0.5, "expect": "0.5"},
               "opacity interpolation expectation mismatch")
        _check(interp["opacity"]["underlying"] is None, "opacity underlying must be null")
        _check(interp["border-radius"]["underlying"] == "0px",
               "border-radius underlying mismatch")
        _check(interp["border-radius"]["tier"] == "implemented", "border-radius interp tier")

        # End-to-end extraction into a temp tree; nothing may be written to the repo.
        before = _snapshot_vectors(repo_root)
        with tempfile.TemporaryDirectory(prefix="j2v-wpt-selftest-") as tmp:
            tmp_path = Path(tmp)
            wpt_dir = tmp_path / "wpt"
            (wpt_dir / "css/css-backgrounds/parsing").mkdir(parents=True)
            (wpt_dir / "css/css-flexbox/animation").mkdir(parents=True)
            (wpt_dir / "css/css-backgrounds/parsing/border-radius-valid.html").write_text(
                '<style>#c { color: red; }</style>'
                '<script>test_valid_value("border-radius", "4px");'
                'test_valid_value("color", dyn);</script>',
                encoding="utf-8",
            )
            (wpt_dir / "css/css-flexbox/animation/flex-flow-interpolation.html").write_text(
                '<script>test_interpolation({property: "position-anchor", from: "row",'
                ' to: "column"}, [{at: 0.5, expect: "row"}]);</script>',
                encoding="utf-8",
            )
            css_modules, anim_modules, _commit = extract_tree(
                wpt_dir, repo_root, catalog=(implemented, roadmap)
            )
            css_out = tmp_path / "out-css"
            anim_out = tmp_path / "out-anim"
            css_manifest = write_tree(css_modules, _commit, css_out)
            anim_manifest = write_tree(anim_modules, _commit, anim_out)
            _check((css_out / "css-backgrounds.json").exists(), "css module json missing")
            _check((anim_out / "css-flexbox.json").exists(), "anim module json missing")
            css_data = json.loads((css_out / "css-backgrounds.json").read_text(encoding="utf-8"))
            _check(css_data["schema_version"] == 1 and css_data["module"] == "css-backgrounds",
                   "css schema header mismatch")
            entry = css_data["files"][0]
            _check(entry["wpt_path"] == "css/css-backgrounds/parsing/border-radius-valid.html",
                   "wpt_path mismatch")
            _check(len(entry["source_sha256"]) == 64, "source_sha256 must be 64 hex chars")
            _check(entry["setup_css"] is not None and "color: red" in entry["setup_css"],
                   "temp setup_css mismatch")
            _check(entry["skipped_dynamic_calls"] == 1, "temp skipped_dynamic mismatch")
            _check(entry["cases"][0]["id"].endswith("#0"), "case id mismatch")
            _check(css_manifest["implemented_cases"] == 1 and css_manifest["total_files"] == 1,
                   f"css manifest mismatch: {css_manifest}")
            _check(anim_manifest["roadmap_cases"] == 1
                   and anim_manifest["roadmap_properties_found"] == ["position-anchor"],
                   f"anim manifest mismatch: {anim_manifest}")
            _check(css_out.resolve().is_relative_to(tmp_path.resolve()),
                   "css output escaped the temp dir")
        after = _snapshot_vectors(repo_root)
        _check(before == after, "self-test modified committed wpt_vectors/")
    except AssertionError as exc:
        print(f"SELF_TEST_FAILED: {exc}")
        return 1
    print(
        "self-test OK: "
        f"implemented={len(implemented)} roadmap={len(roadmap)} "
        "synthetic_css_cases=9 synthetic_interp_cases=2"
    )
    return 0


# --------------------------------------------------------------------------
# CLI
# --------------------------------------------------------------------------

def _diff_trees(committed: Path, generated: Path):
    committed_snap = _snapshot_tree(committed)
    generated_snap = _snapshot_tree(generated)
    diffs = []
    for name in sorted(set(committed_snap) | set(generated_snap)):
        if name not in committed_snap:
            diffs.append(f"only in generated: {name}")
        elif name not in generated_snap:
            diffs.append(f"only in committed: {name}")
        elif committed_snap[name] != generated_snap[name]:
            diffs.append(f"differs: {name}")
    return diffs


def main(argv=None) -> int:
    try:
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    except (AttributeError, ValueError):
        pass
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--wpt-dir", default="/tmp/wpt", help="sparse WPT checkout directory")
    parser.add_argument("--check", action="store_true",
                        help="regenerate into a temp dir and diff against committed vectors")
    parser.add_argument("--audit-coverage", action="store_true",
                        help="print two-tier coverage from committed vectors (offline)")
    parser.add_argument("--self-test", action="store_true",
                        help="run built-in synthetic + catalog self-tests")
    parser.add_argument("--repo-root", default=None,
                        help="repo root (default: parent of this script's directory)")
    args = parser.parse_args(argv)

    script_dir = Path(__file__).resolve().parent
    repo_root = Path(args.repo_root).resolve() if args.repo_root else script_dir.parent
    wpt_dir = Path(args.wpt_dir)

    if args.self_test:
        return run_self_test(repo_root)
    if args.audit_coverage:
        audit_coverage(repo_root)
        return 0

    if not wpt_dir.is_dir():
        print(f"error: WPT dir not found: {wpt_dir} (run scripts/fetch-wpt-sparse.sh first)",
              file=sys.stderr)
        return 2

    css_modules, anim_modules, commit = extract_tree(wpt_dir, repo_root)
    css_out = repo_root / CSS_VECTOR_DIR
    anim_out = repo_root / ANIMATION_VECTOR_DIR

    if args.check:
        with tempfile.TemporaryDirectory(prefix="j2v-wpt-check-") as tmp:
            tmp_css = Path(tmp) / "css"
            tmp_anim = Path(tmp) / "anim"
            write_tree(css_modules, commit, tmp_css)
            write_tree(anim_modules, commit, tmp_anim)
            diffs = (
                [f"css: {d}" for d in _diff_trees(css_out, tmp_css)]
                + [f"animation: {d}" for d in _diff_trees(anim_out, tmp_anim)]
            )
        if diffs:
            print("CHECK_FAILED: committed wpt_vectors/ drift:")
            for line in diffs:
                print(f"  {line}")
            return 1
        print("check OK: committed wpt_vectors/ matches regeneration")
        return 0

    write_tree(css_modules, commit, css_out)
    write_tree(anim_modules, commit, anim_out)
    print(
        f"extracted wpt_commit={commit or '(unknown)'} "
        f"css_modules={len(css_modules)} animation_modules={len(anim_modules)} "
        f"css_out={css_out} animation_out={anim_out}"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
