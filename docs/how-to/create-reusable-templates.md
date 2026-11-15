# How-To: Create and Compose Reusable Component Templates

This guide demonstrates how to author, parameterize, compose, and test reusable JSON component templates using the J2V engine. Rather than repeating dozens of lines of repetitive layout and animation JSON for every card, badge, or list item, templates encapsulate structure, styling, and default animations behind a typed, declarative tag.

---

## Prerequisites

- **J2V CLI Binary**: Ensure `j2v` is available on your system path.
- **Project Structure**: A standard J2V project directory with a `project.json` file and a `templates/` folder.

---

## Core Template Authoring Workflow

Follow this 4-step workflow whenever creating a new reusable component:

```mermaid
flowchart LR
    A["1. Create Template JSON<br/>templates/&lt;tag&gt;.json"] --> B["2. Declare Typed Props<br/>&amp; &lt;slot&gt; Placeholders"]
    B --> C["3. Instantiate Custom Tag<br/>in project.json"]
    C --> D["4. Validate &amp; Snapshot<br/>j2v validate &amp;&amp; j2v frame"]
```

1. **Create the Template File**: Place `<tag>.json` inside your project's `templates/` directory (or register it explicitly in `project.templates`).
2. **Define Properties & Structure**: Specify typed `props` (`string`, `number`, `bool`, `color`, `array`, `object`) and structure the `root` node with `'slot'` placeholders for content injection.
3. **Instantiate the Custom Tag**: Call `<tag>` in your scene JSON like a native node, passing arguments via `attrs` or `props`.
4. **Validate and Test**: Run `j2v validate project.json` to verify property types, and extract a preview frame with `j2v frame`.

---

## Example 1: Slotted Glassmorphic Card (`01-slotted-card`)

### Goal
Create a reusable metric card with customizable `title`, `subtitle`, and `accent` color, named `header` and `body` slots with default fallback content, and independent lifecycle entrance animations.

### 1. Template Definition (`templates/ui-card.json`)

```json
{
  "name": "ui-card",
  "description": "Glassmorphic card with header/body slots and sensible defaults.",
  "props": {
    "title": { "type": "string", "required": true },
    "subtitle": { "type": "string", "default": "" },
    "accent": { "type": "color", "default": "#38bdf8" },
    "padding": { "type": "string", "default": "28px" }
  },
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
      "border": "1px solid {{ props.accent }}",
      "boxShadow": "0 20px 40px rgba(0,0,0,0.45)"
    },
    "children": [
      {
        "tag": "div",
        "id": "header_row",
        "style": {
          "display": "flex",
          "flexDirection": "row",
          "alignItems": "center",
          "justifyContent": "space-between",
          "marginBottom": "12px"
        },
        "children": [
          {
            "tag": "h2",
            "content": "{{ props.title }}",
            "style": { "color": "#f8fafc", "fontSize": "30px", "fontWeight": 700 }
          },
          { "tag": "slot", "attrs": { "name": "header" } }
        ]
      },
      {
        "tag": "slot",
        "attrs": { "name": "subtitle" },
        "children": [
          {
            "tag": "p",
            "content": "{{ props.subtitle }}",
            "style": { "color": "#94a3b8", "fontSize": "20px", "marginBottom": "16px" }
          }
        ]
      },
      {
        "tag": "slot",
        "attrs": { "name": "body" },
        "children": [
          {
            "tag": "p",
            "content": "No content provided",
            "style": { "color": "#64748b", "fontSize": "18px" }
          }
        ]
      }
    ]
  }
}
```

### 2. Scene Caller Project (`project.json`)

```json
{
  "version": "1.0",
  "meta": {
    "title": "Template 01 - Slotted Card",
    "width": 1920,
    "height": 1080,
    "fps": 30,
    "background": "#080c14"
  },
  "templates": {
    "ui-card": "templates/ui-card.json"
  },
  "scenes": [
    {
      "id": "cards",
      "duration": "4s",
      "background": "#080c14",
      "nodes": [
        {
          "tag": "div",
          "style": {
            "display": "flex",
            "flexDirection": "row",
            "alignItems": "center",
            "justifyContent": "center",
            "gap": "40px",
            "width": "1920px",
            "height": "1080px"
          },
          "children": [
            {
              "tag": "ui-card",
              "id": "revenue",
              "start": "0.2s",
              "animationIn": { "preset": "fadeInUp", "duration": "0.6s" },
              "attrs": {
                "title": "Monthly Recurring Revenue",
                "subtitle": "Q4 2026 Performance",
                "accent": "#10b981"
              },
              "children": [
                {
                  "slot": "body",
                  "tag": "counter",
                  "attrs": { "from": 0, "to": 142500, "format": "currency", "rollDuration": "2.5s" },
                  "style": { "color": "#10b981", "fontSize": "60px", "fontWeight": 800 }
                }
              ]
            },
            {
              "tag": "ui-card",
              "id": "users",
              "start": "0.5s",
              "animationIn": { "preset": "fadeInUp", "duration": "0.6s" },
              "attrs": { "title": "Active Users", "accent": "#38bdf8" },
              "children": [
                {
                  "slot": "header",
                  "tag": "span",
                  "content": "LIVE",
                  "style": { "color": "#38bdf8", "fontSize": "18px", "fontWeight": 800 }
                },
                {
                  "slot": "body",
                  "tag": "counter",
                  "attrs": { "from": 0, "to": 48210, "format": "compact", "decimals": 1, "rollDuration": "2.5s" },
                  "style": { "color": "#f8fafc", "fontSize": "60px", "fontWeight": 800 }
                }
              ]
            }
          ]
        }
      ]
    }
  ]
}
```

### 3. Verification & Execution

Test validation and inspect a snapshot at 2.0 seconds:

```bash
# Validate template syntax and slot routing
j2v validate project.json

# Extract a rendered preview frame
j2v frame project.json -t 2.0s -o preview-cards.png
```

> [!TIP]
> **Key Architectural Highlights**:
> - **Fallback Slots**: In `revenue`, the `header` slot is omitted by the caller; J2V cleanly drops the placeholder without emitting empty DOM wrappers. In contrast, the `subtitle` slot renders its default fallback content (`{{ props.subtitle }}`).
> - **Collision-Free IDs**: The internal ID `"header_row"` becomes `"revenue__header_row"` on the first card and `"users__header_row"` on the second card.

---

## Example 2: Data Leaderboard with Rhai Loops & Fragments (`02-data-leaderboard`)

### Goal
Render a dynamic, data-driven leaderboard from an array of JSON objects without using clumsy `$for` or `$if` DSLs. Filter out zero-score entries, compute ranks dynamically, format numbers compactly, and apply staggered entrance animations.

### 1. Template Definition (`templates/leaderboard.json`)

```json
{
  "name": "leaderboard",
  "description": "Data-driven ranked list: Rhai loop + fragments, filtering, staggered entrances.",
  "props": {
    "rows": { "type": "array", "required": true },
    "stagger": { "type": "number", "default": 0.12 }
  },
  "inlineScript": "fn render_rows(rows, stagger) { let out = []; let rank = 0; for (row, idx) in rows { if get(row, \"score\", 0) > 0 { rank += 1; out.push(fragment(\"row_item\", #{ row: row, idx: idx, rank: rank, delay: `${idx * stagger}s` })); } } out }",
  "root": {
    "tag": "div",
    "id": "board",
    "style": { "display": "flex", "flexDirection": "column", "gap": "12px", "width": "800px" },
    "children": ["{{ render_rows(props.rows, props.stagger) }}"]
  },
  "fragments": {
    "row_item": {
      "tag": "div",
      "id": "row_{{ idx }}",
      "style": {
        "display": "flex",
        "flexDirection": "row",
        "alignItems": "center",
        "justifyContent": "space-between",
        "padding": "16px 24px",
        "borderRadius": "12px",
        "backgroundColor": "{{ if idx == 0 { \"#1e293b\" } else { \"#0f172a\" } }}",
        "border": "{{ if get(row, \"highlight\", false) { \"2px solid #38bdf8\" } else { \"1px solid #334155\" } }}"
      },
      "animationIn": { "preset": "slideInLeft", "duration": "0.5s", "delay": "{{ delay }}" },
      "children": [
        {
          "tag": "span",
          "content": "#{{ rank }} {{ row.name }}",
          "style": { "fontWeight": 700, "fontSize": "24px", "color": "#f8fafc" }
        },
        {
          "tag": "span",
          "content": "{{ format_compact(row.score, 1) }}",
          "style": { "color": "#38bdf8", "fontSize": "24px", "fontVariantNumeric": "tabular-nums" }
        }
      ]
    }
  }
}
```

### 2. Scene Caller Project (`project.json`)

```json
{
  "version": "1.0",
  "meta": {
    "title": "Template 02 - Data Leaderboard",
    "width": 1920,
    "height": 1080,
    "fps": 30,
    "background": "#080c14"
  },
  "templates": {
    "leaderboard": "templates/leaderboard.json"
  },
  "scenes": [
    {
      "id": "board",
      "duration": "5s",
      "background": "#080c14",
      "nodes": [
        {
          "tag": "div",
          "style": {
            "display": "flex",
            "flexDirection": "column",
            "alignItems": "center",
            "justifyContent": "center",
            "gap": "28px",
            "width": "1920px",
            "height": "1080px"
          },
          "children": [
            {
              "tag": "h1",
              "content": "Sprint Velocity",
              "style": { "color": "#f8fafc", "fontSize": "54px", "fontWeight": 800 }
            },
            {
              "tag": "leaderboard",
              "id": "velocity",
              "attrs": {
                "stagger": 0.15,
                "rows": [
                  { "name": "nova", "score": 48210, "highlight": true },
                  { "name": "pulse", "score": 31150 },
                  { "name": "ember", "score": 27890 },
                  { "name": "ghost", "score": 0 },
                  { "name": "flux", "score": 15230 }
                ]
              }
            }
          ]
        }
      ]
    }
  ]
}
```

### 3. Verification & Execution

```bash
j2v frame project.json -t 1.5s -o preview-leaderboard.png
```

> [!IMPORTANT]
> **Key Architectural Highlights**:
> - **Splicing Semantics**: The array returned by `render_rows()` splices directly into the parent `div.children` array.
> - **Data Filtering**: Row `"ghost"` has `score: 0`. The condition `if get(row, "score", 0) > 0` omits it completely, ensuring rank numbering increments sequentially (`rank += 1`) without gaps.
> - **Safe Property Lookup**: Using `get(row, "highlight", false)` prevents Rhai runtime exceptions when optional attributes are omitted in input data.

---

## Example 3: Minimal Stat Badge Pill Component (`03-badge-row`)

### Goal
Author a clean, lightweight badge component with typed defaults. Instantiate multiple timed instances in a single row to display release metrics.

### 1. Template Definition (`templates/stat-badge.json`)

```json
{
  "name": "stat-badge",
  "description": "Small labeled stat pill with an emphasized value.",
  "props": {
    "label": { "type": "string", "required": true },
    "value": { "type": "string", "required": true },
    "tone": { "type": "color", "default": "#38bdf8" }
  },
  "root": {
    "tag": "div",
    "id": "badge",
    "style": {
      "display": "flex",
      "flexDirection": "row",
      "alignItems": "baseline",
      "gap": "10px",
      "padding": "12px 22px",
      "backgroundColor": "#0b1220",
      "borderRadius": "999px",
      "border": "1px solid {{ props.tone }}"
    },
    "children": [
      {
        "tag": "span",
        "content": "{{ props.value }}",
        "style": {
          "color": "{{ props.tone }}",
          "fontSize": "24px",
          "fontWeight": 800,
          "fontVariantNumeric": "tabular-nums"
        }
      },
      {
        "tag": "span",
        "content": "{{ props.label }}",
        "style": { "color": "#94a3b8", "fontSize": "16px", "fontWeight": 600 }
      }
    ]
  }
}
```

### 2. Scene Caller Project (`project.json`)

```json
{
  "version": "1.0",
  "meta": {
    "title": "Template 03 - Badge Row",
    "width": 1920,
    "height": 1080,
    "fps": 30,
    "background": "#080c14"
  },
  "templates": {
    "stat-badge": "templates/stat-badge.json"
  },
  "scenes": [
    {
      "id": "badges",
      "duration": "3s",
      "background": "#080c14",
      "nodes": [
        {
          "tag": "div",
          "style": {
            "display": "flex",
            "flexDirection": "column",
            "alignItems": "center",
            "justifyContent": "center",
            "gap": "24px",
            "width": "1920px",
            "height": "1080px"
          },
          "children": [
            {
              "tag": "h1",
              "content": "Release v2.4",
              "style": { "color": "#f8fafc", "fontSize": "54px", "fontWeight": 800 }
            },
            {
              "tag": "div",
              "style": { "display": "flex", "flexDirection": "row", "gap": "16px" },
              "children": [
                {
                  "tag": "stat-badge",
                  "id": "b1",
                  "start": "0.2s",
                  "animationIn": { "preset": "fadeIn", "duration": "0.5s" },
                  "attrs": { "label": "tests passing", "value": "248", "tone": "#10b981" }
                },
                {
                  "tag": "stat-badge",
                  "id": "b2",
                  "start": "0.4s",
                  "animationIn": { "preset": "fadeIn", "duration": "0.5s" },
                  "attrs": { "label": "coverage", "value": "92%", "tone": "#38bdf8" }
                },
                {
                  "tag": "stat-badge",
                  "id": "b3",
                  "start": "0.6s",
                  "animationIn": { "preset": "fadeIn", "duration": "0.5s" },
                  "attrs": { "label": "open issues", "value": "3" }
                }
              ]
            }
          ]
        }
      ]
    }
  ]
}
```

### 3. Verification & Filmstrip Inspection

```bash
# Extract an 8-frame contact sheet to verify staggered entrance timings
j2v strip project.json -n 8 -c 4 -o badges-filmstrip.png
```

> [!NOTE]
> Instance `b3` omits the optional `tone` prop. The engine automatically injects the default value `"#38bdf8"`, preserving color styling across all children without authoring repetition.

---

## Example 4: Nested Dashboard with Scope Chaining & ID Namespacing (`04-nested-dashboard`)

### Goal
Compose three tiers of templates: a top-level `dashboard` template containing multiple `metric-card` templates, which in turn instantiate `stat-badge` templates. Demonstrate that internal relative timeline anchors (`badge@end + 0.3s`) rewrite cleanly per instance without DAG collision.

```mermaid
flowchart TD
    D["&lt;dashboard id='main'&gt;"] --> MC1["&lt;metric-card id='rev'&gt;"]
    D --> MC2["&lt;metric-card id='churn'&gt;"]
    MC1 --> SB1["&lt;stat-badge id='badge' &rarr; rev__badge&gt;"]
    MC1 --> FN1["Note (start: rev__badge@end + 0.3s)"]
    MC2 --> SB2["&lt;stat-badge id='badge' &rarr; churn__badge&gt;"]
    MC2 --> FN2["Note (start: churn__badge@end + 0.3s)"]
```

### 1. Dashboard Template (`templates/dashboard.json`)

```json
{
  "name": "dashboard",
  "description": "Two-column dashboard composing nested metric-card templates.",
  "props": {
    "heading": { "type": "string", "default": "Overview" }
  },
  "root": {
    "tag": "div",
    "id": "dash",
    "style": {
      "display": "flex",
      "flexDirection": "column",
      "alignItems": "center",
      "gap": "28px"
    },
    "children": [
      {
        "tag": "h1",
        "content": "{{ props.heading }}",
        "style": { "color": "#f8fafc", "fontSize": "52px", "fontWeight": 800 }
      },
      {
        "tag": "div",
        "style": { "display": "flex", "flexDirection": "row", "gap": "32px" },
        "children": [
          {
            "tag": "slot",
            "attrs": { "name": "cards" },
            "children": [
              {
                "tag": "metric-card",
                "id": "m1",
                "attrs": { "title": "Fallback A", "value": "1", "note": "default card" }
              }
            ]
          }
        ]
      }
    ]
  }
}
```

### 2. Metric Card Template (`templates/metric-card.json`)

```json
{
  "name": "metric-card",
  "description": "Metric card composing a stat-badge plus a delayed footnote (relative timeline refs are namespaced per instance).",
  "props": {
    "title": { "type": "string", "required": true },
    "value": { "type": "string", "required": true },
    "tone": { "type": "color", "default": "#38bdf8" },
    "note": { "type": "string", "default": "" }
  },
  "root": {
    "tag": "div",
    "id": "card",
    "style": {
      "display": "flex",
      "flexDirection": "column",
      "gap": "14px",
      "padding": "28px",
      "backgroundColor": "#0f172a",
      "borderRadius": "20px",
      "border": "1px solid #1e293b",
      "width": "560px"
    },
    "children": [
      {
        "tag": "h2",
        "content": "{{ props.title }}",
        "style": { "color": "#f8fafc", "fontSize": "28px", "fontWeight": 700 }
      },
      {
        "tag": "stat-badge",
        "id": "badge",
        "animationIn": { "preset": "fadeIn", "duration": "0.4s" },
        "attrs": { "label": "current", "value": "{{ props.value }}", "tone": "{{ props.tone }}" }
      },
      {
        "tag": "span",
        "id": "note",
        "start": "badge@end + 0.3s",
        "content": "{{ props.note }}",
        "style": { "color": "#64748b", "fontSize": "16px" }
      }
    ]
  }
}
```

### 3. Stat Badge Template (`templates/stat-badge.json`)

*(Refer to Example 3 for `stat-badge.json`).*

### 4. Scene Caller Project (`project.json`)

```json
{
  "version": "1.0",
  "meta": {
    "title": "Template 04 - Nested Dashboard",
    "width": 1920,
    "height": 1080,
    "fps": 30,
    "background": "#080c14"
  },
  "templates": {
    "dashboard": "templates/dashboard.json",
    "metric-card": "templates/metric-card.json",
    "stat-badge": "templates/stat-badge.json"
  },
  "scenes": [
    {
      "id": "dash",
      "duration": "5s",
      "background": "#080c14",
      "nodes": [
        {
          "tag": "div",
          "style": {
            "display": "flex",
            "flexDirection": "column",
            "alignItems": "center",
            "justifyContent": "center",
            "width": "1920px",
            "height": "1080px"
          },
          "children": [
            {
              "tag": "dashboard",
              "id": "main",
              "attrs": { "heading": "Growth Overview" },
              "children": [
                {
                  "slot": "cards",
                  "tag": "metric-card",
                  "id": "rev",
                  "start": "0.2s",
                  "animationIn": { "preset": "fadeInUp", "duration": "0.5s" },
                  "attrs": {
                    "title": "Revenue",
                    "value": "$1.2M",
                    "tone": "#10b981",
                    "note": "up 18% vs last quarter"
                  }
                },
                {
                  "slot": "cards",
                  "tag": "metric-card",
                  "id": "churn",
                  "start": "0.5s",
                  "animationIn": { "preset": "fadeInUp", "duration": "0.5s" },
                  "attrs": {
                    "title": "Churn",
                    "value": "2.1%",
                    "tone": "#f43f5e",
                    "note": "down 0.4 pts vs last quarter"
                  }
                }
              ]
            }
          ]
        }
      ]
    }
  ]
}
```

### 5. Verification & Timeline Resolution

```bash
# Validate nested template hierarchy
j2v validate project.json

# Check resolved timeline durations and node counts
j2v duration project.json

# Extract a frame showing both cards and footnotes
j2v frame project.json -t 2.0s -o preview-dashboard.png
```

> [!TIP]
> **Timeline Rewriting in Action**:
> Look at the internal footnote node in `metric-card.json`:
> ```json
> "start": "badge@end + 0.3s"
> ```
> In the `rev` card instance, the engine automatically rewrites this relative anchor to:
> ```json
> "start": "rev__badge@end + 0.3s"
> ```
> In the `churn` card instance, it resolves to:
> ```json
> "start": "churn__badge@end + 0.3s"
> ```
> Neither card collides in the DAG, allowing both footnotes to animate smoothly relative to their respective badges!

---

## Standalone Project Bundling

To distribute your video project as a single monolithic JSON file (e.g. for external microservices or cold cloud renders):

```bash
j2v bundle project.json -o bundled.json
```

The `j2v bundle` command:
1. Inlines all external scene files declared with `$ref`.
2. Fully expands all custom template tags into standard primitives (`div`, `text`, `image`).
3. Strips the `"templates"` registration map.
4. Preserves all reactive frame hooks (`onFrame`, `frameExprs`) so frame pre-baking runs identically on the bundled output.

---

## Troubleshooting & Common Pitfalls

| Issue | Cause | Solution |
| :--- | :--- | :--- |
| **`Template missing required prop`** | Caller omitted an attribute marked `"required": true`. | Add the missing property inside the caller's `"attrs"` or `"props"` map. |
| **`Unknown slot 'x' on template '<y>'`** | Caller passed `{ "slot": "x" }` but template `<y>` does not declare that slot. | Check the template's declared slots. Note: typos trigger a "Did you mean?" suggestion in CLI diagnostics. |
| **`Slot 'x' has no effect`** | Placed a `"slot"` attribute on a top-level scene node or a child of a built-in primitive (`div`, `span`). | Remove the `"slot"` attribute or nest the node inside an actual template instance. |
| **Literal `{{` in text strings** | Unescaped double curly braces intended as literal text (e.g. shell scripts or Mustache tags). | Escape the opening braces with a backslash: write `\{{` to render literal `{{` without triggering Rhai interpolation. |
| **Rhai Property Error (`field not found`)** | Directly accessing an optional key in Rhai script (e.g. `row.score`). | Use the safe lookup helper `get(row, "score", 0)` instead of direct dot notation. |
