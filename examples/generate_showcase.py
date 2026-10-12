#!/usr/bin/env python3
"""
Generates the comprehensive 15-scene CSS styles showcase for J2V Native Rust.
Demonstrates all 69 currently supported CSS styles.
"""

import json

def make_header(title, category, subtitle, pill_props):
    return {
        "tag": "div",
        "style": {
            "display": "flex",
            "flexDirection": "row",
            "justifyContent": "spaceBetween",
            "alignItems": "center",
            "marginBottom": "28px"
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
                        "tag": "h1",
                        "content": title,
                        "style": {
                            "color": "#f8fafc",
                            "fontSize": "40px",
                            "fontWeight": 900,
                            "letterSpacing": -0.5
                        }
                    },
                    {
                        "tag": "span",
                        "content": subtitle,
                        "style": {
                            "color": "#94a3b8",
                            "fontSize": "17px",
                            "fontWeight": 500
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
                    "gap": "8px"
                },
                "children": [
                    {
                        "tag": "span",
                        "content": category,
                        "style": {
                            "color": "#38bdf8",
                            "fontSize": "13px",
                            "fontWeight": 800,
                            "letterSpacing": 1.5,
                            "padding": "6px 14px",
                            "backgroundColor": "rgba(56, 189, 248, 0.12)",
                            "borderRadius": "16px",
                            "borderWidth": 1.0,
                            "borderColor": "rgba(56, 189, 248, 0.3)"
                        }
                    },
                    {
                        "tag": "span",
                        "content": pill_props,
                        "style": {
                            "color": "#c084fc",
                            "fontSize": "12px",
                            "fontFamily": "Fira Code",
                            "fontWeight": 600,
                            "padding": "4px 10px",
                            "backgroundColor": "rgba(192, 132, 252, 0.1)",
                            "borderRadius": "8px"
                        }
                    }
                ]
            }
        ]
    }

def scene_1_flexbox_flow():
    return {
        "id": "scene_01_flexbox_flow",
        "duration": "2.5s",
        "background": "radial-gradient(circle at 50% 20%, #1e1b4b 0%, #030408 90%)",
        "nodes": [
            {
                "tag": "div",
                "style": {
                    "display": "flex",
                    "flexDirection": "column",
                    "width": "100%",
                    "height": "100%",
                    "padding": "50px 80px"
                },
                "children": [
                    make_header(
                        "Flexbox Flow, Direction & Alignment",
                        "CSS LAYOUT ENGINE",
                        "Demonstrating flex directions, wrapping modes, and axis alignments",
                        "display: flex | flexDirection | flexWrap | justifyContent | alignItems"
                    ),
                    {
                        "tag": "div",
                        "style": {
                            "display": "grid",
                            "gridTemplateColumns": "1fr 1fr",
                            "gap": "24px",
                            "width": "100%",
                            "flexGrow": 1.0
                        },
                        "children": [
                            # Card 1: flexDirection (row, column, row-reverse, column-reverse)
                            {
                                "tag": "div",
                                "style": {
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "padding": "24px",
                                    "backgroundColor": "rgba(15, 23, 42, 0.8)",
                                    "borderRadius": "20px",
                                    "borderWidth": 1.0,
                                    "borderColor": "rgba(99, 102, 241, 0.3)"
                                },
                                "children": [
                                    {"tag": "span", "content": "FLEX DIRECTION & REVERSE ORDERS", "style": {"color": "#818cf8", "fontSize": "13px", "fontWeight": 800, "marginBottom": "12px"}},
                                    {
                                        "tag": "div",
                                        "style": {"display": "flex", "flexDirection": "row", "gap": "10px", "marginBottom": "14px"},
                                        "children": [
                                            {"tag": "div", "style": {"display": "flex", "flexDirection": "row", "gap": "8px", "padding": "10px", "backgroundColor": "rgba(30, 41, 59, 0.8)", "borderRadius": "10px", "flexGrow": 1.0},
                                             "children": [
                                                 {"tag": "span", "content": "row: 1", "style": {"color": "#ffffff", "backgroundColor": "#6366f1", "padding": "6px 12px", "borderRadius": "6px", "fontSize": "12px", "fontWeight": 700}},
                                                 {"tag": "span", "content": "2", "style": {"color": "#ffffff", "backgroundColor": "#818cf8", "padding": "6px 12px", "borderRadius": "6px", "fontSize": "12px", "fontWeight": 700}},
                                                 {"tag": "span", "content": "3", "style": {"color": "#ffffff", "backgroundColor": "#a5b4fc", "padding": "6px 12px", "borderRadius": "6px", "fontSize": "12px", "fontWeight": 700}}
                                             ]}
                                        ]
                                    },
                                    {
                                        "tag": "div",
                                        "style": {"display": "flex", "flexDirection": "row-reverse", "gap": "8px", "padding": "10px", "backgroundColor": "rgba(30, 41, 59, 0.8)", "borderRadius": "10px", "marginBottom": "14px"},
                                        "children": [
                                            {"tag": "span", "content": "row-reverse: 1", "style": {"color": "#ffffff", "backgroundColor": "#ec4899", "padding": "6px 12px", "borderRadius": "6px", "fontSize": "12px", "fontWeight": 700}},
                                            {"tag": "span", "content": "2", "style": {"color": "#ffffff", "backgroundColor": "#f472b6", "padding": "6px 12px", "borderRadius": "6px", "fontSize": "12px", "fontWeight": 700}},
                                            {"tag": "span", "content": "3", "style": {"color": "#ffffff", "backgroundColor": "#fbcfe8", "padding": "6px 12px", "borderRadius": "6px", "fontSize": "12px", "fontWeight": 700}}
                                        ]
                                    },
                                    {
                                        "tag": "div",
                                        "style": {"display": "flex", "flexDirection": "row", "gap": "12px"},
                                        "children": [
                                            {"tag": "div", "style": {"display": "flex", "flexDirection": "column", "gap": "6px", "padding": "10px", "backgroundColor": "rgba(30, 41, 59, 0.8)", "borderRadius": "10px", "flexGrow": 1.0},
                                             "children": [
                                                 {"tag": "span", "content": "column: A", "style": {"color": "#ffffff", "backgroundColor": "#10b981", "padding": "4px 8px", "borderRadius": "4px", "fontSize": "11px", "fontWeight": 700}},
                                                 {"tag": "span", "content": "B", "style": {"color": "#ffffff", "backgroundColor": "#34d399", "padding": "4px 8px", "borderRadius": "4px", "fontSize": "11px", "fontWeight": 700}}
                                             ]},
                                            {"tag": "div", "style": {"display": "flex", "flexDirection": "column-reverse", "gap": "6px", "padding": "10px", "backgroundColor": "rgba(30, 41, 59, 0.8)", "borderRadius": "10px", "flexGrow": 1.0},
                                             "children": [
                                                 {"tag": "span", "content": "col-rev: A", "style": {"color": "#ffffff", "backgroundColor": "#f59e0b", "padding": "4px 8px", "borderRadius": "4px", "fontSize": "11px", "fontWeight": 700}},
                                                 {"tag": "span", "content": "B", "style": {"color": "#ffffff", "backgroundColor": "#fbbf24", "padding": "4px 8px", "borderRadius": "4px", "fontSize": "11px", "fontWeight": 700}}
                                             ]}
                                        ]
                                    }
                                ]
                            },
                            # Card 2: flexWrap (nowrap, wrap, wrap-reverse)
                            {
                                "tag": "div",
                                "style": {
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "padding": "24px",
                                    "backgroundColor": "rgba(15, 23, 42, 0.8)",
                                    "borderRadius": "20px",
                                    "borderWidth": 1.0,
                                    "borderColor": "rgba(56, 189, 248, 0.3)"
                                },
                                "children": [
                                    {"tag": "span", "content": "FLEX WRAPPING DYNAMICS (flexWrap)", "style": {"color": "#38bdf8", "fontSize": "13px", "fontWeight": 800, "marginBottom": "12px"}},
                                    {"tag": "span", "content": "flexWrap: wrap (auto-wrapping pills)", "style": {"color": "#94a3b8", "fontSize": "12px", "marginBottom": "6px"}},
                                    {
                                        "tag": "div",
                                        "style": {"display": "flex", "flexDirection": "row", "flexWrap": "wrap", "gap": "8px", "padding": "12px", "backgroundColor": "rgba(30, 41, 59, 0.8)", "borderRadius": "10px", "marginBottom": "14px"},
                                        "children": [
                                            {"tag": "span", "content": "Rust 1.99", "style": {"backgroundColor": "#3b82f6", "color": "#fff", "padding": "6px 14px", "borderRadius": "14px", "fontSize": "12px", "fontWeight": 700}},
                                            {"tag": "span", "content": "Skia GPU", "style": {"backgroundColor": "#06b6d4", "color": "#fff", "padding": "6px 14px", "borderRadius": "14px", "fontSize": "12px", "fontWeight": 700}},
                                            {"tag": "span", "content": "Taffy Flex/Grid", "style": {"backgroundColor": "#10b981", "color": "#fff", "padding": "6px 14px", "borderRadius": "14px", "fontSize": "12px", "fontWeight": 700}},
                                            {"tag": "span", "content": "HarfBuzz BiDi", "style": {"backgroundColor": "#a855f7", "color": "#fff", "padding": "6px 14px", "borderRadius": "14px", "fontSize": "12px", "fontWeight": 700}},
                                            {"tag": "span", "content": "Zero Node.js", "style": {"backgroundColor": "#f43f5e", "color": "#fff", "padding": "6px 14px", "borderRadius": "14px", "fontSize": "12px", "fontWeight": 700}},
                                            {"tag": "span", "content": "Direct MP4 Encode", "style": {"backgroundColor": "#eab308", "color": "#fff", "padding": "6px 14px", "borderRadius": "14px", "fontSize": "12px", "fontWeight": 700}}
                                        ]
                                    },
                                    {"tag": "span", "content": "flexWrap: wrap-reverse", "style": {"color": "#94a3b8", "fontSize": "12px", "marginBottom": "6px"}},
                                    {
                                        "tag": "div",
                                        "style": {"display": "flex", "flexDirection": "row", "flexWrap": "wrap-reverse", "gap": "8px", "padding": "12px", "backgroundColor": "rgba(30, 41, 59, 0.8)", "borderRadius": "10px"},
                                        "children": [
                                            {"tag": "span", "content": "Bottom Layer 1", "style": {"backgroundColor": "#6366f1", "color": "#fff", "padding": "4px 10px", "borderRadius": "8px", "fontSize": "11px"}},
                                            {"tag": "span", "content": "Bottom Layer 2", "style": {"backgroundColor": "#6366f1", "color": "#fff", "padding": "4px 10px", "borderRadius": "8px", "fontSize": "11px"}},
                                            {"tag": "span", "content": "Overflow Stack Upwards", "style": {"backgroundColor": "#ec4899", "color": "#fff", "padding": "4px 10px", "borderRadius": "8px", "fontSize": "11px"}}
                                        ]
                                    }
                                ]
                            },
                            # Card 3: justifyContent (flex-start, center, flex-end, space-between, space-around, space-evenly)
                            {
                                "tag": "div",
                                "style": {
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "padding": "24px",
                                    "backgroundColor": "rgba(15, 23, 42, 0.8)",
                                    "borderRadius": "20px",
                                    "borderWidth": 1.0,
                                    "borderColor": "rgba(16, 185, 129, 0.3)"
                                },
                                "children": [
                                    {"tag": "span", "content": "JUSTIFY CONTENT (MAIN AXIS)", "style": {"color": "#10b981", "fontSize": "13px", "fontWeight": 800, "marginBottom": "12px"}},
                                    # space-between
                                    {
                                        "tag": "div",
                                        "style": {"display": "flex", "flexDirection": "row", "justifyContent": "spaceBetween", "padding": "8px 12px", "backgroundColor": "rgba(30, 41, 59, 0.8)", "borderRadius": "8px", "marginBottom": "10px"},
                                        "children": [
                                            {"tag": "span", "content": "spaceBetween", "style": {"color": "#10b981", "fontSize": "12px", "fontWeight": 700}},
                                            {"tag": "span", "content": "Middle", "style": {"color": "#cbd5e1", "fontSize": "12px"}},
                                            {"tag": "span", "content": "End", "style": {"color": "#10b981", "fontSize": "12px", "fontWeight": 700}}
                                        ]
                                    },
                                    # center
                                    {
                                        "tag": "div",
                                        "style": {"display": "flex", "flexDirection": "row", "justifyContent": "center", "gap": "12px", "padding": "8px 12px", "backgroundColor": "rgba(30, 41, 59, 0.8)", "borderRadius": "8px", "marginBottom": "10px"},
                                        "children": [
                                            {"tag": "span", "content": "center", "style": {"color": "#38bdf8", "fontSize": "12px", "fontWeight": 700}},
                                            {"tag": "span", "content": "Centered Hub", "style": {"color": "#fff", "fontSize": "12px"}}
                                        ]
                                    },
                                    # space-evenly
                                    {
                                        "tag": "div",
                                        "style": {"display": "flex", "flexDirection": "row", "justifyContent": "spaceEvenly", "padding": "8px 12px", "backgroundColor": "rgba(30, 41, 59, 0.8)", "borderRadius": "8px", "marginBottom": "10px"},
                                        "children": [
                                            {"tag": "span", "content": "space-evenly", "style": {"color": "#f59e0b", "fontSize": "11px", "fontWeight": 700}},
                                            {"tag": "span", "content": "Equal A", "style": {"color": "#fff", "fontSize": "11px"}},
                                            {"tag": "span", "content": "Equal B", "style": {"color": "#fff", "fontSize": "11px"}}
                                        ]
                                    },
                                    # flex-end
                                    {
                                        "tag": "div",
                                        "style": {"display": "flex", "flexDirection": "row", "justifyContent": "flexEnd", "gap": "10px", "padding": "8px 12px", "backgroundColor": "rgba(30, 41, 59, 0.8)", "borderRadius": "8px"},
                                        "children": [
                                            {"tag": "span", "content": "flexEnd / spaceAround", "style": {"color": "#ec4899", "fontSize": "12px", "fontWeight": 700}}
                                        ]
                                    }
                                ]
                            },
                            # Card 4: alignItems (flex-start, center, flex-end, baseline, stretch)
                            {
                                "tag": "div",
                                "style": {
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "padding": "24px",
                                    "backgroundColor": "rgba(15, 23, 42, 0.8)",
                                    "borderRadius": "20px",
                                    "borderWidth": 1.0,
                                    "borderColor": "rgba(236, 72, 153, 0.3)"
                                },
                                "children": [
                                    {"tag": "span", "content": "ALIGN ITEMS (CROSS AXIS)", "style": {"color": "#ec4899", "fontSize": "13px", "fontWeight": 800, "marginBottom": "12px"}},
                                    {
                                        "tag": "div",
                                        "style": {"display": "flex", "flexDirection": "row", "gap": "10px", "alignItems": "flexStart", "height": "65px", "padding": "8px", "backgroundColor": "rgba(30, 41, 59, 0.8)", "borderRadius": "8px", "marginBottom": "10px"},
                                        "children": [
                                            {"tag": "span", "content": "alignItems: flexStart", "style": {"backgroundColor": "#ec4899", "color": "#fff", "padding": "4px 8px", "borderRadius": "4px", "fontSize": "11px"}},
                                            {"tag": "span", "content": "Top Aligned", "style": {"backgroundColor": "#64748b", "color": "#fff", "padding": "8px 12px", "borderRadius": "4px", "fontSize": "11px"}}
                                        ]
                                    },
                                    {
                                        "tag": "div",
                                        "style": {"display": "flex", "flexDirection": "row", "gap": "10px", "alignItems": "center", "height": "65px", "padding": "8px", "backgroundColor": "rgba(30, 41, 59, 0.8)", "borderRadius": "8px"},
                                        "children": [
                                            {"tag": "span", "content": "alignItems: center / stretch / baseline", "style": {"backgroundColor": "#6366f1", "color": "#fff", "padding": "6px 12px", "borderRadius": "6px", "fontSize": "12px", "fontWeight": 700}},
                                            {"tag": "span", "content": "Centered Vertical", "style": {"color": "#38bdf8", "fontSize": "12px", "fontWeight": 600}}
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

def scene_2_flex_mechanics():
    return {
        "id": "scene_02_flex_mechanics",
        "duration": "2.5s",
        "background": "radial-gradient(circle at 50% 20%, #1e293b 0%, #050811 90%)",
        "nodes": [
            {
                "tag": "div",
                "style": {
                    "display": "flex",
                    "flexDirection": "column",
                    "width": "100%",
                    "height": "100%",
                    "padding": "50px 80px"
                },
                "children": [
                    make_header(
                        "Flex Item Mechanics & Sizing",
                        "CHILD ITEM CONTROLS",
                        "Demonstrating flexGrow proportional weights, flexShrink, flexBasis, and alignSelf overrides",
                        "flexGrow | flexShrink | flexBasis | alignSelf | alignContent"
                    ),
                    {
                        "tag": "div",
                        "style": {
                            "display": "flex",
                            "flexDirection": "column",
                            "gap": "20px",
                            "flexGrow": 1.0
                        },
                        "children": [
                            # Bar 1: flexGrow ratios (1.0 vs 2.0 vs 3.0)
                            {
                                "tag": "div",
                                "style": {
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "padding": "20px",
                                    "backgroundColor": "rgba(15, 23, 42, 0.85)",
                                    "borderRadius": "16px",
                                    "borderWidth": 1.0,
                                    "borderColor": "rgba(99, 102, 241, 0.3)"
                                },
                                "children": [
                                    {"tag": "span", "content": "PROPORTIONAL SPACE EXPANSION: flexGrow 1.0 vs 2.0 vs 3.0", "style": {"color": "#818cf8", "fontSize": "13px", "fontWeight": 800, "marginBottom": "10px"}},
                                    {
                                        "tag": "div",
                                        "style": {"display": "flex", "flexDirection": "row", "gap": "12px", "width": "100%"},
                                        "children": [
                                            {"tag": "div", "style": {"flexGrow": 1.0, "backgroundColor": "#6366f1", "padding": "18px", "borderRadius": "10px", "textAlign": "center"},
                                             "children": [{"tag": "span", "content": "flexGrow: 1.0 (1x)", "style": {"color": "#fff", "fontWeight": 700, "fontSize": "14px"}}]},
                                            {"tag": "div", "style": {"flexGrow": 2.0, "backgroundColor": "#8b5cf6", "padding": "18px", "borderRadius": "10px", "textAlign": "center"},
                                             "children": [{"tag": "span", "content": "flexGrow: 2.0 (2x)", "style": {"color": "#fff", "fontWeight": 700, "fontSize": "14px"}}]},
                                            {"tag": "div", "style": {"flexGrow": 3.0, "backgroundColor": "#ec4899", "padding": "18px", "borderRadius": "10px", "textAlign": "center"},
                                             "children": [{"tag": "span", "content": "flexGrow: 3.0 (3x)", "style": {"color": "#fff", "fontWeight": 700, "fontSize": "14px"}}]}
                                        ]
                                    }
                                ]
                            },
                            # Row 2: flexShrink & flexBasis
                            {
                                "tag": "div",
                                "style": {
                                    "display": "flex",
                                    "flexDirection": "row",
                                    "gap": "20px"
                                },
                                "children": [
                                    {
                                        "tag": "div",
                                        "style": {
                                            "display": "flex",
                                            "flexDirection": "column",
                                            "flexGrow": 1.0,
                                            "padding": "20px",
                                            "backgroundColor": "rgba(15, 23, 42, 0.85)",
                                            "borderRadius": "16px",
                                            "borderWidth": 1.0,
                                            "borderColor": "rgba(56, 189, 248, 0.3)"
                                        },
                                        "children": [
                                            {"tag": "span", "content": "BASE SIZE & SHRINK DEFENSE (flexBasis & flexShrink)", "style": {"color": "#38bdf8", "fontSize": "13px", "fontWeight": 800, "marginBottom": "10px"}},
                                            {
                                                "tag": "div",
                                                "style": {"display": "flex", "flexDirection": "row", "gap": "12px"},
                                                "children": [
                                                    {"tag": "div", "style": {"flexBasis": "220px", "flexShrink": 0.0, "backgroundColor": "#0284c7", "padding": "14px", "borderRadius": "8px"},
                                                     "children": [{"tag": "span", "content": "basis: 220px (shrink: 0)", "style": {"color": "#fff", "fontSize": "12px", "fontWeight": 700}}]},
                                                    {"tag": "div", "style": {"flexBasis": "40%", "flexShrink": 1.0, "backgroundColor": "#0ea5e9", "padding": "14px", "borderRadius": "8px", "flexGrow": 1.0},
                                                     "children": [{"tag": "span", "content": "basis: 40% (shrink: 1.0)", "style": {"color": "#fff", "fontSize": "12px", "fontWeight": 700}}]}
                                                ]
                                            }
                                        ]
                                    },
                                    {
                                        "tag": "div",
                                        "style": {
                                            "display": "flex",
                                            "flexDirection": "column",
                                            "flexGrow": 1.0,
                                            "padding": "20px",
                                            "backgroundColor": "rgba(15, 23, 42, 0.85)",
                                            "borderRadius": "16px",
                                            "borderWidth": 1.0,
                                            "borderColor": "rgba(16, 185, 129, 0.3)"
                                        },
                                        "children": [
                                            {"tag": "span", "content": "INDIVIDUAL CROSS-AXIS OVERRIDES (alignSelf & alignContent)", "style": {"color": "#10b981", "fontSize": "13px", "fontWeight": 800, "marginBottom": "10px"}},
                                            {
                                                "tag": "div",
                                                "style": {"display": "flex", "flexDirection": "row", "alignItems": "flexStart", "alignContent": "spaceBetween", "height": "90px", "gap": "10px", "padding": "8px", "backgroundColor": "rgba(30, 41, 59, 0.7)", "borderRadius": "8px"},
                                                "children": [
                                                    {"tag": "div", "style": {"alignSelf": "flexStart", "backgroundColor": "#10b981", "padding": "6px 10px", "borderRadius": "6px"},
                                                     "children": [{"tag": "span", "content": "self: start", "style": {"color": "#fff", "fontSize": "11px", "fontWeight": 700}}]},
                                                    {"tag": "div", "style": {"alignSelf": "center", "backgroundColor": "#059669", "padding": "6px 10px", "borderRadius": "6px"},
                                                     "children": [{"tag": "span", "content": "self: center", "style": {"color": "#fff", "fontSize": "11px", "fontWeight": 700}}]},
                                                    {"tag": "div", "style": {"alignSelf": "flexEnd", "backgroundColor": "#047857", "padding": "6px 10px", "borderRadius": "6px"},
                                                     "children": [{"tag": "span", "content": "self: end", "style": {"color": "#fff", "fontSize": "11px", "fontWeight": 700}}]},
                                                    {"tag": "div", "style": {"alignSelf": "stretch", "backgroundColor": "#0f766e", "padding": "6px 10px", "borderRadius": "6px"},
                                                     "children": [{"tag": "span", "content": "self: stretch", "style": {"color": "#fff", "fontSize": "11px", "fontWeight": 700}}]}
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
        ]
    }

def scene_3_grid_engine():
    return {
        "id": "scene_03_grid_engine",
        "duration": "2.5s",
        "background": "radial-gradient(circle at 50% 20%, #1e1b4b 0%, #030408 90%)",
        "nodes": [
            {
                "tag": "div",
                "style": {
                    "display": "flex",
                    "flexDirection": "column",
                    "width": "100%",
                    "height": "100%",
                    "padding": "50px 80px"
                },
                "children": [
                    make_header(
                        "CSS Grid Engine & Track Matrix",
                        "2D GRID SYSTEM",
                        "Demonstrating multi-track templates, fractional units, span coordinates, and dynamic repeat()",
                        "display: grid | gridTemplateColumns | gridTemplateRows | gridColumn | gridRow"
                    ),
                    {
                        "tag": "div",
                        "style": {
                            "display": "grid",
                            "gridTemplateColumns": "2fr 1fr 1fr",
                            "gridTemplateRows": "200px 200px",
                            "gap": "20px",
                            "width": "100%",
                            "flexGrow": 1.0
                        },
                        "children": [
                            # Hero Card: span 2 col, span 2 rows
                            {
                                "tag": "div",
                                "style": {
                                    "gridColumn": "span 1",
                                    "gridRow": "span 2",
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "justifyContent": "spaceBetween",
                                    "padding": "28px",
                                    "background": "linear-gradient(135deg, rgba(99, 102, 241, 0.3) 0%, rgba(168, 85, 247, 0.15) 100%)",
                                    "borderRadius": "24px",
                                    "borderWidth": 1.5,
                                    "borderColor": "rgba(99, 102, 241, 0.5)",
                                    "boxShadow": "0 10px 30px rgba(0, 0, 0, 0.5)"
                                },
                                "children": [
                                    {
                                        "tag": "div",
                                        "children": [
                                            {"tag": "span", "content": "FEATURED HERO CELL", "style": {"color": "#818cf8", "fontSize": "13px", "fontWeight": 800}},
                                            {"tag": "h3", "content": "gridRow: span 2", "style": {"color": "#ffffff", "fontSize": "22px", "fontWeight": 800, "marginTop": "8px"}},
                                            {"tag": "p", "content": "Multi-row spanning powered by Taffy 0.6 CSS Grid solver. Handles explicit fractional sizing & automated line placements.", "style": {"color": "#cbd5e1", "fontSize": "13px", "lineHeight": 1.4, "marginTop": "8px"}}
                                        ]
                                    },
                                    {
                                        "tag": "div",
                                        "style": {"display": "flex", "flexDirection": "row", "gap": "10px"},
                                        "children": [
                                            {"tag": "span", "content": "2fr Column Track", "style": {"backgroundColor": "#6366f1", "color": "#fff", "padding": "6px 14px", "borderRadius": "12px", "fontSize": "12px", "fontWeight": 700}}
                                        ]
                                    }
                                ]
                            },
                            # Top Cell 2: gridColumn: span 2
                            {
                                "tag": "div",
                                "style": {
                                    "gridColumn": "span 2",
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "justifyContent": "center",
                                    "padding": "24px",
                                    "backgroundColor": "rgba(15, 23, 42, 0.8)",
                                    "borderRadius": "20px",
                                    "borderWidth": 1.0,
                                    "borderColor": "rgba(56, 189, 248, 0.4)"
                                },
                                "children": [
                                    {"tag": "span", "content": "SPAN 2 COLUMNS: gridColumn: 'span 2'", "style": {"color": "#38bdf8", "fontSize": "13px", "fontWeight": 800}},
                                    {"tag": "h4", "content": "Wide Banner Track (1fr + 1fr combined)", "style": {"color": "#fff", "fontSize": "20px", "fontWeight": 700, "marginTop": "6px"}},
                                    {"tag": "span", "content": "Dynamic horizontal expansion across multiple track lines.", "style": {"color": "#94a3b8", "fontSize": "13px"}}
                                ]
                            },
                            # Bottom Cell 1
                            {
                                "tag": "div",
                                "style": {
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "justifyContent": "center",
                                    "padding": "20px",
                                    "backgroundColor": "rgba(15, 23, 42, 0.8)",
                                    "borderRadius": "20px",
                                    "borderWidth": 1.0,
                                    "borderColor": "rgba(16, 185, 129, 0.4)"
                                },
                                "children": [
                                    {"tag": "span", "content": "CELL [2, 2]", "style": {"color": "#10b981", "fontSize": "12px", "fontWeight": 800}},
                                    {"tag": "h5", "content": "1fr Metric Tile", "style": {"color": "#fff", "fontSize": "18px", "fontWeight": 700, "marginTop": "4px"}},
                                    {"tag": "span", "content": "100% Native Skia", "style": {"color": "#6ee7b7", "fontSize": "12px"}}
                                ]
                            },
                            # Bottom Cell 2
                            {
                                "tag": "div",
                                "style": {
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "justifyContent": "center",
                                    "padding": "20px",
                                    "backgroundColor": "rgba(15, 23, 42, 0.8)",
                                    "borderRadius": "20px",
                                    "borderWidth": 1.0,
                                    "borderColor": "rgba(244, 63, 94, 0.4)"
                                },
                                "children": [
                                    {"tag": "span", "content": "CELL [2, 3]", "style": {"color": "#f43f5e", "fontSize": "12px", "fontWeight": 800}},
                                    {"tag": "h5", "content": "1fr KPI Tile", "style": {"color": "#fff", "fontSize": "18px", "fontWeight": 700, "marginTop": "4px"}},
                                    {"tag": "span", "content": "Zero Overhead", "style": {"color": "#fda4af", "fontSize": "12px"}}
                                ]
                            }
                        ]
                    }
                ]
            }
        ]
    }

def scene_4_box_dimensions():
    return {
        "id": "scene_04_box_dimensions",
        "duration": "2.5s",
        "background": "radial-gradient(circle at 50% 20%, #0c1a2e 0%, #030712 90%)",
        "nodes": [
            {
                "tag": "div",
                "style": {
                    "display": "flex",
                    "flexDirection": "column",
                    "width": "100%",
                    "height": "100%",
                    "padding": "50px 80px"
                },
                "children": [
                    make_header(
                        "Box Dimensions & Aspect Ratios",
                        "GEOMETRY & SIZING",
                        "Demonstrating length units, min/max dimension bounds, and mathematical aspect ratios",
                        "width | height | minWidth | minHeight | maxWidth | maxHeight | aspectRatio"
                    ),
                    {
                        "tag": "div",
                        "style": {
                            "display": "flex",
                            "flexDirection": "row",
                            "justifyContent": "spaceBetween",
                            "alignItems": "center",
                            "flexGrow": 1.0,
                            "gap": "28px",
                            "width": "100%"
                        },
                        "children": [
                            # 16:9 Aspect Ratio Card
                            {
                                "tag": "div",
                                "style": {
                                    "width": "380px",
                                    "aspectRatio": 1.777,
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "justifyContent": "spaceBetween",
                                    "padding": "24px",
                                    "background": "linear-gradient(135deg, rgba(56, 189, 248, 0.25), rgba(99, 102, 241, 0.1))",
                                    "borderRadius": "20px",
                                    "borderWidth": 1.5,
                                    "borderColor": "rgba(56, 189, 248, 0.5)",
                                    "boxShadow": "0 10px 25px rgba(0, 0, 0, 0.4)"
                                },
                                "children": [
                                    {"tag": "span", "content": "CINEMATIC 16:9", "style": {"color": "#38bdf8", "fontSize": "13px", "fontWeight": 800}},
                                    {"tag": "h3", "content": "aspectRatio: 1.777", "style": {"color": "#ffffff", "fontSize": "22px", "fontWeight": 800}},
                                    {"tag": "span", "content": "width: 380px -> height: 214px auto", "style": {"color": "#94a3b8", "fontSize": "13px"}}
                                ]
                            },
                            # 1:1 Square Card with minWidth/minHeight
                            {
                                "tag": "div",
                                "style": {
                                    "width": "220px",
                                    "aspectRatio": 1.0,
                                    "minWidth": "200px",
                                    "minHeight": "200px",
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "justifyContent": "center",
                                    "alignItems": "center",
                                    "padding": "20px",
                                    "background": "linear-gradient(135deg, rgba(236, 72, 153, 0.25), rgba(168, 85, 247, 0.1))",
                                    "borderRadius": "20px",
                                    "borderWidth": 1.5,
                                    "borderColor": "rgba(236, 72, 153, 0.5)"
                                },
                                "children": [
                                    {"tag": "span", "content": "SQUARE 1:1", "style": {"color": "#ec4899", "fontSize": "13px", "fontWeight": 800}},
                                    {"tag": "h3", "content": "1.0", "style": {"color": "#ffffff", "fontSize": "32px", "fontWeight": 900, "marginTop": "6px"}},
                                    {"tag": "span", "content": "minWidth/Height 200px", "style": {"color": "#fbcfe8", "fontSize": "11px", "marginTop": "4px"}}
                                ]
                            },
                            # 4:3 Aspect Ratio Card with maxWidth / maxHeight
                            {
                                "tag": "div",
                                "style": {
                                    "width": "300px",
                                    "aspectRatio": 1.333,
                                    "maxWidth": "320px",
                                    "maxHeight": "240px",
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "justifyContent": "spaceBetween",
                                    "padding": "24px",
                                    "background": "linear-gradient(135deg, rgba(16, 185, 129, 0.25), rgba(6, 182, 212, 0.1))",
                                    "borderRadius": "20px",
                                    "borderWidth": 1.5,
                                    "borderColor": "rgba(16, 185, 129, 0.5)"
                                },
                                "children": [
                                    {"tag": "span", "content": "CLASSIC 4:3", "style": {"color": "#10b981", "fontSize": "13px", "fontWeight": 800}},
                                    {"tag": "h3", "content": "aspectRatio: 1.333", "style": {"color": "#ffffff", "fontSize": "22px", "fontWeight": 800}},
                                    {"tag": "span", "content": "maxWidth / maxHeight clamping", "style": {"color": "#a7f3d0", "fontSize": "12px"}}
                                ]
                            },
                            # 9:16 Portrait Card (Reels / Shorts)
                            {
                                "tag": "div",
                                "style": {
                                    "width": "180px",
                                    "aspectRatio": 0.5625,
                                    "height": "320px",
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "justifyContent": "spaceBetween",
                                    "padding": "20px",
                                    "background": "linear-gradient(135deg, rgba(245, 158, 11, 0.25), rgba(239, 68, 68, 0.1))",
                                    "borderRadius": "20px",
                                    "borderWidth": 1.5,
                                    "borderColor": "rgba(245, 158, 11, 0.5)"
                                },
                                "children": [
                                    {"tag": "span", "content": "PORTRAIT 9:16", "style": {"color": "#f59e0b", "fontSize": "11px", "fontWeight": 800}},
                                    {"tag": "h3", "content": "0.5625", "style": {"color": "#ffffff", "fontSize": "20px", "fontWeight": 800}},
                                    {"tag": "span", "content": "Reels / Shorts", "style": {"color": "#fde68a", "fontSize": "11px"}}
                                ]
                            }
                        ]
                    }
                ]
            }
        ]
    }

def scene_5_spacing_matrix():
    return {
        "id": "scene_05_spacing_matrix",
        "duration": "2.5s",
        "background": "radial-gradient(circle at 50% 20%, #1e1b4b 0%, #030408 90%)",
        "nodes": [
            {
                "tag": "div",
                "style": {
                    "display": "flex",
                    "flexDirection": "column",
                    "width": "100%",
                    "height": "100%",
                    "padding": "50px 80px"
                },
                "children": [
                    make_header(
                        "Spacing Matrix: Padding, Margin & Gaps",
                        "BOX MODEL SPACING",
                        "Demonstrating directional padding, directional margins, margin auto centering, and row/column gaps",
                        "padding[T/R/B/L] | margin[T/R/B/L, auto] | gap | rowGap | columnGap"
                    ),
                    {
                        "tag": "div",
                        "style": {
                            "display": "grid",
                            "gridTemplateColumns": "1fr 1fr",
                            "gap": "28px",
                            "width": "100%",
                            "flexGrow": 1.0
                        },
                        "children": [
                            # Box Model Concentric Layers
                            {
                                "tag": "div",
                                "style": {
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "padding": "24px",
                                    "backgroundColor": "rgba(15, 23, 42, 0.8)",
                                    "borderRadius": "20px",
                                    "borderWidth": 1.0,
                                    "borderColor": "rgba(99, 102, 241, 0.3)"
                                },
                                "children": [
                                    {"tag": "span", "content": "CONCENTRIC BOX MODEL (MARGIN -> BORDER -> PADDING)", "style": {"color": "#818cf8", "fontSize": "13px", "fontWeight": 800, "marginBottom": "12px"}},
                                    # Margin outer box
                                    {
                                        "tag": "div",
                                        "style": {
                                            "margin": "8px",
                                            "paddingTop": "28px",
                                            "paddingRight": "20px",
                                            "paddingBottom": "16px",
                                            "paddingLeft": "36px",
                                            "backgroundColor": "rgba(99, 102, 241, 0.15)",
                                            "borderRadius": "16px",
                                            "borderWidth": 2.0,
                                            "borderColor": "#6366f1"
                                        },
                                        "children": [
                                            {"tag": "span", "content": "paddingTop: 28px | paddingLeft: 36px", "style": {"color": "#a5b4fc", "fontSize": "12px", "fontWeight": 700}},
                                            # Content inner box
                                            {
                                                "tag": "div",
                                                "style": {
                                                    "marginTop": "14px",
                                                    "padding": "16px",
                                                    "backgroundColor": "rgba(16, 185, 129, 0.2)",
                                                    "borderRadius": "10px",
                                                    "borderWidth": 1.5,
                                                    "borderColor": "#10b981"
                                                },
                                                "children": [
                                                    {"tag": "span", "content": "Inner Content Box (margin: 14px)", "style": {"color": "#34d399", "fontSize": "13px", "fontWeight": 800}}
                                                ]
                                            }
                                        ]
                                    }
                                ]
                            },
                            # Auto Margins & Row/Column Gap Separation
                            {
                                "tag": "div",
                                "style": {
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "padding": "24px",
                                    "backgroundColor": "rgba(15, 23, 42, 0.8)",
                                    "borderRadius": "20px",
                                    "borderWidth": 1.0,
                                    "borderColor": "rgba(244, 63, 94, 0.3)"
                                },
                                "children": [
                                    {"tag": "span", "content": "MARGIN AUTO & INDEPENDENT ROW / COLUMN GAPS", "style": {"color": "#f43f5e", "fontSize": "13px", "fontWeight": 800, "marginBottom": "12px"}},
                                    # Margin auto push
                                    {
                                        "tag": "div",
                                        "style": {"display": "flex", "flexDirection": "row", "padding": "12px", "backgroundColor": "rgba(30, 41, 59, 0.8)", "borderRadius": "12px", "marginBottom": "16px"},
                                        "children": [
                                            {"tag": "span", "content": "Left Edge", "style": {"backgroundColor": "#3b82f6", "color": "#fff", "padding": "6px 12px", "borderRadius": "6px", "fontSize": "12px", "fontWeight": 700}},
                                            {"tag": "span", "content": "marginLeft: auto -> Pushed Right", "style": {"marginLeft": "auto", "backgroundColor": "#ec4899", "color": "#fff", "padding": "6px 12px", "borderRadius": "6px", "fontSize": "12px", "fontWeight": 700}}
                                        ]
                                    },
                                    # RowGap vs ColumnGap 2x2 grid
                                    {
                                        "tag": "div",
                                        "style": {
                                            "display": "grid",
                                            "gridTemplateColumns": "1fr 1fr",
                                            "rowGap": "20px",
                                            "columnGap": "10px",
                                            "padding": "12px",
                                            "backgroundColor": "rgba(30, 41, 59, 0.8)",
                                            "borderRadius": "12px"
                                        },
                                        "children": [
                                            {"tag": "div", "style": {"backgroundColor": "#8b5cf6", "padding": "10px", "borderRadius": "8px", "textAlign": "center"}, "children": [{"tag": "span", "content": "rowGap: 20px", "style": {"color": "#fff", "fontSize": "11px", "fontWeight": 700}}]},
                                            {"tag": "div", "style": {"backgroundColor": "#8b5cf6", "padding": "10px", "borderRadius": "8px", "textAlign": "center"}, "children": [{"tag": "span", "content": "columnGap: 10px", "style": {"color": "#fff", "fontSize": "11px", "fontWeight": 700}}]},
                                            {"tag": "div", "style": {"backgroundColor": "#10b981", "padding": "10px", "borderRadius": "8px", "textAlign": "center"}, "children": [{"tag": "span", "content": "Lower Left", "style": {"color": "#fff", "fontSize": "11px", "fontWeight": 700}}]},
                                            {"tag": "div", "style": {"backgroundColor": "#10b981", "padding": "10px", "borderRadius": "8px", "textAlign": "center"}, "children": [{"tag": "span", "content": "Lower Right", "style": {"color": "#fff", "fontSize": "11px", "fontWeight": 700}}]}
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

def scene_6_positioning_stacking():
    return {
        "id": "scene_06_positioning_stacking",
        "duration": "2.5s",
        "background": "radial-gradient(circle at 50% 20%, #1e1b4b 0%, #030408 90%)",
        "nodes": [
            {
                "tag": "div",
                "style": {
                    "display": "flex",
                    "flexDirection": "column",
                    "width": "100%",
                    "height": "100%",
                    "padding": "50px 80px"
                },
                "children": [
                    make_header(
                        "Positioning & Stacking Context (Z-Index)",
                        "SPATIAL OVERLAYS",
                        "Demonstrating absolute positioning, directional offsets, and depth layering via zIndex",
                        "position: relative / absolute | top | right | bottom | left | zIndex"
                    ),
                    {
                        "tag": "div",
                        "style": {
                            "position": "relative",
                            "width": "100%",
                            "height": "480px",
                            "backgroundColor": "rgba(15, 23, 42, 0.6)",
                            "borderRadius": "24px",
                            "borderWidth": 1.0,
                            "borderColor": "rgba(99, 102, 241, 0.3)",
                            "flexGrow": 1.0
                        },
                        "children": [
                            # Layer 1: Base Card (zIndex 1)
                            {
                                "tag": "div",
                                "style": {
                                    "position": "absolute",
                                    "top": "60px",
                                    "left": "80px",
                                    "width": "360px",
                                    "height": "240px",
                                    "zIndex": 1,
                                    "padding": "24px",
                                    "backgroundColor": "#1e293b",
                                    "borderRadius": "20px",
                                    "borderWidth": 1.5,
                                    "borderColor": "#475569",
                                    "boxShadow": "0 10px 30px rgba(0,0,0,0.5)"
                                },
                                "children": [
                                    {"tag": "span", "content": "BASE LAYER (zIndex: 1)", "style": {"color": "#94a3b8", "fontSize": "13px", "fontWeight": 800}},
                                    {"tag": "h3", "content": "Card #1", "style": {"color": "#fff", "fontSize": "26px", "fontWeight": 800, "marginTop": "6px"}},
                                    {"tag": "span", "content": "top: 60px | left: 80px", "style": {"color": "#64748b", "fontSize": "13px"}}
                                ]
                            },
                            # Layer 2: Middle Overlapping Card (zIndex 10)
                            {
                                "tag": "div",
                                "style": {
                                    "position": "absolute",
                                    "top": "110px",
                                    "left": "240px",
                                    "width": "380px",
                                    "height": "250px",
                                    "zIndex": 10,
                                    "padding": "24px",
                                    "backgroundColor": "#4338ca",
                                    "borderRadius": "20px",
                                    "borderWidth": 1.5,
                                    "borderColor": "#6366f1",
                                    "boxShadow": "0 15px 35px rgba(0,0,0,0.6)"
                                },
                                "children": [
                                    {"tag": "span", "content": "MIDDLE LAYER (zIndex: 10)", "style": {"color": "#a5b4fc", "fontSize": "13px", "fontWeight": 800}},
                                    {"tag": "h3", "content": "Card #2 (Overlaps #1)", "style": {"color": "#fff", "fontSize": "26px", "fontWeight": 800, "marginTop": "6px"}},
                                    {"tag": "span", "content": "top: 110px | left: 240px", "style": {"color": "#c7d2fe", "fontSize": "13px"}}
                                ]
                            },
                            # Layer 3: Foreground Card (zIndex 20)
                            {
                                "tag": "div",
                                "style": {
                                    "position": "absolute",
                                    "top": "160px",
                                    "left": "420px",
                                    "width": "400px",
                                    "height": "260px",
                                    "zIndex": 20,
                                    "padding": "24px",
                                    "background": "linear-gradient(135deg, #059669, #0d9488)",
                                    "borderRadius": "20px",
                                    "borderWidth": 1.5,
                                    "borderColor": "#34d399",
                                    "boxShadow": "0 20px 45px rgba(0,0,0,0.7)"
                                },
                                "children": [
                                    {"tag": "span", "content": "TOP LAYER (zIndex: 20)", "style": {"color": "#a7f3d0", "fontSize": "13px", "fontWeight": 800}},
                                    {"tag": "h3", "content": "Card #3 (Dominant)", "style": {"color": "#fff", "fontSize": "26px", "fontWeight": 800, "marginTop": "6px"}},
                                    {"tag": "span", "content": "top: 160px | left: 420px", "style": {"color": "#d1fae5", "fontSize": "13px"}}
                                ]
                            },
                            # Floating Badge pinned top-right (zIndex 50)
                            {
                                "tag": "div",
                                "style": {
                                    "position": "absolute",
                                    "top": "24px",
                                    "right": "32px",
                                    "zIndex": 50,
                                    "padding": "10px 20px",
                                    "backgroundColor": "#f43f5e",
                                    "borderRadius": "30px",
                                    "boxShadow": "0 8px 25px rgba(244, 63, 94, 0.5)"
                                },
                                "children": [
                                    {"tag": "span", "content": "top: 24px | right: 32px (zIndex: 50)", "style": {"color": "#fff", "fontSize": "13px", "fontWeight": 800}}
                                ]
                            },
                            # Floating Pill pinned bottom-left (zIndex 100)
                            {
                                "tag": "div",
                                "style": {
                                    "position": "absolute",
                                    "bottom": "24px",
                                    "left": "32px",
                                    "zIndex": 100,
                                    "padding": "10px 20px",
                                    "backgroundColor": "#8b5cf6",
                                    "borderRadius": "30px",
                                    "boxShadow": "0 8px 25px rgba(139, 92, 246, 0.5)"
                                },
                                "children": [
                                    {"tag": "span", "content": "bottom: 24px | left: 32px (zIndex: 100)", "style": {"color": "#fff", "fontSize": "13px", "fontWeight": 800}}
                                ]
                            }
                        ]
                    }
                ]
            }
        ]
    }

def scene_7_typography_formatting():
    return {
        "id": "scene_07_typography_formatting",
        "duration": "2.5s",
        "background": "radial-gradient(circle at 50% 20%, #1e1b4b 0%, #030408 90%)",
        "nodes": [
            {
                "tag": "div",
                "style": {
                    "display": "flex",
                    "flexDirection": "column",
                    "width": "100%",
                    "height": "100%",
                    "padding": "50px 80px"
                },
                "children": [
                    make_header(
                        "Typography Engine & Font Formatting",
                        "TEXT RENDERING",
                        "Demonstrating font families, numeric & named weights, slants, leading, and tracking",
                        "color | fontSize | fontFamily | fontWeight | fontStyle | lineHeight | letterSpacing"
                    ),
                    {
                        "tag": "div",
                        "style": {
                            "display": "grid",
                            "gridTemplateColumns": "1fr 1fr 1fr",
                            "gap": "24px",
                            "width": "100%",
                            "flexGrow": 1.0
                        },
                        "children": [
                            # Column 1: Font Weights & Slants
                            {
                                "tag": "div",
                                "style": {
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "gap": "10px",
                                    "padding": "24px",
                                    "backgroundColor": "rgba(15, 23, 42, 0.8)",
                                    "borderRadius": "20px",
                                    "borderWidth": 1.0,
                                    "borderColor": "rgba(99, 102, 241, 0.3)"
                                },
                                "children": [
                                    {"tag": "span", "content": "FONT WEIGHTS & STYLES", "style": {"color": "#818cf8", "fontSize": "13px", "fontWeight": 800, "marginBottom": "6px"}},
                                    {"tag": "p", "content": "Weight 100 Thin", "style": {"color": "#fff", "fontSize": "18px", "fontWeight": 100}},
                                    {"tag": "p", "content": "Weight 300 Light", "style": {"color": "#fff", "fontSize": "18px", "fontWeight": 300}},
                                    {"tag": "p", "content": "Weight 400 Normal", "style": {"color": "#fff", "fontSize": "18px", "fontWeight": "normal"}},
                                    {"tag": "p", "content": "Weight 700 Bold", "style": {"color": "#fff", "fontSize": "18px", "fontWeight": "bold"}},
                                    {"tag": "p", "content": "Weight 900 Black", "style": {"color": "#fff", "fontSize": "18px", "fontWeight": 900}},
                                    {"tag": "p", "content": "fontStyle: italic", "style": {"color": "#38bdf8", "fontSize": "18px", "fontStyle": "italic"}},
                                    {"tag": "p", "content": "fontStyle: oblique", "style": {"color": "#ec4899", "fontSize": "18px", "fontStyle": "oblique"}}
                                ]
                            },
                            # Column 2: Font Families & Color Formats
                            {
                                "tag": "div",
                                "style": {
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "gap": "12px",
                                    "padding": "24px",
                                    "backgroundColor": "rgba(15, 23, 42, 0.8)",
                                    "borderRadius": "20px",
                                    "borderWidth": 1.0,
                                    "borderColor": "rgba(56, 189, 248, 0.3)"
                                },
                                "children": [
                                    {"tag": "span", "content": "FONT FAMILIES & COLORS", "style": {"color": "#38bdf8", "fontSize": "13px", "fontWeight": 800, "marginBottom": "6px"}},
                                    {"tag": "p", "content": "Inter Sans-Serif", "style": {"color": "#ffffff", "fontFamily": "Inter", "fontSize": "20px", "fontWeight": 600}},
                                    {"tag": "p", "content": "Fira Code Monospace", "style": {"color": "#38bdf8", "fontFamily": "Fira Code", "fontSize": "19px", "fontWeight": 600}},
                                    {"tag": "p", "content": "Editorial Serif Headline", "style": {"color": "#fbcfe8", "fontFamily": "serif", "fontSize": "22px", "fontWeight": 700}},
                                    {"tag": "p", "content": "color: Hex #38bdf8", "style": {"color": "#38bdf8", "fontSize": "16px", "fontWeight": 700}},
                                    {"tag": "p", "content": "color: rgb(244, 63, 94)", "style": {"color": "rgb(244, 63, 94)", "fontSize": "16px", "fontWeight": 700}},
                                    {"tag": "p", "content": "color: rgba(168, 85, 247, 0.8)", "style": {"color": "rgba(168, 85, 247, 0.8)", "fontSize": "16px", "fontWeight": 700}}
                                ]
                            },
                            # Column 3: Line Height & Letter Spacing
                            {
                                "tag": "div",
                                "style": {
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "gap": "14px",
                                    "padding": "24px",
                                    "backgroundColor": "rgba(15, 23, 42, 0.8)",
                                    "borderRadius": "20px",
                                    "borderWidth": 1.0,
                                    "borderColor": "rgba(16, 185, 129, 0.3)"
                                },
                                "children": [
                                    {"tag": "span", "content": "LINE HEIGHT & KERNING", "style": {"color": "#10b981", "fontSize": "13px", "fontWeight": 800, "marginBottom": "6px"}},
                                    {"tag": "p", "content": "Tight Leading (lineHeight: 1.1)<br>Compacts vertical text stack cleanly.", "style": {"color": "#ffffff", "fontSize": "15px", "lineHeight": 1.1}},
                                    {"tag": "p", "content": "Comfortable Leading (lineHeight: 1.8)<br>Expands reading cadence with natural breathing room.", "style": {"color": "#a7f3d0", "fontSize": "15px", "lineHeight": 1.8}},
                                    {"tag": "p", "content": "TRACKING: +4.0px", "style": {"color": "#f59e0b", "fontSize": "14px", "fontWeight": 800, "letterSpacing": 4.0}},
                                    {"tag": "p", "content": "EXPANDED: +8.0px", "style": {"color": "#ec4899", "fontSize": "14px", "fontWeight": 900, "letterSpacing": 8.0}}
                                ]
                            }
                        ]
                    }
                ]
            }
        ]
    }

def scene_8_text_alignments_rtl():
    return {
        "id": "scene_08_text_alignments_rtl",
        "duration": "2.5s",
        "background": "radial-gradient(circle at 50% 20%, #1e1b4b 0%, #030408 90%)",
        "nodes": [
            {
                "tag": "div",
                "style": {
                    "display": "flex",
                    "flexDirection": "column",
                    "width": "100%",
                    "height": "100%",
                    "padding": "50px 80px"
                },
                "children": [
                    make_header(
                        "Alignments, BiDi RTL & Rich Text Spans",
                        "INTERNATIONALIZATION",
                        "Demonstrating text alignment modes, HarfBuzz Arabic/Hebrew BiDi shaping, text decorations, and inline tokens",
                        "textAlign | direction: rtl/ltr | textDecoration | <b><i><u><s><mark><span>"
                    ),
                    {
                        "tag": "div",
                        "style": {
                            "display": "grid",
                            "gridTemplateColumns": "1fr 1fr",
                            "gap": "24px",
                            "width": "100%",
                            "flexGrow": 1.0
                        },
                        "children": [
                            # Alignments: Left, Center, Right, Justify
                            {
                                "tag": "div",
                                "style": {
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "gap": "10px",
                                    "padding": "24px",
                                    "backgroundColor": "rgba(15, 23, 42, 0.8)",
                                    "borderRadius": "20px",
                                    "borderWidth": 1.0,
                                    "borderColor": "rgba(99, 102, 241, 0.3)"
                                },
                                "children": [
                                    {"tag": "span", "content": "PARAGRAPH ALIGNMENT MODES (textAlign)", "style": {"color": "#818cf8", "fontSize": "13px", "fontWeight": 800, "marginBottom": "6px"}},
                                    {"tag": "p", "content": "Left: Standard start edge alignment.", "style": {"color": "#fff", "fontSize": "14px", "textAlign": "left"}},
                                    {"tag": "p", "content": "Center: Balanced symmetric alignment.", "style": {"color": "#38bdf8", "fontSize": "14px", "textAlign": "center"}},
                                    {"tag": "p", "content": "Right: End edge margin alignment.", "style": {"color": "#ec4899", "fontSize": "14px", "textAlign": "right"}},
                                    {"tag": "p", "content": "Justify: Stretches full line width evenly across paragraph margins for professional editorial formatting.", "style": {"color": "#cbd5e1", "fontSize": "13px", "textAlign": "justify", "lineHeight": 1.5}}
                                ]
                            },
                            # International BiDi RTL
                            {
                                "tag": "div",
                                "style": {
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "gap": "10px",
                                    "padding": "24px",
                                    "backgroundColor": "rgba(15, 23, 42, 0.8)",
                                    "borderRadius": "20px",
                                    "borderWidth": 1.0,
                                    "borderColor": "rgba(16, 185, 129, 0.3)"
                                },
                                "children": [
                                    {"tag": "span", "content": "HARFBUZZ BiDi RTL (direction: rtl)", "style": {"color": "#10b981", "fontSize": "13px", "fontWeight": 800, "marginBottom": "6px"}},
                                    {"tag": "p", "content": "مرحبا بكم في محرك الفيديو الأصلي J2V", "style": {"color": "#ffffff", "fontSize": "22px", "direction": "rtl", "textAlign": "right", "fontWeight": 700}},
                                    {"tag": "p", "content": "أداء فائق السرعة بدعم كامل للغة العربية", "style": {"color": "#34d399", "fontSize": "18px", "direction": "rtl", "textAlign": "right"}},
                                    {"tag": "p", "content": "שלום עולם — תמיכה מלאה בעברית", "style": {"color": "#38bdf8", "fontSize": "20px", "direction": "rtl", "textAlign": "right", "fontWeight": 700}}
                                ]
                            },
                            # Text Decorations: underline, line-through, overline
                            {
                                "tag": "div",
                                "style": {
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "gap": "10px",
                                    "padding": "24px",
                                    "backgroundColor": "rgba(15, 23, 42, 0.8)",
                                    "borderRadius": "20px",
                                    "borderWidth": 1.0,
                                    "borderColor": "rgba(244, 63, 94, 0.3)"
                                },
                                "children": [
                                    {"tag": "span", "content": "TEXT DECORATIONS (textDecoration)", "style": {"color": "#f43f5e", "fontSize": "13px", "fontWeight": 800, "marginBottom": "6px"}},
                                    {"tag": "p", "content": "textDecoration: underline", "style": {"color": "#ffffff", "fontSize": "17px", "textDecoration": "underline"}},
                                    {"tag": "p", "content": "textDecoration: line-through", "style": {"color": "#94a3b8", "fontSize": "17px", "textDecoration": "line-through"}},
                                    {"tag": "p", "content": "textDecoration: overline", "style": {"color": "#38bdf8", "fontSize": "17px", "textDecoration": "overline"}},
                                    {"tag": "p", "content": "textDecoration: none", "style": {"color": "#10b981", "fontSize": "17px", "textDecoration": "none"}}
                                ]
                            },
                            # Inline HTML / Rich Text formatting
                            {
                                "tag": "div",
                                "style": {
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "gap": "10px",
                                    "padding": "24px",
                                    "backgroundColor": "rgba(15, 23, 42, 0.8)",
                                    "borderRadius": "20px",
                                    "borderWidth": 1.0,
                                    "borderColor": "rgba(168, 85, 247, 0.3)"
                                },
                                "children": [
                                    {"tag": "span", "content": "INLINE HTML TAGS & SPAN SHAPING", "style": {"color": "#c084fc", "fontSize": "13px", "fontWeight": 800, "marginBottom": "6px"}},
                                    {"tag": "p", "content": "Inline <b>bold weight</b> and <i>italic slant</i>.", "style": {"color": "#ffffff", "fontSize": "16px"}},
                                    {"tag": "p", "content": "Inline <u>underlined</u> and <s>strikethrough</s> words.", "style": {"color": "#cbd5e1", "fontSize": "16px"}},
                                    {"tag": "p", "content": "Keyword <mark>highlight badge</mark> with golden tint.", "style": {"color": "#ffffff", "fontSize": "16px"}},
                                    {"tag": "p", "content": "Token <span color=\"#38bdf8\">cyan</span>, <span color=\"#ec4899\">magenta</span>, and <span color=\"#10b981\">emerald</span>.", "style": {"color": "#ffffff", "fontSize": "16px"}}
                                ]
                            }
                        ]
                    }
                ]
            }
        ]
    }

def scene_9_backgrounds_radii():
    return {
        "id": "scene_09_backgrounds_radii",
        "duration": "2.5s",
        "background": "radial-gradient(circle at 50% 20%, #1e1b4b 0%, #030408 90%)",
        "nodes": [
            {
                "tag": "div",
                "style": {
                    "display": "flex",
                    "flexDirection": "column",
                    "width": "100%",
                    "height": "100%",
                    "padding": "50px 80px"
                },
                "children": [
                    make_header(
                        "Background Fills, Gradients & Radii",
                        "SURFACE RENDERING",
                        "Demonstrating solid colors, directional linear & radial gradients, uniform & asymmetrical corner radii",
                        "backgroundColor | background: linear/radial-gradient | borderRadius | border[TL/TR/BL/BR]Radius"
                    ),
                    {
                        "tag": "div",
                        "style": {
                            "display": "grid",
                            "gridTemplateColumns": "1fr 1fr 1fr 1fr",
                            "gap": "24px",
                            "width": "100%",
                            "flexGrow": 1.0
                        },
                        "children": [
                            # Card 1: Linear Gradient
                            {
                                "tag": "div",
                                "style": {
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "justifyContent": "spaceBetween",
                                    "padding": "28px",
                                    "background": "linear-gradient(135deg, #6366f1 0%, #ec4899 100%)",
                                    "borderRadius": "24px",
                                    "boxShadow": "0 12px 35px rgba(99, 102, 241, 0.4)"
                                },
                                "children": [
                                    {"tag": "span", "content": "LINEAR GRADIENT", "style": {"color": "rgba(255,255,255,0.8)", "fontSize": "12px", "fontWeight": 800}},
                                    {"tag": "h3", "content": "135deg Multi-Stop", "style": {"color": "#ffffff", "fontSize": "22px", "fontWeight": 800}},
                                    {"tag": "span", "content": "Indigo to Pink", "style": {"color": "rgba(255,255,255,0.9)", "fontSize": "13px"}}
                                ]
                            },
                            # Card 2: Radial Gradient
                            {
                                "tag": "div",
                                "style": {
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "justifyContent": "spaceBetween",
                                    "padding": "28px",
                                    "background": "radial-gradient(circle at 50% 50%, #06b6d4 0%, #0f172a 90%)",
                                    "borderRadius": "24px",
                                    "borderWidth": 1.0,
                                    "borderColor": "rgba(6, 182, 212, 0.4)",
                                    "boxShadow": "0 12px 35px rgba(6, 182, 212, 0.3)"
                                },
                                "children": [
                                    {"tag": "span", "content": "RADIAL GRADIENT", "style": {"color": "#38bdf8", "fontSize": "12px", "fontWeight": 800}},
                                    {"tag": "h3", "content": "Circular Core Glow", "style": {"color": "#ffffff", "fontSize": "22px", "fontWeight": 800}},
                                    {"tag": "span", "content": "Cyan Core to Slate", "style": {"color": "#94a3b8", "fontSize": "13px"}}
                                ]
                            },
                            # Card 3: Asymmetrical Border Radii (borderTopLeftRadius, borderBottomRightRadius)
                            {
                                "tag": "div",
                                "style": {
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "justifyContent": "spaceBetween",
                                    "padding": "28px",
                                    "backgroundColor": "#1e293b",
                                    "borderTopLeftRadius": "40px",
                                    "borderTopRightRadius": "8px",
                                    "borderBottomLeftRadius": "8px",
                                    "borderBottomRightRadius": "40px",
                                    "borderWidth": 1.5,
                                    "borderColor": "#10b981",
                                    "boxShadow": "0 12px 35px rgba(0,0,0,0.5)"
                                },
                                "children": [
                                    {"tag": "span", "content": "ASYMMETRICAL RADII", "style": {"color": "#10b981", "fontSize": "12px", "fontWeight": 800}},
                                    {"tag": "h3", "content": "TL: 40px | BR: 40px", "style": {"color": "#ffffff", "fontSize": "20px", "fontWeight": 800}},
                                    {"tag": "span", "content": "TR: 8px | BL: 8px", "style": {"color": "#6ee7b7", "fontSize": "13px"}}
                                ]
                            },
                            # Card 4: 50% Circular Pill + overflow: hidden
                            {
                                "tag": "div",
                                "style": {
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "justifyContent": "center",
                                    "alignItems": "center",
                                    "padding": "20px",
                                    "backgroundColor": "rgba(30, 41, 59, 0.9)",
                                    "borderRadius": "32px",
                                    "overflow": "hidden",
                                    "borderWidth": 1.5,
                                    "borderColor": "#f59e0b",
                                    "boxShadow": "0 12px 35px rgba(245, 158, 11, 0.3)"
                                },
                                "children": [
                                    {
                                        "tag": "div",
                                        "style": {
                                            "width": "90px",
                                            "height": "90px",
                                            "borderRadius": "50%",
                                            "background": "linear-gradient(135deg, #f59e0b, #ef4444)",
                                            "display": "flex",
                                            "justifyContent": "center",
                                            "alignItems": "center",
                                            "marginBottom": "12px"
                                        },
                                        "children": [{"tag": "span", "content": "50%", "style": {"color": "#fff", "fontSize": "20px", "fontWeight": 900}}]
                                    },
                                    {"tag": "span", "content": "borderRadius: 50%", "style": {"color": "#f59e0b", "fontSize": "13px", "fontWeight": 800}},
                                    {"tag": "span", "content": "overflow: hidden clip", "style": {"color": "#94a3b8", "fontSize": "11px"}}
                                ]
                            }
                        ]
                    }
                ]
            }
        ]
    }

def scene_10_borders_shadows():
    return {
        "id": "scene_10_borders_shadows",
        "duration": "2.5s",
        "background": "radial-gradient(circle at 50% 20%, #1e1b4b 0%, #030408 90%)",
        "nodes": [
            {
                "tag": "div",
                "style": {
                    "display": "flex",
                    "flexDirection": "column",
                    "width": "100%",
                    "height": "100%",
                    "padding": "50px 80px"
                },
                "children": [
                    make_header(
                        "Borders, Opacity & Box Shadow Systems",
                        "STROKES & SHADOWS",
                        "Demonstrating border widths, border colors, opacity stepping, multi-tier neon halos, and inset vignettes",
                        "borderWidth | borderColor | opacity | boxShadow (multi-tier & inset) | overflow"
                    ),
                    {
                        "tag": "div",
                        "style": {
                            "display": "grid",
                            "gridTemplateColumns": "1fr 1fr",
                            "gap": "28px",
                            "width": "100%",
                            "flexGrow": 1.0
                        },
                        "children": [
                            # Multi-Tier Neon Box Shadow
                            {
                                "tag": "div",
                                "style": {
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "padding": "32px",
                                    "backgroundColor": "rgba(15, 23, 42, 0.85)",
                                    "borderRadius": "24px",
                                    "borderWidth": 2.0,
                                    "borderColor": "rgba(56, 189, 248, 0.5)",
                                    "boxShadow": "0 0 20px rgba(56, 189, 248, 0.6), 0 0 60px rgba(56, 189, 248, 0.25), 0 20px 40px rgba(0, 0, 0, 0.7)"
                                },
                                "children": [
                                    {"tag": "span", "content": "MULTI-TIER NEON GLOW HALO", "style": {"color": "#38bdf8", "fontSize": "13px", "fontWeight": 800}},
                                    {"tag": "h3", "content": "Comma-Separated Glows", "style": {"color": "#ffffff", "fontSize": "22px", "fontWeight": 800, "marginTop": "6px"}},
                                    {"tag": "p", "content": "Tight core emission (20px) + ambient atmospheric halo (60px) + deep drop-shadow (40px) rendered natively via Skia blur masks.", "style": {"color": "#cbd5e1", "fontSize": "13px", "lineHeight": 1.4, "marginTop": "6px"}}
                                ]
                            },
                            # Inset Shadow & Vignette
                            {
                                "tag": "div",
                                "style": {
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "padding": "32px",
                                    "backgroundColor": "#1e293b",
                                    "borderRadius": "24px",
                                    "borderWidth": 1.5,
                                    "borderColor": "rgba(244, 63, 94, 0.5)",
                                    "boxShadow": "inset 0 0 40px rgba(0, 0, 0, 0.9), inset 0 2px 6px rgba(244, 63, 94, 0.4)"
                                },
                                "children": [
                                    {"tag": "span", "content": "INSET VIGNETTE & INNER BEVEL", "style": {"color": "#f43f5e", "fontSize": "13px", "fontWeight": 800}},
                                    {"tag": "h3", "content": "boxShadow: inset ...", "style": {"color": "#ffffff", "fontSize": "22px", "fontWeight": 800, "marginTop": "6px"}},
                                    {"tag": "p", "content": "Mathematical even-odd reverse-clipped inner shadow simulates recessed instrument cockpit panels and deep camera vignettes.", "style": {"color": "#cbd5e1", "fontSize": "13px", "lineHeight": 1.4, "marginTop": "6px"}}
                                ]
                            },
                            # Opacity Stepping Ladder
                            {
                                "tag": "div",
                                "style": {
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "padding": "24px",
                                    "backgroundColor": "rgba(15, 23, 42, 0.8)",
                                    "borderRadius": "20px",
                                    "borderWidth": 1.0,
                                    "borderColor": "rgba(168, 85, 247, 0.3)"
                                },
                                "children": [
                                    {"tag": "span", "content": "LAYER OPACITY STEPPING (opacity: 0.25 to 1.0)", "style": {"color": "#c084fc", "fontSize": "13px", "fontWeight": 800, "marginBottom": "12px"}},
                                    {
                                        "tag": "div",
                                        "style": {"display": "flex", "flexDirection": "row", "gap": "10px"},
                                        "children": [
                                            {"tag": "div", "style": {"opacity": 0.25, "backgroundColor": "#a855f7", "padding": "12px", "borderRadius": "8px", "flexGrow": 1.0, "textAlign": "center"}, "children": [{"tag": "span", "content": "25%", "style": {"color": "#fff", "fontSize": "12px", "fontWeight": 700}}]},
                                            {"tag": "div", "style": {"opacity": 0.50, "backgroundColor": "#a855f7", "padding": "12px", "borderRadius": "8px", "flexGrow": 1.0, "textAlign": "center"}, "children": [{"tag": "span", "content": "50%", "style": {"color": "#fff", "fontSize": "12px", "fontWeight": 700}}]},
                                            {"tag": "div", "style": {"opacity": 0.75, "backgroundColor": "#a855f7", "padding": "12px", "borderRadius": "8px", "flexGrow": 1.0, "textAlign": "center"}, "children": [{"tag": "span", "content": "75%", "style": {"color": "#fff", "fontSize": "12px", "fontWeight": 700}}]},
                                            {"tag": "div", "style": {"opacity": 1.00, "backgroundColor": "#a855f7", "padding": "12px", "borderRadius": "8px", "flexGrow": 1.0, "textAlign": "center"}, "children": [{"tag": "span", "content": "100%", "style": {"color": "#fff", "fontSize": "12px", "fontWeight": 700}}]}
                                        ]
                                    }
                                ]
                            },
                            # Border Strokes & Colors
                            {
                                "tag": "div",
                                "style": {
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "padding": "24px",
                                    "backgroundColor": "rgba(15, 23, 42, 0.8)",
                                    "borderRadius": "20px",
                                    "borderWidth": 1.0,
                                    "borderColor": "rgba(16, 185, 129, 0.3)"
                                },
                                "children": [
                                    {"tag": "span", "content": "BORDER STROKE WEIGHTS (borderWidth: 1px to 5px)", "style": {"color": "#10b981", "fontSize": "13px", "fontWeight": 800, "marginBottom": "12px"}},
                                    {
                                        "tag": "div",
                                        "style": {"display": "flex", "flexDirection": "row", "gap": "12px"},
                                        "children": [
                                            {"tag": "div", "style": {"borderWidth": 1.0, "borderColor": "#10b981", "padding": "10px", "borderRadius": "8px", "flexGrow": 1.0, "textAlign": "center"}, "children": [{"tag": "span", "content": "1.0px Stroke", "style": {"color": "#fff", "fontSize": "11px"}}]},
                                            {"tag": "div", "style": {"borderWidth": 2.5, "borderColor": "#34d399", "padding": "10px", "borderRadius": "8px", "flexGrow": 1.0, "textAlign": "center"}, "children": [{"tag": "span", "content": "2.5px Stroke", "style": {"color": "#fff", "fontSize": "11px", "fontWeight": 700}}]},
                                            {"tag": "div", "style": {"borderWidth": 5.0, "borderColor": "#6ee7b7", "padding": "10px", "borderRadius": "8px", "flexGrow": 1.0, "textAlign": "center"}, "children": [{"tag": "span", "content": "5.0px Stroke", "style": {"color": "#fff", "fontSize": "11px", "fontWeight": 900}}]}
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

def scene_11_backdrop_filter():
    return {
        "id": "scene_11_backdrop_filter",
        "duration": "2.5s",
        "background": "radial-gradient(circle at 50% 30%, #1e1b4b 0%, #030408 90%)",
        "nodes": [
            {
                "tag": "div",
                "style": {
                    "display": "flex",
                    "flexDirection": "column",
                    "width": "100%",
                    "height": "100%",
                    "padding": "50px 80px",
                    "position": "relative"
                },
                "children": [
                    make_header(
                        "Phase 1: Cinematic Frosted Glassmorphism",
                        "SKIA BACKDROP BLUR",
                        "Real-time backdrop filtering blurring underlying geometry through rounded glass panels",
                        "backdropFilter: 'blur(20px) brightness(1.1)' | SaveLayerRec::backdrop"
                    ),
                    # Background Orbs
                    {
                        "tag": "div",
                        "style": {
                            "position": "relative",
                            "width": "100%",
                            "height": "500px",
                            "flexGrow": 1.0,
                            "overflow": "hidden",
                            "borderRadius": "24px"
                        },
                        "children": [
                            # Vivid Orbs in background
                            {
                                "tag": "div",
                                "style": {
                                    "position": "absolute",
                                    "top": "30px",
                                    "left": "100px",
                                    "width": "300px",
                                    "height": "300px",
                                    "borderRadius": "50%",
                                    "background": "linear-gradient(135deg, #f43f5e, #fb923c)"
                                }
                            },
                            {
                                "tag": "div",
                                "style": {
                                    "position": "absolute",
                                    "top": "90px",
                                    "left": "550px",
                                    "width": "340px",
                                    "height": "340px",
                                    "borderRadius": "50%",
                                    "background": "linear-gradient(135deg, #06b6d4, #3b82f6)"
                                }
                            },
                            {
                                "tag": "div",
                                "style": {
                                    "position": "absolute",
                                    "top": "40px",
                                    "right": "120px",
                                    "width": "280px",
                                    "height": "280px",
                                    "borderRadius": "50%",
                                    "background": "linear-gradient(135deg, #a855f7, #ec4899)"
                                }
                            },
                            # Frosted Glass Cards floating directly over the orbs
                            {
                                "tag": "div",
                                "style": {
                                    "position": "absolute",
                                    "top": "60px",
                                    "left": "60px",
                                    "right": "60px",
                                    "display": "grid",
                                    "gridTemplateColumns": "1fr 1fr 1fr",
                                    "gap": "30px"
                                },
                                "children": [
                                    {
                                        "tag": "div",
                                        "style": {
                                            "display": "flex",
                                            "flexDirection": "column",
                                            "padding": "32px",
                                            "backdropFilter": "blur(20px) brightness(1.15)",
                                            "backgroundColor": "rgba(255, 255, 255, 0.08)",
                                            "borderRadius": "24px",
                                            "borderWidth": 1.5,
                                            "borderColor": "rgba(255, 255, 255, 0.25)",
                                            "boxShadow": "0 20px 40px rgba(0, 0, 0, 0.4)"
                                        },
                                        "children": [
                                            {"tag": "span", "content": "FROSTED GLASS #1", "style": {"color": "#ffffff", "fontSize": "13px", "fontWeight": 800}},
                                            {"tag": "h3", "content": "blur(20px)", "style": {"color": "#ffffff", "fontSize": "26px", "fontWeight": 900, "marginTop": "8px"}},
                                            {"tag": "p", "content": "Diffuses sunset red orb beneath with crystal-clear frosted glass.", "style": {"color": "#f1f5f9", "fontSize": "14px", "lineHeight": 1.5, "marginTop": "8px"}}
                                        ]
                                    },
                                    {
                                        "tag": "div",
                                        "style": {
                                            "display": "flex",
                                            "flexDirection": "column",
                                            "padding": "32px",
                                            "backdropFilter": "blur(32px) saturate(180%)",
                                            "backgroundColor": "rgba(255, 255, 255, 0.1)",
                                            "borderRadius": "24px",
                                            "borderWidth": 1.5,
                                            "borderColor": "rgba(255, 255, 255, 0.3)",
                                            "boxShadow": "0 20px 40px rgba(0, 0, 0, 0.4)"
                                        },
                                        "children": [
                                            {"tag": "span", "content": "FROSTED GLASS #2", "style": {"color": "#ffffff", "fontSize": "13px", "fontWeight": 800}},
                                            {"tag": "h3", "content": "blur(32px) saturate", "style": {"color": "#ffffff", "fontSize": "26px", "fontWeight": 900, "marginTop": "8px"}},
                                            {"tag": "p", "content": "Intensifies cyan/blue light rays with deep optical diffusion.", "style": {"color": "#f1f5f9", "fontSize": "14px", "lineHeight": 1.5, "marginTop": "8px"}}
                                        ]
                                    },
                                    {
                                        "tag": "div",
                                        "style": {
                                            "display": "flex",
                                            "flexDirection": "column",
                                            "padding": "32px",
                                            "backdropFilter": "blur(24px) contrast(120%)",
                                            "backgroundColor": "rgba(255, 255, 255, 0.08)",
                                            "borderRadius": "24px",
                                            "borderWidth": 1.5,
                                            "borderColor": "rgba(255, 255, 255, 0.25)",
                                            "boxShadow": "0 20px 40px rgba(0, 0, 0, 0.4)"
                                        },
                                        "children": [
                                            {"tag": "span", "content": "FROSTED GLASS #3", "style": {"color": "#ffffff", "fontSize": "13px", "fontWeight": 800}},
                                            {"tag": "h3", "content": "blur(24px) contrast", "style": {"color": "#ffffff", "fontSize": "26px", "fontWeight": 900, "marginTop": "8px"}},
                                            {"tag": "p", "content": "Smooth edge clipping preserves rounded corners automatically.", "style": {"color": "#f1f5f9", "fontSize": "14px", "lineHeight": 1.5, "marginTop": "8px"}}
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

def scene_12_gradient_text():
    return {
        "id": "scene_12_gradient_text",
        "duration": "2.5s",
        "background": "radial-gradient(circle at 50% 20%, #1e1b4b 0%, #030408 90%)",
        "nodes": [
            {
                "tag": "div",
                "style": {
                    "display": "flex",
                    "flexDirection": "column",
                    "width": "100%",
                    "height": "100%",
                    "padding": "50px 80px"
                },
                "children": [
                    make_header(
                        "Phase 1: Gradient Shaded Typography",
                        "TEXT FOREGROUND SHADERS",
                        "Linear gradient fills applied directly across glyph vector contours via backgroundClip: text",
                        "backgroundClip: 'text' | linear-gradient(...) text shader"
                    ),
                    {
                        "tag": "div",
                        "style": {
                            "display": "flex",
                            "flexDirection": "column",
                            "justifyContent": "center",
                            "gap": "32px",
                            "width": "100%",
                            "flexGrow": 1.0
                        },
                        "children": [
                            # Fire Sunset Gradient Heading
                            {
                                "tag": "div",
                                "style": {"display": "flex", "flexDirection": "column"},
                                "children": [
                                    {"tag": "span", "content": "SUNSET FIRE SHADER", "style": {"color": "#f43f5e", "fontSize": "13px", "fontWeight": 800, "marginBottom": "4px"}},
                                    {
                                        "tag": "h1",
                                        "content": "IRIDESCENT FLAME VECTOR STACK",
                                        "style": {
                                            "background": "linear-gradient(90deg, #f43f5e, #fb923c, #facc15)",
                                            "backgroundClip": "text",
                                            "fontSize": "58px",
                                            "fontWeight": 900,
                                            "letterSpacing": -1.0
                                        }
                                    }
                                ]
                            },
                            # Cyan Holographic Gradient Heading
                            {
                                "tag": "div",
                                "style": {"display": "flex", "flexDirection": "column"},
                                "children": [
                                    {"tag": "span", "content": "CYAN HOLOGRAPHIC SHADER", "style": {"color": "#38bdf8", "fontSize": "13px", "fontWeight": 800, "marginBottom": "4px"}},
                                    {
                                        "tag": "h1",
                                        "content": "CYBERNETIC QUANTUM COMPUTING",
                                        "style": {
                                            "background": "linear-gradient(90deg, #38bdf8, #818cf8, #c084fc)",
                                            "backgroundClip": "text",
                                            "fontSize": "58px",
                                            "fontWeight": 900,
                                            "letterSpacing": -1.0
                                        }
                                    }
                                ]
                            },
                            # Aurora Emerald Gradient Heading
                            {
                                "tag": "div",
                                "style": {"display": "flex", "flexDirection": "column"},
                                "children": [
                                    {"tag": "span", "content": "AURORA EMERALD SHADER", "style": {"color": "#10b981", "fontSize": "13px", "fontWeight": 800, "marginBottom": "4px"}},
                                    {
                                        "tag": "h1",
                                        "content": "100% NATIVE RUST ENGINE ACCELERATION",
                                        "style": {
                                            "background": "linear-gradient(90deg, #34d399, #10b981, #06b6d4)",
                                            "backgroundClip": "text",
                                            "fontSize": "58px",
                                            "fontWeight": 900,
                                            "letterSpacing": -1.0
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

def scene_13_css_filters():
    return {
        "id": "scene_13_css_filters",
        "duration": "2.5s",
        "background": "radial-gradient(circle at 50% 20%, #1e1b4b 0%, #030408 90%)",
        "nodes": [
            {
                "tag": "div",
                "style": {
                    "display": "flex",
                    "flexDirection": "column",
                    "width": "100%",
                    "height": "100%",
                    "padding": "50px 80px"
                },
                "children": [
                    make_header(
                        "Phase 1: Post-Processing Filter Pipeline",
                        "SKIA COLOR FILTERS",
                        "Demonstrating blur, grayscale, sepia, invert, hue-rotate, contrast, and drop-shadow",
                        "filter: blur | grayscale | sepia | invert | hue-rotate | contrast | saturate | drop-shadow"
                    ),
                    {
                        "tag": "div",
                        "style": {
                            "display": "grid",
                            "gridTemplateColumns": "1fr 1fr 1fr",
                            "gap": "24px",
                            "width": "100%",
                            "flexGrow": 1.0
                        },
                        "children": [
                            # Filter 1: blur(6px)
                            {
                                "tag": "div",
                                "style": {
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "justifyContent": "center",
                                    "alignItems": "center",
                                    "padding": "24px",
                                    "background": "linear-gradient(135deg, #f43f5e, #fb923c)",
                                    "borderRadius": "20px",
                                    "filter": "blur(6px)"
                                },
                                "children": [
                                    {"tag": "h3", "content": "filter: blur(6px)", "style": {"color": "#ffffff", "fontSize": "22px", "fontWeight": 900}}
                                ]
                            },
                            # Filter 2: grayscale(100%)
                            {
                                "tag": "div",
                                "style": {
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "justifyContent": "center",
                                    "alignItems": "center",
                                    "padding": "24px",
                                    "background": "linear-gradient(135deg, #06b6d4, #3b82f6)",
                                    "borderRadius": "20px",
                                    "filter": "grayscale(100%)"
                                },
                                "children": [
                                    {"tag": "h3", "content": "filter: grayscale(100%)", "style": {"color": "#ffffff", "fontSize": "22px", "fontWeight": 900}}
                                ]
                            },
                            # Filter 3: sepia(90%)
                            {
                                "tag": "div",
                                "style": {
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "justifyContent": "center",
                                    "alignItems": "center",
                                    "padding": "24px",
                                    "background": "linear-gradient(135deg, #a855f7, #ec4899)",
                                    "borderRadius": "20px",
                                    "filter": "sepia(90%)"
                                },
                                "children": [
                                    {"tag": "h3", "content": "filter: sepia(90%)", "style": {"color": "#ffffff", "fontSize": "22px", "fontWeight": 900}}
                                ]
                            },
                            # Filter 4: invert(90%)
                            {
                                "tag": "div",
                                "style": {
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "justifyContent": "center",
                                    "alignItems": "center",
                                    "padding": "24px",
                                    "background": "linear-gradient(135deg, #10b981, #06b6d4)",
                                    "borderRadius": "20px",
                                    "filter": "invert(90%)"
                                },
                                "children": [
                                    {"tag": "h3", "content": "filter: invert(90%)", "style": {"color": "#ffffff", "fontSize": "22px", "fontWeight": 900}}
                                ]
                            },
                            # Filter 5: hue-rotate(180deg)
                            {
                                "tag": "div",
                                "style": {
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "justifyContent": "center",
                                    "alignItems": "center",
                                    "padding": "24px",
                                    "background": "linear-gradient(135deg, #f59e0b, #ef4444)",
                                    "borderRadius": "20px",
                                    "filter": "hue-rotate(180deg)"
                                },
                                "children": [
                                    {"tag": "h3", "content": "filter: hue-rotate(180deg)", "style": {"color": "#ffffff", "fontSize": "22px", "fontWeight": 900}}
                                ]
                            },
                            # Filter 6: drop-shadow + contrast
                            {
                                "tag": "div",
                                "style": {
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "justifyContent": "center",
                                    "alignItems": "center",
                                    "padding": "24px",
                                    "background": "linear-gradient(135deg, #6366f1, #a855f7)",
                                    "borderRadius": "20px",
                                    "filter": "drop-shadow(0 15px 30px rgba(99, 102, 241, 0.7)) contrast(150%)"
                                },
                                "children": [
                                    {"tag": "h3", "content": "filter: drop-shadow(...) contrast", "style": {"color": "#ffffff", "fontSize": "20px", "fontWeight": 900}}
                                ]
                            }
                        ]
                    }
                ]
            }
        ]
    }

def scene_14_mix_blend_modes():
    return {
        "id": "scene_14_mix_blend_modes",
        "duration": "2.5s",
        "background": "radial-gradient(circle at 50% 20%, #1e1b4b 0%, #030408 90%)",
        "nodes": [
            {
                "tag": "div",
                "style": {
                    "display": "flex",
                    "flexDirection": "column",
                    "width": "100%",
                    "height": "100%",
                    "padding": "50px 80px"
                },
                "children": [
                    make_header(
                        "Phase 1: Cinematic Mix Blend Modes",
                        "COMPOSITING MODES",
                        "Demonstrating screen, multiply, overlay, color-dodge, difference, and hard-light blend modes",
                        "mixBlendMode: screen | multiply | overlay | color-dodge | difference | hard-light"
                    ),
                    {
                        "tag": "div",
                        "style": {
                            "display": "grid",
                            "gridTemplateColumns": "1fr 1fr 1fr",
                            "gridTemplateRows": "230px 230px",
                            "gap": "24px",
                            "width": "100%",
                            "flexGrow": 1.0
                        },
                        "children": [
                            # Group 1: Screen (Add Light)
                            {
                                "tag": "div",
                                "style": {
                                    "position": "relative",
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "alignItems": "center",
                                    "justifyContent": "center",
                                    "padding": "20px",
                                    "backgroundColor": "#0f172a",
                                    "borderRadius": "20px",
                                    "borderWidth": 1.0,
                                    "borderColor": "rgba(56, 189, 248, 0.4)",
                                    "overflow": "hidden"
                                },
                                "children": [
                                    {"tag": "div", "style": {"position": "absolute", "width": "140px", "height": "140px", "borderRadius": "50%", "backgroundColor": "#f43f5e", "transform": "translateX(-30px)"}},
                                    {"tag": "div", "style": {"position": "absolute", "width": "140px", "height": "140px", "borderRadius": "50%", "backgroundColor": "#06b6d4", "mixBlendMode": "screen", "transform": "translateX(30px)"}},
                                    {"tag": "span", "content": "mixBlendMode: screen", "style": {"position": "absolute", "bottom": "16px", "color": "#fff", "fontSize": "13px", "fontWeight": 800}}
                                ]
                            },
                            # Group 2: Multiply
                            {
                                "tag": "div",
                                "style": {
                                    "position": "relative",
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "alignItems": "center",
                                    "justifyContent": "center",
                                    "padding": "20px",
                                    "backgroundColor": "#f1f5f9",
                                    "borderRadius": "20px",
                                    "borderWidth": 1.0,
                                    "borderColor": "rgba(99, 102, 241, 0.4)",
                                    "overflow": "hidden"
                                },
                                "children": [
                                    {"tag": "div", "style": {"position": "absolute", "width": "140px", "height": "140px", "borderRadius": "50%", "backgroundColor": "#3b82f6", "transform": "translateX(-30px)"}},
                                    {"tag": "div", "style": {"position": "absolute", "width": "140px", "height": "140px", "borderRadius": "50%", "backgroundColor": "#ec4899", "mixBlendMode": "multiply", "transform": "translateX(30px)"}},
                                    {"tag": "span", "content": "mixBlendMode: multiply", "style": {"position": "absolute", "bottom": "16px", "color": "#0f172a", "fontSize": "13px", "fontWeight": 800}}
                                ]
                            },
                            # Group 3: Color Dodge
                            {
                                "tag": "div",
                                "style": {
                                    "position": "relative",
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "alignItems": "center",
                                    "justifyContent": "center",
                                    "padding": "20px",
                                    "backgroundColor": "#0f172a",
                                    "borderRadius": "20px",
                                    "borderWidth": 1.0,
                                    "borderColor": "rgba(245, 158, 11, 0.4)",
                                    "overflow": "hidden"
                                },
                                "children": [
                                    {"tag": "div", "style": {"position": "absolute", "width": "140px", "height": "140px", "borderRadius": "50%", "backgroundColor": "#8b5cf6", "transform": "translateX(-30px)"}},
                                    {"tag": "div", "style": {"position": "absolute", "width": "140px", "height": "140px", "borderRadius": "50%", "backgroundColor": "#f59e0b", "mixBlendMode": "color-dodge", "transform": "translateX(30px)"}},
                                    {"tag": "span", "content": "mixBlendMode: color-dodge", "style": {"position": "absolute", "bottom": "16px", "color": "#fff", "fontSize": "13px", "fontWeight": 800}}
                                ]
                            },
                            # Group 4: Difference
                            {
                                "tag": "div",
                                "style": {
                                    "position": "relative",
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "alignItems": "center",
                                    "justifyContent": "center",
                                    "padding": "20px",
                                    "backgroundColor": "#1e293b",
                                    "borderRadius": "20px",
                                    "borderWidth": 1.0,
                                    "borderColor": "rgba(236, 72, 153, 0.4)",
                                    "overflow": "hidden"
                                },
                                "children": [
                                    {"tag": "div", "style": {"position": "absolute", "width": "140px", "height": "140px", "borderRadius": "50%", "backgroundColor": "#10b981", "transform": "translateX(-30px)"}},
                                    {"tag": "div", "style": {"position": "absolute", "width": "140px", "height": "140px", "borderRadius": "50%", "backgroundColor": "#f43f5e", "mixBlendMode": "difference", "transform": "translateX(30px)"}},
                                    {"tag": "span", "content": "mixBlendMode: difference", "style": {"position": "absolute", "bottom": "16px", "color": "#fff", "fontSize": "13px", "fontWeight": 800}}
                                ]
                            },
                            # Group 5: Overlay
                            {
                                "tag": "div",
                                "style": {
                                    "position": "relative",
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "alignItems": "center",
                                    "justifyContent": "center",
                                    "padding": "20px",
                                    "backgroundColor": "#0f172a",
                                    "borderRadius": "20px",
                                    "borderWidth": 1.0,
                                    "borderColor": "rgba(168, 85, 247, 0.4)",
                                    "overflow": "hidden"
                                },
                                "children": [
                                    {"tag": "div", "style": {"position": "absolute", "width": "140px", "height": "140px", "borderRadius": "50%", "backgroundColor": "#6366f1", "transform": "translateX(-30px)"}},
                                    {"tag": "div", "style": {"position": "absolute", "width": "140px", "height": "140px", "borderRadius": "50%", "backgroundColor": "#a855f7", "mixBlendMode": "overlay", "transform": "translateX(30px)"}},
                                    {"tag": "span", "content": "mixBlendMode: overlay", "style": {"position": "absolute", "bottom": "16px", "color": "#fff", "fontSize": "13px", "fontWeight": 800}}
                                ]
                            },
                            # Group 6: Hard-Light
                            {
                                "tag": "div",
                                "style": {
                                    "position": "relative",
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "alignItems": "center",
                                    "justifyContent": "center",
                                    "padding": "20px",
                                    "backgroundColor": "#0f172a",
                                    "borderRadius": "20px",
                                    "borderWidth": 1.0,
                                    "borderColor": "rgba(16, 185, 129, 0.4)",
                                    "overflow": "hidden"
                                },
                                "children": [
                                    {"tag": "div", "style": {"position": "absolute", "width": "140px", "height": "140px", "borderRadius": "50%", "backgroundColor": "#0ea5e9", "transform": "translateX(-30px)"}},
                                    {"tag": "div", "style": {"position": "absolute", "width": "140px", "height": "140px", "borderRadius": "50%", "backgroundColor": "#10b981", "mixBlendMode": "hard-light", "transform": "translateX(30px)"}},
                                    {"tag": "span", "content": "mixBlendMode: hard-light", "style": {"position": "absolute", "bottom": "16px", "color": "#fff", "fontSize": "13px", "fontWeight": 800}}
                                ]
                            }
                        ]
                    }
                ]
            }
        ]
    }

def scene_15_transforms_media():
    return {
        "id": "scene_15_transforms_media",
        "duration": "2.5s",
        "background": "radial-gradient(circle at 50% 20%, #1e1b4b 0%, #030408 90%)",
        "nodes": [
            {
                "tag": "div",
                "style": {
                    "display": "flex",
                    "flexDirection": "column",
                    "width": "100%",
                    "height": "100%",
                    "padding": "50px 80px"
                },
                "children": [
                    make_header(
                        "2D Transforms, Object-Fit & Visibility",
                        "SPATIAL MATRICES & MEDIA",
                        "Demonstrating 4x4 matrix transforms (translate, rotate, scale), media object-fit modes, and display: none",
                        "transform: rotate / scale / translate | objectFit: contain / cover / fill | display: none"
                    ),
                    {
                        "tag": "div",
                        "style": {
                            "display": "grid",
                            "gridTemplateColumns": "1fr 1fr",
                            "gap": "28px",
                            "width": "100%",
                            "flexGrow": 1.0
                        },
                        "children": [
                            # Left Card: 2D Transforms
                            {
                                "tag": "div",
                                "style": {
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "padding": "24px",
                                    "backgroundColor": "rgba(15, 23, 42, 0.8)",
                                    "borderRadius": "20px",
                                    "borderWidth": 1.0,
                                    "borderColor": "rgba(99, 102, 241, 0.3)"
                                },
                                "children": [
                                    {"tag": "span", "content": "2D MATRIX TRANSFORMS (transform)", "style": {"color": "#818cf8", "fontSize": "13px", "fontWeight": 800, "marginBottom": "16px"}},
                                    {
                                        "tag": "div",
                                        "style": {"display": "flex", "flexDirection": "row", "justifyContent": "spaceAround", "alignItems": "center", "height": "220px"},
                                        "children": [
                                            {
                                                "tag": "div",
                                                "style": {
                                                    "padding": "18px 24px",
                                                    "backgroundColor": "#6366f1",
                                                    "borderRadius": "14px",
                                                    "transform": "rotate(-10deg) scale(0.95)",
                                                    "boxShadow": "0 10px 25px rgba(99, 102, 241, 0.4)"
                                                },
                                                "children": [{"tag": "span", "content": "rotate(-10deg)", "style": {"color": "#fff", "fontSize": "13px", "fontWeight": 800}}]
                                            },
                                            {
                                                "tag": "div",
                                                "style": {
                                                    "padding": "18px 24px",
                                                    "backgroundColor": "#ec4899",
                                                    "borderRadius": "14px",
                                                    "transform": "translateX(10px) translateY(-15px) scale(1.05)",
                                                    "boxShadow": "0 10px 25px rgba(236, 72, 153, 0.4)"
                                                },
                                                "children": [{"tag": "span", "content": "translate + scale", "style": {"color": "#fff", "fontSize": "13px", "fontWeight": 800}}]
                                            },
                                            {
                                                "tag": "div",
                                                "style": {
                                                    "padding": "18px 24px",
                                                    "backgroundColor": "#10b981",
                                                    "borderRadius": "14px",
                                                    "transform": "rotate(12deg) scaleX(1.15)",
                                                    "boxShadow": "0 10px 25px rgba(16, 185, 129, 0.4)"
                                                },
                                                "children": [{"tag": "span", "content": "rotate(12deg)", "style": {"color": "#fff", "fontSize": "13px", "fontWeight": 800}}]
                                            }
                                        ]
                                    },
                                    # display: none test node (omitted from layout)
                                    {
                                        "tag": "div",
                                        "style": {"display": "none"},
                                        "children": [{"tag": "span", "content": "Hidden element (display: none)"}]
                                    },
                                    {"tag": "span", "content": "Sibling rendered normally — display: none element skipped cleanly by Taffy", "style": {"color": "#94a3b8", "fontSize": "12px", "marginTop": "10px"}}
                                ]
                            },
                            # Right Card: Media Object-Fit
                            {
                                "tag": "div",
                                "style": {
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "padding": "24px",
                                    "backgroundColor": "rgba(15, 23, 42, 0.8)",
                                    "borderRadius": "20px",
                                    "borderWidth": 1.0,
                                    "borderColor": "rgba(56, 189, 248, 0.3)"
                                },
                                "children": [
                                    {"tag": "span", "content": "MEDIA SCALE FITTING (objectFit: contain / cover / fill)", "style": {"color": "#38bdf8", "fontSize": "13px", "fontWeight": 800, "marginBottom": "16px"}},
                                    {
                                        "tag": "div",
                                        "style": {"display": "flex", "flexDirection": "row", "gap": "16px", "justifyContent": "spaceBetween"},
                                        "children": [
                                            {
                                                "tag": "div",
                                                "style": {"display": "flex", "flexDirection": "column", "alignItems": "center"},
                                                "children": [
                                                    {
                                                        "tag": "img",
                                                        "attrs": {"src": "assets/logo.png"},
                                                        "style": {"width": "140px", "height": "140px", "objectFit": "contain", "backgroundColor": "#0f172a", "borderRadius": "12px", "borderWidth": 1.0, "borderColor": "#334155"}
                                                    },
                                                    {"tag": "span", "content": "contain", "style": {"color": "#38bdf8", "fontSize": "12px", "fontWeight": 700, "marginTop": "8px"}}
                                                ]
                                            },
                                            {
                                                "tag": "div",
                                                "style": {"display": "flex", "flexDirection": "column", "alignItems": "center"},
                                                "children": [
                                                    {
                                                        "tag": "img",
                                                        "attrs": {"src": "assets/logo.png"},
                                                        "style": {"width": "140px", "height": "140px", "objectFit": "cover", "backgroundColor": "#0f172a", "borderRadius": "12px", "borderWidth": 1.0, "borderColor": "#334155"}
                                                    },
                                                    {"tag": "span", "content": "cover", "style": {"color": "#10b981", "fontSize": "12px", "fontWeight": 700, "marginTop": "8px"}}
                                                ]
                                            },
                                            {
                                                "tag": "div",
                                                "style": {"display": "flex", "flexDirection": "column", "alignItems": "center"},
                                                "children": [
                                                    {
                                                        "tag": "img",
                                                        "attrs": {"src": "assets/logo.png"},
                                                        "style": {"width": "140px", "height": "140px", "objectFit": "fill", "backgroundColor": "#0f172a", "borderRadius": "12px", "borderWidth": 1.0, "borderColor": "#334155"}
                                                    },
                                                    {"tag": "span", "content": "fill", "style": {"color": "#ec4899", "fontSize": "12px", "fontWeight": 700, "marginTop": "8px"}}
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
        ]
    }

def main():
    project = {
        "version": "1.0",
        "meta": {
            "title": "J2V Native Rust — CSS Styles Complete Showcase",
            "width": 1920,
            "height": 1080,
            "fps": 30,
            "background": "#07090e"
        },
        "scenes": [
            scene_1_flexbox_flow(),
            scene_2_flex_mechanics(),
            scene_3_grid_engine(),
            scene_4_box_dimensions(),
            scene_5_spacing_matrix(),
            scene_6_positioning_stacking(),
            scene_7_typography_formatting(),
            scene_8_text_alignments_rtl(),
            scene_9_backgrounds_radii(),
            scene_10_borders_shadows(),
            scene_11_backdrop_filter(),
            scene_12_gradient_text(),
            scene_13_css_filters(),
            scene_14_mix_blend_modes(),
            scene_15_transforms_media()
        ]
    }

    out_file = "/root/orca/workspaces/j2v-HiC/rust-viability/rust/examples/css-styles-showcase.json"
    with open(out_file, "w") as f:
        json.dump(project, f, indent=2)
    print(f"Successfully generated {out_file} with {len(project['scenes'])} scenes.")

if __name__ == "__main__":
    main()
