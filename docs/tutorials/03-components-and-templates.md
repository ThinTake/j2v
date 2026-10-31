# Tutorial 3: Components and Templates

As video projects scale from short clips to multi-scene explainers, duplicating JSON trees for repeated UI widgets (such as stat cards, badges, comparison tables, and lower thirds) becomes tedious and error-prone.

J2V solves this with **Reusable Node Templates**: you can declare custom tags (e.g. `<metric-card>`, `<video-card>`, `<user-badge>`) with validated properties, slot-based content routing, and reactive Rhai frame expressions.

In this tutorial, you will build a modular analytics dashboard video featuring a custom `<metric-card>` component.

---

## What You Will Build

You will create:
1. A reusable template file (`templates/metric-card.json`) that defines a glassmorphic dashboard card with a header, customizable accent color, and a body slot.
2. An animated counter that counts up dynamically using a reactive frame expression (`={{ ... }}`).
3. A main project file (`project.json`) that registers the template, instantiates multiple cards with different props, and slots in unique icons and content.

---

## Step 1: Create the Project Directory

Set up a clean directory structure:

```bash
mkdir modular-video
cd modular-video
mkdir templates
```

---

## Step 2: Define the Component Template

Create a file named `templates/metric-card.json`. This file defines the template's property contract (`props`) and root layout structure (`root`):

```json
{
  "name": "metric-card",
  "description": "Glassmorphism stat card with customizable header, accent color, and body slot.",
  "props": {
    "title": { "type": "string", "required": true },
    "accent": { "type": "color", "default": "#38bdf8" },
    "padding": { "type": "string", "default": "24px" }
  },
  "root": {
    "tag": "div",
    "style": {
      "display": "flex",
      "flexDirection": "column",
      "backgroundColor": "#1e293b",
      "borderRadius": "16px",
      "border": "1px solid #334155",
      "padding": "{{ props.padding }}",
      "gap": "16px",
      "boxShadow": "0 20px 25px -5px rgba(0, 0, 0, 0.4)"
    },
    "children": [
      {
        "tag": "div",
        "style": {
          "display": "flex",
          "flexDirection": "row",
          "alignItems": "center",
          "justifyContent": "space-between",
          "width": "100%"
        },
        "children": [
          {
            "tag": "text",
            "content": "{{ props.title }}",
            "style": {
              "fontSize": "18px",
              "fontWeight": 600,
              "color": "#94a3b8",
              "textTransform": "uppercase",
              "letterSpacing": 1
            }
          },
          {
            "tag": "slot",
            "attrs": { "name": "icon" },
            "children": [
              {
                "tag": "div",
                "style": {
                  "width": "12px",
                  "height": "12px",
                  "borderRadius": "6px",
                  "backgroundColor": "{{ props.accent }}"
                }
              }
            ]
          }
        ]
      },
      {
        "tag": "slot"
      }
    ]
  }
}
```

### Understanding Template Features:
1. **`props`**: Declares expected inputs with runtime validation. Required props (`"required": true`) prevent missing parameters. Default values are supplied when omitted.
2. **`{{ props.name }}`**: Load-time template interpolation. Injected once during project load.
3. **Named Slot (`{ "tag": "slot", "attrs": { "name": "icon" } }`)**: Content targeted at `slot: "icon"` will be placed here. If no child targets this slot, the fallback colored circle is used.
4. **Default Slot (`'slot'`)**: Any children provided without an explicit slot name will be injected here.

---

## Step 3: Register the Template in `project.json`

Create `project.json` at the root of your project directory. Register the template under the top-level `templates` map:

```json
{
  "version": "1.0",
  "meta": {
    "title": "Modular Components Demo",
    "width": 1920,
    "height": 1080,
    "fps": 30,
    "background": "#0b0f19"
  },
  "templates": {
    "metric-card": "templates/metric-card.json"
  },
  "scenes": [
    {
      "id": "dashboard-scene",
      "duration": "5s",
      "background": "#0b0f19",
      "nodes": [
        {
          "tag": "div",
          "id": "container",
          "style": {
            "display": "flex",
            "flexDirection": "column",
            "alignItems": "center",
            "justifyContent": "center",
            "width": "100%",
            "height": "100%",
            "gap": "40px"
          },
          "children": [
            {
              "tag": "text",
              "content": "REAL-TIME METRICS",
              "animationIn": { "preset": "fadeInDown", "duration": "0.6s" },
              "style": {
                "fontSize": "36px",
                "fontWeight": 800,
                "color": "#ffffff",
                "letterSpacing": 2
              }
            },
            {
              "tag": "div",
              "id": "cards-row",
              "style": {
                "display": "flex",
                "flexDirection": "row",
                "gap": "32px",
                "justifyContent": "center"
              },
              "children": [
                {
                  "tag": "metric-card",
                  "id": "card-revenue",
                  "animationIn": { "preset": "fadeInUp", "duration": "0.6s", "delay": "0.2s" },
                  "style": { "width": "420px" },
                  "attrs": {
                    "title": "Total Revenue",
                    "accent": "#10b981"
                  },
                  "children": [
                    {
                      "tag": "text",
                      "attrs": { "target": 128450 },
                      "content": "={{ `$${round(lerp(0, props.target, ease_out_cubic(progress)), 0)}` }}",
                      "style": {
                        "fontSize": "48px",
                        "fontWeight": 800,
                        "color": "#10b981"
                      }
                    }
                  ]
                },
                {
                  "tag": "metric-card",
                  "id": "card-users",
                  "animationIn": { "preset": "fadeInUp", "duration": "0.6s", "delay": "0.4s" },
                  "style": { "width": "420px" },
                  "attrs": {
                    "title": "Active Users",
                    "accent": "#38bdf8"
                  },
                  "children": [
                    {
                      "tag": "text",
                      "attrs": { "target": 45200 },
                      "content": "={{ `${round(lerp(0, props.target, ease_out_cubic(progress)), 0)}` }}",
                      "style": {
                        "fontSize": "48px",
                        "fontWeight": 800,
                        "color": "#38bdf8"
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
  ]
}
```

---

## Step 4: Understand Reactive Frame Expressions (`={{ expr }}`)

Notice the `content` expression on our text nodes:

```json
"content": "={{ `$${round(lerp(0, props.target, ease_out_cubic(progress)), 0)}` }}"
```

### How Frame Dynamics Work in J2V:
1. **The `={{ ... }}` Syntax**: Indicates an expression evaluated across each active frame during pre-baking.
2. **Provided Context Variables**:
   - `progress`: Normalized `0.0` to `1.0` progress over the node's lifespan.
   - `t`: Elapsed time in seconds since the node became active.
   - `props`: The node's `attrs` map (including `target`).
3. **Built-in Rhai Functions**: `lerp(a, b, t)`, `ease_out_cubic(t)`, `round(num, decimals)`, `sin(t)`, `cos(t)`.
4. **Pre-Baking Architecture**: Expressions are **never** executed inside Skia parallel render threads! J2V pre-evaluates and bakes them once after timeline resolution into an $O(1)$ memory lookup table (`BakedNodeFrames`), ensuring maximum rendering throughput.

---

## Step 5: Validate and Inspect the Expanded Project

Check your project for syntax and template errors:

```bash
j2v validate project.json
```

The validator verifies:
- Template source files exist.
- Required props are supplied.
- Props match declared data types (`color`, `string`, etc.).
- The expanded node tree satisfies all core schema rules.

Now inspect the timeline:
```bash
j2v inspect project.json
```

---

## Step 6: Preview Keyframes and Render

Extract a frame halfway through the animation (`2.5s`) to observe the dynamic counting numbers:

```bash
j2v frame project.json --time 2.5s -o preview-counter.png
```

Notice how both cards are neatly rendered with their respective accent colors, titles, and interpolated numbers!

Now render the complete video:

```bash
j2v render project.json -o dashboard.mp4
```

---

## What You Learned

In this tutorial, you learned how to:
1. Create reusable component templates with schema contracts (`props`) and fallback slots (`'slot'`).
2. Register and instantiate templates using custom tags (`'metric-card'`).
3. Inject slotted content into named and default slots.
4. Animate text dynamically using reactive frame expressions (`={{ ... }}`) and built-in easing math.
5. Benefit from J2V's two-phase template expansion and pre-baking architecture.

---

## Next Steps

- **[How-To: Create Reusable Templates](../how-to/create-reusable-templates.md)**: Deep dive into fragment instantiation, nested scopes, and companion `.rhai` helper scripts.
- **[How-To: Script Frame Dynamics with Rhai](../how-to/script-frame-dynamics-rhai.md)**: Build advanced stateful physics, spring oscillators, and audio-reactive animations.
