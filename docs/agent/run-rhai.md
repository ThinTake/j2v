# Workspace-Jailed Agent Scripting (`run_rhai`)

`run_rhai` is J2V's **safe, workspace-jailed Rhai automation tool** for AI agents (local MCP and hosted `j2v-server`). Use it instead of shell or Python scripts to build large multi-scene `$ref` projects from JSON/data files, compute procedural SVG diagrams, select `@word:` narration anchors, audit text/timings, and generate companion Markdown (`transcript.md`, `workbook.md`).

> **Two separate Rhai runtimes:**
> - **`run_rhai` (`j2v-agent-script`)** — **Agent-invoked build/automation tool.** Has workspace-jailed `fs_*`, JSON, regex, XML, `gcd`, and word-anchor helpers (`10M` ops, `16 MB` files, `10s` default timeout). **Zero shell, zero network, zero access outside workspace.**
> - **Template Rhai (`j2v-template`)** — **Embedded inside `project.json`** (`{{ }}`, `={{ }}`, `onFrame`, `inlineScript`, `<tag>.rhai`). Pure & I/O-free; see `get_doc agent/rhai-language` and `get_doc agent/j2v-stdlib`.

---

## Quick Syntax Rules (Rhai 1.27)

Full language guide: `get_doc agent/rhai-language`. Key rules that avoid errors:

- **Strings:** Use double quotes `"..."` or backtick templates `` `val=${x}` ``. Single quotes `'x'` are **chars only** (`'active'` fails to compile). Raw strings `#"..."#` avoid escaping quotes/backslashes.
- **Types (`type_of(v)`):** `"i64"`, `"f64"`, `"bool"`, `"string"`, `"char"`, `"array"`, `"map"`, `"()"`. Wait: `10 / 4 == 2` (integer division); use `10.0 / 4.0` or `.to_float()` for float math.
- **Strict booleans:** Missing map keys return `()`, which is **not** falsy (`if obj.missing` errors). Use `if get(obj, "flag", false)` or `if ("k" in obj) && obj.k != ()`.
- **Single-variable `for` loops take NO parens:** `for item in items { ... }` (parens only for `(item, idx)`).
- **Arguments & logging:** Tool input `args` is pre-bound as `args` in script scope; `print(...)` / `debug(...)` output returns in `logs`; the script's last expression becomes `result` (JSON).

---

## Sandbox Limits & Workspace Safety Guardrails

| Guardrail | Default Limit | Behavior on Violation |
| :--- | :--- | :--- |
| **Path jailing** | Workspace root only (`projects/<projectId>/` on server; `--workspace` or CWD on CLI MCP) | Blocks `..` escapes, leading `/` or `\`, drive prefixes (`C:`), `:`, `\0`, symlinks outside root, `.git` at any depth, and `.j2v/.trash` (case-insensitive) |
| **Extension hygiene** | Best-effort denylist on write/copy | Blocks `.exe`, `.dll`, `.so`, `.dylib`, `.bat`, `.cmd`, `.ps1`, `.sh`, `.py`, `.js`, `.mjs`, `.cjs`, `.rb`, `.pl`, `.php`, `.vbs`, `.com`, `.msi`, `.jar`, etc. (OS/container sandboxing enforces execution isolation) |
| **Single file & script** | `16 MB` max file/string · `1 MB` max script source | Fails with size/compile error (`regex_replace_all` output also capped at `16 MB`) |
| **Workspace disk quota** | `500 MB` / `2,000` entries (files + dirs) total | Checked incrementally across `fs_write`, `fs_copy`, and `fs_mkdir` |
| **Operations & depth** | `10,000,000` ops · call depth `64` · array/map `50,000` | Halts infinite loops cleanly |
| **Wall-clock timeout** | `10,000 ms` (`timeoutMs` configurable `100..=30_000`) | Checked in VM progress AND inside `fs_*`, `regex_*`, and `j2v_word_anchors` |
| **Soft delete** | Enabled outside `.j2v/` | `fs_remove` moves user files to `.j2v/.trash/` instead of permanent unlink |

---

## Host Functions Reference (`run_rhai` Scope)

### 1. Workspace-Jailed Filesystem (`fs_*`)

All paths must be workspace-relative (`"scenes/01-intro.json"`, `"content/part1.json"`).

| Function | Returns | Notes |
| :--- | :--- | :--- |
| `fs_read(path)` | `string` | Reads UTF-8 text file inside workspace (`<= 16 MB`). |
| `fs_write(path, content)` | `()` | Creates parent dirs inside jail; enforces quota and blocks executable extensions. |
| `fs_mkdir(path)` | `()` | Recursively creates workspace subdirectories. |
| `fs_exists(path)` | `bool` | `true` if path exists inside jail (`"."` allowed). |
| `fs_is_file(path)` / `fs_is_dir(path)` | `bool` | Safe file/directory type checks inside jail. |
| `fs_list(dir)` | `Array<string>` | Sorted immediate children as workspace-relative `/` paths (`"."` for root). |
| `fs_glob(pattern)` | `Array<string>` | Recursive glob (`*`, `**`, `?`), e.g. `"content/**/*.json"`. Excludes `.git` & `.j2v/.trash`. |
| `fs_copy(src, dst)` | `()` | Copies file or directory tree recursively inside workspace (skips symlinks; enforces extension & quota). |
| `fs_remove(path)` | `()` | Removes file/dir; user files move to `.j2v/.trash/`, files inside `.j2v/` delete directly. |

### 2. JSON & Regex

| Function | Returns | Notes |
| :--- | :--- | :--- |
| `parse_json(str)` | `Dynamic` | Parses JSON string into Rhai Map/Array/primitives. |
| `to_json(val)` | `string` | Compact JSON serialization. |
| `to_json_pretty(val)` | `string` | Pretty-printed 2-space JSON serialization (ideal for `scenes/*.json` & `project.json`). |
| `regex_match(pattern, text)` | `bool` | Compiled with `1 MB` size/DFA limits against ReDoS. |
| `regex_find_all(pattern, text)` | `Array<string>` | Returns all substring matches. |
| `regex_split(pattern, text)` | `Array<string>` | Splits `text` by regex pattern. |
| `regex_replace_all(pattern, text, rep)` | `string` | Replaces all regex matches (supports `$1` capture groups). |

### 3. Text, XML, Math & Narration Word-Anchor Helpers

| Function | Returns | Notes |
| :--- | :--- | :--- |
| `xml_escape(text)` | `string` | Escapes `&`, `<`, `>`, `"`, `'` for safe inline SVG generation. |
| `gcd(a, b)` | `i64` | Greatest common divisor of two integers. |
| `word_count(text)` | `i64` | Whitespace word count matching J2V narrator estimation (`split_whitespace().count()`). |
| `j2v_word_tokens(text)` | `Array<Map>` | Exact J2V `split_whitespace()` + outer-punctuation-trim tokenization (`index`, `text`, `key`, `occurrence`, `totalOccurrences`, `anchorToken`). |
| `j2v_word_anchors(text, narrator_id, targets)` | `Array<string>` | Picks non-stop-word tokens near fractional `targets` (e.g. `[0.2, 0.5, 0.8]`) and formats `"vo@word:<token>"` or `"vo@word:<token>#<n>"`. |

Plus **all 28 `j2v-template::stdlib` functions** (`lerp`, `clamp`, `round`, `remap`, `smoothstep`, `spring`, `ease_*`, `rgba`, `mix_color`, `lighten`, `darken`, `format_*`, `get`) and built-in Rhai math (`sin`, `cos`, `tan`, `sqrt`, `pow`, `PI`, etc.).

---

## Recipes (Replacing Python Scripts)

### Compiling Modular `$ref` Scenes + SVGs + Word Anchors

```rhai
let parts = fs_glob("content/*.json");
let lessons = [];
for p in parts {
    let data = parse_json(fs_read(p));
    // Handle both array and map shapes safely:
    if type_of(data.lessons) == "map" {
        for k in data.lessons.keys() { lessons.push(data.lessons[k]); }
    } else {
        for l in data.lessons { lessons.push(l); }
    }
}

let scene_refs = [];
for (lesson, i) in lessons {
    let anchors = j2v_word_anchors(lesson.narration, "vo", [0.25, 0.70]);
    let label = xml_escape(lesson.title);
    let svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 600 120"><text x="20" y="60">${label}</text></svg>`;
    let svg_path = `assets/diag-${i + 1}.svg`;
    fs_write(svg_path, svg);

    let sc_path = `scenes/${pad_start(i + 1, 2, "0")}-${lesson.id}.json`;
    fs_write(sc_path, to_json_pretty(#{
        id: lesson.id,
        nodes: [
            #{ id: "vo", tag: "narrator", start: "0s", attrs: #{ text: lesson.narration } },
            #{ id: "diag", tag: "img", start: anchors[0], attrs: #{ src: svg_path } },
            #{ id: "note", tag: "text", start: anchors[1], attrs: #{ text: lesson.title } }
        ]
    }));
    scene_refs.push(#{ "$ref": sc_path });
}

fs_write("project.json", to_json_pretty(#{
    version: "1.0",
    meta: #{ title: args.title, width: 1920, height: 1080, fps: 30 },
    scenes: scene_refs
}));
#{ compiledScenes: scene_refs.len() }
```

Then validate slices offline and inspect paginated QA sheets natively without copying `project.json`:
- `validate_project({ projectPath: "project.json", alignMode: "estimate", scenes: ["0..4"] })`
- `capture_strip({ projectPath: "project.json", alignMode: "estimate", scenes: ["0..9"], framesPerScene: 3, scenesPerSheet: 5 })`
