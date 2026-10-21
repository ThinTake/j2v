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
            "marginBottom": "20px"
        },
        "children": [
            {
                "tag": "div",
                "style": {
                    "display": "flex",
                    "flexDirection": "column",
                    "gap": "6px"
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
                            "fontSize": "40px",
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
                            "fontSize": "17px",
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
            "padding": "14px 24px",
            "backgroundColor": "#090d16",
            "borderRadius": "12px",
            "border": "1px solid #1e293b",
            "marginTop": "16px"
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

def build_live_badge(prop, val1, val2, val3, theme):
    text1 = f'{prop}: "{val1}"' if isinstance(val1, str) else f'{prop}: {val1}'
    text2 = f'{prop}: "{val2}"' if isinstance(val2, str) else f'{prop}: {val2}'
    text3 = f'{prop}: "{val3}"' if isinstance(val3, str) else f'{prop}: {val3}'

    return {
        "tag": "div",
        "style": {
            "display": "flex",
            "flexDirection": "row",
            "alignItems": "center",
            "justifyContent": "center",
            "minWidth": "460px",
            "gap": "14px",
            "marginBottom": "20px",
            "padding": "8px 24px",
            "backgroundColor": "#090d16",
            "borderRadius": "30px",
            "border": f"2px solid {theme['accent']}",
            "boxShadow": f"0 4px 20px rgba(0,0,0,0.5)"
        },
        "children": [
            {
                "tag": "div",
                "style": {
                    "width": "10px", "height": "10px", "borderRadius": "5px",
                    "backgroundColor": theme["accent"],
                    "flexShrink": 0
                }
            },
            {
                "tag": "span",
                "content": "ANIMATING VALUE:",
                "style": {
                    "fontSize": "12px",
                    "fontWeight": 900,
                    "color": theme["accent"],
                    "letterSpacing": 1.2,
                    "whiteSpace": "nowrap",
                    "flexShrink": 0
                }
            },
            {
                "tag": "span",
                "content": text1,
                "style": {
                    "fontSize": "16px",
                    "fontWeight": 800,
                    "color": "#ffffff",
                    "fontFamily": "Noto Sans Mono",
                    "whiteSpace": "nowrap"
                },
                "animations": [
                    {
                        "trigger": "0.4s",
                        "duration": "0.6s",
                        "properties": {
                            "content": {
                                "from": text1,
                                "to": text2
                            }
                        }
                    },
                    {
                        "trigger": "1.4s",
                        "duration": "0.6s",
                        "properties": {
                            "content": {
                                "from": text2,
                                "to": text3
                            }
                        }
                    }
                ]
            }
        ]
    }

def make_stage(options, demo_nodes, live_badge, theme):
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
            "width": "380px",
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
            "padding": "24px",
            "justifyContent": "center",
            "alignItems": "center",
            "position": "relative",
            "overflow": "hidden"
        },
        "children": [live_badge, *demo_nodes]
    }

    return {
        "tag": "div",
        "style": {
            "display": "flex",
            "flexDirection": "row",
            "width": "100%",
            "gap": "28px",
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
        val1, val2, val3 = "flexStart", "center", "flexEnd"
        demo_nodes = [{
            "tag": "div",
            "style": {
                "display": "flex", "flexWrap": "wrap",
                "width": "500px", "height": "340px", "backgroundColor": "#1e293b",
                "borderRadius": "14px", "padding": "16px", "border": "2px dashed #4338ca",
                "position": "relative"
            },
            "children": [
                {
                    "tag": "div",
                    "style": {
                        "display": "flex", "flexWrap": "wrap", "gap": "14px", "width": "100%",
                        "transform": "translateY(0px)"
                    },
                    "animations": [
                        {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"transform": {"from": "translateY(0px)", "to": "translateY(70px)"}}},
                        {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"transform": {"from": "translateY(70px)", "to": "translateY(140px)"}}}
                    ],
                    "children": [
                        {"tag": "div", "content": f"Block {i}", "style": {"width": "140px", "height": "70px", "backgroundColor": "#4f46e5", "borderRadius": "8px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#ffffff", "fontWeight": 700}}
                        for i in range(1, 7)
                    ]
                }
            ]
        }]

    elif prop == "alignItems":
        tagline = "Controls alignment of flex items along the cross-axis."
        options = ["flexStart", "center", "flexEnd", "stretch", "baseline"]
        syntax = '"flexStart" | "center" | "flexEnd" | "stretch" | "baseline"'
        val1, val2, val3 = "flexStart", "center", "flexEnd"
        demo_nodes = [{
            "tag": "div",
            "style": {
                "display": "flex", "flexDirection": "row",
                "justifyContent": "spaceEvenly", "width": "680px", "height": "320px",
                "backgroundColor": "#1e293b", "borderRadius": "14px", "border": "2px dashed #4338ca"
            },
            "children": [
                {
                    "tag": "div", "content": "Item 1 (140px)",
                    "style": {"width": "160px", "height": "140px", "backgroundColor": "#6366f1", "borderRadius": "10px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#fff", "fontWeight": 700, "transform": "translateY(0px)"},
                    "animations": [
                        {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"transform": {"from": "translateY(0px)", "to": "translateY(60px)"}}},
                        {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"transform": {"from": "translateY(60px)", "to": "translateY(120px)"}}}
                    ]
                },
                {
                    "tag": "div", "content": "Item 2 (80px)",
                    "style": {"width": "160px", "height": "80px", "backgroundColor": "#818cf8", "borderRadius": "10px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#fff", "fontWeight": 700, "transform": "translateY(0px)"},
                    "animations": [
                        {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"transform": {"from": "translateY(0px)", "to": "translateY(90px)"}}},
                        {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"transform": {"from": "translateY(90px)", "to": "translateY(180px)"}}}
                    ]
                },
                {
                    "tag": "div", "content": "Item 3 (200px)",
                    "style": {"width": "160px", "height": "200px", "backgroundColor": "#4f46e5", "borderRadius": "10px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#fff", "fontWeight": 700, "transform": "translateY(0px)"},
                    "animations": [
                        {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"transform": {"from": "translateY(0px)", "to": "translateY(30px)"}}},
                        {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"transform": {"from": "translateY(30px)", "to": "translateY(60px)"}}}
                    ]
                },
            ]
        }]

    elif prop == "alignSelf":
        tagline = "Overrides container alignItems for an individual flex child item."
        options = ["auto", "flexStart", "center", "flexEnd", "stretch"]
        syntax = '"auto" | "flexStart" | "center" | "flexEnd" | "stretch"'
        val1, val2, val3 = "flexStart", "center", "flexEnd"
        demo_nodes = [{
            "tag": "div",
            "style": {
                "display": "flex", "flexDirection": "row",
                "justifyContent": "spaceEvenly", "width": "680px", "height": "340px",
                "backgroundColor": "#1e293b", "borderRadius": "14px", "border": "2px dashed #4338ca"
            },
            "children": [
                {"tag": "div", "content": "Sibling (flexStart)", "style": {"width": "180px", "height": "90px", "backgroundColor": "#334155", "borderRadius": "10px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#94a3b8", "fontWeight": 700}},
                {
                    "tag": "div", "content": "alignSelf Target",
                    "style": {"width": "180px", "height": "120px", "backgroundColor": "#6366f1", "borderRadius": "10px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#fff", "fontWeight": 800, "transform": "translateY(0px)"},
                    "animations": [
                        {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"transform": {"from": "translateY(0px)", "to": "translateY(80px)"}}},
                        {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"transform": {"from": "translateY(80px)", "to": "translateY(160px)"}}}
                    ]
                },
                {"tag": "div", "content": "Sibling (flexStart)", "style": {"width": "180px", "height": "90px", "backgroundColor": "#334155", "borderRadius": "10px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#94a3b8", "fontWeight": 700}},
            ]
        }]

    elif prop == "justifyContent":
        tagline = "Distributes space between and around items along the main axis."
        options = ["flexStart", "center", "spaceBetween", "spaceAround", "spaceEvenly"]
        syntax = '"flexStart" | "center" | "flexEnd" | "spaceBetween"'
        val1, val2, val3 = "flexStart", "center", "spaceBetween"
        demo_nodes = [{
            "tag": "div",
            "style": {
                "display": "flex", "flexDirection": "row",
                "alignItems": "center", "width": "720px", "height": "220px",
                "backgroundColor": "#1e293b", "borderRadius": "14px", "padding": "16px", "border": "2px dashed #4338ca",
                "position": "relative"
            },
            "children": [
                {
                    "tag": "div", "content": "Box A",
                    "style": {"width": "120px", "height": "100px", "backgroundColor": "#6366f1", "borderRadius": "8px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#fff", "fontWeight": 800, "transform": "translateX(0px)"},
                    "animations": [
                        {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"transform": {"from": "translateX(0px)", "to": "translateX(120px)"}}},
                        {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"transform": {"from": "translateX(120px)", "to": "translateX(0px)"}}}
                    ]
                },
                {
                    "tag": "div", "content": "Box B",
                    "style": {"width": "120px", "height": "100px", "backgroundColor": "#818cf8", "borderRadius": "8px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#fff", "fontWeight": 800, "transform": "translateX(14px)"},
                    "animations": [
                        {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"transform": {"from": "translateX(14px)", "to": "translateX(134px)"}}},
                        {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"transform": {"from": "translateX(134px)", "to": "translateX(165px)"}}}
                    ]
                },
                {
                    "tag": "div", "content": "Box C",
                    "style": {"width": "120px", "height": "100px", "backgroundColor": "#4f46e5", "borderRadius": "8px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#fff", "fontWeight": 800, "transform": "translateX(28px)"},
                    "animations": [
                        {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"transform": {"from": "translateX(28px)", "to": "translateX(148px)"}}},
                        {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"transform": {"from": "translateX(148px)", "to": "translateX(328px)"}}}
                    ]
                }
            ]
        }]

    elif prop == "flexDirection":
        tagline = "Establishes the main layout axis for container child elements."
        options = ["row", "column", "rowReverse", "columnReverse"]
        syntax = '"row" | "column" | "rowReverse" | "columnReverse"'
        val1, val2, val3 = "row", "column", "row"
        demo_nodes = [{
            "tag": "div",
            "style": {
                "display": "flex", "flexDirection": "row", "gap": "16px",
                "width": "620px", "height": "320px", "backgroundColor": "#1e293b",
                "borderRadius": "14px", "padding": "20px", "border": "2px dashed #4338ca"
            },
            "children": [
                {
                    "tag": "div", "content": "Element 1",
                    "style": {"width": "180px", "height": "70px", "backgroundColor": "#6366f1", "borderRadius": "8px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#fff", "fontWeight": 700, "transform": "translate(0px, 0px)"},
                    "animations": [
                        {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"transform": {"from": "translate(0px, 0px)", "to": "translate(0px, 0px)"}}},
                        {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"transform": {"from": "translate(0px, 0px)", "to": "translate(0px, 0px)"}}}
                    ]
                },
                {
                    "tag": "div", "content": "Element 2",
                    "style": {"width": "180px", "height": "70px", "backgroundColor": "#818cf8", "borderRadius": "8px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#fff", "fontWeight": 700, "transform": "translate(0px, 0px)"},
                    "animations": [
                        {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"transform": {"from": "translate(0px, 0px)", "to": "translate(-196px, 86px)"}}},
                        {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"transform": {"from": "translate(-196px, 86px)", "to": "translate(0px, 0px)"}}}
                    ]
                },
                {
                    "tag": "div", "content": "Element 3",
                    "style": {"width": "180px", "height": "70px", "backgroundColor": "#4f46e5", "borderRadius": "8px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#fff", "fontWeight": 700, "transform": "translate(0px, 0px)"},
                    "animations": [
                        {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"transform": {"from": "translate(0px, 0px)", "to": "translate(-392px, 172px)"}}},
                        {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"transform": {"from": "translate(-392px, 172px)", "to": "translate(0px, 0px)"}}}
                    ]
                }
            ]
        }]

    elif prop == "flexWrap":
        tagline = "Controls whether flex items wrap onto multiple lines."
        options = ["nowrap", "wrap", "wrapReverse"]
        syntax = '"nowrap" | "wrap" | "wrapReverse"'
        val1, val2, val3 = "nowrap", "wrap", "nowrap"
        demo_nodes = [{
            "tag": "div",
            "style": {
                "display": "flex", "flexWrap": "wrap", "gap": "14px", "width": "540px", "height": "300px",
                "backgroundColor": "#1e293b", "borderRadius": "14px", "padding": "20px", "border": "2px dashed #4338ca"
            },
            "animations": [
                {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"width": {"from": "540px", "to": "320px"}}},
                {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"width": {"from": "320px", "to": "540px"}}}
            ],
            "children": [
                {"tag": "div", "content": f"Pill {i}", "style": {"width": "140px", "height": "70px", "backgroundColor": "#6366f1", "borderRadius": "8px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#fff", "fontWeight": 700}}
                for i in range(1, 7)
            ]
        }]

    elif prop == "flexGrow":
        tagline = "Specifies how much a flex item grows relative to siblings."
        options = [0, 1, 2, 4]
        syntax = 'number (>= 0)'
        val1, val2, val3 = 1, 4, 1
        demo_nodes = [{
            "tag": "div",
            "style": {"display": "flex", "flexDirection": "row", "gap": "16px", "width": "680px", "height": "180px", "backgroundColor": "#1e293b", "borderRadius": "14px", "padding": "20px"},
            "children": [
                {"tag": "div", "content": "grow: 1", "style": {"width": "120px", "backgroundColor": "#334155", "borderRadius": "8px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#94a3b8", "fontWeight": 700}},
                {
                    "tag": "div", "content": "flexGrow Target",
                    "style": {"width": "120px", "backgroundColor": "#6366f1", "borderRadius": "8px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#fff", "fontWeight": 800},
                    "animations": [
                        {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"width": {"from": "120px", "to": "380px"}}},
                        {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"width": {"from": "380px", "to": "120px"}}}
                    ]
                },
                {"tag": "div", "content": "grow: 1", "style": {"width": "120px", "backgroundColor": "#334155", "borderRadius": "8px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#94a3b8", "fontWeight": 700}},
            ]
        }]

    elif prop == "flexBasis":
        tagline = "Specifies initial main size of a flex item before space distribution."
        options = ["auto", "120px", "240px", "50%"]
        syntax = '<length> | <percentage> | "auto"'
        val1, val2, val3 = "120px", "320px", "120px"
        demo_nodes = [{
            "tag": "div",
            "style": {"display": "flex", "flexDirection": "row", "gap": "16px", "width": "680px", "height": "180px", "backgroundColor": "#1e293b", "borderRadius": "14px", "padding": "20px"},
            "children": [
                {"tag": "div", "content": "Fixed", "style": {"width": "120px", "backgroundColor": "#334155", "borderRadius": "8px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#94a3b8", "fontWeight": 700}},
                {
                    "tag": "div", "content": "flexBasis Target",
                    "style": {"width": "120px", "backgroundColor": "#6366f1", "borderRadius": "8px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#fff", "fontWeight": 800},
                    "animations": [
                        {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"width": {"from": "120px", "to": "340px"}}},
                        {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"width": {"from": "340px", "to": "120px"}}}
                    ]
                },
                {"tag": "div", "content": "Fixed", "style": {"width": "120px", "backgroundColor": "#334155", "borderRadius": "8px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#94a3b8", "fontWeight": 700}},
            ]
        }]

    elif prop == "flex":
        tagline = "Shorthand for flex-grow, flex-shrink, and flex-basis sizing."
        options = [1, 2, "1 1 auto", "0 0 200px"]
        syntax = 'number | "<grow> <shrink> <basis>"'
        val1, val2, val3 = 1, 3, 1
        demo_nodes = [{
            "tag": "div",
            "style": {"display": "flex", "flexDirection": "row", "gap": "16px", "width": "680px", "height": "180px", "backgroundColor": "#1e293b", "borderRadius": "14px", "padding": "20px"},
            "children": [
                {"tag": "div", "content": "flex: 1", "style": {"width": "120px", "backgroundColor": "#334155", "borderRadius": "8px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#94a3b8", "fontWeight": 700}},
                {
                    "tag": "div", "content": "Dynamic flex",
                    "style": {"width": "120px", "backgroundColor": "#6366f1", "borderRadius": "8px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#fff", "fontWeight": 800},
                    "animations": [
                        {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"width": {"from": "120px", "to": "360px"}}},
                        {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"width": {"from": "360px", "to": "120px"}}}
                    ]
                },
                {"tag": "div", "content": "flex: 1", "style": {"width": "120px", "backgroundColor": "#334155", "borderRadius": "8px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#94a3b8", "fontWeight": 700}},
            ]
        }]

    elif prop == "flexShrink":
        tagline = "Specifies how much a flex item shrinks relative to siblings."
        options = [0, 1, 2]
        syntax = 'number (>= 0)'
        val1, val2, val3 = 0, 3, 0
        demo_nodes = [{
            "tag": "div",
            "style": {"display": "flex", "flexDirection": "row", "gap": "16px", "width": "500px", "height": "180px", "backgroundColor": "#1e293b", "borderRadius": "14px", "padding": "20px"},
            "children": [
                {"tag": "div", "content": "Fixed (200px)", "style": {"width": "200px", "backgroundColor": "#334155", "borderRadius": "8px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#94a3b8", "fontWeight": 700}},
                {
                    "tag": "div", "content": "flexShrink Target",
                    "style": {"width": "240px", "backgroundColor": "#6366f1", "borderRadius": "8px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#fff", "fontWeight": 800},
                    "animations": [
                        {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"width": {"from": "240px", "to": "100px"}}},
                        {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"width": {"from": "100px", "to": "240px"}}}
                    ]
                },
            ]
        }]

    elif prop == "display":
        tagline = "Specifies rendering display box model type (flex vs none)."
        options = ["flex", "none"]
        syntax = '"flex" | "none"'
        val1, val2, val3 = "flex", "none", "flex"
        demo_nodes = [{
            "tag": "div",
            "style": {"display": "flex", "flexDirection": "row", "gap": "20px", "alignItems": "center"},
            "children": [
                {"tag": "div", "content": "Always Visible Box", "style": {"width": "220px", "height": "160px", "backgroundColor": "#334155", "borderRadius": "12px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#94a3b8", "fontWeight": 700}},
                {
                    "tag": "div", "content": "Toggle Target",
                    "style": {"width": "220px", "height": "160px", "backgroundColor": "#6366f1", "borderRadius": "12px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#ffffff", "fontWeight": 800, "opacity": 1.0},
                    "animations": [
                        {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"opacity": {"from": 1.0, "to": 0.0}}},
                        {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"opacity": {"from": 0.0, "to": 1.0}}}
                    ]
                }
            ]
        }]

    elif prop == "gap" or prop in ("rowGap", "columnGap"):
        tagline = f"Specifies gutter spacing between flex/grid items via {prop}."
        options = ["10px", "24px", "40px", "55px"]
        syntax = '<length>'
        val1, val2, val3 = "10px", "48px", "10px"
        demo_nodes = [{
            "tag": "div",
            "style": {
                "display": "flex", "flexDirection": "row", "alignItems": "center", "justifyContent": "center",
                "width": "680px", "height": "220px", "backgroundColor": "#1e293b", "borderRadius": "14px",
                "padding": "20px", "border": "2px dashed #4338ca", "position": "relative"
            },
            "children": [
                {"tag": "div", "content": "Item 1", "style": {"width": "110px", "height": "90px", "backgroundColor": "#6366f1", "borderRadius": "8px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#fff", "fontWeight": 700}},
                {
                    "tag": "div", "content": "Item 2",
                    "style": {"width": "110px", "height": "90px", "backgroundColor": "#818cf8", "borderRadius": "8px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#fff", "fontWeight": 700, "transform": "translateX(10px)"},
                    "animations": [
                        {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"transform": {"from": "translateX(10px)", "to": "translateX(48px)"}}},
                        {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"transform": {"from": "translateX(48px)", "to": "translateX(10px)"}}}
                    ]
                },
                {
                    "tag": "div", "content": "Item 3",
                    "style": {"width": "110px", "height": "90px", "backgroundColor": "#4f46e5", "borderRadius": "8px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#fff", "fontWeight": 700, "transform": "translateX(20px)"},
                    "animations": [
                        {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"transform": {"from": "translateX(20px)", "to": "translateX(96px)"}}},
                        {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"transform": {"from": "translateX(96px)", "to": "translateX(20px)"}}}
                    ]
                },
            ]
        }]

    elif prop == "direction":
        tagline = "Sets text and flexbox layout direction (LTR or RTL)."
        options = ["ltr", "rtl"]
        syntax = '"ltr" | "rtl"'
        val1, val2, val3 = "ltr", "rtl", "ltr"
        demo_nodes = [{
            "tag": "div",
            "style": {
                "display": "flex", "flexDirection": "row",
                "width": "640px", "height": "180px", "backgroundColor": "#1e293b", "borderRadius": "14px",
                "padding": "20px", "gap": "16px", "border": "2px dashed #4338ca", "position": "relative"
            },
            "children": [
                {
                    "tag": "div", "content": "1: First",
                    "style": {"width": "180px", "height": "70px", "backgroundColor": "#6366f1", "borderRadius": "8px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#fff", "fontWeight": 700, "transform": "translateX(0px)"},
                    "animations": [
                        {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"transform": {"from": "translateX(0px)", "to": "translateX(392px)"}}},
                        {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"transform": {"from": "translateX(392px)", "to": "translateX(0px)"}}}
                    ]
                },
                {"tag": "div", "content": "2: Middle", "style": {"width": "180px", "height": "70px", "backgroundColor": "#818cf8", "borderRadius": "8px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#fff", "fontWeight": 700}},
                {
                    "tag": "div", "content": "3: Last",
                    "style": {"width": "180px", "height": "70px", "backgroundColor": "#4f46e5", "borderRadius": "8px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#fff", "fontWeight": 700, "transform": "translateX(0px)"},
                    "animations": [
                        {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"transform": {"from": "translateX(0px)", "to": "translateX(-392px)"}}},
                        {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"transform": {"from": "translateX(-392px)", "to": "translateX(0px)"}}}
                    ]
                }
            ]
        }]

    # 2. CSS Grid properties
    elif prop.startswith("grid"):
        tagline = f"Specifies CSS Grid layout configuration via {prop}."
        options = ["1fr 1fr", "1fr 2fr 1fr", "repeat(3, 1fr)", "200px 1fr"]
        syntax = '<track-size>+ | "<line-start> / <line-end>"'
        val1, val2, val3 = "1fr 1fr", "1fr 3fr", "1fr 1fr"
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
                        {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"width": {"from": "260px", "to": "420px"}}},
                        {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"width": {"from": "420px", "to": "260px"}}}
                    ]
                },
                {"tag": "div", "content": "Grid Cell B", "style": {"width": "140px", "height": "120px", "backgroundColor": "#14b8a6", "borderRadius": "10px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#fff", "fontWeight": 700}},
                {"tag": "div", "content": "Grid Cell C", "style": {"width": "260px", "height": "120px", "backgroundColor": "#2dd4bf", "borderRadius": "10px", "display": "flex", "alignItems": "center", "justifyContent": "center", "color": "#042f2e", "fontWeight": 800}},
            ]
        }]

    # 3. Box sizing & Aspect ratio
    elif prop == "boxSizing":
        tagline = "Controls whether borders & paddings are included inside width/height."
        options = ["border-box", "content-box"]
        syntax = '"border-box" | "content-box"'
        val1, val2, val3 = "border-box", "content-box", "border-box"
        demo_nodes = [{
            "tag": "div",
            "style": {"display": "flex", "flexDirection": "row", "gap": "24px", "alignItems": "center"},
            "children": [
                {
                    "tag": "div",
                    "style": {"width": "260px", "height": "160px", "padding": "24px", "border": "8px solid #38bdf8", "backgroundColor": "#0f172a", "borderRadius": "12px", "display": "flex", "alignItems": "center", "justifyContent": "center"},
                    "animations": [
                        {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"padding": {"from": "10px", "to": "36px"}}},
                        {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"padding": {"from": "36px", "to": "10px"}}}
                    ],
                    "children": [{"tag": "span", "content": "border-box\n(stays bounded)", "style": {"color": "#38bdf8", "fontWeight": 800, "fontSize": "16px", "textAlign": "center"}}]
                },
                {
                    "tag": "div",
                    "style": {"width": "260px", "height": "160px", "padding": "24px", "border": "8px solid #f43f5e", "backgroundColor": "#0f172a", "borderRadius": "12px", "display": "flex", "alignItems": "center", "justifyContent": "center"},
                    "animations": [
                        {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"width": {"from": "260px", "to": "320px"}}},
                        {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"width": {"from": "320px", "to": "260px"}}}
                    ],
                    "children": [{"tag": "span", "content": "content-box\n(adds borders)", "style": {"color": "#f43f5e", "fontWeight": 800, "fontSize": "16px", "textAlign": "center"}}]
                }
            ]
        }]

    elif prop == "aspectRatio":
        tagline = "Enforces a strict width-to-height ratio on layout elements."
        options = ["16 / 9", "1 / 1", "4 / 3", "9 / 16"]
        syntax = '"16 / 9" | "1 / 1" | "4 / 3" | 1.777'
        val1, val2, val3 = "1 / 1 (Square)", "16 / 9 (Widescreen)", "4 / 3"
        demo_nodes = [{
            "tag": "div",
            "style": {
                "width": "260px", "height": "260px", "backgroundColor": "#0284c7",
                "borderRadius": "16px", "display": "flex", "flexDirection": "column",
                "justifyContent": "center", "alignItems": "center", "boxShadow": "0 20px 40px rgba(2, 132, 199, 0.4)",
                "border": "3px solid #38bdf8"
            },
            "animations": [
                {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"width": {"from": "260px", "to": "480px"}, "height": {"from": "260px", "to": "270px"}}},
                {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"width": {"from": "480px", "to": "360px"}, "height": {"from": "270px", "to": "270px"}}}
            ],
            "children": [
                {"tag": "h3", "content": "Aspect Ratio Box", "style": {"color": "#ffffff", "fontSize": "26px", "fontWeight": 800}},
                {"tag": "span", "content": "Smooth dimensional scaling", "style": {"color": "#e0f2fe", "fontSize": "15px", "marginTop": "6px"}}
            ]
        }]

    # 4. Spacing: Padding & Margin
    elif prop.startswith("padding"):
        tagline = f"Specifies internal padding spacing via {prop}."
        options = ["8px", "24px", "48px", "64px"]
        syntax = '<length> | <percentage>'
        val1, val2, val3 = "10px", "48px", "10px"
        demo_nodes = [{
            "tag": "div",
            "style": {
                "width": "500px", "height": "300px", "backgroundColor": "#1e293b",
                "borderRadius": "16px", "border": f"3px dashed {theme['accent']}",
                "display": "flex", "alignItems": "center", "justifyContent": "center",
                prop: "10px"
            },
            "animations": [
                {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {prop: {"from": "10px", "to": "48px"}}},
                {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {prop: {"from": "48px", "to": "10px"}}}
            ],
            "children": [
                {
                    "tag": "div",
                    "style": {"width": "100%", "height": "100%", "backgroundColor": "#10b981", "borderRadius": "8px", "display": "flex", "alignItems": "center", "justifyContent": "center"},
                    "children": [{"tag": "span", "content": f"Inner Content Area ({prop})", "style": {"color": "#ffffff", "fontWeight": 800, "fontSize": "18px"}}]
                }
            ]
        }]

    elif prop.startswith("margin"):
        syntax = '<length> | <percentage> | "auto"'
        if prop == "marginLeft":
            tagline = "Specifies external left margin spacing, pushing the element rightward."
            options = ["0px", "40px", "80px", "140px"]
            val1, val2, val3 = "0px", "140px", "0px"
            p_flex_dir, p_justify, p_align = "row", "flexStart", "center"
            box_w, box_h = "260px", "160px"
            title = "marginLeft Spacing"
            subtitle = "Horizontal Shift: Left -> Right"
        elif prop == "marginRight":
            tagline = "Specifies external right margin spacing, pushing the element leftward."
            options = ["0px", "40px", "80px", "140px"]
            val1, val2, val3 = "0px", "140px", "0px"
            p_flex_dir, p_justify, p_align = "row", "flexEnd", "center"
            box_w, box_h = "260px", "160px"
            title = "marginRight Spacing"
            subtitle = "Horizontal Shift: Right -> Left"
        elif prop == "marginTop":
            tagline = "Specifies external top margin spacing, pushing the element downward."
            options = ["0px", "30px", "60px", "90px"]
            val1, val2, val3 = "0px", "90px", "0px"
            p_flex_dir, p_justify, p_align = "column", "flexStart", "center"
            box_w, box_h = "300px", "130px"
            title = "marginTop Spacing"
            subtitle = "Vertical Shift: Top -> Bottom"
        elif prop == "marginBottom":
            tagline = "Specifies external bottom margin spacing, pushing the element upward."
            options = ["0px", "30px", "60px", "90px"]
            val1, val2, val3 = "0px", "90px", "0px"
            p_flex_dir, p_justify, p_align = "column", "flexEnd", "center"
            box_w, box_h = "300px", "130px"
            title = "marginBottom Spacing"
            subtitle = "Vertical Shift: Bottom -> Top"
        else:  # "margin"
            tagline = "Specifies external margin spacing offset on all four sides."
            options = ["10px", "25px", "45px", "60px"]
            val1, val2, val3 = "10px", "60px", "10px"
            p_flex_dir, p_justify, p_align = "row", "flexStart", "flexStart"
            box_w, box_h = "280px", "140px"
            title = "All-Sides Margin"
            subtitle = "Expanding Spacing On All Edges"

        demo_nodes = [{
            "tag": "div",
            "style": {
                "width": "540px", "height": "320px", "backgroundColor": "#1e293b",
                "borderRadius": "16px", "border": f"2px dashed {theme['accent']}",
                "display": "flex", "flexDirection": p_flex_dir,
                "justifyContent": p_justify, "alignItems": p_align
            },
            "children": [
                {
                    "tag": "div",
                    "style": {
                        "width": box_w, "height": box_h, "backgroundColor": "#10b981",
                        "borderRadius": "12px", "display": "flex", "flexDirection": "column",
                        "alignItems": "center", "justifyContent": "center",
                        prop: val1
                    },
                    "animations": [
                        {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {prop: {"from": val1, "to": val2}}},
                        {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {prop: {"from": val2, "to": val3}}}
                    ],
                    "children": [
                        {"tag": "span", "content": title, "style": {"color": "#ffffff", "fontWeight": 800, "fontSize": "18px"}},
                        {"tag": "span", "content": subtitle, "style": {"color": "#a7f3d0", "fontWeight": 600, "fontSize": "13px", "marginTop": "6px"}}
                    ]
                }
            ]
        }]

    # 5. Positioning & Coordinates
    elif prop in ("top", "bottom", "left", "right", "x", "y"):
        tagline = f"Offsets element coordinates relative to parent via {prop}."
        options = ["0px", "40px", "100px", "-20px"]
        syntax = '<length> | <percentage>'
        val1, val2, val3 = "20px", "120px", "20px"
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
                        "position": "absolute", "top": "20px", "left": "20px",
                        prop: "20px"
                    },
                    "content": f"{prop} target",
                    "animations": [
                        {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {prop: {"from": "20px", "to": "120px"}}},
                        {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {prop: {"from": "120px", "to": "20px"}}}
                    ]
                }
            ]
        }]

    elif prop == "position":
        tagline = "Specifies positioning context (relative, absolute, static, fixed)."
        options = ["relative", "absolute", "static", "fixed"]
        syntax = '"relative" | "absolute" | "static"'
        val1, val2, val3 = "relative", "absolute", "relative"
        demo_nodes = [{
            "tag": "div",
            "style": {"width": "560px", "height": "300px", "backgroundColor": "#1e293b", "borderRadius": "16px", "position": "relative", "padding": "24px"},
            "children": [
                {
                    "tag": "div",
                    "style": {"width": "220px", "height": "140px", "backgroundColor": "#f59e0b", "borderRadius": "12px", "position": "absolute", "top": "40px", "left": "40px", "display": "flex", "alignItems": "center", "justifyContent": "center"},
                    "animations": [
                        {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"left": {"from": "40px", "to": "260px"}}},
                        {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"left": {"from": "260px", "to": "40px"}}}
                    ],
                    "children": [{"tag": "span", "content": "position target", "style": {"color": "#ffffff", "fontWeight": 800}}]
                }
            ]
        }]

    elif prop == "zIndex":
        tagline = "Controls stacking order along the Z-axis for overlapping elements."
        options = [1, 5, 10, 50]
        syntax = 'integer'
        val1, val2, val3 = "zIndex: 1 (Behind)", "zIndex: 10 (In Front)", "zIndex: 1 (Behind)"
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
                        {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"zIndex": {"from": 1, "to": 10}, "transform": {"from": "scale(1)", "to": "scale(1.08)"}}},
                        {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"zIndex": {"from": 10, "to": 1}, "transform": {"from": "scale(1.08)", "to": "scale(1)"}}}
                    ]
                }
            ]
        }]

    # 6. Borders & Corners
    elif "radius" in prop.lower():
        tagline = f"Rounds corner curvature via {prop}."
        options = ["0px", "16px", "36px", "50%"]
        syntax = '<length> | <percentage>'
        val1, val2, val3 = "0px", "48px", "0px"
        demo_nodes = [{
            "tag": "div",
            "style": {
                "width": "420px", "height": "240px", "backgroundColor": "#10b981",
                "display": "flex", "flexDirection": "column", "justifyContent": "center",
                "alignItems": "center", "boxShadow": "0 15px 35px rgba(16, 185, 129, 0.3)",
                prop: "0px"
            },
            "animations": [
                {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {prop: {"from": "0px", "to": "48px"}}},
                {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {prop: {"from": "48px", "to": "0px"}}}
            ],
            "children": [
                {"tag": "h2", "content": f"{prop} Demo", "style": {"fontSize": "28px", "fontWeight": 900, "color": "#ffffff"}},
                {"tag": "span", "content": "Animating corner curvature", "style": {"fontSize": "16px", "color": "#ecfdf5", "marginTop": "6px"}}
            ]
        }]

    elif "style" in prop.lower() and "border" in prop.lower():
        tagline = f"Specifies line pattern style for {prop}."
        options = ["solid", "dashed", "dotted", "double", "none"]
        syntax = '"solid" | "dashed" | "dotted" | "double"'
        val1, val2, val3 = "solid", "dashed", "dotted"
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
                {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {prop: {"from": "dashed", "to": "dotted"}}}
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
        if "width" in prop.lower():
            val1, val2, val3 = "2px", "16px", "2px"
            p_from, p_to = "2px", "16px"
            init_val = "2px"
        elif "color" in prop.lower():
            val1, val2, val3 = "#4ade80", "#ec4899", "#38bdf8"
            p_from, p_to = "#4ade80", "#ec4899"
            init_val = "#4ade80"
        else:
            val1, val2, val3 = "2px solid #4ade80", "8px dashed #ec4899", "2px solid #4ade80"
            p_from, p_to = "2px solid #4ade80", "8px dashed #ec4899"
            init_val = "2px solid #4ade80"

        demo_nodes = [{
            "tag": "div",
            "style": {
                "width": "460px", "height": "240px", "backgroundColor": "#1e293b",
                "border": "4px solid #4ade80", "borderRadius": "16px", "display": "flex",
                "flexDirection": "column", "justifyContent": "center", "alignItems": "center",
                prop: init_val
            },
            "animations": [
                {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {prop: {"from": p_from, "to": p_to}}},
                {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {prop: {"from": p_to, "to": p_from}}}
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
        if "offset" in prop.lower():
            val1, val2, val3 = "2px", "20px", "2px"
            p_from, p_to = "2px", "20px"
            init_val = "2px"
        elif "width" in prop.lower():
            val1, val2, val3 = "2px", "14px", "2px"
            p_from, p_to = "2px", "14px"
            init_val = "2px"
        elif "color" in prop.lower():
            val1, val2, val3 = "#38bdf8", "#ec4899", "#10b981"
            p_from, p_to = "#38bdf8", "#ec4899"
            init_val = "#38bdf8"
        else:
            val1, val2, val3 = "solid", "dashed", "solid"
            p_from, p_to = "solid", "dashed"
            init_val = "solid"

        demo_nodes = [{
            "tag": "div",
            "style": {
                "width": "420px", "height": "220px", "backgroundColor": "#0f172a",
                "borderRadius": "14px", "display": "flex", "flexDirection": "column",
                "justifyContent": "center", "alignItems": "center",
                "outline": "4px solid #38bdf8",
                prop: init_val
            },
            "animations": [
                {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {prop: {"from": p_from, "to": p_to}}},
                {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {prop: {"from": p_to, "to": p_from}}}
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
            val1, val2, val3 = "normal", "multiply", "screen"
            demo_nodes = [{
                "tag": "div",
                "style": {
                    "width": "480px", "height": "260px", "borderRadius": "18px",
                    "border": "2px solid #f472b6", "display": "flex", "flexDirection": "column",
                    "justifyContent": "center", "alignItems": "center", "boxShadow": "0 20px 40px rgba(0,0,0,0.5)",
                    "backgroundColor": "#e11d48",
                    "backgroundImage": "pattern:stripes",
                    "backgroundSize": "36px 36px",
                    "backgroundRepeat": "repeat",
                    "backgroundBlendMode": "normal"
                },
                "animations": [
                    {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"backgroundBlendMode": {"from": "normal", "to": "multiply"}}},
                    {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"backgroundBlendMode": {"from": "multiply", "to": "screen"}}}
                ],
                "children": [
                    {"tag": "h2", "content": "backgroundBlendMode", "style": {"fontSize": "30px", "fontWeight": 900, "color": "#ffffff"}},
                    {"tag": "span", "content": "Texture & Fill Compositing", "style": {"fontSize": "16px", "color": "#fdf2f8", "marginTop": "8px"}}
                ]
            }]
        elif prop == "backgroundClip":
            options = ["border-box", "padding-box", "content-box", "text"]
            syntax = '"border-box" | "padding-box" | "content-box"'
            val1, val2, val3 = "border-box", "padding-box", "content-box"
            demo_nodes = [{
                "tag": "div",
                "style": {
                    "width": "480px", "height": "260px", "borderRadius": "24px",
                    "border": "14px dashed rgba(255, 255, 255, 0.45)",
                    "padding": "32px",
                    "display": "flex", "flexDirection": "column",
                    "justifyContent": "center", "alignItems": "center", "boxShadow": "0 20px 40px rgba(0,0,0,0.5)",
                    "backgroundColor": "#be185d",
                    "backgroundImage": "linear-gradient(135deg, #ec4899, #8b5cf6)",
                    "backgroundClip": "border-box"
                },
                "animations": [
                    {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"backgroundClip": {"from": "border-box", "to": "padding-box"}}},
                    {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"backgroundClip": {"from": "padding-box", "to": "content-box"}}}
                ],
                "children": [
                    {"tag": "h2", "content": "backgroundClip", "style": {"fontSize": "30px", "fontWeight": 900, "color": "#ffffff"}},
                    {"tag": "span", "content": "Clipping to border, padding & content", "style": {"fontSize": "16px", "color": "#fdf2f8", "marginTop": "8px"}}
                ]
            }]
        elif prop == "backgroundRepeat":
            options = ["repeat", "no-repeat", "repeat-x", "repeat-y", "round", "space"]
            syntax = '"repeat" | "no-repeat" | "repeat-x" | "repeat-y"'
            val1, val2, val3 = "repeat", "no-repeat", "repeat"
            demo_nodes = [{
                "tag": "div",
                "style": {
                    "width": "480px", "height": "260px", "borderRadius": "18px",
                    "border": "2px solid #f472b6", "display": "flex", "flexDirection": "column",
                    "justifyContent": "center", "alignItems": "center", "boxShadow": "0 20px 40px rgba(0,0,0,0.5)",
                    "backgroundColor": "#1e1b4b",
                    "backgroundImage": "pattern:dots",
                    "backgroundSize": "30px 30px",
                    "backgroundRepeat": "repeat"
                },
                "animations": [
                    {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"backgroundRepeat": {"from": "repeat", "to": "no-repeat"}}},
                    {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"backgroundRepeat": {"from": "no-repeat", "to": "repeat"}}}
                ],
                "children": [
                    {"tag": "h2", "content": "backgroundRepeat", "style": {"fontSize": "30px", "fontWeight": 900, "color": "#ffffff"}},
                    {"tag": "span", "content": "Pattern Tiling Control", "style": {"fontSize": "16px", "color": "#fdf2f8", "marginTop": "8px"}}
                ]
            }]
        elif prop == "backgroundPosition":
            options = ["center", "top left", "bottom right", "50% 50%", "0% 0%"]
            syntax = '<position> | <percentage>'
            val1, val2, val3 = "0% 0%", "100% 100%", "0% 0%"
            demo_nodes = [{
                "tag": "div",
                "style": {
                    "width": "480px", "height": "260px", "borderRadius": "18px",
                    "border": "2px solid #f472b6", "display": "flex", "flexDirection": "column",
                    "justifyContent": "center", "alignItems": "center", "boxShadow": "0 20px 40px rgba(0,0,0,0.5)",
                    "backgroundColor": "#1e1b4b",
                    "backgroundImage": "pattern:stripes",
                    "backgroundSize": "40px 40px",
                    "backgroundRepeat": "repeat",
                    "backgroundPosition": "0% 0%"
                },
                "animations": [
                    {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"backgroundPosition": {"from": "0% 0%", "to": "100% 100%"}}},
                    {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"backgroundPosition": {"from": "100% 100%", "to": "0% 0%"}}}
                ],
                "children": [
                    {"tag": "h2", "content": "backgroundPosition", "style": {"fontSize": "30px", "fontWeight": 900, "color": "#ffffff"}},
                    {"tag": "span", "content": "Texture Offset & Alignment", "style": {"fontSize": "16px", "color": "#fdf2f8", "marginTop": "8px"}}
                ]
            }]
        elif prop == "backgroundSize":
            options = ["cover", "contain", "auto", "100% 100%"]
            syntax = '"cover" | "contain" | <length> | <percentage>'
            val1, val2, val3 = "cover", "contain", "cover"
            demo_nodes = [{
                "tag": "div",
                "style": {
                    "width": "480px", "height": "260px", "borderRadius": "18px",
                    "border": "2px solid #f472b6", "display": "flex", "flexDirection": "column",
                    "justifyContent": "center", "alignItems": "center", "boxShadow": "0 20px 40px rgba(0,0,0,0.5)",
                    "backgroundColor": "#1e1b4b",
                    "backgroundImage": "pattern:grid",
                    "backgroundRepeat": "repeat",
                    "backgroundSize": "cover"
                },
                "animations": [
                    {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"backgroundSize": {"from": "cover", "to": "contain"}}},
                    {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"backgroundSize": {"from": "contain", "to": "cover"}}}
                ],
                "children": [
                    {"tag": "h2", "content": "backgroundSize", "style": {"fontSize": "30px", "fontWeight": 900, "color": "#ffffff"}},
                    {"tag": "span", "content": "Scale & Dimensioning", "style": {"fontSize": "16px", "color": "#fdf2f8", "marginTop": "8px"}}
                ]
            }]
        elif prop == "backgroundImage":
            options = ["linear-gradient(45deg, #4f46e5, #06b6d4)", "radial-gradient(circle, #ec4899, #10b981)", "none"]
            syntax = '<image> | <gradient> | "none"'
            val1, val2, val3 = "Gradient 1", "Gradient 2", "Gradient 1"
            demo_nodes = [{
                "tag": "div",
                "style": {
                    "width": "480px", "height": "260px", "borderRadius": "18px",
                    "border": "2px solid #f472b6", "display": "flex", "flexDirection": "column",
                    "justifyContent": "center", "alignItems": "center", "boxShadow": "0 20px 40px rgba(0,0,0,0.5)",
                    "backgroundImage": "linear-gradient(45deg, #4f46e5, #06b6d4)"
                },
                "animations": [
                    {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"backgroundImage": {"from": "linear-gradient(45deg, #4f46e5, #06b6d4)", "to": "linear-gradient(135deg, #ec4899, #f59e0b)"}}},
                    {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"backgroundImage": {"from": "linear-gradient(135deg, #ec4899, #f59e0b)", "to": "linear-gradient(45deg, #4f46e5, #06b6d4)"}}}
                ],
                "children": [
                    {"tag": "h2", "content": "backgroundImage", "style": {"fontSize": "30px", "fontWeight": 900, "color": "#ffffff"}},
                    {"tag": "span", "content": "Shader & Gradient Generation", "style": {"fontSize": "16px", "color": "#fdf2f8", "marginTop": "8px"}}
                ]
            }]
        else: # backgroundColor, background
            options = ["#4f46e5", "#ec4899", "#10b981", "linear-gradient(45deg, #4f46e5, #06b6d4)"]
            syntax = '<color> | <gradient>'
            val1, val2, val3 = "#4f46e5", "#ec4899", "#10b981"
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
                    {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {prop: {"from": anim_to, "to": anim_from}}}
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
        val1, val2, val3 = "#38bdf8", "#ec4899", "#10b981"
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
                        {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"color": {"from": "#ec4899", "to": "#10b981"}}}
                    ]
                },
                {"tag": "p", "content": "OKLab perceptually uniform color interpolation", "style": {"fontSize": "18px", "color": "#94a3b8", "marginTop": "10px"}}
            ]
        }]

    elif prop == "fontWeight":
        tagline = "Sets font weight thickness (100 to 900)."
        options = [300, 400, 600, 700, 900]
        syntax = 'number (100 | 400 | 700 | 900) | "bold"'
        val1, val2, val3 = 300, 900, 300
        demo_nodes = [{
            "tag": "div",
            "style": {"display": "flex", "flexDirection": "column", "alignItems": "center", "justifyContent": "center"},
            "children": [
                {
                    "tag": "h1",
                    "content": "Variable Font Weight",
                    "style": {"fontSize": "42px", "fontWeight": 300, "color": "#f8fafc", "fontFamily": "Inter"},
                    "animations": [
                        {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"fontWeight": {"from": 300, "to": 900}}},
                        {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"fontWeight": {"from": 900, "to": 300}}}
                    ]
                },
                {"tag": "p", "content": "Fluid weight interpolation via FreeType / Skia", "style": {"fontSize": "18px", "color": "#93c5fd", "marginTop": "10px"}}
            ]
        }]

    elif prop == "fontStyle":
        tagline = "Specifies font slant style (normal, italic, oblique)."
        options = ["normal", "italic", "oblique"]
        syntax = '"normal" | "italic" | "oblique"'
        val1, val2, val3 = "normal", "italic", "normal"
        demo_nodes = [{
            "tag": "div",
            "style": {"display": "flex", "flexDirection": "column", "alignItems": "center", "justifyContent": "center"},
            "children": [
                {
                    "tag": "h1",
                    "content": "Kinetic Font Style",
                    "style": {"fontSize": "42px", "fontWeight": 800, "color": "#f8fafc", "fontStyle": "normal", "fontFamily": "Inter"},
                    "animations": [
                        {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"fontStyle": {"from": "normal", "to": "italic"}}},
                        {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"fontStyle": {"from": "italic", "to": "normal"}}}
                    ]
                },
                {"tag": "p", "content": "Italic typeface glyph substitution", "style": {"fontSize": "18px", "color": "#93c5fd", "marginTop": "10px"}}
            ]
        }]

    elif prop == "textAlign":
        tagline = "Aligns text horizontally within container lines."
        options = ["left", "center", "right", "justify"]
        syntax = '"left" | "center" | "right" | "justify"'
        val1, val2, val3 = "left", "center", "right"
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
                        {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"textAlign": {"from": "center", "to": "right"}}}
                    ]
                },
                {"tag": "p", "content": "Taffy text layout paragraph alignment computation", "style": {"fontSize": "16px", "color": "#94a3b8", "marginTop": "10px", "textAlign": "center"}}
            ]
        }]

    elif prop == "textTransform":
        tagline = "Controls capitalization effects on text glyphs."
        options = ["none", "uppercase", "lowercase", "capitalize"]
        syntax = '"none" | "uppercase" | "lowercase" | "capitalize"'
        val1, val2, val3 = "none", "uppercase", "capitalize"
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
                        {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"textTransform": {"from": "uppercase", "to": "capitalize"}}}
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
            val1, val2, val3 = "underline", "line-through", "underline"
            prop_val = "underline"
            anim_from, anim_to = "underline", "line-through"
        elif prop == "textDecorationColor":
            options = ["#38bdf8", "#ec4899", "#10b981", "#f59e0b"]
            syntax = '<color>'
            val1, val2, val3 = "#38bdf8", "#ec4899", "#38bdf8"
            prop_val = "#38bdf8"
            anim_from, anim_to = "#38bdf8", "#ec4899"
        elif prop == "textDecorationStyle":
            options = ["solid", "wavy", "dashed", "dotted", "double"]
            syntax = '"solid" | "wavy" | "dashed" | "dotted" | "double"'
            val1, val2, val3 = "solid", "wavy", "solid"
            prop_val = "solid"
            anim_from, anim_to = "solid", "wavy"
        else: # textDecorationThickness
            options = ["2px", "4px", "8px", "12px"]
            syntax = '<length>'
            val1, val2, val3 = "2px", "10px", "2px"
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
                        {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {prop: {"from": anim_to, "to": anim_from}}}
                    ]
                },
                {"tag": "p", "content": f"Hardware-accelerated text decoration ({prop})", "style": {"fontSize": "18px", "color": "#94a3b8", "marginTop": "12px"}}
            ]
        }]

    elif prop.startswith("textStroke"):
        tagline = f"Renders outline stroke around text glyphs via {prop}."
        options = ["2px #38bdf8", "#ec4899", "4px", "1px"]
        syntax = f'"{prop}": <value>'
        val1, val2, val3 = "1px", "6px", "1px" if "width" in prop.lower() else ("#38bdf8", "#ec4899", "#38bdf8")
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
                        {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {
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
        val1, val2, val3 = "0 0 5px #38bdf8", "0 0 35px #ec4899", "0 0 5px #38bdf8"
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
                        {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"textShadow": {"from": "0 0 35px #ec4899", "to": "0 0 5px #38bdf8"}}}
                    ]
                },
                {"tag": "p", "content": "Smooth gaussian blur text shadow shader", "style": {"fontSize": "18px", "color": "#94a3b8", "marginTop": "10px"}}
            ]
        }]

    elif prop in ("letterSpacing", "wordSpacing"):
        tagline = f"Adjusts inter-character or inter-word spacing via {prop}."
        options = ["0px", "4px", "8px", "16px"]
        syntax = '<length>'
        val1, val2, val3 = "0px", "14px", "0px"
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
                        {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {prop: {"from": "14px", "to": "0px"}}}
                    ]
                },
                {"tag": "p", "content": f"Demonstrating animated {prop} in HarfBuzz / Skia", "style": {"fontSize": "16px", "color": "#94a3b8", "marginTop": "10px"}}
            ]
        }]

    elif prop == "fontSize":
        tagline = "Specifies font size with fluid scalable typography."
        options = ["16px", "28px", "44px", "64px"]
        syntax = '<length>'
        val1, val2, val3 = "24px", "52px", "24px"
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
                        {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"fontSize": {"from": "52px", "to": "24px"}}}
                    ]
                },
                {"tag": "p", "content": "Zero raster distortion at any resolution", "style": {"fontSize": "18px", "color": "#38bdf8", "marginTop": "12px"}}
            ]
        }]

    elif prop in ("lineHeight", "lineClamp", "maxLines"):
        tagline = f"Controls paragraph vertical metrics and clamping via {prop}."
        options = [1.2, 1.6, 2.0, 3]
        syntax = '<number> | <length>'
        val1, val2, val3 = 1.2, 2.2, 1.2 if prop == "lineHeight" else (1, 3, 1)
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
                        {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {prop: {"from": 2.2, "to": 1.2} if prop == "lineHeight" else {"from": 3, "to": 1}}}
                    ]
                }
            ]
        }]

    # 10. Transforms, 3D & Perspective
    elif prop == "transform":
        tagline = "Applies 2D and 3D affine matrix transformations."
        options = ["rotate(25deg)", "scale(1.2)", "translateX(60px)", "skewX(15deg)"]
        syntax = '"scale(s)" | "rotate(deg)" | "translate(x, y)"'
        val1, val2, val3 = "scale(0.8) rotate(-10deg)", "scale(1.2) rotate(10deg)", "scale(0.8) rotate(-10deg)"
        demo_nodes = [{
            "tag": "div",
            "style": {
                "width": "420px", "height": "220px", "backgroundColor": "#8b5cf6", "borderRadius": "18px",
                "display": "flex", "flexDirection": "column", "justifyContent": "center", "alignItems": "center",
                "boxShadow": "0 20px 45px rgba(139, 92, 246, 0.4)", "transform": "scale(1)"
            },
            "animations": [
                {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"transform": {"from": "scale(0.8) rotate(-10deg)", "to": "scale(1.2) rotate(10deg)"}}},
                {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"transform": {"from": "scale(1.2) rotate(10deg)", "to": "scale(0.8) rotate(-10deg)"}}}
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
            val1, val2, val3 = "visible", "hidden", "visible"
            prop_val = "hidden"
            anim_from, anim_to = "visible", "hidden"
        elif prop == "transformStyle":
            options = ["flat", "preserve-3d"]
            syntax = '"flat" | "preserve-3d"'
            val1, val2, val3 = "flat", "preserve-3d", "flat"
            prop_val = "preserve-3d"
            anim_from, anim_to = "flat", "preserve-3d"
        elif prop == "perspectiveOrigin":
            options = ["center", "top left", "bottom right", "50% 50%"]
            syntax = '<position>'
            val1, val2, val3 = "center", "top left", "center"
            prop_val = "center"
            anim_from, anim_to = "center", "top left"
        else: # perspective
            options = ["400px", "800px", "1200px", "none"]
            syntax = '<length> | "none"'
            val1, val2, val3 = "400px", "1000px", "400px"
            prop_val = "600px"
            anim_from, anim_to = "400px", "1000px"

        demo_nodes = [{
            "tag": "div",
            "style": {
                "width": "440px", "height": "240px", "backgroundColor": "#312e81", "borderRadius": "18px",
                "display": "flex", "flexDirection": "column", "justifyContent": "center", "alignItems": "center",
                "boxShadow": "0 20px 45px rgba(49, 46, 129, 0.4)",
                "transform": "rotateY(0deg) rotateX(15deg)",
                prop: prop_val
            },
            "animations": [
                {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"transform": {"from": "rotateY(0deg) rotateX(15deg)", "to": "rotateY(60deg) rotateX(15deg)"}}},
                {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"transform": {"from": "rotateY(60deg) rotateX(15deg)", "to": "rotateY(0deg) rotateX(15deg)"}}}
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
        val1, val2, val3 = "0 4px 10px (Subtle)", "0 0 45px (Neon Glow)", "0 4px 10px (Subtle)"
        demo_nodes = [{
            "tag": "div",
            "style": {
                "width": "420px", "height": "220px", "backgroundColor": "#1e293b", "borderRadius": "16px",
                "border": "1px solid #334155", "display": "flex", "flexDirection": "column", "justifyContent": "center",
                "alignItems": "center", "boxShadow": "0 4px 10px rgba(0,0,0,0.3)"
            },
            "animations": [
                {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"boxShadow": {"from": "0 4px 10px rgba(0,0,0,0.3)", "to": "0 0 45px #6366f1"}}},
                {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"boxShadow": {"from": "0 0 45px #6366f1", "to": "0 4px 10px rgba(0,0,0,0.3)"}}}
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
        val1, val2, val3 = "blur(0px)", "blur(8px) contrast(1.6)", "blur(0px)"
        demo_nodes = [{
            "tag": "div",
            "style": {
                "width": "440px", "height": "240px", "backgroundColor": "#f43f5e", "borderRadius": "18px",
                "display": "flex", "flexDirection": "column", "justifyContent": "center", "alignItems": "center",
                "boxShadow": "0 20px 40px rgba(244, 63, 94, 0.4)", "filter": "blur(0px)"
            },
            "animations": [
                {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"filter": {"from": "blur(0px) contrast(1.0)", "to": "blur(8px) contrast(1.6)"}}},
                {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"filter": {"from": "blur(8px) contrast(1.6)", "to": "blur(0px) contrast(1.0)"}}}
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
        val1, val2, val3 = "blur(2px)", "blur(18px)", "blur(2px)"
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
                            "backdropFilter": "blur(2px)", "borderRadius": "18px", "border": "1px solid rgba(255, 255, 255, 0.3)",
                            "display": "flex", "flexDirection": "column", "justifyContent": "center", "alignItems": "center",
                            "zIndex": 10
                        },
                        "animations": [
                            {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"backdropFilter": {"from": "blur(2px)", "to": "blur(18px)"}}},
                            {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"backdropFilter": {"from": "blur(18px)", "to": "blur(2px)"}}}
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
        val1, val2, val3 = 0.15, 1.0, 0.15
        demo_nodes = [{
            "tag": "div",
            "style": {
                "width": "460px", "height": "240px", "backgroundColor": "#ec4899", "borderRadius": "20px",
                "display": "flex", "flexDirection": "column", "justifyContent": "center", "alignItems": "center",
                "boxShadow": "0 20px 40px rgba(236, 72, 153, 0.4)", "opacity": 0.15
            },
            "animations": [
                {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"opacity": {"from": 0.15, "to": 1.0}}},
                {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"opacity": {"from": 1.0, "to": 0.15}}}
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
        val1, val2, val3 = "circle(18%)", "circle(68%)", "circle(18%)"
        demo_nodes = [{
            "tag": "div",
            "style": {
                "width": "440px", "height": "240px", "backgroundColor": "#f43f5e", "borderRadius": "18px",
                "display": "flex", "flexDirection": "column", "justifyContent": "center", "alignItems": "center",
                "boxShadow": "0 20px 40px rgba(244, 63, 94, 0.4)",
                "clipPath": "circle(18% at 50% 50%)"
            },
            "animations": [
                {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"clipPath": {"from": "circle(18% at 50% 50%)", "to": "circle(68% at 50% 50%)"}}},
                {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"clipPath": {"from": "circle(68% at 50% 50%)", "to": "circle(18% at 50% 50%)"}}}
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
        val1, val2, val3 = "screen", "multiply", "screen" if prop == "mixBlendMode" else ("hidden", "visible", "hidden")
        demo_nodes = [{
            "tag": "div",
            "style": {"width": "500px", "height": "260px", "position": "relative", "display": "flex", "alignItems": "center", "justifyContent": "center"},
            "children": [
                {"tag": "div", "style": {"width": "180px", "height": "180px", "borderRadius": "90px", "backgroundColor": "#ec4899", "position": "absolute", "left": "80px"}},
                {
                    "tag": "div",
                    "style": {
                        "width": "180px", "height": "180px", "borderRadius": "90px", "backgroundColor": "#38bdf8",
                        "position": "absolute", "right": "80px",
                        prop: "screen" if prop == "mixBlendMode" else "hidden"
                    },
                    "animations": [
                        {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {prop: {"from": "screen", "to": "multiply"} if prop == "mixBlendMode" else {"from": "hidden", "to": "visible"}}},
                        {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {prop: {"from": "multiply", "to": "screen"} if prop == "mixBlendMode" else {"from": "visible", "to": "hidden"}}}
                    ]
                }
            ]
        }]

    # 12. Media, Tables & General fallback
    elif prop in ("width", "minWidth", "maxWidth"):
        tagline = f"Controls horizontal dimension bounds via {prop}."
        options = ["240px", "400px", "560px", "80%"]
        syntax = '<length> | <percentage>'
        val1, val2, val3 = "240px", "560px", "240px"
        demo_nodes = [{
            "tag": "div",
            "style": {
                "width": "240px", "height": "220px", "backgroundColor": "#6366f1", "borderRadius": "16px",
                "display": "flex", "flexDirection": "column", "justifyContent": "center",
                "alignItems": "center", "boxShadow": "0 15px 35px rgba(99, 102, 241, 0.35)"
            },
            "animations": [
                {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"width": {"from": "240px", "to": "560px"}}},
                {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"width": {"from": "560px", "to": "240px"}}}
            ],
            "children": [
                {"tag": "h2", "content": f"{prop} Sweep", "style": {"fontSize": "28px", "fontWeight": 900, "color": "#ffffff"}},
                {"tag": "span", "content": "Width transitioning smoothly", "style": {"fontSize": "16px", "color": "#e0e7ff", "marginTop": "6px"}}
            ]
        }]

    elif prop in ("height", "minHeight", "maxHeight"):
        tagline = f"Controls vertical dimension bounds via {prop}."
        options = ["120px", "220px", "320px", "60%"]
        syntax = '<length> | <percentage>'
        val1, val2, val3 = "120px", "300px", "120px"
        demo_nodes = [{
            "tag": "div",
            "style": {
                "width": "460px", "height": "120px", "backgroundColor": "#0ea5e9", "borderRadius": "16px",
                "display": "flex", "flexDirection": "column", "justifyContent": "center",
                "alignItems": "center", "boxShadow": "0 15px 35px rgba(14, 165, 233, 0.35)"
            },
            "animations": [
                {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"height": {"from": "120px", "to": "300px"}}},
                {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"height": {"from": "300px", "to": "120px"}}}
            ],
            "children": [
                {"tag": "h2", "content": f"{prop} Sweep", "style": {"fontSize": "28px", "fontWeight": 900, "color": "#ffffff"}},
                {"tag": "span", "content": "Height transitioning smoothly", "style": {"fontSize": "16px", "color": "#f0f9ff", "marginTop": "6px"}}
            ]
        }]

    elif prop in ("objectFit", "objectPosition", "tableLayout", "borderCollapse", "borderSpacing", "captionSide"):
        tagline = f"Specifies media or tabular formatting via {prop}."
        options = ["cover", "contain", "auto", "separate", "12px", "top"]
        syntax = f'"{prop}": <value>'
        val1, val2, val3 = "Option A", "Option B", "Option A"
        demo_nodes = [{
            "tag": "div",
            "style": {
                "width": "460px", "height": "240px", "backgroundColor": "#1e293b", "borderRadius": "16px",
                "border": "2px solid #38bdf8", "display": "flex", "flexDirection": "column",
                "justifyContent": "center", "alignItems": "center", "transform": "scale(0.9)"
            },
            "animations": [
                {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"transform": {"from": "scale(0.9)", "to": "scale(1.08)"}}},
                {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"transform": {"from": "scale(1.08)", "to": "scale(0.9)"}}}
            ],
            "children": [
                {"tag": "h2", "content": f"{prop}", "style": {"fontSize": "28px", "fontWeight": 900, "color": "#ffffff"}},
                {"tag": "span", "content": "Media / Tabular Layout Parameter", "style": {"fontSize": "16px", "color": "#38bdf8", "marginTop": "8px"}}
            ]
        }]

    # General fallback
    else:
        tagline = f"Demonstrates the {prop} CSS style property."
        options = ["standard", "accent", "highlight", "active"]
        syntax = f'"{prop}": <value>'
        val1, val2, val3 = "State 1", "State 2", "State 1"
        demo_nodes = [{
            "tag": "div",
            "style": {
                "width": "460px", "height": "240px", "backgroundColor": theme["card_bg"],
                "border": f"2px solid {theme['accent']}", "borderRadius": "16px", "display": "flex",
                "flexDirection": "column", "justifyContent": "center", "alignItems": "center",
                "boxShadow": f"0 15px 35px rgba(0,0,0,0.5)", "transform": "scale(0.9)"
            },
            "animations": [
                {"trigger": "0.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"transform": {"from": "scale(0.9)", "to": "scale(1.08)"}}},
                {"trigger": "1.4s", "duration": "0.8s", "easing": "easeInOutCubic", "properties": {"transform": {"from": "scale(1.08)", "to": "scale(0.9)"}}}
            ],
            "children": [
                {"tag": "h2", "content": f"{prop}", "style": {"fontSize": "32px", "fontWeight": 900, "color": "#ffffff"}},
                {"tag": "span", "content": "Full Native Rust Execution", "style": {"fontSize": "16px", "color": theme["accent"], "marginTop": "8px"}}
            ]
        }]

    live_badge = build_live_badge(prop, val1, val2, val3, theme)
    stage = make_stage(options, demo_nodes, live_badge, theme)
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
                    "padding": "36px 54px", "justifyContent": "spaceBetween"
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
