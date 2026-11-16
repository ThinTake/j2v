# Reusable Node Templates Reference

> **Agent summary:** reusable tags in `templates/<tag>.json` (needs `name, props{}, root`; `category` = `devices`/`layout`/`general`). BEFORE hand-building any device frame or grid from `div`s, call MCP `list_templates` (`category` filter) or `j2v templates list --category <name>`, then `get_template <tag>` for the snippet. Registered under project `"templates": {"<tag>": "path"}`. Params pass via caller `attrs`; internal ids auto-prefix `<instance>__<id>`, never hardcode them. `{{ }}` = load-time (props/loops/conditionals), `={{ }}`/`onFrame` = per-frame pre-baked. Slots via `{tag:slot}` + caller `"slot": "name"`. Fast path: `j2v docs show agent/templates` + `agent/frame-dynamics`. MCP: `get_doc {id:"agent/templates"}`.

This document provides a comprehensive technical reference for the J2V (JSON-to-Video) template engine implemented in [`j2v-template`](file:///C:REPO_ROOT/orca/j2v-rust/crates/j2v-template/). 

Templates allow video authors and AI generation agents to define declarative, parameterized custom tags (such as `<ui-card>`, `<stat-badge>`, `<leaderboard>`, or `<device-mockup>`) constructed from built-in primitives (`div`, `text`, `image`, `counter`, etc.). Templates are expanded at project load time into primitive Abstract Syntax Tree (AST) nodes before CSS style computation, HarfBuzz text measurement, and DAG timeline resolution.

---

## 1. Discovery & Resolution Priority

When the J2V engine encounters an unknown or custom node tag during project loading, it resolves the definition using the following strict three-tier priority order (highest priority first):

```mermaid
flowchart TD
    Tag["Custom Tag Encountered (&lt;custom-tag&gt;)"]
    T1{"1. Declared in project.templates?"}
    T2{"2. Exists in &lt;project_dir&gt;/templates/?"}
    T3{"3. Exists in &lt;j2v_bin_dir&gt;/templates/?"}
    Load1["Load Explicit Path"]
    Load2["Load Auto-discovered Project Template"]
    Load3["Load Standard Library Template"]
    Err["Emit ValidationError: Unknown Tag (with suggestions)"]

    Tag --> T1
    T1 -- Yes --> Load1
    T1 -- No --> T2
    T2 -- Yes --> Load2
    T2 -- No --> T3
    T3 -- Yes --> Load3
    T3 -- No --> Err
```

### Resolution Order Details

1. **Explicit Project Registration (`project.templates`)**:
   - Declared in the root [`Project`](file:///C:REPO_ROOT/orca/j2v-rust/crates/j2v-types/src/project.rs#L7-L30) object under the `"templates"` key.
   - Values support either a shorthand string path or an explicit detailed object:
     ```json
     "templates": {
       "ui-card": "components/ui-card.json",
       "leaderboard": {
         "src": "components/leaderboard.json",
         "script": "components/leaderboard.rhai"
       }
     }
     ```
   - Paths are resolved relative to the directory containing the project file.
   - **Path Traversal Security**: Any path containing `..` segments that escape the project directory root is strictly rejected via lexical containment verification (`join_contained`).

2. **Project Templates Directory Auto-Discovery (`<project_dir>/templates/`)**:
   - If a tag is not explicitly declared in `project.templates`, J2V scans the `<project_dir>/templates/` folder.
   - Supported disk layouts:
     - Flat file: `<project_dir>/templates/<tag>.json` (with optional sibling `<tag>.rhai` automatically loaded as its companion script).
     - Directory component: `<project_dir>/templates/<tag>/template.json` (with optional `<project_dir>/templates/<tag>/script.rhai`).
   - Discovery order is deterministic (lexicographically sorted). Explicitly registered tags are never shadowed by auto-discovery.

3. **Engine Standard Library (`<j2v_binary_dir>/templates/`)**:
   - If not found in the project directory, J2V searches the `templates/` directory located alongside the running `j2v` binary executable.
   - Standard components shipped with the engine can be used without local project declaration.

### Companion Rhai Script Resolution

A template can pair with a companion [Rhai](https://rhai.rs/) script for data manipulation, formatting, and mathematical calculations:
- Explicit: Declared via the `"script"` field in the template definition JSON or in `project.templates.<tag>.script`.
- Implicit Sibling: If no `"script"` is declared, J2V automatically searches for a sibling file with the same base name and a `.rhai` extension (e.g. `ui-card.rhai` next to `ui-card.json`).

---

## 2. Template Definition JSON Schema

A template definition file must be a JSON object conforming to the [`TemplateDefinition`](file:///C:REPO_ROOT/orca/j2v-rust/crates/j2v-template/src/schema.rs#L100-L215) model.

```json
{
  "name": "ui-card",
  "description": "Glassmorphic metric card with header and body slots.",
  "category": "layout",
  "props": {
    "title": { "type": "string", "required": true },
    "subtitle": { "type": "string", "default": "" },
    "accent": { "type": "color", "default": "#38bdf8" },
    "elevated": { "type": "bool", "default": true },
    "padding": { "type": "string", "default": "28px" }
  },
  "script": "ui-card.rhai",
  "inlineScript": "fn badge_bg(c) { if c == \"red\" { \"#ef4444\" } else { \"#3b82f6\" } }",
  "root": {
    "tag": "div",
    "id": "card_root",
    "style": {
      "display": "flex",
      "flexDirection": "column",
      "width": "620px",
      "padding": "{{ props.padding }}",
      "backgroundColor": "#0f172a",
      "borderRadius": "20px",
      "border": "1px solid {{ props.accent }}"
    },
    "children": [
      {
        "tag": "h2",
        "content": "{{ props.title }}",
        "style": { "color": "#f8fafc", "fontSize": "30px" }
      },
      { "tag": "slot", "attrs": { "name": "body" } }
    ]
  },
  "fragments": {
    "metric_badge": {
      "tag": "div",
      "style": { "padding": "4px 8px", "borderRadius": "6px" },
      "children": [
        { "tag": "text", "content": "{{ label }}: {{ value }}" }
      ]
    }
  }
}
```

### Schema Properties

| Field | Type | Required | Description |
| :--- | :--- | :--- | :--- |
| `name` | `string` | Optional | Identifier for the template tag. If omitted, defaults to the file stem name. |
| `description` | `string` | Optional | Author-facing documentation explaining the component's purpose and slot contracts. |
| `category` | `string` | Optional (required for bundled templates) | Discovery category: `devices` (device mockups with a screen slot), `layout` (grid/flex composition primitives), or `general` (default when omitted). Powers `j2v templates list --category` / MCP `list_templates { category }` filtering. |
| `props` | `object` | Optional | Map of property names to property specifications ([`PropSpec`](file:///C:REPO_ROOT/orca/j2v-rust/crates/j2v-template/src/schema.rs#L92-L97)). |
| `script` | `string` | Optional | Path to companion Rhai script file, relative to the template JSON file. |
| `inlineScript` | `string` | Optional | Inline Rhai script functions and helpers compiled into the template's AST. |
| `root` | `object` | **Required** | The root node of the component tree. Must be a JSON object containing a valid primitive string `"tag"`. |
| `fragments` | `object` | Optional | Named reusable sub-trees callable from Rhai via `fragment("name", vars)`. |

---

## 3. Property Specifications & Type Validation

Template properties define the component's public contract. Properties are declared in the `props` map using either full specification objects or shorthand type strings.

### Declaration Syntax

```json
"props": {
  "title": { "type": "string", "required": true },
  "accent": { "type": "color", "default": "#38bdf8" },
  "count": { "type": "number", "default": 0 },
  "compact": "bool"
}
```

> [!NOTE]
> Setting `"required": true` alongside a `"default"` value is invalid and triggers an immediate `TemplateError::InvalidDefinition` at parse time.

### Supported Property Types

| Type Name | Enum | Accepted JSON Types | Coercion & Matching Rules |
| :--- | :--- | :--- | :--- |
| `"string"` | `PropType::String` | String | Matches exact JSON strings. |
| `"number"` | `PropType::Number` | Number, String | Matches numeric values or strings that parse cleanly to `f64` (e.g. `"42"`, `"3.14"`). |
| `"bool"` / `"boolean"` | `PropType::Bool` | Boolean, String | Matches boolean values or literal strings `"true"` / `"false"`. |
| `"color"` | `PropType::Color` | String | Matches color hex, rgb, or named strings (validated as colors during render). |
| `"array"` | `PropType::Array` | Array | Matches any JSON array (`[...]`). |
| `"object"` / `"map"` | `PropType::Object` | Object | Matches any JSON object (`{...}`). |

### Validation Invariants & Rules

1. **Missing Required Properties**:
   If a caller omits a property marked `"required": true`, J2V aborts expansion with an RFC 6902 validation error indicating the missing property, expected type, and definition location:
   ```
   Template '<ui-card>' missing required prop 'title' (expected string) at /scenes/0/nodes/1/attrs
   ```
2. **Default Value Injection**:
   If a caller omits an optional property, its declared `"default"` value is automatically injected into `props_map`. This guarantees that `{{ props.propName }}` expressions always resolve without throwing null errors.
3. **Deferred Expression Validation**:
   If a property value passed by a caller contains an unresolved expression (e.g. `"{{ outerVar }}"`), type checking is **deferred**. The value is resolved against the chained parent scope before type assertion.
4. **Unknown Properties**:
   Passing properties not declared in `props` triggers a non-fatal warning (`template-unknown-prop`) accompanied by a Levenshtein `best_match` suggestion:
   ```
   unknown prop 'titel' passed to template '<ui-card>'. Did you mean 'title'?
   ```

---

## 4. Invoking Templates & Caller Override Mechanics

In scene files, templates are instantiated like native primitive nodes:

```json
{
  "tag": "ui-card",
  "id": "revenue_card",
  "start": "0.5s",
  "duration": "4s",
  "style": { "width": "640px" },
  "animationIn": { "preset": "fadeInUp", "duration": "0.6s" },
  "attrs": {
    "title": "Monthly Recurring Revenue",
    "subtitle": "Q4 Financials",
    "accent": "#10b981"
  },
  "children": [
    {
      "slot": "body",
      "tag": "counter",
      "attrs": { "from": 0, "to": 142500, "format": "currency" }
    }
  ]
}
```

### Parameter Mapping (`attrs` vs `props`)

Parameters can be supplied under `"attrs"` or the `"props"` alias. Both maps are merged:
- `"props"` is merged over `"attrs"`.
- Properties in `"props"` override matching keys in `"attrs"`.
- The `"slot"` key is excluded from property mapping so child routing is preserved.

### Caller vs Root Override Rules

When a template is expanded, the caller's attributes merge onto the template's `root` node according to strict rules:

| Field | Merging Behavior | Priority & Evaluation Rule |
| :--- | :--- | :--- |
| **`id`** | Replaced | The caller's `id` becomes the expanded root node's `id`. The root ID is the **instance identity** and is never namespaced. If the caller provides no `id`, an auto-incremented `_tpl_<n>` ID is assigned. |
| **`start`, `end`, `duration`, `triggerBy`** | Replaced | Caller timeline parameters overwrite any default timeline bounds on the template root. |
| **`style`** | Deep Merged | Caller styles merge on top of the template's base root styles; caller CSS properties take precedence. |
| **`animationIn`, `animationOut`** | Replaced | Caller lifecycle animations override any default lifecycle presets on the template root. |
| **`animations`** | Concatenated | Sequence animations are concatenated: template root animations run first, followed by caller animations. |
| **`attrs`** | Merged | Caller parameters merge into the root's `attrs` map so that values remain accessible to `onFrame` hooks and `={{ }}` frame scripts during post-timeline bake time. |
| **`onFrame`** | Replaced | A caller-supplied `onFrame` script replaces the template root's `onFrame` hook. |
| **`frameExprs`** | Merged | Caller reactive frame expression maps merge over the template root's frame expressions (caller keys win). |

---

## 5. Slots (`slot`) & Content Projection

Slots provide placeholders inside a template where callers can project custom child trees.

### Template Definition Side

```json
{ "tag": "slot", "attrs": { "name": "header" } }
{ "tag": "slot" }
```

- **Default Slot**: A bare `{ "tag": "slot" }` or `{ "tag": "slot", "attrs": { "name": "default" } }`.
- **Named Slot**: Declared using `"name"`, `"slot"`, `"attrs.name"`, or `"attrs.slot"`.
- **Fallback Content**: Any `children` nested inside a `'slot'` definition represent fallback content. Fallback content renders **only** if the caller supplies no content for that slot:
  ```json
  {
    "tag": "slot",
    "attrs": { "name": "body" },
    "children": [
      { "tag": "p", "content": "No metric data provided.", "style": { "color": "#64748b" } }
    ]
  }
  ```
- **Direct Splicing**: Slot placeholders splice directly in place into the parent's child list without generating wrapper container nodes. Empty slots without fallback content are cleanly omitted.

### Caller Invocation Side

Callers project nodes into slots using either per-node routing or explicit grouping:

1. **Per-Node Routing**:
   ```json
   { "slot": "header", "tag": "span", "content": "LIVE STATUS" }
   ```
2. **Explicit Slot Grouping**:
   ```json
   {
     "tag": "slot",
     "name": "header",
     "children": [
       { "tag": "img", "attrs": { "src": "icon.png" } },
       { "tag": "span", "content": "LIVE" }
     ]
   }
   ```
   The grouping node is unwrapped, and its children are spliced directly into the slot.

### Default and Body Slot Fallback

If an unlabelled child (no `"slot"` attribute) is passed:
- It targets the `"default"` slot.
- **Shorthand Rule**: If the template defines no `"default"` slot but declares a `"body"` slot, unlabelled children are automatically routed to the `"body"` slot.

### Slot Validation Diagnostics

- **Unknown Slots**: Passing a child targeting an undeclared slot emits a `template-unknown-slot` warning with `best_match` candidate suggestions. The engine falls back leniently by projecting the orphaned child into the default or body slot.
- **Dead Slot Routings**: Specifying `"slot": "..."` on top-level scene nodes or on children of non-template primitives triggers a warning:
  ```
  Slot 'header' has no effect: top-level nodes have no parent template to fill at /scenes/0/nodes/2/slot
  ```

---

## 6. Data-Driven Generation (Rhai Loops & Fragments)

J2V intentionally excludes specialized `$for` or `$if` JSON DSLs. Dynamic node generation is executed natively using Rhai loops and the `fragment()` function.

### Children Expression Splicing

Inside any `"children": [...]` array, an embedded `"{{ expr }}"` string evaluates according to its return type:

| Rhai Return Value | Expansion Action |
| :--- | :--- |
| Unit `()` | **Dropped** (omitted from the child list). Used for conditional rendering (`if cond { ... }`). |
| Node Object (`Map`) | **Inserted** as a single child node. |
| Array of Nodes (`Vec<Dynamic>`) | **Spliced in place** into the child list at the expression's index. |

### The `fragment(name, vars)` API

Inside Rhai helper functions or load-time expressions, `fragment(name, vars)` instantiates a named fragment from the template's `fragments` map:

```json
{
  "name": "leaderboard",
  "props": {
    "rows": { "type": "array", "required": true },
    "stagger": { "type": "number", "default": 0.12 }
  },
  "inlineScript": "fn render_rows(rows, stagger) { let out = []; let rank = 0; for (row, idx) in rows { if get(row, \"score\", 0) > 0 { rank += 1; out.push(fragment(\"row_item\", #{ row: row, idx: idx, rank: rank, delay: `${idx * stagger}s` })); } } out }",
  "root": {
    "tag": "div",
    "children": ["{{ render_rows(props.rows, props.stagger) }}"]
  },
  "fragments": {
    "row_item": {
      "tag": "div",
      "id": "row_{{ idx }}",
      "animationIn": { "preset": "slideInLeft", "duration": "0.5s", "delay": "{{ delay }}" },
      "style": {
        "backgroundColor": "{{ if idx == 0 { \"#1e293b\" } else { \"#0f172a\" } }}",
        "border": "{{ if get(row, \"highlight\", false) { \"2px solid #38bdf8\" } else { \"1px solid #334155\" } }}"
      },
      "children": [
        { "tag": "span", "content": "#{{ rank }} {{ row.name }}" },
        { "tag": "span", "content": "{{ format_compact(row.score, 1) }}" }
      ]
    }
  }
}
```

### Fragment Evaluation Rules

1. **Variable Merging**: The object passed as the second argument to `fragment()` merges on top of the template's base scope (`props`).
2. **Safe Property Access (`get`)**: In Rhai, accessing a non-existent property on an object throws an exception. Use `get(obj, key, default)` (e.g. `get(row, "score", 0)`) to safely retrieve optional fields.
3. **Nested Template Subtrees**: If a fragment contains custom template tags, their interpolation is deferred. They expand during the recursive expansion pass with their own independent scopes.

---

## 7. Instance ID Namespacing & DAG Safety

When a template is instantiated multiple times in the same scene, hardcoded node IDs could cause Directed Acyclic Graph (DAG) timeline collisions. J2V eliminates this via automated instance ID namespacing.

### Namespacing Rules

1. **Descendant Node IDs**:
   All internal IDs declared within a template definition are automatically prefixed using the format:
   ```
   <instance_id>__<internal_id>
   ```
   For example, an internal node with `id: "badge"` inside `<ui-card id="revenue">` becomes `"revenue__badge"`.
2. **Root ID Preservation**:
   The expanded root node's ID is the instance identity itself (e.g. `"revenue"`). It is **never** prefixed.
3. **Old Root Rewriting**:
   If the template definition declared an ID on its root node (e.g. `"old_root"`), all internal relative references to `"old_root"` are rewritten to the instance ID (e.g. `"revenue"`).
4. **Timeline Reference Rewriting**:
   Every relative timeline reference (`start`, `end`, `duration`, `triggerBy`, `trigger`) inside the template is rewritten to match the prefixed IDs:
   - `"badge@end + 0.3s"` $\rightarrow$ `"revenue__badge@end + 0.3s"`
   - `"until:footer@start"` $\rightarrow$ `"until:revenue__footer@start"`
   References are matched using longest-first ID sorting to prevent substring collisions (e.g. `row_1` will not corrupt `row_10@start`).
5. **Slotted Children Exemption**:
   Nodes passed into `'slot'` by the caller retain their original caller-supplied IDs. This ensures scene-level timeline expressions can anchor to projected children:
   ```json
   "start": "custom_metric_counter@end + 0.5s"
   ```

---

## 8. Scope Chaining & Nested Templates

Templates can be nested hierarchically. A parent template can invoke another template inside its `root` or `fragments`.

```mermaid
flowchart TD
    Dashboard["&lt;dashboard id='main'&gt; (Scope: heading='Growth')"]
    MetricCard["&lt;metric-card id='rev'&gt; (Chained Scope: heading, title='Revenue', value='$1.2M')"]
    StatBadge["&lt;stat-badge id='badge'&gt; (Chained Scope: heading, title, value, label='current')"]

    Dashboard --> MetricCard
    MetricCard --> StatBadge
```

### Chaining Mechanics

- When an inner template is expanded, the caller's arguments are evaluated against a **chained scope**:
  $$\text{Scope}_{\text{effective}} = \text{Scope}_{\text{parent}} \cup \text{Props}_{\text{inner}}$$
- **Innermost Precedence**: The innermost template's own `props` override any matching variables from parent scopes.
- `props.x` always refers to the immediate template's declared properties.
- Outer variables remain accessible by bare name unless shadowed.

### Safety Limits

To protect against circular dependencies and runaway macro expansions, [`j2v-template`](file:///C:REPO_ROOT/orca/j2v-rust/crates/j2v-template/) enforces two hard limits:

| Limit Constant | Value | Failure Diagnostic |
| :--- | :--- | :--- |
| `MAX_TEMPLATE_DEPTH` | `16` | `TemplateError::RecursionLimit`: Fails with cycle trace (e.g. `card -> badge -> card`). |
| `MAX_EXPANDED_NODES` | `10,000` | `TemplateError::NodeLimit`: Fails if total expanded nodes exceed threshold. |

---

## 9. Validation & Bundling Workflow

### Pre-Expansion vs Post-Expansion Validation

Running `j2v validate project.json` executes a two-phase check:

1. **Pre-Expansion Check ([`check_template_usage`](file:///C:REPO_ROOT/orca/j2v-rust/crates/j2v-template/src/validate.rs#L20-L59))**:
   - Inspects raw project JSON against the loaded [`TemplateRegistry`](file:///C:REPO_ROOT/orca/j2v-rust/crates/j2v-template/src/registry.rs#L52-L134).
   - Validates missing required props, type mismatches, unknown props, unknown slots, and orphaned top-level slot routings.
   - Emits exact RFC 6902 JSON pointer errors (e.g. `/scenes/0/nodes/1/attrs/title`).
2. **Post-Expansion Check**:
   - Expands the template AST into primitive nodes in memory.
   - Executes standard core schema validation, CSS style cascade checks, and DAG cycle detection on the expanded tree.
   - Custom tags never leak into core schema validation.

### Monolithic Project Bundling (`j2v bundle`)

The `j2v bundle` command packages a multi-file, template-driven project into a single, portable `project.json`:

```bash
j2v bundle project.json -o bundled-project.json
```

**Bundling Process**:
1. Inlines all external scene `$ref` files into the `scenes` array.
2. Expands all template tags into primitive node trees (`div`, `text`, `image`, etc.).
3. Strips the `"templates"` registration map.
4. Preserves all reactive frame scripts (`onFrame`, `frameExprs`, `state`) so dynamic animations bake identically downstream.

The output `bundled-project.json` is completely standalone and can be rendered by any J2V engine instance without access to original template files or external directories.

## 10. Built-in Layout Templates

In addition to the device mockups (`iphone`, `android`, `desktop`, `computer`, `laptop`, `tablet`, `browser`), the engine ships layout helpers:

- `<bento-grid columns={3} gap="24px" rowGap="" padding="0px" autoRows="auto" width="100%">` — `display: grid` container with `repeat(N, 1fr)` columns. Empty `rowGap` falls back to `gap`.
- `<bento-card span={1} rowSpan={1} background="#141418" borderColor="#27272A" radius="20px" padding="24px" accent="#10B981" title="">` — surface card with `gridColumn: span N` / `gridRow: span N`, title, accent rule, and default slot body.
- `<bento-cards items={[...]} columns={3} gap="24px" rowGap="" padding="0px" width="100%">` — array-driven variant: each item `{span, rowSpan, title, text, accent}` becomes a card (missing keys use card defaults). Same grid container as `bento-grid`; rich bodies (counters, charts) still need hand-authored `bento-card`.
- `<stack gap="16px" padding="0px" align="stretch" width="100%">` — vertical flex column (`align` → `alignItems`).
- `<cluster gap="16px" padding="0px" align="center" justify="flex-start" width="100%">` — horizontal wrapping flex row.

```json
{ "tag": "bento-grid", "attrs": { "columns": 3, "gap": "24px" }, "children": [
  { "tag": "bento-card", "attrs": { "span": 2, "title": "Revenue" } }
]}
{ "tag": "bento-cards", "attrs": { "columns": 2, "items": [
  { "span": 2, "title": "Revenue", "text": "$1.2M" },
  { "title": "Latency", "text": "42ms" }
]}}
{ "tag": "stack", "attrs": { "gap": "12px" }, "children": [...] }
{ "tag": "cluster", "attrs": { "gap": "8px", "justify": "center" }, "children": [...] }
```

Project-local `templates/bento-grid.json` shadows the built-in. See `examples/bento-grid-demo.json`, `examples/bento-cards-demo.json`, and `docs/reference/nodes/containers.md` Example 3.
