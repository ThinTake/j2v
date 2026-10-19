#!/usr/bin/env python3
"""
Generates the complete modular CSS styles showcase for J2V Native Rust.
Covers all 139 supported CSS style properties from `KNOWN_CSS_PROPERTIES`.

Each style property has its own separate scene file in `examples/css-styles/scenes/`:
  - `001_alignContent.json`
  - ...
  - `139_zIndex.json`

The root project file `examples/css-styles-showcase.json` references each modular scene
via `{"$ref": "./css-styles/scenes/<scene_file>.json"}`.

Usage:
  python3 examples/generate_css_showcase.py
"""

import os
import sys
import json
import re

HERE = os.path.dirname(os.path.abspath(__file__))
SCENES_DIR = os.path.join(HERE, "css-styles", "scenes")
MASTER_JSON = os.path.join(HERE, "css-styles-showcase.json")

os.makedirs(SCENES_DIR, exist_ok=True)

# ---------------------------------------------------------------------------
# Extract 139 known CSS properties from Rust validator source
# ---------------------------------------------------------------------------
FUZZY_RS = os.path.join(HERE, "..", "crates", "j2v-types", "src", "validator", "fuzzy.rs")
with open(FUZZY_RS, "r", encoding="utf-8") as f:
    text = f.read()

start_idx = text.find("pub const KNOWN_CSS_PROPERTIES: &[&str] = &[")
end_idx = text.find("];", start_idx)
prop_lines = text[start_idx:end_idx].splitlines()[1:]
PROPERTIES = [l.strip().strip('",').strip('"') for l in prop_lines if '"' in l]

assert len(PROPERTIES) == 139, f"Expected 139 properties, found {len(PROPERTIES)}"

# ---------------------------------------------------------------------------
# Category & theme styling
# ---------------------------------------------------------------------------
THEMES = {
    "flex": {
        "cat": "LAYOUT & FLEXBOX",
        "bg": "radial-gradient(circle at 50% 25%, #1e1b4b 0%, #030408 85%)",
        "badge_border": "1px solid #4338ca",
        "badge_bg": "#1e1b4b",
        "accent": "#818cf8",
        "card_bg": "#0f172a",
        "card_border": "1px solid #1e293b",
    },
    "grid": {
        "cat": "CSS GRID",
        "bg": "radial-gradient(circle at 50% 25%, #134e4a 0%, #030408 85%)",
        "badge_border": "1px solid #0f766e",
        "badge_bg": "#134e4a",
        "accent": "#2dd4bf",
        "card_bg": "#0f172a",
        "card_border": "1px solid #1e293b",
    },
    "dimension": {
        "cat": "DIMENSIONS & SIZING",
        "bg": "radial-gradient(circle at 50% 25%, #064e3b 0%, #030408 85%)",
        "badge_border": "1px solid #047857",
        "badge_bg": "#064e3b",
        "accent": "#34d399",
        "card_bg": "#0f172a",
        "card_border": "1px solid #1e293b",
    },
    "spacing": {
        "cat": "BOX MODEL & SPACING",
        "bg": "radial-gradient(circle at 50% 25%, #065f46 0%, #030408 85%)",
        "badge_border": "1px solid #059669",
        "badge_bg": "#065f46",
        "accent": "#10b981",
        "card_bg": "#0f172a",
        "card_border": "1px solid #1e293b",
    },
    "position": {
        "cat": "POSITIONING & OFFSETS",
        "bg": "radial-gradient(circle at 50% 25%, #713f12 0%, #030408 85%)",
        "badge_border": "1px solid #a16207",
        "badge_bg": "#713f12",
        "accent": "#fbbf24",
        "card_bg": "#0f172a",
        "card_border": "1px solid #1e293b",
    },
    "border": {
        "cat": "BORDERS & CORNERS",
        "bg": "radial-gradient(circle at 50% 25%, #14532d 0%, #030408 85%)",
        "badge_border": "1px solid #15803d",
        "badge_bg": "#14532d",
        "accent": "#4ade80",
        "card_bg": "#0f172a",
        "card_border": "1px solid #1e293b",
    },
    "outline": {
        "cat": "OUTLINES & OFFSETS",
        "bg": "radial-gradient(circle at 50% 25%, #0e7490 0%, #030408 85%)",
        "badge_border": "1px solid #0891b2",
        "badge_bg": "#0e7490",
        "accent": "#38bdf8",
        "card_bg": "#0f172a",
        "card_border": "1px solid #1e293b",
    },
    "background": {
        "cat": "BACKGROUNDS & GRADIENTS",
        "bg": "radial-gradient(circle at 50% 25%, #701a75 0%, #030408 85%)",
        "badge_border": "1px solid #a21caf",
        "badge_bg": "#701a75",
        "accent": "#f472b6",
        "card_bg": "#0f172a",
        "card_border": "1px solid #1e293b",
    },
    "typography": {
        "cat": "TYPOGRAPHY & TEXT",
        "bg": "radial-gradient(circle at 50% 25%, #1e293b 0%, #030408 85%)",
        "badge_border": "1px solid #334155",
        "badge_bg": "#1e293b",
        "accent": "#93c5fd",
        "card_bg": "#0f172a",
        "card_border": "1px solid #1e293b",
    },
    "transform": {
        "cat": "TRANSFORMS, 3D & PERSPECTIVE",
        "bg": "radial-gradient(circle at 50% 25%, #312e81 0%, #030408 85%)",
        "badge_border": "1px solid #4338ca",
        "badge_bg": "#312e81",
        "accent": "#a5b4fc",
        "card_bg": "#0f172a",
        "card_border": "1px solid #1e293b",
    },
    "fx": {
        "cat": "VISUAL FX, FILTERS & MASKS",
        "bg": "radial-gradient(circle at 50% 25%, #831843 0%, #030408 85%)",
        "badge_border": "1px solid #be185d",
        "badge_bg": "#831843",
        "accent": "#f43f5e",
        "card_bg": "#0f172a",
        "card_border": "1px solid #1e293b",
    },
    "media": {
        "cat": "MEDIA & TABLES",
        "bg": "radial-gradient(circle at 50% 25%, #1e1b4b 0%, #030408 85%)",
        "badge_border": "1px solid #4f46e5",
        "badge_bg": "#312e81",
        "accent": "#38bdf8",
        "card_bg": "#0f172a",
        "card_border": "1px solid #1e293b",
    },
}

def get_theme_for_prop(prop):
    if prop.startswith("grid"):
        return THEMES["grid"]
    if prop in ("display", "flex", "flexBasis", "flexDirection", "flexGrow", "flexShrink",
                "flexWrap", "justifyContent", "alignItems", "alignSelf", "alignContent",
                "gap", "rowGap", "columnGap", "direction"):
        return THEMES["flex"]
    if prop in ("width", "height", "minWidth", "maxWidth", "minHeight", "maxHeight", "aspectRatio", "boxSizing"):
        return THEMES["dimension"]
    if prop.startswith("padding") or prop.startswith("margin"):
        return THEMES["spacing"]
    if prop in ("position", "top", "bottom", "left", "right", "x", "y", "zIndex"):
        return THEMES["position"]
    if prop.startswith("border") and not prop.startswith("borderRadius") and "radius" not in prop.lower() and prop not in ("borderCollapse", "borderSpacing"):
        return THEMES["border"]
    if "radius" in prop.lower():
        return THEMES["border"]
    if prop.startswith("outline"):
        return THEMES["outline"]
    if prop.startswith("background"):
        return THEMES["background"]
    if prop in ("color", "fontFamily", "fontSize", "fontWeight", "fontStyle",
                "fontFeatureSettings", "fontVariantNumeric", "lineHeight",
                "letterSpacing", "wordSpacing", "textAlign", "textTransform",
                "textDecoration", "textDecorationColor", "textDecorationStyle", "textDecorationThickness",
                "textShadow", "textStroke", "textStrokeColor", "textStrokeWidth",
                "textOverflow", "textWrap", "whiteSpace", "wordBreak", "overflowWrap",
                "lineClamp", "maxLines", "baselineShift", "verticalAlign"):
        return THEMES["typography"]
    if prop in ("transform", "transformOrigin", "transformStyle", "perspective", "perspectiveOrigin", "backfaceVisibility"):
        return THEMES["transform"]
    if prop in ("opacity", "visibility", "isolation", "boxShadow", "filter", "backdropFilter",
                "clipPath", "mask", "maskImage", "maskPosition", "maskRepeat", "maskSize", "maskType", "mixBlendMode", "overflow"):
        return THEMES["fx"]
    if prop in ("objectFit", "objectPosition", "tableLayout", "borderCollapse", "borderSpacing", "captionSide"):
        return THEMES["media"]
    return THEMES["flex"]

# ---------------------------------------------------------------------------
# Header, Stage & Footer builders
# ---------------------------------------------------------------------------
def build_header(prop, idx, total, tagline, theme):
    return {
        "tag": "div",
        "style": {
            "display": "flex",
            "flexDirection": "row",
            "justifyContent": "spaceBetween",
            "alignItems": "flexStart",
            "width": "100%",
            "marginBottom": "24px"
        },
        "children": [
            {
                "tag": "div",
                "style": {
                    "display": "flex",
                    "flexDirection": "column",
                    "gap": "8px"
                },
                "children": [
                    {
                        "tag": "div",
                        "style": {
                            "display": "flex",
                            "flexDirection": "row",
                            "alignItems": "center",
                            "gap": "10px"
                        },
                        "children": [
                            {
                                "tag": "div",
                                "content": theme["cat"],
                                "style": {
                                    "fontSize": "11px",
                                    "fontWeight": 700,
                                    "letterSpacing": 1.2,
                                    "color": theme["accent"],
                                    "backgroundColor": theme["badge_bg"],
                                    "border": theme["badge_border"],
                                    "borderRadius": "6px",
                                    "padding": "3px 10px"
                                }
                            },
                            {
                                "tag": "span",
                                "content": "J2V NATIVE RUST ENGINE",
                                "style": {
                                    "fontSize": "11px",
                                    "fontWeight": 700,
                                    "letterSpacing": 1.0,
                                    "color": "#64748b"
                                }
                            }
                        ]
                    },
                    {
                        "tag": "h1",
                        "content": f'style: {{ "{prop}": ... }}',
                        "style": {
                            "fontSize": "42px",
                            "fontWeight": 900,
                            "letterSpacing": -0.5,
                            "color": "#f8fafc",
                            "fontFamily": "Outfit"
                        }
                    },
                    {
                        "tag": "p",
                        "content": tagline,
                        "style": {
                            "fontSize": "18px",
                            "color": "#94a3b8",
                            "fontWeight": 400
                        }
                    }
                ]
            },
            {
                "tag": "div",
                "style": {
                    "display": "flex",
                    "flexDirection": "column",
                    "alignItems": "flexEnd",
                    "gap": "6px"
                },
                "children": [
                    {
                        "tag": "div",
                        "content": f"#{idx:03d} / {total:03d}",
                        "style": {
                            "fontSize": "18px",
                            "fontWeight": 900,
                            "color": theme["accent"],
                            "fontFamily": "Noto Sans Mono",
                            "backgroundColor": "#0f172a",
                            "border": "1px solid #1e293b",
                            "padding": "6px 14px",
                            "borderRadius": "8px"
                        }
                    },
                    {
                        "tag": "span",
                        "content": "CSS REFERENCE DEMO",
                        "style": {
                            "fontSize": "10px",
                            "fontWeight": 700,
                            "letterSpacing": 1.2,
                            "color": "#64748b"
                        }
                    }
                ]
            }
        ]
    }

def build_footer(syntax_text, theme):
    return {
        "tag": "div",
        "style": {
            "display": "flex",
            "flexDirection": "row",
            "justifyContent": "spaceBetween",
            "alignItems": "center",
            "width": "100%",
            "padding": "16px 24px",
            "backgroundColor": "#090d16",
            "borderRadius": "12px",
            "border": "1px solid #1e293b",
            "marginTop": "20px"
        },
        "children": [
            {
                "tag": "div",
                "style": {
                    "display": "flex",
                    "flexDirection": "row",
                    "alignItems": "center",
                    "gap": "12px"
                },
                "children": [
                    {
                        "tag": "span",
                        "content": "SYNTAX & OPTIONS:",
                        "style": {
                            "fontSize": "12px",
                            "fontWeight": 800,
                            "color": theme["accent"],
                            "letterSpacing": 1.0
                        }
                    },
                    {
                        "tag": "span",
                        "content": syntax_text,
                        "style": {
                            "fontSize": "14px",
                            "fontFamily": "Noto Sans Mono",
                            "color": "#e2e8f0"
                        }
                    }
                ]
            },
            {
                "tag": "span",
                "content": "100% Rust · Taffy Layout & Google Skia",
                "style": {
                    "fontSize": "12px",
                    "fontWeight": 600,
                    "color": "#64748b"
                }
            }
        ]
    }

def make_stage(options, demo_nodes, theme):
    option_pills = []
    for opt in options[:6]:
        option_pills.append({
            "tag": "div",
            "style": {
                "display": "flex",
                "flexDirection": "row",
                "alignItems": "center",
                "justifyContent": "spaceBetween",
                "padding": "10px 16px",
                "backgroundColor": "#111827",
                "borderRadius": "10px",
                "border": "1px solid #1f2937",
                "marginBottom": "8px"
            },
            "children": [
                {
                    "tag": "span",
                    "content": f'"{opt}"' if isinstance(opt, str) else str(opt),
                    "style": {
                        "fontSize": "14px",
                        "fontFamily": "Noto Sans Mono",
                        "fontWeight": 700,
                        "color": "#f8fafc"
                    }
                },
                {
                    "tag": "div",
                    "content": "SUPPORTED",
                    "style": {
                        "fontSize": "10px",
                        "fontWeight": 800,
                        "color": theme["accent"],
                        "backgroundColor": theme["badge_bg"],
                        "padding": "2px 8px",
                        "borderRadius": "4px"
                    }
                }
            ]
        })

    left_panel = {
        "tag": "div",
        "style": {
            "display": "flex",
            "flexDirection": "column",
            "width": "400px",
            "gap": "6px"
        },
        "children": [
            {
                "tag": "div",
                "content": "SUPPORTED PROPERTY OPTIONS",
                "style": {
                    "fontSize": "12px",
                    "fontWeight": 800,
                    "color": "#94a3b8",
                    "letterSpacing": 1.2,
                    "marginBottom": "6px"
                }
            },
            *option_pills
        ]
    }

    right_panel = {
        "tag": "div",
        "style": {
            "display": "flex",
            "flexDirection": "column",
            "flex": 1,
            "height": "640px",
            "backgroundColor": "#0d1322",
            "borderRadius": "16px",
            "border": "1px solid #1e293b",
            "padding": "28px",
            "justifyContent": "center",
            "alignItems": "center",
            "position": "relative",
            "overflow": "hidden"
        },
        "children": demo_nodes
    }

    return {
        "tag": "div",
        "style": {
            "display": "flex",
            "flexDirection": "row",
            "width": "100%",
            "gap": "32px",
            "alignItems": "stretch",
            "flex": 1
        },
        "children": [left_panel, right_panel]
    }

# ---------------------------------------------------------------------------
# Individual property specs and generator functions
# ---------------------------------------------------------------------------
def generate_scene_for_prop(prop, idx, total):
    theme = get_theme_for_prop(prop)

    # 1. Flexbox layout & alignment
    if prop == "alignContent":
        tagline = "Aligns multi-line flex container lines along the cross-axis."
        options = ["flexStart", "center", "flexEnd", "spaceBetween", "spaceAround", "stretch"]
        syntax = '"flexStart" | "center" | "flexEnd" | "spaceBetween" | "stretch"'
        demo_nodes = [{
            "tag": "div",
            "style": {
                "display": "flex", "flexWrap": "wrap", "alignContent": "center",
                "width": "500px", "height": "340px", "backgroundColor": "#1e293b",
                "borderRadius": "14px", "padding": "16px", "gap": "14px", "border": "2px dashed #4338ca"
            },
            "animations": [
                {"trigger": "0.3s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"alignContent": {"from": "flexStart", "to": "center"}}},
                {"trigger": "1.3s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"alignContent": {"from": "center", "to": "spaceBetween"}}}
            ],
            "children": [
                {"tag": "div", "content": f"Block {i}", "style": {"width": "140px", "height": "70px", "backgroundColor": "#4f46e5", "borderRadius": "8px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#ffffff", "fontWeight": 700}}
                for i in range(1, 7)
            ]
        }]

    elif prop == "alignItems":
        tagline = "Controls alignment of flex items along the cross-axis."
        options = ["flexStart", "center", "flexEnd", "stretch", "baseline"]
        syntax = '"flexStart" | "center" | "flexEnd" | "stretch" | "baseline"'
        demo_nodes = [{
            "tag": "div",
            "style": {
                "display": "flex", "flexDirection": "row", "alignItems": "center",
                "justifyContent": "spaceEvenly", "width": "680px", "height": "320px",
                "backgroundColor": "#1e293b", "borderRadius": "14px", "border": "2px dashed #4338ca"
            },
            "animations": [
                {"trigger": "0.3s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"alignItems": {"from": "flexStart", "to": "center"}}},
                {"trigger": "1.3s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"alignItems": {"from": "center", "to": "flexEnd"}}}
            ],
            "children": [
                {"tag": "div", "content": "Item 1 (140px)", "style": {"width": "160px", "height": "140px", "backgroundColor": "#6366f1", "borderRadius": "10px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#fff", "fontWeight": 700}},
                {"tag": "div", "content": "Item 2 (80px)", "style": {"width": "160px", "height": "80px", "backgroundColor": "#818cf8", "borderRadius": "10px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#fff", "fontWeight": 700}},
                {"tag": "div", "content": "Item 3 (200px)", "style": {"width": "160px", "height": "200px", "backgroundColor": "#4f46e5", "borderRadius": "10px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#fff", "fontWeight": 700}},
            ]
        }]

    elif prop == "alignSelf":
        tagline = "Overrides container alignItems for an individual flex child item."
        options = ["auto", "flexStart", "center", "flexEnd", "stretch"]
        syntax = '"auto" | "flexStart" | "center" | "flexEnd" | "stretch"'
        demo_nodes = [{
            "tag": "div",
            "style": {
                "display": "flex", "flexDirection": "row", "alignItems": "flexStart",
                "justifyContent": "spaceEvenly", "width": "680px", "height": "340px",
                "backgroundColor": "#1e293b", "borderRadius": "14px", "border": "2px dashed #4338ca"
            },
            "children": [
                {"tag": "div", "content": "Default (flexStart)", "style": {"width": "180px", "height": "90px", "backgroundColor": "#334155", "borderRadius": "10px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#94a3b8", "fontWeight": 700}},
                {
                    "tag": "div", "content": "alignSelf Target",
                    "style": {"width": "180px", "height": "120px", "backgroundColor": "#6366f1", "borderRadius": "10px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#fff", "fontWeight": 800, "alignSelf": "center"},
                    "animations": [
                        {"trigger": "0.3s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"alignSelf": {"from": "flexStart", "to": "center"}}},
                        {"trigger": "1.3s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"alignSelf": {"from": "center", "to": "flexEnd"}}}
                    ]
                },
                {"tag": "div", "content": "Default (flexStart)", "style": {"width": "180px", "height": "90px", "backgroundColor": "#334155", "borderRadius": "10px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#94a3b8", "fontWeight": 700}},
            ]
        }]

    elif prop == "flexDirection":
        tagline = "Establishes the main layout axis for container child elements."
        options = ["row", "column", "rowReverse", "columnReverse"]
        syntax = '"row" | "column" | "rowReverse" | "columnReverse"'
        demo_nodes = [{
            "tag": "div",
            "style": {
                "display": "flex", "flexDirection": "row", "gap": "16px",
                "width": "620px", "height": "320px", "backgroundColor": "#1e293b",
                "borderRadius": "14px", "padding": "20px", "border": "2px dashed #4338ca"
            },
            "animations": [
                {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"flexDirection": {"from": "row", "to": "column"}}},
                {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"flexDirection": {"from": "column", "to": "row"}}}
            ],
            "children": [
                {"tag": "div", "content": "First Element", "style": {"flex": 1, "height": "70px", "backgroundColor": "#6366f1", "borderRadius": "8px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#fff", "fontWeight": 700}},
                {"tag": "div", "content": "Second Element", "style": {"flex": 1, "height": "70px", "backgroundColor": "#818cf8", "borderRadius": "8px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#fff", "fontWeight": 700}},
                {"tag": "div", "content": "Third Element", "style": {"flex": 1, "height": "70px", "backgroundColor": "#4f46e5", "borderRadius": "8px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#fff", "fontWeight": 700}}
            ]
        }]

    elif prop == "justifyContent":
        tagline = "Distributes space between and around items along the main axis."
        options = ["flexStart", "center", "flexEnd", "spaceBetween", "spaceAround", "spaceEvenly"]
        syntax = '"flexStart" | "center" | "flexEnd" | "spaceBetween" | "spaceEvenly"'
        demo_nodes = [{
            "tag": "div",
            "style": {
                "display": "flex", "flexDirection": "row", "justifyContent": "center",
                "alignItems": "center", "width": "720px", "height": "220px",
                "backgroundColor": "#1e293b", "borderRadius": "14px", "padding": "16px", "border": "2px dashed #4338ca"
            },
            "animations": [
                {"trigger": "0.3s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"justifyContent": {"from": "flexStart", "to": "center"}}},
                {"trigger": "1.3s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"justifyContent": {"from": "center", "to": "spaceBetween"}}}
            ],
            "children": [
                {"tag": "div", "content": "Box A", "style": {"width": "110px", "height": "90px", "backgroundColor": "#6366f1", "borderRadius": "8px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#fff", "fontWeight": 800}},
                {"tag": "div", "content": "Box B", "style": {"width": "110px", "height": "90px", "backgroundColor": "#818cf8", "borderRadius": "8px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#fff", "fontWeight": 800}},
                {"tag": "div", "content": "Box C", "style": {"width": "110px", "height": "90px", "backgroundColor": "#4f46e5", "borderRadius": "8px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#fff", "fontWeight": 800}}
            ]
        }]

    elif prop == "flexWrap":
        tagline = "Controls whether flex items wrap onto multiple lines."
        options = ["nowrap", "wrap", "wrapReverse"]
        syntax = '"nowrap" | "wrap" | "wrapReverse"'
        demo_nodes = [{
            "tag": "div",
            "style": {
                "display": "flex", "flexWrap": "wrap", "gap": "14px", "width": "520px", "height": "300px",
                "backgroundColor": "#1e293b", "borderRadius": "14px", "padding": "20px", "border": "2px dashed #4338ca"
            },
            "animations": [
                {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"flexWrap": {"from": "nowrap", "to": "wrap"}}},
                {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"flexWrap": {"from": "wrap", "to": "nowrap"}}}
            ],
            "children": [
                {"tag": "div", "content": f"Pill {i}", "style": {"width": "140px", "height": "70px", "backgroundColor": "#6366f1", "borderRadius": "8px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#fff", "fontWeight": 700}}
                for i in range(1, 7)
            ]
        }]

    elif prop == "flex":
        tagline = "Shorthand for flex-grow, flex-shrink, and flex-basis sizing."
        options = [1, 2, "1 1 auto", "0 0 200px"]
        syntax = 'number | "<grow> <shrink> <basis>"'
        demo_nodes = [{
            "tag": "div",
            "style": {
                "display": "flex", "flexDirection": "row", "gap": "16px", "width": "680px", "height": "180px",
                "backgroundColor": "#1e293b", "borderRadius": "14px", "padding": "20px"
            },
            "children": [
                {"tag": "div", "content": "flex: 1", "style": {"flex": 1, "backgroundColor": "#334155", "borderRadius": "8px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#94a3b8", "fontWeight": 700}},
                {
                    "tag": "div", "content": "Dynamic flex",
                    "style": {"flex": 1, "backgroundColor": "#6366f1", "borderRadius": "8px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#fff", "fontWeight": 800},
                    "animations": [
                        {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"flex": {"from": 1, "to": 3}}},
                        {"trigger": "1.3s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"flex": {"from": 3, "to": 1}}}
                    ]
                },
                {"tag": "div", "content": "flex: 1", "style": {"flex": 1, "backgroundColor": "#334155", "borderRadius": "8px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#94a3b8", "fontWeight": 700}},
            ]
        }]

    elif prop == "flexBasis":
        tagline = "Specifies initial main size of a flex item before space distribution."
        options = ["auto", "120px", "240px", "50%"]
        syntax = '<length> | <percentage> | "auto"'
        demo_nodes = [{
            "tag": "div",
            "style": {"display": "flex", "flexDirection": "row", "gap": "16px", "width": "680px", "height": "180px", "backgroundColor": "#1e293b", "borderRadius": "14px", "padding": "20px"},
            "children": [
                {"tag": "div", "content": "Fixed", "style": {"width": "120px", "backgroundColor": "#334155", "borderRadius": "8px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#94a3b8", "fontWeight": 700}},
                {
                    "tag": "div", "content": "flexBasis Target",
                    "style": {"flexBasis": "120px", "backgroundColor": "#6366f1", "borderRadius": "8px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#fff", "fontWeight": 800},
                    "animations": [
                        {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"flexBasis": {"from": "120px", "to": "340px"}}},
                        {"trigger": "1.3s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"flexBasis": {"from": "340px", "to": "120px"}}}
                    ]
                },
                {"tag": "div", "content": "Fixed", "style": {"width": "120px", "backgroundColor": "#334155", "borderRadius": "8px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#94a3b8", "fontWeight": 700}},
            ]
        }]

    elif prop == "flexGrow":
        tagline = "Specifies how much a flex item grows relative to siblings."
        options = [0, 1, 2, 4]
        syntax = 'number (>= 0)'
        demo_nodes = [{
            "tag": "div",
            "style": {"display": "flex", "flexDirection": "row", "gap": "16px", "width": "680px", "height": "180px", "backgroundColor": "#1e293b", "borderRadius": "14px", "padding": "20px"},
            "children": [
                {"tag": "div", "content": "grow: 1", "style": {"flexGrow": 1, "backgroundColor": "#334155", "borderRadius": "8px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#94a3b8", "fontWeight": 700}},
                {
                    "tag": "div", "content": "flexGrow Target",
                    "style": {"flexGrow": 1, "backgroundColor": "#6366f1", "borderRadius": "8px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#fff", "fontWeight": 800},
                    "animations": [
                        {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"flexGrow": {"from": 1, "to": 4}}},
                        {"trigger": "1.3s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"flexGrow": {"from": 4, "to": 1}}}
                    ]
                },
                {"tag": "div", "content": "grow: 1", "style": {"flexGrow": 1, "backgroundColor": "#334155", "borderRadius": "8px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#94a3b8", "fontWeight": 700}},
            ]
        }]

    elif prop == "flexShrink":
        tagline = "Specifies how much a flex item shrinks relative to siblings when space is constrained."
        options = [0, 1, 2]
        syntax = 'number (>= 0)'
        demo_nodes = [{
            "tag": "div",
            "style": {"display": "flex", "flexDirection": "row", "gap": "16px", "width": "500px", "height": "180px", "backgroundColor": "#1e293b", "borderRadius": "14px", "padding": "20px"},
            "children": [
                {"tag": "div", "content": "shrink: 1", "style": {"width": "240px", "flexShrink": 1, "backgroundColor": "#334155", "borderRadius": "8px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#94a3b8", "fontWeight": 700}},
                {
                    "tag": "div", "content": "flexShrink Target",
                    "style": {"width": "240px", "flexShrink": 0, "backgroundColor": "#6366f1", "borderRadius": "8px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#fff", "fontWeight": 800},
                    "animations": [
                        {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"flexShrink": {"from": 0, "to": 3}}},
                        {"trigger": "1.3s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"flexShrink": {"from": 3, "to": 0}}}
                    ]
                },
            ]
        }]

    elif prop == "display":
        tagline = "Specifies rendering display box model type (flex vs none)."
        options = ["flex", "none"]
        syntax = '"flex" | "none"'
        demo_nodes = [{
            "tag": "div",
            "style": {"display": "flex", "flexDirection": "row", "gap": "20px", "alignItems": "center"},
            "children": [
                {"tag": "div", "content": "Always Visible Box", "style": {"width": "220px", "height": "160px", "backgroundColor": "#334155", "borderRadius": "12px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#94a3b8", "fontWeight": 700}},
                {
                    "tag": "div", "content": "Toggle Target",
                    "style": {"width": "220px", "height": "160px", "backgroundColor": "#6366f1", "borderRadius": "12px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#ffffff", "fontWeight": 800},
                    "animations": [
                        {"trigger": "0.5s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"opacity": {"from": 1.0, "to": 0.1}}},
                        {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"opacity": {"from": 0.1, "to": 1.0}}}
                    ]
                }
            ]
        }]

    elif prop == "gap" or prop in ("rowGap", "columnGap"):
        tagline = f"Specifies gutter spacing between flex/grid items via {prop}."
        options = ["8px", "20px", "36px", "50px"]
        syntax = '<length>'
        demo_nodes = [{
            "tag": "div",
            "style": {
                "display": "flex", "flexDirection": "row", "alignItems": "center", "justifyContent": "center",
                "width": "680px", "height": "220px", "backgroundColor": "#1e293b", "borderRadius": "14px",
                "padding": "20px", "border": "2px dashed #4338ca",
                prop: "16px"
            },
            "animations": [
                {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {prop: {"from": "10px", "to": "45px"}}},
                {"trigger": "1.3s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {prop: {"from": "45px", "to": "10px"}}}
            ],
            "children": [
                {"tag": "div", "content": "Item 1", "style": {"width": "110px", "height": "90px", "backgroundColor": "#6366f1", "borderRadius": "8px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#fff", "fontWeight": 700}},
                {"tag": "div", "content": "Item 2", "style": {"width": "110px", "height": "90px", "backgroundColor": "#818cf8", "borderRadius": "8px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#fff", "fontWeight": 700}},
                {"tag": "div", "content": "Item 3", "style": {"width": "110px", "height": "90px", "backgroundColor": "#4f46e5", "borderRadius": "8px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#fff", "fontWeight": 700}},
            ]
        }]

    elif prop == "direction":
        tagline = "Sets text and flexbox layout direction (LTR or RTL)."
        options = ["ltr", "rtl"]
        syntax = '"ltr" | "rtl"'
        demo_nodes = [{
            "tag": "div",
            "style": {
                "display": "flex", "flexDirection": "row", "direction": "ltr",
                "width": "640px", "height": "180px", "backgroundColor": "#1e293b", "borderRadius": "14px",
                "padding": "20px", "gap": "16px", "border": "2px dashed #4338ca"
            },
            "animations": [
                {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"direction": {"from": "ltr", "to": "rtl"}}},
                {"trigger": "1.3s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"direction": {"from": "rtl", "to": "ltr"}}}
            ],
            "children": [
                {"tag": "div", "content": "First", "style": {"flex": 1, "height": "70px", "backgroundColor": "#6366f1", "borderRadius": "8px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#fff", "fontWeight": 700}},
                {"tag": "div", "content": "Middle", "style": {"flex": 1, "height": "70px", "backgroundColor": "#818cf8", "borderRadius": "8px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#fff", "fontWeight": 700}},
                {"tag": "div", "content": "Last", "style": {"flex": 1, "height": "70px", "backgroundColor": "#4f46e5", "borderRadius": "8px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#fff", "fontWeight": 700}}
            ]
        }]

    # 2. CSS Grid properties
    elif prop.startswith("grid"):
        tagline = f"Specifies CSS Grid layout configuration via {prop}."
        options = ["1fr 1fr", "1fr 2fr 1fr", "repeat(3, 1fr)", "200px 1fr"]
        syntax = '<track-size>+ | "<line-start> / <line-end>"'
        demo_nodes = [{
            "tag": "div",
            "style": {
                "display": "flex", "flexWrap": "wrap", "gap": "16px",
                "width": "620px", "height": "320px", "backgroundColor": "#1e293b",
                "borderRadius": "16px", "padding": "20px", "border": "2px dashed #0d9488"
            },
            "children": [
                {
                    "tag": "div", "content": f"{prop} Cell A",
                    "style": {"width": "260px", "height": "120px", "backgroundColor": "#0d9488", "borderRadius": "10px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#fff", "fontWeight": 800},
                    "animations": [
                        {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"width": {"from": "260px", "to": "400px"}}},
                        {"trigger": "1.3s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"width": {"from": "400px", "to": "260px"}}}
                    ]
                },
                {"tag": "div", "content": "Grid Cell B", "style": {"flex": 1, "height": "120px", "backgroundColor": "#14b8a6", "borderRadius": "10px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#fff", "fontWeight": 700}},
                {"tag": "div", "content": "Grid Cell C", "style": {"flex": 1, "height": "120px", "backgroundColor": "#2dd4bf", "borderRadius": "10px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#042f2e", "fontWeight": 800}},
            ]
        }]

    # 3. Box sizing & Aspect ratio
    elif prop == "boxSizing":
        tagline = "Controls whether borders & paddings are included inside width/height."
        options = ["border-box", "content-box"]
        syntax = '"border-box" | "content-box"'
        demo_nodes = [{
            "tag": "div",
            "style": {"display": "flex", "flexDirection": "row", "gap": "24px", "alignItems": "center"},
            "children": [
                {
                    "tag": "div",
                    "style": {"width": "260px", "height": "160px", "padding": "24px", "border": "8px solid #38bdf8", "backgroundColor": "#0f172a", "borderRadius": "12px", "display": "flex", "alignItems": "center", "justifyContent": "center"},
                    "animations": [
                        {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"padding": {"from": "10px", "to": "36px"}}},
                        {"trigger": "1.3s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"padding": {"from": "36px", "to": "10px"}}}
                    ],
                    "children": [{"tag": "span", "content": "border-box\n(stays bounded)", "style": {"color": "#38bdf8", "fontWeight": 800, "fontSize": "16px", "textAlign": "center"}}]
                },
                {
                    "tag": "div",
                    "style": {"width": "260px", "height": "160px", "padding": "24px", "border": "8px solid #f43f5e", "backgroundColor": "#0f172a", "borderRadius": "12px", "display": "flex", "alignItems": "center", "justifyContent": "center"},
                    "children": [{"tag": "span", "content": "content-box\n(adds borders)", "style": {"color": "#f43f5e", "fontWeight": 800, "fontSize": "16px", "textAlign": "center"}}]
                }
            ]
        }]

    elif prop == "aspectRatio":
        tagline = "Enforces a strict width-to-height ratio on layout elements."
        options = ["16 / 9", "1 / 1", "4 / 3", "9 / 16"]
        syntax = '"16 / 9" | "1 / 1" | "4 / 3" | 1.777'
        demo_nodes = [{
            "tag": "div",
            "style": {
                "width": "480px", "aspectRatio": 1.777, "backgroundColor": "#0284c7",
                "borderRadius": "16px", "display": "flex", "flexDirection": "column",
                "justifyContent": "center", "alignItems": "center", "boxShadow": "0 20px 40px rgba(2, 132, 199, 0.4)",
                "border": "3px solid #38bdf8"
            },
            "animations": [
                {"trigger": "0.4s", "duration": "0.9s", "easing": "easeInOutCubic", "properties": {"width": {"from": "340px", "to": "560px"}}},
                {"trigger": "1.4s", "duration": "0.9s", "easing": "easeInOutCubic", "properties": {"width": {"from": "560px", "to": "340px"}}}
            ],
            "children": [
                {"tag": "h3", "content": "16:9 Aspect Ratio Box", "style": {"color": "#ffffff", "fontSize": "26px", "fontWeight": 800}},
                {"tag": "span", "content": "Height automatically calculated: width / (16/9)", "style": {"color": "#e0f2fe", "fontSize": "15px", "marginTop": "6px"}}
            ]
        }]

    # 4. Spacing: Padding & Margin
    elif prop.startswith("padding"):
        side = prop[7:].lower() if len(prop) > 7 else "all"
        tagline = f"Specifies internal padding spacing via {prop}."
        options = ["8px", "24px", "48px", "64px"]
        syntax = '<length> | <percentage>'
        demo_nodes = [{
            "tag": "div",
            "style": {
                "width": "500px", "height": "300px", "backgroundColor": "#1e293b",
                "borderRadius": "16px", "border": f"3px dashed {theme['accent']}",
                "display": "flex", "alignItems": "center", "justifyContent": "center",
                prop: "16px"
            },
            "animations": [
                {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {prop: {"from": "8px", "to": "50px"}}},
                {"trigger": "1.3s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {prop: {"from": "50px", "to": "8px"}}}
            ],
            "children": [
                {
                    "tag": "div",
                    "style": {"flex": 1, "backgroundColor": "#10b981", "borderRadius": "8px", "display": "flex", "alignItems": "center", "justifyContent": "center"},
                    "children": [{"tag": "span", "content": f"Inner Content Area ({prop})", "style": {"color": "#ffffff", "fontWeight": 800, "fontSize": "18px"}}]
                }
            ]
        }]

    elif prop.startswith("margin"):
        tagline = f"Specifies external margin spacing offset via {prop}."
        options = ["0px", "20px", "40px", "60px"]
        syntax = '<length> | <percentage> | "auto"'
        demo_nodes = [{
            "tag": "div",
            "style": {
                "width": "540px", "height": "320px", "backgroundColor": "#1e293b",
                "borderRadius": "16px", "border": "2px dashed #475569", "display": "flex", "alignItems": "center", "justifyContent": "center"
            },
            "children": [
                {
                    "tag": "div",
                    "style": {
                        "width": "300px", "height": "160px", "backgroundColor": "#10b981",
                        "borderRadius": "12px", "display": "flex", "alignItems": "center", "justifyContent": "center",
                        prop: "10px"
                    },
                    "animations": [
                        {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {prop: {"from": "10px", "to": "50px"}}},
                        {"trigger": "1.3s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {prop: {"from": "50px", "to": "10px"}}}
                    ],
                    "children": [{"tag": "span", "content": f"Margin Box ({prop})", "style": {"color": "#ffffff", "fontWeight": 800, "fontSize": "18px"}}]
                }
            ]
        }]

    # 5. Positioning & Coordinates
    elif prop in ("top", "bottom", "left", "right", "x", "y"):
        tagline = f"Offsets element coordinates relative to parent via {prop}."
        options = ["0px", "40px", "100px", "-20px"]
        syntax = '<length> | <percentage>'
        demo_nodes = [{
            "tag": "div",
            "style": {
                "width": "560px", "height": "320px", "backgroundColor": "#1e293b",
                "borderRadius": "16px", "border": "2px dashed #475569", "position": "relative"
            },
            "children": [
                {
                    "tag": "div",
                    "style": {
                        "width": "180px", "height": "120px", "backgroundColor": "#f59e0b",
                        "borderRadius": "12px", "display": "flex", "alignItems": "center",
                        "justifyContent": "center", "color": "#ffffff", "fontWeight": 800,
                        "position": "absolute", prop: "20px"
                    },
                    "content": f"{prop} target",
                    "animations": [
                        {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {prop: {"from": "20px", "to": "120px"}}},
                        {"trigger": "1.3s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {prop: {"from": "120px", "to": "20px"}}}
                    ]
                }
            ]
        }]

    elif prop == "position":
        tagline = "Specifies positioning context (relative, absolute, static, fixed)."
        options = ["relative", "absolute", "static", "fixed"]
        syntax = '"relative" | "absolute" | "static"'
        demo_nodes = [{
            "tag": "div",
            "style": {"width": "560px", "height": "300px", "backgroundColor": "#1e293b", "borderRadius": "16px", "position": "relative", "padding": "24px"},
            "children": [
                {
                    "tag": "div",
                    "style": {"width": "220px", "height": "140px", "backgroundColor": "#f59e0b", "borderRadius": "12px", "position": "absolute", "top": "40px", "left": "40px", "display": "flex", "alignItems": "center", "justifyContent": "center"},
                    "animations": [
                        {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"left": {"from": "40px", "to": "260px"}}},
                        {"trigger": "1.3s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"left": {"from": "260px", "to": "40px"}}}
                    ],
                    "children": [{"tag": "span", "content": "position: absolute", "style": {"color": "#ffffff", "fontWeight": 800}}]
                }
            ]
        }]

    elif prop == "zIndex":
        tagline = "Controls stacking order along the Z-axis for overlapping elements."
        options = [1, 5, 10, 50]
        syntax = 'integer'
        demo_nodes = [{
            "tag": "div",
            "style": {"width": "540px", "height": "320px", "backgroundColor": "#1e293b", "borderRadius": "16px", "position": "relative"},
            "children": [
                {
                    "tag": "div", "content": "Back Card (zIndex: 2)",
                    "style": {"width": "240px", "height": "160px", "backgroundColor": "#6366f1", "borderRadius": "12px", "position": "absolute", "top": "50px", "left": "80px", "zIndex": 2, "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#fff", "fontWeight": 700}
                },
                {
                    "tag": "div", "content": "Elevating Card (zIndex)",
                    "style": {"width": "240px", "height": "160px", "backgroundColor": "#ec4899", "borderRadius": "12px", "position": "absolute", "top": "90px", "left": "180px", "zIndex": 1, "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#fff", "fontWeight": 800, "boxShadow": "0 15px 30px rgba(0,0,0,0.5)"},
                    "animations": [
                        {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"zIndex": {"from": 1, "to": 5}}},
                        {"trigger": "1.3s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"zIndex": {"from": 5, "to": 1}}}
                    ]
                }
            ]
        }]

    # 6. Borders & Corners
    elif "radius" in prop.lower():
        tagline = f"Rounds corner curvature via {prop}."
        options = ["0px", "16px", "36px", "50%"]
        syntax = '<length> | <percentage>'
        demo_nodes = [{
            "tag": "div",
            "style": {
                "width": "420px", "height": "240px", "backgroundColor": "#10b981",
                "display": "flex", "flexDirection": "column", "justifyContent": "center",
                "alignItems": "center", "boxShadow": "0 15px 35px rgba(16, 185, 129, 0.3)",
                prop: "12px"
            },
            "animations": [
                {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {prop: {"from": "4px", "to": "50px"}}},
                {"trigger": "1.3s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {prop: {"from": "50px", "to": "4px"}}}
            ],
            "children": [
                {"tag": "h2", "content": f"{prop} Demo", "style": {"fontSize": "28px", "fontWeight": 900, "color": "#ffffff"}},
                {"tag": "span", "content": "Animating corner radius", "style": {"fontSize": "16px", "color": "#ecfdf5", "marginTop": "6px"}}
            ]
        }]

    elif "style" in prop.lower() and "border" in prop.lower():
        tagline = f"Specifies line pattern style for {prop}."
        options = ["solid", "dashed", "dotted", "double", "none"]
        syntax = '"solid" | "dashed" | "dotted" | "double"'
        demo_nodes = [{
            "tag": "div",
            "style": {
                "width": "460px", "height": "240px", "backgroundColor": "#1e293b",
                "border": "6px solid #4ade80", "borderRadius": "16px", "display": "flex",
                "flexDirection": "column", "justifyContent": "center", "alignItems": "center",
                prop: "solid"
            },
            "animations": [
                {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {prop: {"from": "solid", "to": "dashed"}}},
                {"trigger": "1.3s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {prop: {"from": "dashed", "to": "dotted"}}}
            ],
            "children": [
                {"tag": "h2", "content": f"{prop} Stroke", "style": {"fontSize": "28px", "fontWeight": 900, "color": "#ffffff"}},
                {"tag": "span", "content": "Solid -> Dashed -> Dotted", "style": {"fontSize": "16px", "color": "#4ade80", "marginTop": "8px"}}
            ]
        }]

    elif prop.startswith("border") and not prop.startswith("borderRadius") and prop not in ("borderCollapse", "borderSpacing"):
        tagline = f"Configures border styling via {prop}."
        options = ["2px solid #4ade80", "6px dashed #38bdf8", "#ec4899", "12px"]
        syntax = f'"{prop}": <value>'
        demo_nodes = [{
            "tag": "div",
            "style": {
                "width": "460px", "height": "240px", "backgroundColor": "#1e293b",
                "border": "4px solid #4ade80", "borderRadius": "16px", "display": "flex",
                "flexDirection": "column", "justifyContent": "center", "alignItems": "center",
                prop: "6px" if "width" in prop.lower() else ("#ec4899" if "color" in prop.lower() else "4px solid #4ade80")
            },
            "animations": [
                {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {
                    prop: {"from": "2px", "to": "16px"} if "width" in prop.lower() else (
                        {"from": "#4ade80", "to": "#ec4899"} if "color" in prop.lower() else
                        {"from": "2px solid #4ade80", "to": "8px solid #ec4899"}
                    )
                }},
                {"trigger": "1.3s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {
                    prop: {"from": "16px", "to": "2px"} if "width" in prop.lower() else (
                        {"from": "#ec4899", "to": "#4ade80"} if "color" in prop.lower() else
                        {"from": "8px solid #ec4899", "to": "2px solid #4ade80"}
                    )
                }}
            ],
            "children": [
                {"tag": "h2", "content": f"{prop}", "style": {"fontSize": "28px", "fontWeight": 900, "color": "#ffffff"}},
                {"tag": "span", "content": "Skia Antialiased Border Drawing", "style": {"fontSize": "16px", "color": "#4ade80", "marginTop": "8px"}}
            ]
        }]

    # 7. Outlines
    elif prop.startswith("outline"):
        tagline = f"Renders an outline drawn outside the border edge via {prop}."
        options = ["2px solid #38bdf8", "8px dashed #ec4899", "14px", "#38bdf8"]
        syntax = f'"{prop}": <value>'
        demo_nodes = [{
            "tag": "div",
            "style": {
                "width": "420px", "height": "220px", "backgroundColor": "#0f172a",
                "borderRadius": "14px", "display": "flex", "flexDirection": "column",
                "justifyContent": "center", "alignItems": "center",
                "outline": "4px solid #38bdf8",
                prop: "12px" if "width" in prop.lower() or "offset" in prop.lower() else ("#ec4899" if "color" in prop.lower() else "dashed")
            },
            "animations": [
                {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {
                    prop: {"from": "2px", "to": "18px"} if "width" in prop.lower() or "offset" in prop.lower() else (
                        {"from": "#38bdf8", "to": "#ec4899"} if "color" in prop.lower() else
                        {"from": "solid", "to": "dashed"}
                    )
                }},
                {"trigger": "1.3s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {
                    prop: {"from": "18px", "to": "2px"} if "width" in prop.lower() or "offset" in prop.lower() else (
                        {"from": "#ec4899", "to": "#38bdf8"} if "color" in prop.lower() else
                        {"from": "dashed", "to": "solid"}
                    )
                }}
            ],
            "children": [
                {"tag": "h2", "content": f"{prop}", "style": {"fontSize": "28px", "fontWeight": 900, "color": "#ffffff"}},
                {"tag": "span", "content": "Zero layout reflow impact", "style": {"fontSize": "16px", "color": "#38bdf8", "marginTop": "8px"}}
            ]
        }]

    # 8. Backgrounds & Gradients
    elif prop.startswith("background"):
        tagline = f"Customizes surface rendering via {prop}."
        if prop == "backgroundBlendMode":
            options = ["normal", "multiply", "screen", "overlay", "darken", "lighten"]
            syntax = '"normal" | "multiply" | "screen" | "overlay"'
            prop_val = "normal"
            anim_from, anim_to = "normal", "multiply"
        elif prop == "backgroundClip":
            options = ["border-box", "padding-box", "content-box", "text"]
            syntax = '"border-box" | "padding-box" | "content-box"'
            prop_val = "border-box"
            anim_from, anim_to = "border-box", "padding-box"
        elif prop == "backgroundRepeat":
            options = ["repeat", "no-repeat", "repeat-x", "repeat-y", "round", "space"]
            syntax = '"repeat" | "no-repeat" | "repeat-x" | "repeat-y"'
            prop_val = "repeat"
            anim_from, anim_to = "repeat", "no-repeat"
        elif prop == "backgroundPosition":
            options = ["center", "top left", "bottom right", "50% 50%", "0% 0%"]
            syntax = '<position> | <percentage>'
            prop_val = "center"
            anim_from, anim_to = "0% 0%", "100% 100%"
        elif prop == "backgroundSize":
            options = ["cover", "contain", "auto", "100% 100%"]
            syntax = '"cover" | "contain" | <length> | <percentage>'
            prop_val = "cover"
            anim_from, anim_to = "cover", "contain"
        elif prop == "backgroundImage":
            options = ["linear-gradient(45deg, #4f46e5, #06b6d4)", "radial-gradient(circle, #ec4899, #10b981)", "none"]
            syntax = '<image> | <gradient> | "none"'
            prop_val = "linear-gradient(45deg, #4f46e5, #06b6d4)"
            anim_from, anim_to = "linear-gradient(45deg, #4f46e5, #06b6d4)", "linear-gradient(135deg, #ec4899, #f59e0b)"
        else: # backgroundColor, background
            options = ["#4f46e5", "#ec4899", "#10b981", "linear-gradient(45deg, #4f46e5, #06b6d4)"]
            syntax = '<color> | <gradient>'
            prop_val = "#4f46e5"
            anim_from, anim_to = "#4f46e5", "#ec4899"

        demo_nodes = [{
            "tag": "div",
            "style": {
                "width": "480px", "height": "260px", "borderRadius": "18px",
                "border": "2px solid #f472b6", "display": "flex", "flexDirection": "column",
                "justifyContent": "center", "alignItems": "center", "boxShadow": "0 20px 40px rgba(0,0,0,0.5)",
                prop: prop_val
            },
            "animations": [
                {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {prop: {"from": anim_from, "to": anim_to}}},
                {"trigger": "1.3s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {prop: {"from": anim_to, "to": anim_from}}}
            ],
            "children": [
                {"tag": "h2", "content": f"{prop}", "style": {"fontSize": "30px", "fontWeight": 900, "color": "#ffffff"}},
                {"tag": "span", "content": "Skia Shader Paint Pipeline", "style": {"fontSize": "16px", "color": "#fdf2f8", "marginTop": "8px"}}
            ]
        }]

    # 9. Typography & Text properties
    elif prop == "color":
        tagline = "Specifies text foreground color."
        options = ["#f8fafc", "#38bdf8", "#ec4899", "#10b981"]
        syntax = '<hex> | <rgb> | <rgba> | <hsl>'
        demo_nodes = [{
            "tag": "div",
            "style": {"display": "flex", "flexDirection": "column", "alignItems": "center", "justifyContent": "center"},
            "children": [
                {
                    "tag": "h1",
                    "content": "DYNAMIC TEXT COLOR",
                    "style": {"fontSize": "44px", "fontWeight": 900, "color": "#38bdf8"},
                    "animations": [
                        {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"color": {"from": "#38bdf8", "to": "#ec4899"}}},
                        {"trigger": "1.3s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"color": {"from": "#ec4899", "to": "#10b981"}}}
                    ]
                },
                {"tag": "p", "content": "OKLab perceptually uniform color interpolation", "style": {"fontSize": "18px", "color": "#94a3b8", "marginTop": "10px"}}
            ]
        }]

    elif prop == "fontWeight":
        tagline = "Sets font weight thickness (100 to 900)."
        options = [300, 400, 600, 700, 900]
        syntax = 'number (100 | 400 | 700 | 900) | "bold"'
        demo_nodes = [{
            "tag": "div",
            "style": {"display": "flex", "flexDirection": "column", "alignItems": "center", "justifyContent": "center"},
            "children": [
                {
                    "tag": "h1",
                    "content": "Variable Font Weight",
                    "style": {"fontSize": "42px", "fontWeight": 300, "color": "#f8fafc"},
                    "animations": [
                        {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"fontWeight": {"from": 300, "to": 900}}},
                        {"trigger": "1.3s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"fontWeight": {"from": 900, "to": 300}}}
                    ]
                },
                {"tag": "p", "content": "Fluid weight interpolation via FreeType / Skia", "style": {"fontSize": "18px", "color": "#93c5fd", "marginTop": "10px"}}
            ]
        }]

    elif prop == "fontStyle":
        tagline = "Specifies font slant style (normal, italic, oblique)."
        options = ["normal", "italic", "oblique"]
        syntax = '"normal" | "italic" | "oblique"'
        demo_nodes = [{
            "tag": "div",
            "style": {"display": "flex", "flexDirection": "column", "alignItems": "center", "justifyContent": "center"},
            "children": [
                {
                    "tag": "h1",
                    "content": "Kinetic Font Style",
                    "style": {"fontSize": "42px", "fontWeight": 800, "color": "#f8fafc", "fontStyle": "normal"},
                    "animations": [
                        {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"fontStyle": {"from": "normal", "to": "italic"}}},
                        {"trigger": "1.3s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"fontStyle": {"from": "italic", "to": "normal"}}}
                    ]
                },
                {"tag": "p", "content": "Italic typeface glyph substitution", "style": {"fontSize": "18px", "color": "#93c5fd", "marginTop": "10px"}}
            ]
        }]

    elif prop == "textAlign":
        tagline = "Aligns text horizontally within container lines."
        options = ["left", "center", "right", "justify"]
        syntax = '"left" | "center" | "right" | "justify"'
        demo_nodes = [{
            "tag": "div",
            "style": {"width": "640px", "padding": "24px", "backgroundColor": "#1e293b", "borderRadius": "16px"},
            "children": [
                {
                    "tag": "h2",
                    "content": "Text Alignment Engine",
                    "style": {"fontSize": "32px", "fontWeight": 900, "color": "#f8fafc", "textAlign": "left"},
                    "animations": [
                        {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"textAlign": {"from": "left", "to": "center"}}},
                        {"trigger": "1.3s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"textAlign": {"from": "center", "to": "right"}}}
                    ]
                },
                {"tag": "p", "content": "Taffy text layout paragraph alignment computation", "style": {"fontSize": "16px", "color": "#94a3b8", "marginTop": "10px", "textAlign": "center"}}
            ]
        }]

    elif prop == "textTransform":
        tagline = "Controls capitalization effects on text glyphs."
        options = ["none", "uppercase", "lowercase", "capitalize"]
        syntax = '"none" | "uppercase" | "lowercase" | "capitalize"'
        demo_nodes = [{
            "tag": "div",
            "style": {"display": "flex", "flexDirection": "column", "alignItems": "center", "justifyContent": "center"},
            "children": [
                {
                    "tag": "h1",
                    "content": "responsive text transform",
                    "style": {"fontSize": "38px", "fontWeight": 900, "color": "#38bdf8", "textTransform": "none"},
                    "animations": [
                        {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"textTransform": {"from": "none", "to": "uppercase"}}},
                        {"trigger": "1.3s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"textTransform": {"from": "uppercase", "to": "capitalize"}}}
                    ]
                },
                {"tag": "p", "content": "Automatic unicode case folding", "style": {"fontSize": "18px", "color": "#94a3b8", "marginTop": "10px"}}
            ]
        }]

    elif prop.startswith("textDecoration"):
        tagline = f"Decorates text with lines and underlines via {prop}."
        if prop == "textDecoration":
            options = ["none", "underline", "line-through", "overline"]
            syntax = '"none" | "underline" | "line-through" | "overline"'
            prop_val = "underline"
            anim_from, anim_to = "underline", "line-through"
        elif prop == "textDecorationColor":
            options = ["#38bdf8", "#ec4899", "#10b981", "#f59e0b"]
            syntax = '<color>'
            prop_val = "#38bdf8"
            anim_from, anim_to = "#38bdf8", "#ec4899"
        elif prop == "textDecorationStyle":
            options = ["solid", "wavy", "dashed", "dotted", "double"]
            syntax = '"solid" | "wavy" | "dashed" | "dotted" | "double"'
            prop_val = "solid"
            anim_from, anim_to = "solid", "wavy"
        else: # textDecorationThickness
            options = ["2px", "4px", "8px", "12px"]
            syntax = '<length>'
            prop_val = "4px"
            anim_from, anim_to = "2px", "10px"

        demo_nodes = [{
            "tag": "div",
            "style": {"display": "flex", "flexDirection": "column", "alignItems": "center", "justifyContent": "center"},
            "children": [
                {
                    "tag": "h1",
                    "content": "DECORATED HEADLINE",
                    "style": {
                        "fontSize": "42px", "fontWeight": 900, "color": "#f8fafc",
                        "textDecoration": "underline", "textDecorationColor": "#38bdf8",
                        "textDecorationThickness": "4px", "textDecorationStyle": "solid",
                        prop: prop_val
                    },
                    "animations": [
                        {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {prop: {"from": anim_from, "to": anim_to}}},
                        {"trigger": "1.3s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {prop: {"from": anim_to, "to": anim_from}}}
                    ]
                },
                {"tag": "p", "content": f"Hardware-accelerated text decoration ({prop})", "style": {"fontSize": "18px", "color": "#94a3b8", "marginTop": "12px"}}
            ]
        }]

    elif prop.startswith("textStroke"):
        tagline = f"Renders outline stroke around text glyphs via {prop}."
        options = ["2px #38bdf8", "#ec4899", "4px", "1px"]
        syntax = f'"{prop}": <value>'
        demo_nodes = [{
            "tag": "div",
            "style": {"display": "flex", "flexDirection": "column", "alignItems": "center", "justifyContent": "center"},
            "children": [
                {
                    "tag": "h1",
                    "content": "STROKED GLYPHS",
                    "style": {
                        "fontSize": "60px", "fontWeight": 900, "color": "transparent",
                        "textStroke": "2px #38bdf8", "textStrokeColor": "#38bdf8",
                        prop: "4px" if "width" in prop.lower() else "#ec4899"
                    },
                    "animations": [
                        {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {
                            prop: {"from": "1px", "to": "6px"} if "width" in prop.lower() else {"from": "#38bdf8", "to": "#ec4899"}
                        }},
                        {"trigger": "1.3s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {
                            prop: {"from": "6px", "to": "1px"} if "width" in prop.lower() else {"from": "#ec4899", "to": "#38bdf8"}
                        }}
                    ]
                },
                {"tag": "p", "content": "Skia vector glyph contour outline renderer", "style": {"fontSize": "18px", "color": "#94a3b8", "marginTop": "10px"}}
            ]
        }]

    elif prop == "textShadow":
        tagline = "Applies glowing and drop shadows to text glyphs."
        options = ["0 2px 4px rgba(0,0,0,0.5)", "0 0 25px #38bdf8", "2px 2px 0px #ec4899"]
        syntax = '<offsetX> <offsetY> <blur> <color>'
        demo_nodes = [{
            "tag": "div",
            "style": {"display": "flex", "flexDirection": "column", "alignItems": "center", "justifyContent": "center"},
            "children": [
                {
                    "tag": "h1",
                    "content": "KINETIC GLOW TEXT",
                    "style": {"fontSize": "52px", "fontWeight": 900, "color": "#ffffff", "textShadow": "0 0 10px #38bdf8"},
                    "animations": [
                        {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"textShadow": {"from": "0 0 5px #38bdf8", "to": "0 0 35px #ec4899"}}},
                        {"trigger": "1.3s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"textShadow": {"from": "0 0 35px #ec4899", "to": "0 0 5px #38bdf8"}}}
                    ]
                },
                {"tag": "p", "content": "Smooth gaussian blur text shadow shader", "style": {"fontSize": "18px", "color": "#94a3b8", "marginTop": "10px"}}
            ]
        }]

    elif prop in ("letterSpacing", "wordSpacing"):
        tagline = f"Adjusts inter-character or inter-word spacing via {prop}."
        options = ["0px", "4px", "8px", "16px"]
        syntax = '<length>'
        demo_nodes = [{
            "tag": "div",
            "style": {
                "width": "640px", "padding": "32px", "backgroundColor": "#1e293b", "borderRadius": "16px",
                "border": "1px solid #334155", "display": "flex", "flexDirection": "column", "alignItems": "center"
            },
            "children": [
                {
                    "tag": "h1",
                    "content": "TYPOGRAPHY SPACING",
                    "style": {"fontSize": "38px", "fontWeight": 900, "color": "#38bdf8", prop: "0px"},
                    "animations": [
                        {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {prop: {"from": "0px", "to": "14px"}}},
                        {"trigger": "1.3s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {prop: {"from": "14px", "to": "0px"}}}
                    ]
                },
                {"tag": "p", "content": f"Demonstrating animated {prop} in HarfBuzz / Skia", "style": {"fontSize": "16px", "color": "#94a3b8", "marginTop": "10px"}}
            ]
        }]

    elif prop == "fontSize":
        tagline = "Specifies font size with fluid scalable typography."
        options = ["16px", "28px", "44px", "64px"]
        syntax = '<length>'
        demo_nodes = [{
            "tag": "div",
            "style": {"display": "flex", "flexDirection": "column", "alignItems": "center", "justifyContent": "center"},
            "children": [
                {
                    "tag": "h1",
                    "content": "Scalable Vector Typography",
                    "style": {"fontSize": "26px", "fontWeight": 900, "color": "#f8fafc"},
                    "animations": [
                        {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"fontSize": {"from": "24px", "to": "52px"}}},
                        {"trigger": "1.3s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"fontSize": {"from": "52px", "to": "24px"}}}
                    ]
                },
                {"tag": "p", "content": "Zero raster distortion at any resolution", "style": {"fontSize": "18px", "color": "#38bdf8", "marginTop": "12px"}}
            ]
        }]

    elif prop in ("lineHeight", "lineClamp", "maxLines"):
        tagline = f"Controls paragraph vertical metrics and clamping via {prop}."
        options = [1.2, 1.6, 2.0, 3]
        syntax = '<number> | <length>'
        demo_nodes = [{
            "tag": "div",
            "style": {"width": "620px", "padding": "24px", "backgroundColor": "#1e293b", "borderRadius": "16px"},
            "children": [
                {
                    "tag": "p",
                    "content": "High-performance GPU video rendering requires deterministic typography metrics, pixel-perfect baseline alignments, and rock-solid glyph shaping across every video frame.",
                    "style": {"fontSize": "22px", "color": "#f8fafc", "fontWeight": 600, prop: 1.4 if prop == "lineHeight" else 2},
                    "animations": [
                        {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {prop: {"from": 1.2, "to": 2.2} if prop == "lineHeight" else {"from": 1, "to": 3}}},
                        {"trigger": "1.3s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {prop: {"from": 2.2, "to": 1.2} if prop == "lineHeight" else {"from": 3, "to": 1}}}
                    ]
                }
            ]
        }]

    # 10. Transforms, 3D & Perspective
    elif prop == "transform":
        tagline = "Applies 2D and 3D affine matrix transformations."
        options = ["rotate(25deg)", "scale(1.2)", "translateX(60px)", "skewX(15deg)"]
        syntax = '"scale(s)" | "rotate(deg)" | "translate(x, y)"'
        demo_nodes = [{
            "tag": "div",
            "style": {
                "width": "420px", "height": "220px", "backgroundColor": "#8b5cf6", "borderRadius": "18px",
                "display": "flex", "flexDirection": "column", "justifyContent": "center", "alignItems": "center",
                "boxShadow": "0 20px 45px rgba(139, 92, 246, 0.4)", "transform": "scale(1)"
            },
            "animations": [
                {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"transform": {"from": "scale(0.8) rotate(-10deg)", "to": "scale(1.2) rotate(10deg)"}}},
                {"trigger": "1.3s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"transform": {"from": "scale(1.2) rotate(10deg)", "to": "scale(0.8) rotate(-10deg)"}}}
            ],
            "children": [
                {"tag": "h2", "content": "Transform Matrix", "style": {"fontSize": "28px", "fontWeight": 900, "color": "#ffffff"}},
                {"tag": "span", "content": "Scale & Rotate Interpolation", "style": {"fontSize": "16px", "color": "#ede9fe", "marginTop": "6px"}}
            ]
        }]

    elif prop.startswith("perspective") or prop in ("transformOrigin", "transformStyle", "backfaceVisibility"):
        tagline = f"Controls 3D perspective space and origin via {prop}."
        if prop == "backfaceVisibility":
            options = ["visible", "hidden"]
            syntax = '"visible" | "hidden"'
            prop_val = "hidden"
            anim_from, anim_to = "visible", "hidden"
        elif prop == "transformStyle":
            options = ["flat", "preserve-3d"]
            syntax = '"flat" | "preserve-3d"'
            prop_val = "preserve-3d"
            anim_from, anim_to = "flat", "preserve-3d"
        elif prop == "perspectiveOrigin":
            options = ["center", "top left", "bottom right", "50% 50%"]
            syntax = '<position>'
            prop_val = "center"
            anim_from, anim_to = "center", "top left"
        else: # perspective
            options = ["400px", "800px", "1200px", "none"]
            syntax = '<length> | "none"'
            prop_val = "600px"
            anim_from, anim_to = "400px", "1000px"

        demo_nodes = [{
            "tag": "div",
            "style": {
                "width": "440px", "height": "240px", "backgroundColor": "#312e81", "borderRadius": "18px",
                "display": "flex", "flexDirection": "column", "justifyContent": "center", "alignItems": "center",
                "boxShadow": "0 20px 45px rgba(49, 46, 129, 0.4)",
                "transform": "rotateY(30deg) rotateX(15deg)",
                prop: prop_val
            },
            "animations": [
                {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {prop: {"from": anim_from, "to": anim_to}}},
                {"trigger": "1.3s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {prop: {"from": anim_to, "to": anim_from}}}
            ],
            "children": [
                {"tag": "h2", "content": f"{prop}", "style": {"fontSize": "28px", "fontWeight": 900, "color": "#ffffff"}},
                {"tag": "span", "content": "Full 3D Perspective Projection", "style": {"fontSize": "16px", "color": "#a5b4fc", "marginTop": "6px"}}
            ]
        }]

    # 11. Visual FX, Filters, Shadows & Masks
    elif prop == "boxShadow":
        tagline = "Casts one or more blurred, offset drop shadows behind the box."
        options = ["0 10px 25px rgba(0,0,0,0.5)", "0 0 35px #6366f1", "inset 0 2px 6px #000"]
        syntax = '<offsetX> <offsetY> <blur> <spread> <color>'
        demo_nodes = [{
            "tag": "div",
            "style": {
                "width": "420px", "height": "220px", "backgroundColor": "#1e293b", "borderRadius": "16px",
                "border": "1px solid #334155", "display": "flex", "flexDirection": "column", "justifyContent": "center",
                "alignItems": "center", "boxShadow": "0 10px 25px rgba(0,0,0,0.4)"
            },
            "animations": [
                {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"boxShadow": {"from": "0 4px 10px rgba(0,0,0,0.3)", "to": "0 0 45px #6366f1"}}},
                {"trigger": "1.3s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"boxShadow": {"from": "0 0 45px #6366f1", "to": "0 4px 10px rgba(0,0,0,0.3)"}}}
            ],
            "children": [
                {"tag": "h2", "content": "Glow & Shadow FX", "style": {"fontSize": "28px", "fontWeight": 900, "color": "#ffffff"}},
                {"tag": "span", "content": "BoxShadow animating radius & color", "style": {"fontSize": "16px", "color": "#94a3b8", "marginTop": "6px"}}
            ]
        }]

    elif prop == "filter":
        tagline = "Applies graphical filters like blur, contrast, grayscale, and brightness."
        options = ["blur(8px)", "grayscale(100%)", "contrast(1.6)", "brightness(1.4)"]
        syntax = '"blur(px)" | "contrast(f)" | "grayscale(f)"'
        demo_nodes = [{
            "tag": "div",
            "style": {
                "width": "440px", "height": "240px", "backgroundColor": "#f43f5e", "borderRadius": "18px",
                "display": "flex", "flexDirection": "column", "justifyContent": "center", "alignItems": "center",
                "boxShadow": "0 20px 40px rgba(244, 63, 94, 0.4)", "filter": "blur(0px)"
            },
            "animations": [
                {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"filter": {"from": "blur(0px) contrast(1.0)", "to": "blur(8px) contrast(1.6)"}}},
                {"trigger": "1.3s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"filter": {"from": "blur(8px) contrast(1.6)", "to": "blur(0px) contrast(1.0)"}}}
            ],
            "children": [
                {"tag": "h2", "content": "Filter Engine", "style": {"fontSize": "30px", "fontWeight": 900, "color": "#ffffff"}},
                {"tag": "span", "content": "Live GPU/CPU Blur & Contrast", "style": {"fontSize": "16px", "color": "#fff1f2", "marginTop": "6px"}}
            ]
        }]

    elif prop == "backdropFilter":
        tagline = "Applies graphical blur & saturation filters behind translucent surfaces."
        options = ["blur(12px)", "saturate(180%)", "brightness(1.2)"]
        syntax = '"blur(px)" | "saturate(f)"'
        demo_nodes = [
            {
                "tag": "div",
                "style": {"width": "500px", "height": "280px", "position": "relative", "display": "flex", "alignItems": "center", "justifyContent": "center"},
                "children": [
                    {"tag": "div", "style": {"width": "180px", "height": "180px", "borderRadius": "90px", "backgroundColor": "#ec4899", "position": "absolute", "left": "40px"}},
                    {"tag": "div", "style": {"width": "180px", "height": "180px", "borderRadius": "90px", "backgroundColor": "#38bdf8", "position": "absolute", "right": "40px"}},
                    {
                        "tag": "div",
                        "style": {
                            "width": "420px", "height": "200px", "backgroundColor": "rgba(255, 255, 255, 0.15)",
                            "backdropFilter": "blur(6px)", "borderRadius": "18px", "border": "1px solid rgba(255, 255, 255, 0.3)",
                            "display": "flex", "flexDirection": "column", "justifyContent": "center", "alignItems": "center",
                            "zIndex": 10
                        },
                        "animations": [
                            {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"backdropFilter": {"from": "blur(2px)", "to": "blur(18px)"}}},
                            {"trigger": "1.3s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"backdropFilter": {"from": "blur(18px)", "to": "blur(2px)"}}}
                        ],
                        "children": [
                            {"tag": "h3", "content": "Glassmorphism Frosted Glass", "style": {"fontSize": "24px", "fontWeight": 800, "color": "#ffffff"}},
                            {"tag": "span", "content": "backdropFilter in Skia saveLayer", "style": {"fontSize": "15px", "color": "#f1f5f9", "marginTop": "6px"}}
                        ]
                    }
                ]
            }
        ]

    elif prop == "opacity":
        tagline = "Specifies transparency channel for the element and descendants."
        options = [1.0, 0.7, 0.3, 0.0]
        syntax = 'number (0.0 to 1.0)'
        demo_nodes = [{
            "tag": "div",
            "style": {
                "width": "460px", "height": "240px", "backgroundColor": "#ec4899", "borderRadius": "20px",
                "display": "flex", "flexDirection": "column", "justifyContent": "center", "alignItems": "center",
                "boxShadow": "0 20px 40px rgba(236, 72, 153, 0.4)", "opacity": 0.8
            },
            "animations": [
                {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"opacity": {"from": 0.15, "to": 1.0}}},
                {"trigger": "1.3s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"opacity": {"from": 1.0, "to": 0.15}}}
            ],
            "children": [
                {"tag": "h2", "content": "Alpha Transparency", "style": {"fontSize": "30px", "fontWeight": 900, "color": "#ffffff"}},
                {"tag": "span", "content": "Opacity mutating dynamically", "style": {"fontSize": "16px", "color": "#fdf2f8", "marginTop": "6px"}}
            ]
        }]

    elif prop.startswith("mask") or prop == "clipPath":
        tagline = f"Masks or clips geometry contours via {prop}."
        options = ["circle(50% at 50% 50%)", "inset(10% round 15px)", "linear-gradient(to right, black, transparent)"]
        syntax = f'"{prop}": <value>'
        demo_nodes = [{
            "tag": "div",
            "style": {
                "width": "440px", "height": "240px", "backgroundColor": "#f43f5e", "borderRadius": "18px",
                "display": "flex", "flexDirection": "column", "justifyContent": "center", "alignItems": "center",
                "boxShadow": "0 20px 40px rgba(244, 63, 94, 0.4)",
                "clipPath": "circle(40% at 50% 50%)"
            },
            "animations": [
                {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"clipPath": {"from": "circle(20% at 50% 50%)", "to": "circle(70% at 50% 50%)"}}},
                {"trigger": "1.3s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"clipPath": {"from": "circle(70% at 50% 50%)", "to": "circle(20% at 50% 50%)"}}}
            ],
            "children": [
                {"tag": "h2", "content": f"{prop}", "style": {"fontSize": "30px", "fontWeight": 900, "color": "#ffffff"}},
                {"tag": "span", "content": "Vector Stencil Clipping", "style": {"fontSize": "16px", "color": "#fff1f2", "marginTop": "6px"}}
            ]
        }]

    elif prop in ("mixBlendMode", "overflow"):
        tagline = f"Specifies blending and clipping modes via {prop}."
        options = ["normal", "multiply", "screen", "overlay"] if prop == "mixBlendMode" else ["hidden", "visible", "scroll"]
        syntax = f'"{prop}": <mode>'
        demo_nodes = [{
            "tag": "div",
            "style": {
                "width": "460px", "height": "240px", "backgroundColor": "#1e293b", "borderRadius": "18px",
                "display": "flex", "flexDirection": "column", "justifyContent": "center", "alignItems": "center",
                prop: "normal" if prop == "mixBlendMode" else "hidden"
            },
            "animations": [
                {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {prop: {"from": "normal", "to": "screen"} if prop == "mixBlendMode" else {"from": "hidden", "to": "visible"}}},
                {"trigger": "1.3s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {prop: {"from": "screen", "to": "normal"} if prop == "mixBlendMode" else {"from": "visible", "to": "hidden"}}}
            ],
            "children": [
                {"tag": "h2", "content": f"{prop}", "style": {"fontSize": "30px", "fontWeight": 900, "color": "#ffffff"}},
                {"tag": "span", "content": "Skia BlendMode & Clipping Engine", "style": {"fontSize": "16px", "color": "#f43f5e", "marginTop": "8px"}}
            ]
        }]

    # 12. Media, Tables & Everything else
    elif prop in ("objectFit", "objectPosition", "tableLayout", "borderCollapse", "borderSpacing", "captionSide"):
        tagline = f"Specifies media or tabular formatting via {prop}."
        options = ["cover", "contain", "auto", "separate", "12px", "top"]
        syntax = f'"{prop}": <value>'
        demo_nodes = [{
            "tag": "div",
            "style": {
                "width": "460px", "height": "240px", "backgroundColor": "#1e293b", "borderRadius": "16px",
                "border": "2px solid #38bdf8", "display": "flex", "flexDirection": "column",
                "justifyContent": "center", "alignItems": "center"
            },
            "animations": [
                {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"opacity": {"from": 0.4, "to": 1.0}}},
                {"trigger": "1.3s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"opacity": {"from": 1.0, "to": 0.4}}}
            ],
            "children": [
                {"tag": "h2", "content": f"{prop}", "style": {"fontSize": "28px", "fontWeight": 900, "color": "#ffffff"}},
                {"tag": "span", "content": "Media / Tabular Layout Parameter", "style": {"fontSize": "16px", "color": "#38bdf8", "marginTop": "8px"}}
            ]
        }]

    # General fallback for any remaining property
    else:
        tagline = f"Demonstrates the {prop} CSS style property."
        options = ["standard", "accent", "highlight", "active"]
        syntax = f'"{prop}": <value>'
        demo_nodes = [{
            "tag": "div",
            "style": {
                "width": "460px", "height": "240px", "backgroundColor": theme["card_bg"],
                "border": f"2px solid {theme['accent']}", "borderRadius": "16px", "display": "flex",
                "flexDirection": "column", "justifyContent": "center", "alignItems": "center",
                "boxShadow": f"0 15px 35px rgba(0,0,0,0.5)"
            },
            "animations": [
                {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"opacity": {"from": 0.3, "to": 1.0}}},
                {"trigger": "1.3s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"opacity": {"from": 1.0, "to": 0.3}}}
            ],
            "children": [
                {"tag": "h2", "content": f"{prop}", "style": {"fontSize": "32px", "fontWeight": 900, "color": "#ffffff"}},
                {"tag": "span", "content": "Full Native Rust Execution", "style": {"fontSize": "16px", "color": theme["accent"], "marginTop": "8px"}}
            ]
        }]

    stage = make_stage(options, demo_nodes, theme)
    header = build_header(prop, idx, total, tagline, theme)
    footer = build_footer(syntax, theme)

    scene_data = {
        "id": f"scene_{idx:03d}_{prop}",
        "duration": "2.5s",
        "background": theme["bg"],
        "nodes": [
            {
                "tag": "div",
                "style": {
                    "display": "flex", "flexDirection": "column", "width": "100%", "height": "100%",
                    "padding": "40px 60px", "justifyContent": "spaceBetween"
                },
                "children": [header, stage, footer]
            }
        ]
    }
    return scene_data

# ---------------------------------------------------------------------------
# Main Generation Execution
# ---------------------------------------------------------------------------
def main():
    print(f"==> Generating 139 modular CSS style scenes...")
    total = len(PROPERTIES)
    scene_refs = []

    for idx, prop in enumerate(PROPERTIES, start=1):
        filename = f"{idx:03d}_{prop}.json"
        filepath = os.path.join(SCENES_DIR, filename)
        scene = generate_scene_for_prop(prop, idx, total)

        with open(filepath, "w", encoding="utf-8") as f:
            json.dump(scene, f, indent=2)

        scene_refs.append({
            "$ref": f"./css-styles/scenes/{filename}"
        })
        if idx % 20 == 0 or idx == total:
            print(f"    [{idx:03d} / {total:03d}] Written {filename}")

    master_project = {
        "version": "1.0",
        "meta": {
            "title": "J2V Native Rust — CSS Styles Complete Showcase (139 Properties)",
            "width": 1920,
            "height": 1080,
            "fps": 30,
            "background": "#07090e"
        },
        "scenes": scene_refs
    }

    with open(MASTER_JSON, "w", encoding="utf-8") as f:
        json.dump(master_project, f, indent=2)

    print(f"\n✓ Successfully generated {total} scenes in {SCENES_DIR}")
    print(f"✓ Master project file created: {MASTER_JSON}")

if __name__ == "__main__":
    main()
