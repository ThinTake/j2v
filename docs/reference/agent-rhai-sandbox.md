# Agent Rhai Sandbox Reference (`j2v-agent-script` / `run_rhai`)

This document specifies J2V's **agent-level sandboxed Rhai runtime** implemented in [`crates/j2v-agent-script`](file:///C:REPO_ROOT/orca/j2v-rust/crates/j2v-agent-script/src/lib.rs) and exposed via the MCP `run_rhai` tool on both `j2v mcp` and `j2v-server`.

> [!NOTE]
> **Two Distinct Rhai Runtimes in J2V:**
> 1. **Template Runtime (`j2v-template`):** Executes expressions embedded inside `project.json` (`{{ }}`, `={{ }}`, `onFrame`, template helpers). Strictly I/O-free and pre-baked before parallel Skia rendering; documented in [Rhai Scripting Reference](rhai-scripting.md).
> 2. **Agent Automation Runtime (`j2v-agent-script` / `run_rhai`):** Invoked explicitly by an AI agent during authoring to compile multi-scene `$ref` files, normalize JSON inputs, compute procedural SVGs and `@word:` anchors, and emit companion Markdown artifacts — strictly jailed inside a single project workspace with zero shell or network access.

---

## 1. Security Model & Workspace Path Jailing

`WorkspaceFs` ([`crates/j2v-agent-script/src/fs.rs`](file:///C:REPO_ROOT/orca/j2v-rust/crates/j2v-agent-script/src/fs.rs)) binds every filesystem helper to a canonicalized `workspace_root` directory:

- **Local CLI MCP (`j2v mcp`):** Uses `--workspace <DIR>` / `J2V_WORKSPACE` (defaulting to the server process working directory). Optional `workspace` parameter on `run_rhai` must stay strictly inside that root via `j2v_types::join_contained`.
- **Hosted Multi-Tenant Server (`j2v-server`):** **Requires `projectId`**, sanitizes it with [`sanitize_project_id`](file:///C:REPO_ROOT/orca/j2v-rust/crates/j2v-server/src/projects.rs#L14), and binds `workspace_root` strictly to `projects/<projectId>/`. Missing, invalid, or cross-tenant `projectId` values are rejected.

### Path Resolution & Containment Algorithm

Every path argument passed to `fs_*` helpers undergoes:

1. **Lexical Rejection:** Rejects empty strings, `NUL` (`\0`) or ASCII control characters, leading `/` or `\`, Windows drive prefixes (`C:`), colons (`:`), `Component::Prefix` / `Component::RootDir`, and `.git` at any path depth (case-insensitive).
2. **Depth Tracking:** Normalizes `.` and `..` in memory; rejects immediately if relative traversal drops below workspace depth `0`.
3. **Symlink & Ancestor Canonicalization:**
   - Existing targets (`fs_read`, `fs_exists`, `fs_is_file`, `fs_is_dir`, `fs_list`, `fs_copy` src): runs `symlink_metadata()` + `canonicalize()` and verifies `starts_with(&root_canon)`. Dangling or escaping symlinks fail closed.
   - New targets (`fs_write`, `fs_mkdir`, `fs_copy` dst): refuses writing through an existing symlink (`ProtectedPath`), canonicalizes the deepest existing ancestor verifying `starts_with(&root_canon)`, and appends the clean remaining components.
   - Removal (`fs_remove`): blocks workspace root (`.` / `""`), `.git`, `.j2v`, and `.j2v/.trash` (case-insensitive); verifies parent containment; unlinks symlinks directly without dereferencing; soft-deletes user files outside `.j2v/` into `.j2v/.trash/`.

### Extension Hygiene & Disk Quotas (`FsPolicy`)

| Policy Check | Default | Enforcement |
| :--- | :--- | :--- |
| **Blocked Extensions** *(best-effort hygiene)* | `.exe`, `.dll`, `.so`, `.dylib`, `.bat`, `.cmd`, `.ps1`, `.psm1`, `.psd1`, `.sh`, `.bash`, `.zsh`, `.py`, `.pyw`, `.pyc`, `.vbs`, `.vbe`, `.js`, `.mjs`, `.cjs`, `.rb`, `.pl`, `.php`, `.com`, `.msi`, `.scr`, `.hta`, `.cpl`, `.jar`, `.app` | Rejected case-insensitively on `fs_write` and `fs_copy`. *Note: this is a workspace hygiene guardrail rather than an execution boundary (OS/container sandboxing enforces execution isolation).* |
| **Max Single File Size** | `16 MB` (`16 * 1024 * 1024` bytes) | Enforced on `fs_read`, `fs_write`, `fs_copy`, Rhai `set_max_string_size`, and `regex_replace_all` output. |
| **Workspace Byte Quota** | `500 MB` (`500 * 1024 * 1024` bytes) | Checked against cached workspace usage across `fs_write` and `fs_copy`. |
| **Workspace Entry Cap** | `2,000` entries (files + directories) | Enforced incrementally on `fs_write`, `fs_copy`, and `fs_mkdir`. |

---

## 2. Rhai Engine Budgets (`RunRhaiConfig`)

| Setting | Default | Purpose |
| :--- | :--- | :--- |
| **Operations Budget** | `10,000,000` ops | Supports 75+ scene compilation loops while halting infinite loops (`opsUsed` tracks `on_progress` ticks; trivial constant scripts may report `0`). |
| **Max Script Source Size** | `1 MB` (`1,048,576` bytes) | Checked before `engine.compile(script)` to prevent parser/AST memory spikes. |
| **Wall-Clock Timeout** | `10,000 ms` (`timeoutMs` clamped `100..=30_000`) | Checked in `engine.on_progress(...)` as well as inside `fs_*`, `regex_*`, and `j2v_word_anchors` native loops. |
| **Call Stack / Expr Depth** | `64` levels · `128` top-level / `64` fn | Prevents stack exhaustion on deep recursion or expressions. |
| **Collections** | `50,000` array items · `50,000` map keys | Bounds transient in-memory data structures. |
| **`eval()` Disabled** | Disabled | `engine.disable_symbol("eval")`. |
| **Log Capture** | Max `1,000` lines / `512 KB` | Captures `print()` and `debug()` into `logs[]` without unbounded growth. |

---

## 3. Registered Host Modules & Functions

In addition to Rhai 1.27 language primitives and all 28 functions from `j2v_template::stdlib::register_stdlib` (`format_*`, `round`, `lerp`, `clamp`, `remap`, `smoothstep`, `spring`, `noise1d`, `noise2d`, `rand01`, `ease_*`, `cubic_bezier`, `rgba`, `mix_color`, `lighten`, `darken`, `get`), `run_rhai` registers:

### Workspace Filesystem (`WorkspaceFs`)
- `fs_read(path) -> String`
- `fs_write(path, content) -> ()`
- `fs_mkdir(path) -> ()`
- `fs_exists(path) -> bool`
- `fs_is_file(path) -> bool`
- `fs_is_dir(path) -> bool`
- `fs_list(dir) -> Array<String>`
- `fs_glob(pattern) -> Array<String>` (supports `*`, `**`, `?`; skips `.git` and `.j2v/.trash`)
- `fs_copy(src, dst) -> ()` (file or recursive directory copy)
- `fs_remove(path) -> ()`

### JSON, Regex, XML, Math & Word Anchors
- **JSON (`serde_json`):** `parse_json(str) -> Dynamic`, `to_json(val) -> String`, `to_json_pretty(val) -> String`.
- **Regex (`regex` with `1 MB` size/DFA limits):** `regex_match(pat, text) -> bool`, `regex_find_all(pat, text) -> Array<String>`, `regex_split(pat, text) -> Array<String>`, `regex_replace_all(pat, text, rep) -> String`.
- **XML & Math:** `xml_escape(str) -> String`, `gcd(a, b) -> i64`, `word_count(str) -> i64`.
- **J2V Narration Word Anchors (`j2v_timeline::words::token_key`):**
  - `j2v_word_tokens(text) -> Array<Map>` — tokenizes with `split_whitespace()` + outer-punctuation-trim, returning 1-based `index`, `text`, `key`, `occurrence`, `totalOccurrences`, and `anchorToken`.
  - `j2v_word_anchors(text, narrator_id, targets) -> Array<String>` — selects non-stop-word tokens closest to fractional positions (`targets` in `0.0..=1.0`) and returns `"<narrator_id>@word:<token>"` or `"<narrator_id>@word:<token>#<occ>"`.

---

## 4. MCP Tool Contract (`run_rhai`)

### Request Parameters (`RunRhaiParams`)

| Parameter | Type | Required | Description |
| :--- | :--- | :--- | :--- |
| `script` | String | Yes | Rhai script source code to compile and evaluate. |
| `projectId` | String | Server only | Project workspace ID on `j2v-server` (`projects/<projectId>/`). |
| `workspace` | String | No | Relative subdirectory inside the configured MCP workspace root (cannot escape root). |
| `args` | JSON Value | No | JSON object/value bound to `args` inside the Rhai scope (defaults to `#{}`). |
| `timeoutMs` | Integer | No | Execution deadline in ms (`100..=30000`, default `10000`). |

### Response Payload (`RunRhaiOutput`)

```json
{
  "success": true,
  "result": { "compiledScenes": 3 },
  "logs": ["Compiled 3 modular scenes"],
  "stats": {
    "opsUsed": 1842,
    "durationMs": 4,
    "filesWritten": 4,
    "bytesWritten": 2190
  }
}
```
