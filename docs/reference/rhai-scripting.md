# Rhai Scripting Reference

> **Agent summary:** Rhai 1.27 in `{{ }}`/`={{ }}`/`onFrame` only — never executed by you, the engine pre-bakes it. Strings need `"..."`/backticks (`'x'` is a char). Integers stay integers (`10/4==2`). `for b in arr` / `for (it, idx) in arr` — no parens on single-var loops. No `props` inside helper `fn`s, no `eval`, bounded loops, `get(obj,"k",default)` for optional fields. Full stdlib: `j2v docs show agent/j2v-stdlib`; language: `agent/rhai-language`.

This document provides the definitive technical reference for the embedded [Rhai](https://github.com/rhaiscript/rhai) scripting engine in J2V (JSON-to-Video). It specifies the execution environment, security sandbox, resource limits, file structure, language gotchas, standard library functions, fragment generation API, and runtime diagnostics.

---

## 1. The Rhai Sandbox & Resource Limits

J2V embeds Rhai as a lightweight, deterministic, memory-safe scripting language. It operates across three distinct timeline phases:
1. **Load-time macro expansion** (`{{ expr }}` and fragment construction) in [`expander.rs`](../../crates/j2v-template/src/expander.rs).
2. **Post-timeline frame pre-baking** (`={{ expr }}` and `onFrame` hooks) in [`frame_baker.rs`](../../crates/j2v-template/src/frame_baker.rs).
3. **Template helper modules** (`.rhai` companion scripts and `inlineScript` definitions) in [`registry.rs`](../../crates/j2v-template/src/registry.rs).

```mermaid
flowchart TD
    subgraph Sandbox["Hardened Rhai Sandbox (j2v-template::engine)"]
        NoFS["No Filesystem / OS APIs"]
        NoNet["No Network Sockets / HTTP"]
        NoEval["eval() Symbol Disabled"]
        PathJail["Lexical Directory Containment (join_contained)"]
    end

    subgraph Limits["Strict Resource Budgets"]
        OpsExp["Expansion: 50,000 Ops"]
        OpsFrame["Frame Bake: 10,000 Ops / Frame"]
        Depth["Call Depth: 32 | Expr: 128 (Fn: 64)"]
        Mem["Strings: 64KB | Arrays: 4,096 | Maps: 1,024"]
        Nesting["Template Depth: 16 | Nodes: 10,000"]
    end

    Sandbox --> Limits
```

### 1.1 Isolation Guarantees

To ensure that untrusted video templates, third-party assets, or LLM-generated code cannot compromise the host machine or stall the rendering pipeline:
- **No Operating System or Process Access**: The Rhai standard library packages for filesystem, system command execution, environment variable reads, and threading are omitted from the build.
- **No Network I/O**: Sockets, DNS queries, and HTTP requests cannot be instantiated.
- **`eval()` Disabled**: Dynamic code evaluation via `eval("code_string")` is explicitly removed (`engine.disable_symbol("eval")` in [`engine.rs`](../../crates/j2v-template/src/engine.rs#L41)). All scripts and expressions must be statically parseable at load time.
- **Strict Lexical Path Containment**: External script references (`"onFrame": "file:scripts/hook.rhai"`) and template file paths are validated against [`join_contained`](../../crates/j2v-template/src/registry.rs#L283-L303). Absolute paths (`/etc/...`, `C:\...`) and relative path escapes using `..` that traverse outside the project or template root directory are rejected immediately.

### 1.2 Resource Budgets & Quotas

The virtual machine enforces strict execution limits configured in [`crates/j2v-template/src/engine.rs`](../../crates/j2v-template/src/engine.rs):

| Parameter | Limit | Constant | Scope & Behavior |
| :--- | :--- | :--- | :--- |
| **Expansion Ops Budget** | `50,000` per expr / `500,000` project-wide | `MAX_OPS_EXPAND` / `MAX_TOTAL_EXPAND_OPS` | Load-time template expansion (`{{ }}`). Halts both per-expression and cumulative template DoS loops. |
| **Frame Bake Ops Budget** | `10,000` operations | `MAX_OPS_FRAME` | Per-frame evaluation (`={{ }}` and `onFrame`). Evaluated once per active frame per node. |
| **Frame Bake Caps** | `240` FPS · `108,000` frames/node · `1,000,000` frames/project (`256 MB`) | `MAX_BAKE_FPS` / `MAX_BAKED_*` | Bounds pre-baked frame memory across high-FPS or ultra-long timelines. |
| **Script / Expression Size** | `64 KB` (`65,536` bytes) | `MAX_SCRIPT_BYTES` | Checked before compiling any template helper, `onFrame` script, or inline expression. |
| **Call Depth** | `32` stack frames | `MAX_CALL_LEVELS` | Maximum function call recursion depth. Protects against host stack exhaustion. |
| **Expression Nesting Depth** | `128` levels | `MAX_EXPR_DEPTH` | Maximum expression depth in top-level script statements. |
| **Function Expression Depth**| `64` levels | `MAX_FN_EXPR_DEPTH` | Maximum nested expression depth inside custom Rhai function bodies. |
| **String Allocation Cap** | `64 KB` (`65,536` bytes) | `MAX_STRING_SIZE` | Hard cap on dynamically concatenated or allocated strings. |
| **Array Capacity** | `4,096` elements | `MAX_ARRAY_SIZE` | Prevents runaway memory allocation inside procedural generation loops. |
| **Object Map Capacity** | `1,024` keys | `MAX_MAP_SIZE` | Maximum key-value pairs permitted in a single Rhai object map (`#{ ... }`). |
| **Template & Fragment Depth** | `16` levels | `MAX_TEMPLATE_DEPTH` | Cycle-safe template nesting and `fragment()` call stack (`A -> B -> A` rejected). |
| **Project Node Expansion Cap**| `10,000` nodes | `MAX_EXPANDED_NODES`| Project-wide cap on generated AST nodes (including cumulative transient `fragment()` evaluations). |

### 1.3 Agent Automation Runtime vs Template Runtime

`j2v-template` (described above) runs inside `project.json` and has **zero filesystem/OS APIs**. For external agent automation workflows (compiling multi-scene `$ref` trees from JSON inputs, generating standalone SVG files, or writing Markdown deliverables), use the separate workspace-jailed MCP tool **`run_rhai`** ([Agent Rhai Sandbox Reference](agent-rhai-sandbox.md) / [`docs/agent/run-rhai.md`](../agent/run-rhai.md)). Also available: `j2v_template::escape_template_braces` for embedders sanitizing untrusted text before inserting into project JSON, and top-level statement rejection on explicit helper `script` / `inlineScript` definitions.

> [!CAUTION]
> If a script exceeds any operation budget, Rhai terminates immediately with `TemplateError::ScriptLimitExceeded`. In infinite loops or excessive loops, the engine does not freeze or block worker threads.

---

## 2. `.rhai` Files vs Inline Scripts

J2V supports four distinct mechanisms for scripting templates and scenes, balancing reusability, file organization, and inline convenience.

### 2.1 Comparative Architecture Matrix

| Form | Authored Location | Evaluation Phase | Scope Availability | Primary Use Case |
| :--- | :--- | :--- | :--- | :--- |
| **Companion `<stem>.rhai`** or `script` | Template directory (sibling file or explicitly pointed) | Load-time compilation; invoked during expansion & bake | Pure functions only; no root-level state execution | Reusable mathematical helpers, formatting routines, and procedural layout generators shared across instances of a template. |
| **`inlineScript`** | Inside template JSON definition (`"inlineScript": "..."`) | Load-time compilation; concatenated with companion script | Pure functions only | Lightweight helper functions embedded directly in the template definition without external file overhead. |
| **Inline `{{ }}` / `={{ }}`** | Node attributes, styles, content, or children | `{{ }}` at load time; `={{ }}` at frame bake time | Template props, loop variables, or node frame variables | Single-line mathematical formulas, property bindings, and inline formatting. |
| **`file:` Hook** (`"onFrame": "file:..."`) | Standalone `.rhai` file in project or template directory | Frame pre-baking (sequentially across active window) | Full frame clock (`t`, `progress`), `props`, `state`, and `audio` | Multi-property physics simulations (springs, drag), particle accumulators, and audio-reactive waveforms. |

### 2.2 Scope Merging Rules

When a template is loaded and instantiated, Rhai merges functions and variables across scopes:

```mermaid
flowchart TD
    subgraph Compilation["Load-Time Template Compilation"]
        Inline["inlineScript"] --> Combine["Concatenate Sources"]
        Companion["<stem>.rhai or script"] --> Combine
        Combine --> AST["Compiled Template AST (Pure Functions)"]
    end

    subgraph ExpansionScope["Load-Time Expansion Scope ({{ }})"]
        Props["props Map & Flat Identifiers"] --> ExpScope["Expansion Scope"]
        LoopVars["Fragment / Loop Variables"] --> ExpScope
        AST -->|Merged Functions| ExpScope
        FragFn["fragment(name, vars) API"] --> ExpScope
    end

    subgraph BakeScope["Frame Bake Scope (={{ }} & onFrame)"]
        Clock["Clock Variables (t, dt, progress, frame)"] --> FrmScope["Frame Scope"]
        NodeProps["attrs / props Map"] --> FrmScope
        State["State Accumulator (state Map)"] --> FrmScope
        Audio["audio Spectrum / RMS"] --> FrmScope
        AST -->|Merged Functions| FrmScope
    end
```

1. **Helper Functions Are Pure**: Scripts declared in companion `.rhai` files or `inlineScript` are compiled once into an immutable AST ([`LoadedTemplate.script_ast`](../../crates/j2v-template/src/registry.rs#L28)). They must only define `fn` declarations. Any top-level procedural statements are ignored during compilation.
2. **Expansion Context**: When resolving `{{ expr }}` on a template instance, the engine merges the template helper AST with an active scope containing `props`, flattened prop identifiers, spec defaults, and any caller parameters.
3. **Bake Context**: When pre-baking active frames for a dynamic node, the baker inlines the template's helper AST alongside the node's `frameExprs` and `onFrame` expressions, ensuring that custom functions (e.g. `fn calculate_scale(t) { ... }`) remain callable throughout frame evaluation.
4. **`file:` Hook Path Resolution**:
   - Scene-level nodes (`/scenes/i/nodes/j`): Resolved relative to the **project directory**.
   - Slotted caller children: Resolved relative to the **project directory**.
   - Internal template nodes: Resolved relative to the **template's declaring directory**.
   - Path traversal is strictly bounded by [`join_contained`](../../crates/j2v-template/src/registry.rs#L283-L303).

---

## 3. Syntax Rules That Bite (Gotchas & Nuances)

Rhai looks similar to JavaScript and Rust, but has several strict semantic differences that will cause immediate parse or runtime errors if violated.

### 3.1 String Literals: Double Quotes and Backticks Only

In Rhai, single quotes `'...'` denote a 32-bit Unicode character (`char`). Multi-character strings enclosed in single quotes cause a compile error.

```rhai
// ❌ COMPILE ERROR: Character literal should be one character
let mode = 'active';

// ✅ CORRECT: Double quotes for string literals
let mode = "active";

// ✅ CORRECT: Backticks for template strings
let mode = `active`;
```

### 3.2 Backtick String Interpolation

Rhai provides built-in string interpolation using backticks and `${expression}`:

```rhai
let x = 120.5;
let y = 45.0;

// Evaluates expressions inside ${} at runtime
let transform = `translate(${x}px, ${y}px) rotate(45deg)`;
```

> [!IMPORTANT]
> Do not confuse Rhai's internal `${expr}` backtick syntax with J2V's load-time `{{ expr }}` template expressions or frame-time `={{ expr }}` reactive bindings.

### 3.3 Strict Boolean Typing (No Falsy / Truthy Coercion)

Rhai is strongly and strictly typed regarding control flow. `if` conditions **must** evaluate to a native `bool` (`true` or `false`). Missing map keys or undefined values yield `()` (unit), which is **not** falsy:

```rhai
let row = #{ score: 100 };

// ❌ RUNTIME ERROR: Data type incorrect: () (expecting bool)
if row.highlight {
    "border-cyan"
}

// ❌ RUNTIME ERROR: Numbers are not booleans
if row.score {
    "has-score"
}

// ✅ CORRECT: Explicit boolean comparison
if row.highlight == true {
    "border-cyan"
}

// ✅ CORRECT: Safe map retrieval with default
if get(row, "highlight", false) {
    "border-cyan"
}

// ✅ CORRECT: Explicit numeric check
if row.score > 0 {
    "has-score"
}
```

### 3.4 Integers Stay Integers (`INT` vs `FLOAT`)

In J2V JSON files, integer numbers (e.g. `250000`) arrive in Rhai as `INT` (`i64`). Floating point numbers (e.g. `250000.0`) arrive as `FLOAT` (`f64`).
- Division between two integers performs **integer division**: `10 / 4` returns `2`, not `2.5`.
- Floating-point division requires at least one float: `10.0 / 4.0` returns `2.5`.
- Built-in J2V standard library functions (`format_currency`, `lerp`, `clamp`, etc.) automatically coerce `INT`, `FLOAT`, and numeric strings into `f64`.
- If you author custom helper functions in `.rhai` files, coerce arguments manually if you expect float operations:

```rhai
// Coercing custom helper function
fn calculate_ratio(val, total) {
    let v = if type_of(val) == "INT" { val.to_float() } else { val };
    let t = if type_of(total) == "INT" { total.to_float() } else { total };
    if t == 0.0 { return 0.0; }
    return v / t;
}
```

### 3.5 Literal Braces & Escaping (`\{{` and `\={{`)

When authoring templates that output literal template braces (such as Docker CLI templates, Helm charts, Handlebars snippets, or Vue code examples), escape the opening brace with a backslash:

| Input in JSON | Rendered Output | Behavior |
| :--- | :--- | :--- |
| `"\{{ .Names }}"` | `"{{ .Names }}"` | Escaped: leading backslash stripped; never parsed as Rhai. |
| `"\={{ val }}"` | `"={{ val }}"` | Escaped: literal frame expression syntax preserved without hoisting. |
| `"{{ 10 + 20 }}"` | `30` (or `"30"`) | Evaluated as load-time Rhai macro expression. |
| `"docker ps --format '{{.Names}}'"`| `"docker ps --format '{{.Names}}'"` | Unparseable Rhai syntax falls back to literal text with a `template-literal-braces` warning. |

> [!WARNING]
> While unparseable syntax like shell templates will fall back to literal strings with a diagnostic warning, expressions that **are** syntactically valid Rhai but fail due to missing variables or type errors will **fail fast** with a `TemplateError::Expression` error.

### 3.6 Avoiding Project Variable Collisions (`${variable}`)

J2V supports project-level variable substitution (e.g. `"variables": { "brandColor": "#38bdf8" }`). These substitutions run on the raw JSON AST **before** Rhai compiles.

If a Rhai template script contains a backtick string referencing a local variable with the same name:
```rhai
// If "brandColor" is defined under project "variables", J2V replaces "${brandColor}"
// with "#38bdf8" BEFORE Rhai compiles this string!
let msg = `Theme color: ${brandColor}`;
```

To avoid unintended substitution:
1. Use different identifier naming conventions (e.g. `local_brand_color` in Rhai, `brandColor` in project variables).
2. Or use string concatenation inside backticks: `` `Theme color: ${brandColor + ""}` ``.

---

## 4. Comprehensive Standard Library Reference

J2V injects a deterministic standard library into every Rhai evaluation context across templates, reactive expressions, and frame hooks ([`crates/j2v-template/src/stdlib.rs`](../../crates/j2v-template/src/stdlib.rs)).

All numeric arguments accept `INT`, `FLOAT`, or numeric strings (`"123.45"`), coercing automatically.

### 4.1 Number & String Formatting

Functions for rendering numbers, monetary amounts, compact abbreviations, percentages, timecodes, and padded strings.

| Function Signature | Description | Example Expression | Return Value |
| :--- | :--- | :--- | :--- |
| `format_number(v, decimals)` | Formats a number with comma thousand separators and fixed decimal precision (round half up). | `format_number(1234567.891, 2)` | `"1,234,567.89"` |
| `format_number(v, decimals)` | Handles negative values with leading minus sign. | `format_number(-9876.5, 0)` | `"-9,877"` |
| `format_currency(v, sym, d)` | Formats currency with given symbol, thousand separators, and decimal places. | `format_currency(142500.5, "$", 2)` | `"$142,500.50"` |
| `format_currency(v, sym, d)` | Formats negative currency amounts. | `format_currency(-4200, "€", 0)` | `"€-4,200"` |
| `format_compact(v, decimals)` | Compact metric notation (`k` $\ge 10^3$, `M` $\ge 10^6$, `B` $\ge 10^9$). | `format_compact(45200000, 1)` | `"45.2M"` |
| `format_compact(v, decimals)` | Compact notation for billions. | `format_compact(1850000000, 2)` | `"1.85B"` |
| `format_percent(v, decimals)` | Formats a percentage value with trailing `%`. | `format_percent(84.238, 1)` | `"84.2%"` |
| `format_timer(seconds)` | Formats seconds into `mm:ss` timecode format. | `format_timer(75)` | `"01:15"` |
| `format_timer(seconds)` | Formats long durations into `hh:mm:ss` timecode format. | `format_timer(3665)` | `"01:01:05"` |
| `pad_start(v, len, pad)` | Pads string representation on the left up to `len` using character `pad`. | `pad_start("42", 5, "0")` | `"00042"` |

### 4.2 Math & Procedural Motion

Functions for linear and non-linear interpolation, bounding, remapping, step smoothing, spring dynamics, and deterministic procedural noise.

| Function Signature | Description | Example Expression | Return Value |
| :--- | :--- | :--- | :--- |
| `lerp(a, b, t)` | Linear interpolation $a + (b - a) \cdot t$ clamped to $t \in [0.0, 1.0]$. | `lerp(10.0, 50.0, 0.5)` | `30.0` |
| `clamp(v, lo, hi)` | Clamps value `v` between minimum `lo` and maximum `hi`. | `clamp(150, 0, 100)` | `100.0` |
| `remap(v, in_min, in_max, out_min, out_max)` | Maps value `v` from input range $[in\_min, in\_max]$ to output range $[out\_min, out\_max]$. | `remap(5, 0, 10, 0, 100)` | `50.0` |
| `smoothstep(edge0, edge1, x)` | Hermite cubic interpolation $3t^2 - 2t^3$ for $t = \text{clamp}((x - edge0)/(edge1 - edge0), 0, 1)$. | `smoothstep(0.0, 1.0, 0.5)` | `0.5` |
| `round(x, decimals)` | 2-argument overload rounding float `x` to specified decimal places (round half up). | `round(3.14159, 2)` | `3.14` |
| `spring(t, stiffness, damping, mass)` | Analytical damped harmonic oscillator step response $t \in [0, 1]$ returning $0.0 \to 1.0+$ with natural overshoot. | `spring(0.5, 120.0, 14.0, 1.0)` | `~1.042` |
| `noise1d(x, seed)` | Deterministic 1D hash value noise returning float in $[-1.0, 1.0]$. | `noise1d(2.5, 42)` | `~0.321` |
| `noise2d(x, y, seed)` | Deterministic 2D value noise returning float in $[-1.0, 1.0]$. | `noise2d(1.2, 3.4, 42)` | `~-0.456` |
| `rand01(seed, idx)` | Deterministic pseudo-random number generator returning float in $[0.0, 1.0)$. | `rand01(1234, 0)` | `~0.713` |

### 4.3 Animation Easings

Easing functions matching [`j2v-animation`](../../crates/j2v-animation/src/easing.rs) curves, accepting normalized progress $t \in [0.0, 1.0]$:

| Function Signature | Curve Equation / Characteristics | Example Expression | Return Value |
| :--- | :--- | :--- | :--- |
| `ease_in(t)` | Quadratic acceleration: $t^2$. | `ease_in(0.5)` | `0.25` |
| `ease_out(t)` | Quadratic deceleration: $t(2 - t)$. | `ease_out(0.5)` | `0.75` |
| `ease_in_out(t)` | Symmetric quadratic S-curve. | `ease_in_out(0.5)` | `0.5` |
| `ease_out_cubic(t)` | Cubic deceleration: $(t - 1)^3 + 1$. Smooth stop. | `ease_out_cubic(0.5)` | `0.875` |
| `ease_out_back(t)` | Overshoot curve ($s = 1.70158$). Slightly exceeds $1.0$ before settling. | `ease_out_back(0.8)` | `~1.048` |
| `ease_out_elastic(t)` | Decaying sinusoidal spring response. | `ease_out_elastic(0.3)` | `~0.865` |
| `ease_out_bounce(t)` | Piecewise quadratic bouncing decay simulating gravity. | `ease_out_bounce(0.5)` | `0.765625` |
| `cubic_bezier(x1, y1, x2, y2, t)` | Custom cubic Bézier solved via Newton-Raphson iteration. Parity with CSS `cubic-bezier`. | `cubic_bezier(0.25, 0.1, 0.25, 1.0, 0.5)` | `~0.623` |

### 4.4 Color Utilities

Utilities for color format conversions, linear mixing, and tone adjustment.

| Function Signature | Description | Example Expression | Return Value |
| :--- | :--- | :--- | :--- |
| `rgba(hex, alpha)` | Converts 3-hex (`#rgb`) or 6-hex (`#rrggbb`) color with alpha $[0.0, 1.0]$ to CSS `rgba(...)`. | `rgba("#38bdf8", 0.5)` | `"rgba(56, 189, 248, 0.5)"` |
| `rgba(hex, alpha)` | Fallback behavior on invalid hex strings. | `rgba("invalid", 1.0)` | `"rgba(0, 0, 0, 1)"` |
| `mix_color(hex1, hex2, t)` | Linearly interpolates RGB channels between two hex colors by factor $t \in [0.0, 1.0]$. | `mix_color("#000000", "#ffffff", 0.5)` | `"#808080"` |
| `lighten(hex, amt)` | Lightens a hex color by blending towards white by amount $amt \in [0.0, 1.0]$. | `lighten("#38bdf8", 0.2)` | `"#5fc7f9"` |
| `darken(hex, amt)` | Darkens a hex color by scaling RGB channels down by amount $amt \in [0.0, 1.0]$. | `darken("#38bdf8", 0.3)` | `"#2784ad"` |

### 4.5 Collections & Maps

Utilities for safe map property lookups, avoiding unit `()` type errors.

| Function Signature | Description | Example Expression | Return Value |
| :--- | :--- | :--- | :--- |
| `get(obj, key, default)` | Safely retrieves key from object map. Returns `default` if key is missing or is `()`. | `get(#{ a: 10 }, "a", 0)` | `10` |
| `get(obj, key, default)` | Safe fallback when key does not exist. | `get(#{ a: 10 }, "missing", 99)` | `99` |
| `get(obj, key, default)` | Safe fallback when target object itself is `()`. | `get((), "key", "fallback")` | `"fallback"` |
| `contains(map, key)` | Built-in Rhai method checking key existence. | `#{ a: 1 }.contains("a")` | `true` |
| `len(map_or_array)` | Built-in Rhai method returning element count. | `len([1, 2, 3])` | `3` |

---

### 4.6 Runtime Clock & Element Bounds Functions

Available inside `={{ }}`, `onFrame` (including `file:` hooks), and template
`script` / `inlineScript` `fn` helpers. Outside frame baking clock functions
return `0.0` / `0` and bounds functions return `()`.

| Function | Returns | Meaning |
| :--- | :--- | :--- |
| `current_time()` / `current_frame()` | f64 / INT | **Global** video time in seconds / 0-based global frame (`global_time` / `global_frame`) |
| `node_time()` / `node_frame()` | f64 / INT | Node-local elapsed seconds / node-local frame |
| `scene_time()` / `scene_frame()` / `scene_duration()` | f64 / INT / f64 | Scene-local clock and scene duration |
| `global_time()` / `global_frame()` | f64 / INT | Global clock (same as default) |
| `total_duration()` / `total_frames()` | f64 / INT | Project totals / project frame count |
| `progress()` / `duration()` / `fps()` / `dt()` | f64 | Node progress, node lifespan, project fps, `1/fps` |
| `clock()` | Map | All fields: `time`, `frame`, `node_time`, `node_frame`, `dt`, `progress`, `duration`, `scene_time`, `scene_frame`, `scene_duration`, `global_time`, `global_frame`, `total_duration`, `total_frames`, `fps` |
| `bounds(selector)` | Map or `()` | Layout box for `#id` / `#id:subtarget` (`#code:line(2)`) |
| `visual_bounds(selector)` | Map or `()` | Post-transform/AABB canvas bounds |
| `self_bounds()` / `parent_bounds()` | Map or `()` | Current node / parent layout bounds |
| `bounds_or(selector, fallback)` | Map or fallback | Bounds with fallback when missing/inactive |

Bounds maps contain `x`, `y`, `left`, `top`, `right`, `bottom`, `width`,
`height`, `cx`, `cy`, `local_x`, `local_y`. Overlays query overlay layout
first, then fall back to the active scene at `global_time`.

## 5. The `fragment(name, vars)` API & `props` Scope

In J2V, declarative loop directives (like Remotion's `.map()` or legacy `$for`/`$if`) are replaced by native Rhai array expressions and the `fragment(name, vars)` API ([`crates/j2v-template/src/expander.rs`](../../crates/j2v-template/src/expander.rs#L1324-L1359)).

### 5.1 How the `props` Scope is Constructed

When a template `<leaderboard>` is called with caller properties and attributes:

```json
{
  "tag": "leaderboard",
  "attrs": {
    "title": "Weekly Top Performers",
    "rows": [
      { "name": "Alice", "score": 9800 },
      { "name": "Bob", "score": 8450 }
    ]
  }
}
```

The template engine builds the evaluation scope:
1. **Attrs and Props Overlaid**: The caller's `props` are overlaid with caller `attrs` (`slot` reserved and excluded).
2. **Schema Defaults Injected**: Any optional properties declared in the template schema that were omitted by the caller are populated with their configured defaults.
3. **Structured `props` Map**: A `props` object map is registered (`props.title`, `props.rows`).
4. **Top-Level Identifier Flattening**: Every key in `props` that is a valid ASCII identifier and does not conflict with Rhai reserved keywords is also bound as a direct variable (`title`, `rows`).
5. **Parent Scope Chaining**: In nested templates, the parent template's variables chain underneath the child template's scope (local props take precedence).

### 5.2 Fragment Instantiation API

Templates can define a dictionary of reusable AST subtrees under `"fragments"`. The native function `fragment(name, vars)` instantiates a named fragment with merged local variables.

```mermaid
flowchart LR
    TemplateJSON["Template Definition ('fragments': { 'row_item': { ... } })"]
    RhaiCall["Rhai Expression: fragment('row_item', #{ row: r, idx: i })"]
    EngineTLS["Thread-Local Stack (FRAG_STACK)"]
    NodeAST["Cloned & Interpolated Node AST"]

    TemplateJSON --> EngineTLS
    RhaiCall --> EngineTLS
    EngineTLS --> NodeAST
```

- **Thread-Safe Context**: `fragment()` communicates through a thread-local stack (`FRAG_STACK`), ensuring recursive templates isolate their scopes.
- **Nested Templates Preserved**: If a fragment contains custom tag subtrees, J2V leaves them unexpanded during fragment evaluation, allowing nested templates to expand with their own isolated scopes.

### 5.3 Splicing in `children` Arrays

When a string in a node's `"children"` array consists entirely of a single `{{ expr }}` expression:

```json
{
  "tag": "div",
  "children": [
    "{{ render_children(props.items) }}"
  ]
}
```

The return type of `render_children()` determines the AST transformation:

| Rhai Return Value | JSON Mapping | Structural Result in AST |
| :--- | :--- | :--- |
| `()` (unit / null) | Omitted | The child is **dropped entirely** from the tree. Replaces conditional `$if`. |
| Single Object Map `#{ tag: ... }` | Node Object | The object is **inserted** as a single child node. |
| Array of Object Maps `[ #{ ... }, #{ ... } ]`| Array of Nodes | The array is **spread and spliced inline** into `children`. Replaces loop `$for`. |

### 5.4 Complete Example: Reusable Leaderboard Template

#### Template Definition (`templates/leaderboard.json`)
```json
{
  "tag": "leaderboard",
  "props": {
    "title": { "type": "string", "required": true },
    "entries": { "type": "array", "required": true }
  },
  "fragments": {
    "entry_row": {
      "tag": "div",
      "style": {
        "display": "flex",
        "justifyContent": "space-between",
        "padding": "12px 24px",
        "backgroundColor": "{{ if idx % 2 == 0 { \"#1e293b\" } else { \"#0f172a\" } }}",
        "borderRadius": "8px",
        "marginBottom": "8px"
      },
      "children": [
        {
          "tag": "text",
          "content": "{{ `${idx + 1}. ${entry.name}` }}",
          "style": { "color": "#f8fafc", "fontSize": "20px", "fontWeight": 600 }
        },
        {
          "tag": "text",
          "content": "{{ format_number(entry.score, 0) }}",
          "style": { "color": "#38bdf8", "fontSize": "20px", "fontWeight": 700 }
        }
      ]
    }
  },
  "root": {
    "tag": "div",
    "style": {
      "display": "flex",
      "flexDirection": "column",
      "width": "600px",
      "padding": "24px",
      "backgroundColor": "#020617",
      "borderRadius": "16px"
    },
    "children": [
      {
        "tag": "h2",
        "content": "{{ props.title }}",
        "style": { "color": "#ffffff", "fontSize": "28px", "marginBottom": "20px" }
      },
      "{{ build_rows(props.entries) }}"
    ]
  }
}
```

#### Companion Script (`templates/leaderboard.rhai`)
```rhai
// Pure helper function to generate spliced row nodes
fn build_rows(entries) {
    let list = [];
    for (entry, idx) in entries {
        // Instantiate the 'entry_row' fragment passing local iteration variables
        list.push(fragment("entry_row", #{ entry: entry, idx: idx }));
    }
    return list;
}
```

---

## 6. Complete Error Catalog

When template validation or Rhai script execution fails, J2V produces actionable diagnostics with exact JSON pointer paths (`/scenes/0/nodes/1/attrs/...`).

The following table catalogs every diagnostic error, its underlying cause, and the concrete fix.

| Diagnostic Code / Message | Root Cause | Concrete Actionable Fix |
| :--- | :--- | :--- |
| **`template-script-error`**<br>`Rhai script error in 'path': cannot parse expression ...` | Syntax error in Rhai code: unclosed quotes, single quotes around multi-char strings, or mismatched braces. | Check string literals. Replace single quotes `'active'` with double quotes `"active"` or backticks. Verify parentheses and braces. |
| **`template-expression-error`**<br>`Function not found: foo (...)` | Invoked function or helper is not in standard library and was not defined in template companion script or `inlineScript`. | Declare `fn foo(...)` inside the template's companion `<tag>.rhai` file or `inlineScript`. Verify spelling and argument counts. |
| **`template-expression-error`**<br>`Data type incorrect: () (expecting bool)` | An `if` condition evaluated a missing object property or `()` instead of a boolean. | Use `get(obj, "key", default)` instead of direct access: `if get(row, "highlight", false) { ... }`. |
| **`template-missing-prop`**<br>`Template '<tag>' missing required prop 'x' (expected string) at /scenes/0/nodes/2` | Caller node instantiated a template without providing a prop marked `"required": true` in the template definition. | Add the missing property under `attrs` in the calling node: `"attrs": { "x": "value" }`. |
| **`template-prop-type`**<br>`Template '<tag>' prop 'x' expects number but got string at ...` | Type mismatch between the template schema definition and caller JSON attributes. | Match the expected JSON type (e.g. change `"100"` to `100` for `number`). Note: dynamic `{{ }}` expressions bypass this check and are validated after evaluation. |
| **`template-unknown-slot`**<br>`Unknown slot 'header' on template '<tag>' (defines slots: [body])` | Caller placed a child with `"slot": "header"` into a template that does not define that slot placeholder. | Verify the slot name against the template definition. Use declared slots or default unslotted children. |
| **`template-script-limit`**<br>`Script resource limit exceeded at ...: operations limit exceeded` | Rhai script exceeded the operations budget (`50,000` for expansion, `10,000` per frame). Caused by infinite loops (`while true`) or unbounded recursion. | Replace unbounded `while` loops with bounded `for` loops or clamped iterations. Simplify complex per-frame procedural math. |
| **`template-recursion-limit`**<br>`Template recursion limit exceeded (16 levels) at ...: cycle A -> B -> A` | Circular dependency detected between custom template tags or nested depth exceeds 16. | Break the circular reference chain. Ensure template `A` does not instantiate template `B` which instantiates `A`. |
| **`template-node-limit`**<br>`Template expansion produced N nodes (limit 10000) at ...` | Template expansion produced more than 10,000 AST nodes project-wide. Caused by exponential fragment loops. | Check loops creating nested fragments. Ensure pagination, slicing (`entries.take(10)`), or bounds are applied to input arrays. |
| **`template-invalid-definition`**<br>`onFrame file '...' escapes its directory` | The path specified in `"onFrame": "file:..."` uses `..` or absolute paths to escape the project/template directory. | Keep script files within the project directory or template directory. Use relative paths without leading directory escapes. |
| **`template-bake-error`**<br>`frame scripts (frameExprs/onFrame) are not supported on table-internal 'tr'/'td' nodes` | Attempted to place `onFrame` or `={{ }}` expressions on `tr`, `td`, or `th` nodes. Table cells measure layout statically. | Move dynamic animations to the parent `'table'` node, outer container `'div'`, or use load-time `{{ }}` / fragments for cell content. |

---

## 7. Related Guides & Documentation

- [How-To: Script Frame Dynamics with Rhai](../how-to/script-frame-dynamics-rhai.md) — Step-by-step tutorial on reactive springs, timers, and audio-reactive motion.
- [How-To: Create Reusable Templates](../how-to/create-reusable-templates.md) — Practical guide to authoring templates, slots, and fragments.
- [Explanation: Template Expansion & Pre-Baking](../explanation/template-expansion-and-baking.md) — Deep architectural dive into two-phase compilation and zero-scripting render loops.
- [Plugins & Extensions Reference](plugins-and-extensions.md) — Reference for template discovery, schema definitions, and C ABI extensions (`j2v-math` and `j2v-3d`).
