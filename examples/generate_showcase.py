#!/usr/bin/env python3
"""
Generates the comprehensive 21-scene CSS styles showcase for J2V Native Rust.
Demonstrates all 104 currently supported CSS styles (Phases 1-6).
"""

import json
import os

def scene_01_flexbox_flow():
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
                    {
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
                                        "content": "Flexbox Flow, Direction & Alignment",
                                        "style": {
                                            "color": "#f8fafc",
                                            "fontSize": "40px",
                                            "fontWeight": 900,
                                            "letterSpacing": -0.5
                                        }
                                    },
                                    {
                                        "tag": "span",
                                        "content": "Demonstrating flex directions, wrapping modes, and axis alignments",
                                        "style": {
                                            "color": "#94a3b8",
                                            "fontSize": "17px",
                                            "fontWeight": 500
                                        },
                                        "animationIn": {
                                            "preset": "fadeIn",
                                            "duration": "0.4s",
                                            "delay": "0.05s"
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
                                        "content": "CSS LAYOUT ENGINE",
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
                                        },
                                        "animationIn": {
                                            "preset": "fadeIn",
                                            "duration": "0.4s",
                                            "delay": "0.05s"
                                        }
                                    },
                                    {
                                        "tag": "span",
                                        "content": "display: flex | flexDirection | flexWrap | justifyContent | alignItems",
                                        "style": {
                                            "color": "#c084fc",
                                            "fontSize": "12px",
                                            "fontFamily": "Fira Code",
                                            "fontWeight": 600,
                                            "padding": "4px 10px",
                                            "backgroundColor": "rgba(192, 132, 252, 0.1)",
                                            "borderRadius": "8px"
                                        },
                                        "animationIn": {
                                            "preset": "fadeIn",
                                            "duration": "0.4s",
                                            "delay": "0.05s"
                                        }
                                    }
                                ]
                            }
                        ]
                    },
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
                                    {
                                        "tag": "span",
                                        "content": "FLEX DIRECTION & REVERSE ORDERS",
                                        "style": {
                                            "color": "#818cf8",
                                            "fontSize": "13px",
                                            "fontWeight": 800,
                                            "marginBottom": "12px"
                                        }
                                    },
                                    {
                                        "tag": "div",
                                        "style": {
                                            "display": "flex",
                                            "flexDirection": "row",
                                            "gap": "10px",
                                            "marginBottom": "14px"
                                        },
                                        "children": [
                                            {
                                                "tag": "div",
                                                "style": {
                                                    "display": "flex",
                                                    "flexDirection": "row",
                                                    "gap": "8px",
                                                    "padding": "10px",
                                                    "backgroundColor": "rgba(30, 41, 59, 0.8)",
                                                    "borderRadius": "10px",
                                                    "flexGrow": 1.0
                                                },
                                                "children": [
                                                    {
                                                        "tag": "span",
                                                        "content": "row: 1",
                                                        "style": {
                                                            "color": "#ffffff",
                                                            "backgroundColor": "#6366f1",
                                                            "padding": "6px 12px",
                                                            "borderRadius": "6px",
                                                            "fontSize": "12px",
                                                            "fontWeight": 700
                                                        },
                                                        "animations": [
                                                            {
                                                                "trigger": "0.6s",
                                                                "duration": "1.2s",
                                                                "easing": "easeInOut",
                                                                "properties": {
                                                                    "transform": {
                                                                        "from": "scale(0.92)",
                                                                        "to": "scale(1.08)"
                                                                    }
                                                                }
                                                            }
                                                        ]
                                                    },
                                                    {
                                                        "tag": "span",
                                                        "content": "2",
                                                        "style": {
                                                            "color": "#ffffff",
                                                            "backgroundColor": "#818cf8",
                                                            "padding": "6px 12px",
                                                            "borderRadius": "6px",
                                                            "fontSize": "12px",
                                                            "fontWeight": 700
                                                        },
                                                        "animations": [
                                                            {
                                                                "trigger": "0.6s",
                                                                "duration": "1.2s",
                                                                "easing": "easeInOut",
                                                                "properties": {
                                                                    "transform": {
                                                                        "from": "scale(0.92)",
                                                                        "to": "scale(1.08)"
                                                                    }
                                                                }
                                                            }
                                                        ]
                                                    },
                                                    {
                                                        "tag": "span",
                                                        "content": "3",
                                                        "style": {
                                                            "color": "#ffffff",
                                                            "backgroundColor": "#a5b4fc",
                                                            "padding": "6px 12px",
                                                            "borderRadius": "6px",
                                                            "fontSize": "12px",
                                                            "fontWeight": 700
                                                        }
                                                    }
                                                ]
                                            }
                                        ]
                                    },
                                    {
                                        "tag": "div",
                                        "style": {
                                            "display": "flex",
                                            "flexDirection": "row-reverse",
                                            "gap": "8px",
                                            "padding": "10px",
                                            "backgroundColor": "rgba(30, 41, 59, 0.8)",
                                            "borderRadius": "10px",
                                            "marginBottom": "14px"
                                        },
                                        "children": [
                                            {
                                                "tag": "span",
                                                "content": "row-reverse: 1",
                                                "style": {
                                                    "color": "#ffffff",
                                                    "backgroundColor": "#ec4899",
                                                    "padding": "6px 12px",
                                                    "borderRadius": "6px",
                                                    "fontSize": "12px",
                                                    "fontWeight": 700
                                                }
                                            },
                                            {
                                                "tag": "span",
                                                "content": "2",
                                                "style": {
                                                    "color": "#ffffff",
                                                    "backgroundColor": "#f472b6",
                                                    "padding": "6px 12px",
                                                    "borderRadius": "6px",
                                                    "fontSize": "12px",
                                                    "fontWeight": 700
                                                }
                                            },
                                            {
                                                "tag": "span",
                                                "content": "3",
                                                "style": {
                                                    "color": "#ffffff",
                                                    "backgroundColor": "#fbcfe8",
                                                    "padding": "6px 12px",
                                                    "borderRadius": "6px",
                                                    "fontSize": "12px",
                                                    "fontWeight": 700
                                                }
                                            }
                                        ]
                                    },
                                    {
                                        "tag": "div",
                                        "style": {
                                            "display": "flex",
                                            "flexDirection": "row",
                                            "gap": "12px"
                                        },
                                        "children": [
                                            {
                                                "tag": "div",
                                                "style": {
                                                    "display": "flex",
                                                    "flexDirection": "column",
                                                    "gap": "6px",
                                                    "padding": "10px",
                                                    "backgroundColor": "rgba(30, 41, 59, 0.8)",
                                                    "borderRadius": "10px",
                                                    "flexGrow": 1.0
                                                },
                                                "children": [
                                                    {
                                                        "tag": "span",
                                                        "content": "column: A",
                                                        "style": {
                                                            "color": "#ffffff",
                                                            "backgroundColor": "#10b981",
                                                            "padding": "4px 8px",
                                                            "borderRadius": "4px",
                                                            "fontSize": "11px",
                                                            "fontWeight": 700
                                                        },
                                                        "animations": [
                                                            {
                                                                "trigger": "0.6s",
                                                                "duration": "1.2s",
                                                                "easing": "easeInOut",
                                                                "properties": {
                                                                    "transform": {
                                                                        "from": "scale(0.92)",
                                                                        "to": "scale(1.08)"
                                                                    }
                                                                }
                                                            }
                                                        ]
                                                    },
                                                    {
                                                        "tag": "span",
                                                        "content": "B",
                                                        "style": {
                                                            "color": "#ffffff",
                                                            "backgroundColor": "#34d399",
                                                            "padding": "4px 8px",
                                                            "borderRadius": "4px",
                                                            "fontSize": "11px",
                                                            "fontWeight": 700
                                                        },
                                                        "animations": [
                                                            {
                                                                "trigger": "0.6s",
                                                                "duration": "1.2s",
                                                                "easing": "easeInOut",
                                                                "properties": {
                                                                    "transform": {
                                                                        "from": "scale(0.92)",
                                                                        "to": "scale(1.08)"
                                                                    }
                                                                }
                                                            }
                                                        ]
                                                    }
                                                ]
                                            },
                                            {
                                                "tag": "div",
                                                "style": {
                                                    "display": "flex",
                                                    "flexDirection": "column-reverse",
                                                    "gap": "6px",
                                                    "padding": "10px",
                                                    "backgroundColor": "rgba(30, 41, 59, 0.8)",
                                                    "borderRadius": "10px",
                                                    "flexGrow": 1.0
                                                },
                                                "children": [
                                                    {
                                                        "tag": "span",
                                                        "content": "col-rev: A",
                                                        "style": {
                                                            "color": "#ffffff",
                                                            "backgroundColor": "#f59e0b",
                                                            "padding": "4px 8px",
                                                            "borderRadius": "4px",
                                                            "fontSize": "11px",
                                                            "fontWeight": 700
                                                        },
                                                        "animations": [
                                                            {
                                                                "trigger": "0.6s",
                                                                "duration": "1.2s",
                                                                "easing": "easeInOut",
                                                                "properties": {
                                                                    "transform": {
                                                                        "from": "scale(0.92)",
                                                                        "to": "scale(1.08)"
                                                                    }
                                                                }
                                                            }
                                                        ]
                                                    },
                                                    {
                                                        "tag": "span",
                                                        "content": "B",
                                                        "style": {
                                                            "color": "#ffffff",
                                                            "backgroundColor": "#fbbf24",
                                                            "padding": "4px 8px",
                                                            "borderRadius": "4px",
                                                            "fontSize": "11px",
                                                            "fontWeight": 700
                                                        },
                                                        "animations": [
                                                            {
                                                                "trigger": "0.6s",
                                                                "duration": "1.2s",
                                                                "easing": "easeInOut",
                                                                "properties": {
                                                                    "transform": {
                                                                        "from": "scale(0.92)",
                                                                        "to": "scale(1.08)"
                                                                    }
                                                                }
                                                            }
                                                        ]
                                                    }
                                                ]
                                            }
                                        ]
                                    }
                                ],
                                "animationIn": {
                                    "preset": "fadeInUp",
                                    "duration": "0.5s",
                                    "delay": "0.1s"
                                }
                            },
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
                                    {
                                        "tag": "span",
                                        "content": "FLEX WRAPPING DYNAMICS (flexWrap)",
                                        "style": {
                                            "color": "#38bdf8",
                                            "fontSize": "13px",
                                            "fontWeight": 800,
                                            "marginBottom": "12px"
                                        }
                                    },
                                    {
                                        "tag": "span",
                                        "content": "flexWrap: wrap (auto-wrapping pills)",
                                        "style": {
                                            "color": "#94a3b8",
                                            "fontSize": "12px",
                                            "marginBottom": "6px"
                                        }
                                    },
                                    {
                                        "tag": "div",
                                        "style": {
                                            "display": "flex",
                                            "flexDirection": "row",
                                            "flexWrap": "wrap",
                                            "gap": "8px",
                                            "padding": "12px",
                                            "backgroundColor": "rgba(30, 41, 59, 0.8)",
                                            "borderRadius": "10px",
                                            "marginBottom": "14px"
                                        },
                                        "children": [
                                            {
                                                "tag": "span",
                                                "content": "Rust 1.99",
                                                "style": {
                                                    "backgroundColor": "#3b82f6",
                                                    "color": "#fff",
                                                    "padding": "6px 14px",
                                                    "borderRadius": "14px",
                                                    "fontSize": "12px",
                                                    "fontWeight": 700
                                                }
                                            },
                                            {
                                                "tag": "span",
                                                "content": "Skia GPU",
                                                "style": {
                                                    "backgroundColor": "#06b6d4",
                                                    "color": "#fff",
                                                    "padding": "6px 14px",
                                                    "borderRadius": "14px",
                                                    "fontSize": "12px",
                                                    "fontWeight": 700
                                                }
                                            },
                                            {
                                                "tag": "span",
                                                "content": "Taffy Flex/Grid",
                                                "style": {
                                                    "backgroundColor": "#10b981",
                                                    "color": "#fff",
                                                    "padding": "6px 14px",
                                                    "borderRadius": "14px",
                                                    "fontSize": "12px",
                                                    "fontWeight": 700
                                                }
                                            },
                                            {
                                                "tag": "span",
                                                "content": "HarfBuzz BiDi",
                                                "style": {
                                                    "backgroundColor": "#a855f7",
                                                    "color": "#fff",
                                                    "padding": "6px 14px",
                                                    "borderRadius": "14px",
                                                    "fontSize": "12px",
                                                    "fontWeight": 700
                                                }
                                            },
                                            {
                                                "tag": "span",
                                                "content": "Zero Node.js",
                                                "style": {
                                                    "backgroundColor": "#f43f5e",
                                                    "color": "#fff",
                                                    "padding": "6px 14px",
                                                    "borderRadius": "14px",
                                                    "fontSize": "12px",
                                                    "fontWeight": 700
                                                }
                                            },
                                            {
                                                "tag": "span",
                                                "content": "Direct MP4 Encode",
                                                "style": {
                                                    "backgroundColor": "#eab308",
                                                    "color": "#fff",
                                                    "padding": "6px 14px",
                                                    "borderRadius": "14px",
                                                    "fontSize": "12px",
                                                    "fontWeight": 700
                                                }
                                            }
                                        ]
                                    },
                                    {
                                        "tag": "span",
                                        "content": "flexWrap: wrap-reverse",
                                        "style": {
                                            "color": "#94a3b8",
                                            "fontSize": "12px",
                                            "marginBottom": "6px"
                                        }
                                    },
                                    {
                                        "tag": "div",
                                        "style": {
                                            "display": "flex",
                                            "flexDirection": "row",
                                            "flexWrap": "wrap-reverse",
                                            "gap": "8px",
                                            "padding": "12px",
                                            "backgroundColor": "rgba(30, 41, 59, 0.8)",
                                            "borderRadius": "10px"
                                        },
                                        "children": [
                                            {
                                                "tag": "span",
                                                "content": "Bottom Layer 1",
                                                "style": {
                                                    "backgroundColor": "#6366f1",
                                                    "color": "#fff",
                                                    "padding": "4px 10px",
                                                    "borderRadius": "8px",
                                                    "fontSize": "11px"
                                                }
                                            },
                                            {
                                                "tag": "span",
                                                "content": "Bottom Layer 2",
                                                "style": {
                                                    "backgroundColor": "#6366f1",
                                                    "color": "#fff",
                                                    "padding": "4px 10px",
                                                    "borderRadius": "8px",
                                                    "fontSize": "11px"
                                                }
                                            },
                                            {
                                                "tag": "span",
                                                "content": "Overflow Stack Upwards",
                                                "style": {
                                                    "backgroundColor": "#ec4899",
                                                    "color": "#fff",
                                                    "padding": "4px 10px",
                                                    "borderRadius": "8px",
                                                    "fontSize": "11px"
                                                }
                                            }
                                        ]
                                    }
                                ],
                                "animationIn": {
                                    "preset": "slideInLeft",
                                    "duration": "0.5s",
                                    "delay": "0.2s"
                                }
                            },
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
                                    {
                                        "tag": "span",
                                        "content": "JUSTIFY CONTENT (MAIN AXIS)",
                                        "style": {
                                            "color": "#10b981",
                                            "fontSize": "13px",
                                            "fontWeight": 800,
                                            "marginBottom": "12px"
                                        }
                                    },
                                    {
                                        "tag": "div",
                                        "style": {
                                            "display": "flex",
                                            "flexDirection": "row",
                                            "justifyContent": "spaceBetween",
                                            "padding": "8px 12px",
                                            "backgroundColor": "rgba(30, 41, 59, 0.8)",
                                            "borderRadius": "8px",
                                            "marginBottom": "10px"
                                        },
                                        "children": [
                                            {
                                                "tag": "span",
                                                "content": "spaceBetween",
                                                "style": {
                                                    "color": "#10b981",
                                                    "fontSize": "12px",
                                                    "fontWeight": 700
                                                }
                                            },
                                            {
                                                "tag": "span",
                                                "content": "Middle",
                                                "style": {
                                                    "color": "#cbd5e1",
                                                    "fontSize": "12px"
                                                }
                                            },
                                            {
                                                "tag": "span",
                                                "content": "End",
                                                "style": {
                                                    "color": "#10b981",
                                                    "fontSize": "12px",
                                                    "fontWeight": 700
                                                }
                                            }
                                        ]
                                    },
                                    {
                                        "tag": "div",
                                        "style": {
                                            "display": "flex",
                                            "flexDirection": "row",
                                            "justifyContent": "center",
                                            "gap": "12px",
                                            "padding": "8px 12px",
                                            "backgroundColor": "rgba(30, 41, 59, 0.8)",
                                            "borderRadius": "8px",
                                            "marginBottom": "10px"
                                        },
                                        "children": [
                                            {
                                                "tag": "span",
                                                "content": "center",
                                                "style": {
                                                    "color": "#38bdf8",
                                                    "fontSize": "12px",
                                                    "fontWeight": 700
                                                }
                                            },
                                            {
                                                "tag": "span",
                                                "content": "Centered Hub",
                                                "style": {
                                                    "color": "#fff",
                                                    "fontSize": "12px"
                                                }
                                            }
                                        ]
                                    },
                                    {
                                        "tag": "div",
                                        "style": {
                                            "display": "flex",
                                            "flexDirection": "row",
                                            "justifyContent": "spaceEvenly",
                                            "padding": "8px 12px",
                                            "backgroundColor": "rgba(30, 41, 59, 0.8)",
                                            "borderRadius": "8px",
                                            "marginBottom": "10px"
                                        },
                                        "children": [
                                            {
                                                "tag": "span",
                                                "content": "space-evenly",
                                                "style": {
                                                    "color": "#f59e0b",
                                                    "fontSize": "11px",
                                                    "fontWeight": 700
                                                }
                                            },
                                            {
                                                "tag": "span",
                                                "content": "Equal A",
                                                "style": {
                                                    "color": "#fff",
                                                    "fontSize": "11px"
                                                }
                                            },
                                            {
                                                "tag": "span",
                                                "content": "Equal B",
                                                "style": {
                                                    "color": "#fff",
                                                    "fontSize": "11px"
                                                }
                                            }
                                        ]
                                    },
                                    {
                                        "tag": "div",
                                        "style": {
                                            "display": "flex",
                                            "flexDirection": "row",
                                            "justifyContent": "flexEnd",
                                            "gap": "10px",
                                            "padding": "8px 12px",
                                            "backgroundColor": "rgba(30, 41, 59, 0.8)",
                                            "borderRadius": "8px"
                                        },
                                        "children": [
                                            {
                                                "tag": "span",
                                                "content": "flexEnd / spaceAround",
                                                "style": {
                                                    "color": "#ec4899",
                                                    "fontSize": "12px",
                                                    "fontWeight": 700
                                                }
                                            }
                                        ]
                                    }
                                ],
                                "animationIn": {
                                    "preset": "zoomIn",
                                    "duration": "0.5s",
                                    "delay": "0.3s"
                                }
                            },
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
                                    {
                                        "tag": "span",
                                        "content": "ALIGN ITEMS (CROSS AXIS)",
                                        "style": {
                                            "color": "#ec4899",
                                            "fontSize": "13px",
                                            "fontWeight": 800,
                                            "marginBottom": "12px"
                                        }
                                    },
                                    {
                                        "tag": "div",
                                        "style": {
                                            "display": "flex",
                                            "flexDirection": "row",
                                            "gap": "10px",
                                            "alignItems": "flexStart",
                                            "height": "65px",
                                            "padding": "8px",
                                            "backgroundColor": "rgba(30, 41, 59, 0.8)",
                                            "borderRadius": "8px",
                                            "marginBottom": "10px"
                                        },
                                        "children": [
                                            {
                                                "tag": "span",
                                                "content": "alignItems: flexStart",
                                                "style": {
                                                    "backgroundColor": "#ec4899",
                                                    "color": "#fff",
                                                    "padding": "4px 8px",
                                                    "borderRadius": "4px",
                                                    "fontSize": "11px"
                                                }
                                            },
                                            {
                                                "tag": "span",
                                                "content": "Top Aligned",
                                                "style": {
                                                    "backgroundColor": "#64748b",
                                                    "color": "#fff",
                                                    "padding": "8px 12px",
                                                    "borderRadius": "4px",
                                                    "fontSize": "11px"
                                                }
                                            }
                                        ]
                                    },
                                    {
                                        "tag": "div",
                                        "style": {
                                            "display": "flex",
                                            "flexDirection": "row",
                                            "gap": "10px",
                                            "alignItems": "center",
                                            "height": "65px",
                                            "padding": "8px",
                                            "backgroundColor": "rgba(30, 41, 59, 0.8)",
                                            "borderRadius": "8px"
                                        },
                                        "children": [
                                            {
                                                "tag": "span",
                                                "content": "alignItems: center / stretch / baseline",
                                                "style": {
                                                    "backgroundColor": "#6366f1",
                                                    "color": "#fff",
                                                    "padding": "6px 12px",
                                                    "borderRadius": "6px",
                                                    "fontSize": "12px",
                                                    "fontWeight": 700
                                                }
                                            },
                                            {
                                                "tag": "span",
                                                "content": "Centered Vertical",
                                                "style": {
                                                    "color": "#38bdf8",
                                                    "fontSize": "12px",
                                                    "fontWeight": 600
                                                }
                                            }
                                        ]
                                    }
                                ],
                                "animationIn": {
                                    "preset": "popIn",
                                    "duration": "0.5s",
                                    "delay": "0.4s"
                                }
                            }
                        ]
                    }
                ]
            }
        ]
    }

def scene_02_flex_mechanics():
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
                    {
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
                                        "content": "Flex Item Mechanics & Sizing",
                                        "style": {
                                            "color": "#f8fafc",
                                            "fontSize": "40px",
                                            "fontWeight": 900,
                                            "letterSpacing": -0.5
                                        }
                                    },
                                    {
                                        "tag": "span",
                                        "content": "Demonstrating flexGrow proportional weights, flexShrink, flexBasis, and alignSelf overrides",
                                        "style": {
                                            "color": "#94a3b8",
                                            "fontSize": "17px",
                                            "fontWeight": 500
                                        },
                                        "animationIn": {
                                            "preset": "fadeIn",
                                            "duration": "0.4s",
                                            "delay": "0.05s"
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
                                        "content": "CHILD ITEM CONTROLS",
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
                                        },
                                        "animationIn": {
                                            "preset": "fadeIn",
                                            "duration": "0.4s",
                                            "delay": "0.05s"
                                        }
                                    },
                                    {
                                        "tag": "span",
                                        "content": "flexGrow | flexShrink | flexBasis | alignSelf | alignContent",
                                        "style": {
                                            "color": "#c084fc",
                                            "fontSize": "12px",
                                            "fontFamily": "Fira Code",
                                            "fontWeight": 600,
                                            "padding": "4px 10px",
                                            "backgroundColor": "rgba(192, 132, 252, 0.1)",
                                            "borderRadius": "8px"
                                        },
                                        "animationIn": {
                                            "preset": "fadeIn",
                                            "duration": "0.4s",
                                            "delay": "0.05s"
                                        }
                                    }
                                ]
                            }
                        ]
                    },
                    {
                        "tag": "div",
                        "style": {
                            "display": "flex",
                            "flexDirection": "column",
                            "gap": "20px",
                            "flexGrow": 1.0
                        },
                        "children": [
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
                                    {
                                        "tag": "span",
                                        "content": "PROPORTIONAL SPACE EXPANSION: flexGrow 1.0 vs 2.0 vs 3.0",
                                        "style": {
                                            "color": "#818cf8",
                                            "fontSize": "13px",
                                            "fontWeight": 800,
                                            "marginBottom": "10px"
                                        }
                                    },
                                    {
                                        "tag": "div",
                                        "style": {
                                            "display": "flex",
                                            "flexDirection": "row",
                                            "gap": "12px",
                                            "width": "100%"
                                        },
                                        "children": [
                                            {
                                                "tag": "div",
                                                "style": {
                                                    "flexGrow": 1.0,
                                                    "backgroundColor": "#6366f1",
                                                    "padding": "18px",
                                                    "borderRadius": "10px",
                                                    "textAlign": "center"
                                                },
                                                "children": [
                                                    {
                                                        "tag": "span",
                                                        "content": "flexGrow: 1.0 (1x)",
                                                        "style": {
                                                            "color": "#fff",
                                                            "fontWeight": 700,
                                                            "fontSize": "14px"
                                                        },
                                                        "animations": [
                                                            {
                                                                "trigger": "0.6s",
                                                                "duration": "1.2s",
                                                                "easing": "easeInOut",
                                                                "properties": {
                                                                    "transform": {
                                                                        "from": "scale(0.94)",
                                                                        "to": "scale(1.06)"
                                                                    },
                                                                    "backgroundColor": {
                                                                        "from": "rgba(56, 189, 248, 0.7)",
                                                                        "to": "rgba(34, 197, 94, 0.85)"
                                                                    }
                                                                }
                                                            }
                                                        ]
                                                    }
                                                ]
                                            },
                                            {
                                                "tag": "div",
                                                "style": {
                                                    "flexGrow": 2.0,
                                                    "backgroundColor": "#8b5cf6",
                                                    "padding": "18px",
                                                    "borderRadius": "10px",
                                                    "textAlign": "center"
                                                },
                                                "children": [
                                                    {
                                                        "tag": "span",
                                                        "content": "flexGrow: 2.0 (2x)",
                                                        "style": {
                                                            "color": "#fff",
                                                            "fontWeight": 700,
                                                            "fontSize": "14px"
                                                        },
                                                        "animations": [
                                                            {
                                                                "trigger": "0.6s",
                                                                "duration": "1.2s",
                                                                "easing": "easeInOut",
                                                                "properties": {
                                                                    "transform": {
                                                                        "from": "scale(0.94)",
                                                                        "to": "scale(1.06)"
                                                                    },
                                                                    "backgroundColor": {
                                                                        "from": "rgba(56, 189, 248, 0.7)",
                                                                        "to": "rgba(34, 197, 94, 0.85)"
                                                                    }
                                                                }
                                                            }
                                                        ]
                                                    }
                                                ]
                                            },
                                            {
                                                "tag": "div",
                                                "style": {
                                                    "flexGrow": 3.0,
                                                    "backgroundColor": "#ec4899",
                                                    "padding": "18px",
                                                    "borderRadius": "10px",
                                                    "textAlign": "center"
                                                },
                                                "children": [
                                                    {
                                                        "tag": "span",
                                                        "content": "flexGrow: 3.0 (3x)",
                                                        "style": {
                                                            "color": "#fff",
                                                            "fontWeight": 700,
                                                            "fontSize": "14px"
                                                        },
                                                        "animations": [
                                                            {
                                                                "trigger": "0.6s",
                                                                "duration": "1.2s",
                                                                "easing": "easeInOut",
                                                                "properties": {
                                                                    "transform": {
                                                                        "from": "scale(0.94)",
                                                                        "to": "scale(1.06)"
                                                                    },
                                                                    "backgroundColor": {
                                                                        "from": "rgba(56, 189, 248, 0.7)",
                                                                        "to": "rgba(34, 197, 94, 0.85)"
                                                                    }
                                                                }
                                                            }
                                                        ]
                                                    }
                                                ]
                                            }
                                        ]
                                    }
                                ],
                                "animationIn": {
                                    "preset": "fadeInUp",
                                    "duration": "0.5s",
                                    "delay": "0.1s"
                                }
                            },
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
                                            {
                                                "tag": "span",
                                                "content": "BASE SIZE & SHRINK DEFENSE (flexBasis & flexShrink)",
                                                "style": {
                                                    "color": "#38bdf8",
                                                    "fontSize": "13px",
                                                    "fontWeight": 800,
                                                    "marginBottom": "10px"
                                                }
                                            },
                                            {
                                                "tag": "div",
                                                "style": {
                                                    "display": "flex",
                                                    "flexDirection": "row",
                                                    "gap": "12px"
                                                },
                                                "children": [
                                                    {
                                                        "tag": "div",
                                                        "style": {
                                                            "flexBasis": "220px",
                                                            "flexShrink": 0.0,
                                                            "backgroundColor": "#0284c7",
                                                            "padding": "14px",
                                                            "borderRadius": "8px"
                                                        },
                                                        "children": [
                                                            {
                                                                "tag": "span",
                                                                "content": "basis: 220px (shrink: 0)",
                                                                "style": {
                                                                    "color": "#fff",
                                                                    "fontSize": "12px",
                                                                    "fontWeight": 700
                                                                }
                                                            }
                                                        ]
                                                    },
                                                    {
                                                        "tag": "div",
                                                        "style": {
                                                            "flexBasis": "40%",
                                                            "flexShrink": 1.0,
                                                            "backgroundColor": "#0ea5e9",
                                                            "padding": "14px",
                                                            "borderRadius": "8px",
                                                            "flexGrow": 1.0
                                                        },
                                                        "children": [
                                                            {
                                                                "tag": "span",
                                                                "content": "basis: 40% (shrink: 1.0)",
                                                                "style": {
                                                                    "color": "#fff",
                                                                    "fontSize": "12px",
                                                                    "fontWeight": 700
                                                                }
                                                            }
                                                        ]
                                                    }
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
                                            {
                                                "tag": "span",
                                                "content": "INDIVIDUAL CROSS-AXIS OVERRIDES (alignSelf & alignContent)",
                                                "style": {
                                                    "color": "#10b981",
                                                    "fontSize": "13px",
                                                    "fontWeight": 800,
                                                    "marginBottom": "10px"
                                                }
                                            },
                                            {
                                                "tag": "div",
                                                "style": {
                                                    "display": "flex",
                                                    "flexDirection": "row",
                                                    "alignItems": "flexStart",
                                                    "alignContent": "spaceBetween",
                                                    "height": "90px",
                                                    "gap": "10px",
                                                    "padding": "8px",
                                                    "backgroundColor": "rgba(30, 41, 59, 0.7)",
                                                    "borderRadius": "8px"
                                                },
                                                "children": [
                                                    {
                                                        "tag": "div",
                                                        "style": {
                                                            "alignSelf": "flexStart",
                                                            "backgroundColor": "#10b981",
                                                            "padding": "6px 10px",
                                                            "borderRadius": "6px"
                                                        },
                                                        "children": [
                                                            {
                                                                "tag": "span",
                                                                "content": "self: start",
                                                                "style": {
                                                                    "color": "#fff",
                                                                    "fontSize": "11px",
                                                                    "fontWeight": 700
                                                                }
                                                            }
                                                        ]
                                                    },
                                                    {
                                                        "tag": "div",
                                                        "style": {
                                                            "alignSelf": "center",
                                                            "backgroundColor": "#059669",
                                                            "padding": "6px 10px",
                                                            "borderRadius": "6px"
                                                        },
                                                        "children": [
                                                            {
                                                                "tag": "span",
                                                                "content": "self: center",
                                                                "style": {
                                                                    "color": "#fff",
                                                                    "fontSize": "11px",
                                                                    "fontWeight": 700
                                                                }
                                                            }
                                                        ]
                                                    },
                                                    {
                                                        "tag": "div",
                                                        "style": {
                                                            "alignSelf": "flexEnd",
                                                            "backgroundColor": "#047857",
                                                            "padding": "6px 10px",
                                                            "borderRadius": "6px"
                                                        },
                                                        "children": [
                                                            {
                                                                "tag": "span",
                                                                "content": "self: end",
                                                                "style": {
                                                                    "color": "#fff",
                                                                    "fontSize": "11px",
                                                                    "fontWeight": 700
                                                                }
                                                            }
                                                        ]
                                                    },
                                                    {
                                                        "tag": "div",
                                                        "style": {
                                                            "alignSelf": "stretch",
                                                            "backgroundColor": "#0f766e",
                                                            "padding": "6px 10px",
                                                            "borderRadius": "6px"
                                                        },
                                                        "children": [
                                                            {
                                                                "tag": "span",
                                                                "content": "self: stretch",
                                                                "style": {
                                                                    "color": "#fff",
                                                                    "fontSize": "11px",
                                                                    "fontWeight": 700
                                                                }
                                                            }
                                                        ]
                                                    }
                                                ]
                                            }
                                        ]
                                    }
                                ],
                                "animationIn": {
                                    "preset": "slideInLeft",
                                    "duration": "0.5s",
                                    "delay": "0.2s"
                                }
                            }
                        ]
                    }
                ]
            }
        ]
    }

def scene_03_grid_engine():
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
                    {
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
                                        "content": "CSS Grid Engine & Track Matrix",
                                        "style": {
                                            "color": "#f8fafc",
                                            "fontSize": "40px",
                                            "fontWeight": 900,
                                            "letterSpacing": -0.5
                                        }
                                    },
                                    {
                                        "tag": "span",
                                        "content": "Demonstrating multi-track templates, fractional units, span coordinates, and dynamic repeat()",
                                        "style": {
                                            "color": "#94a3b8",
                                            "fontSize": "17px",
                                            "fontWeight": 500
                                        },
                                        "animationIn": {
                                            "preset": "fadeIn",
                                            "duration": "0.4s",
                                            "delay": "0.05s"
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
                                        "content": "2D GRID SYSTEM",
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
                                        },
                                        "animationIn": {
                                            "preset": "fadeIn",
                                            "duration": "0.4s",
                                            "delay": "0.05s"
                                        }
                                    },
                                    {
                                        "tag": "span",
                                        "content": "display: grid | gridTemplateColumns | gridTemplateRows | gridColumn | gridRow",
                                        "style": {
                                            "color": "#c084fc",
                                            "fontSize": "12px",
                                            "fontFamily": "Fira Code",
                                            "fontWeight": 600,
                                            "padding": "4px 10px",
                                            "backgroundColor": "rgba(192, 132, 252, 0.1)",
                                            "borderRadius": "8px"
                                        },
                                        "animationIn": {
                                            "preset": "fadeIn",
                                            "duration": "0.4s",
                                            "delay": "0.05s"
                                        }
                                    }
                                ]
                            }
                        ]
                    },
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
                                            {
                                                "tag": "span",
                                                "content": "FEATURED HERO CELL",
                                                "style": {
                                                    "color": "#818cf8",
                                                    "fontSize": "13px",
                                                    "fontWeight": 800
                                                }
                                            },
                                            {
                                                "tag": "h3",
                                                "content": "gridRow: span 2",
                                                "style": {
                                                    "color": "#ffffff",
                                                    "fontSize": "22px",
                                                    "fontWeight": 800,
                                                    "marginTop": "8px"
                                                }
                                            },
                                            {
                                                "tag": "p",
                                                "content": "Multi-row spanning powered by Taffy 0.6 CSS Grid solver. Handles explicit fractional sizing & automated line placements.",
                                                "style": {
                                                    "color": "#cbd5e1",
                                                    "fontSize": "13px",
                                                    "lineHeight": 1.4,
                                                    "marginTop": "8px"
                                                }
                                            }
                                        ]
                                    },
                                    {
                                        "tag": "div",
                                        "style": {
                                            "display": "flex",
                                            "flexDirection": "row",
                                            "gap": "10px"
                                        },
                                        "children": [
                                            {
                                                "tag": "span",
                                                "content": "2fr Column Track",
                                                "style": {
                                                    "backgroundColor": "#6366f1",
                                                    "color": "#fff",
                                                    "padding": "6px 14px",
                                                    "borderRadius": "12px",
                                                    "fontSize": "12px",
                                                    "fontWeight": 700
                                                }
                                            }
                                        ]
                                    }
                                ],
                                "animationIn": {
                                    "preset": "fadeInUp",
                                    "duration": "0.5s",
                                    "delay": "0.1s"
                                }
                            },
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
                                    {
                                        "tag": "span",
                                        "content": "SPAN 2 COLUMNS: gridColumn: 'span 2'",
                                        "style": {
                                            "color": "#38bdf8",
                                            "fontSize": "13px",
                                            "fontWeight": 800
                                        }
                                    },
                                    {
                                        "tag": "h4",
                                        "content": "Wide Banner Track (1fr + 1fr combined)",
                                        "style": {
                                            "color": "#fff",
                                            "fontSize": "20px",
                                            "fontWeight": 700,
                                            "marginTop": "6px"
                                        }
                                    },
                                    {
                                        "tag": "span",
                                        "content": "Dynamic horizontal expansion across multiple track lines.",
                                        "style": {
                                            "color": "#94a3b8",
                                            "fontSize": "13px"
                                        }
                                    }
                                ],
                                "animationIn": {
                                    "preset": "slideInLeft",
                                    "duration": "0.5s",
                                    "delay": "0.2s"
                                }
                            },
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
                                    {
                                        "tag": "span",
                                        "content": "CELL [2, 2]",
                                        "style": {
                                            "color": "#10b981",
                                            "fontSize": "12px",
                                            "fontWeight": 800
                                        }
                                    },
                                    {
                                        "tag": "h5",
                                        "content": "1fr Metric Tile",
                                        "style": {
                                            "color": "#fff",
                                            "fontSize": "18px",
                                            "fontWeight": 700,
                                            "marginTop": "4px"
                                        }
                                    },
                                    {
                                        "tag": "span",
                                        "content": "100% Native Skia",
                                        "style": {
                                            "color": "#6ee7b7",
                                            "fontSize": "12px"
                                        }
                                    }
                                ],
                                "animationIn": {
                                    "preset": "zoomIn",
                                    "duration": "0.5s",
                                    "delay": "0.3s"
                                }
                            },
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
                                    {
                                        "tag": "span",
                                        "content": "CELL [2, 3]",
                                        "style": {
                                            "color": "#f43f5e",
                                            "fontSize": "12px",
                                            "fontWeight": 800
                                        }
                                    },
                                    {
                                        "tag": "h5",
                                        "content": "1fr KPI Tile",
                                        "style": {
                                            "color": "#fff",
                                            "fontSize": "18px",
                                            "fontWeight": 700,
                                            "marginTop": "4px"
                                        }
                                    },
                                    {
                                        "tag": "span",
                                        "content": "Zero Overhead",
                                        "style": {
                                            "color": "#fda4af",
                                            "fontSize": "12px"
                                        }
                                    }
                                ],
                                "animationIn": {
                                    "preset": "popIn",
                                    "duration": "0.5s",
                                    "delay": "0.4s"
                                }
                            }
                        ]
                    }
                ]
            }
        ]
    }

def scene_04_box_dimensions():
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
                    {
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
                                        "content": "Box Dimensions & Aspect Ratios",
                                        "style": {
                                            "color": "#f8fafc",
                                            "fontSize": "40px",
                                            "fontWeight": 900,
                                            "letterSpacing": -0.5
                                        }
                                    },
                                    {
                                        "tag": "span",
                                        "content": "Demonstrating length units, min/max dimension bounds, and mathematical aspect ratios",
                                        "style": {
                                            "color": "#94a3b8",
                                            "fontSize": "17px",
                                            "fontWeight": 500
                                        },
                                        "animationIn": {
                                            "preset": "fadeIn",
                                            "duration": "0.4s",
                                            "delay": "0.05s"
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
                                        "content": "GEOMETRY & SIZING",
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
                                        },
                                        "animationIn": {
                                            "preset": "fadeIn",
                                            "duration": "0.4s",
                                            "delay": "0.05s"
                                        }
                                    },
                                    {
                                        "tag": "span",
                                        "content": "width | height | minWidth | minHeight | maxWidth | maxHeight | aspectRatio",
                                        "style": {
                                            "color": "#c084fc",
                                            "fontSize": "12px",
                                            "fontFamily": "Fira Code",
                                            "fontWeight": 600,
                                            "padding": "4px 10px",
                                            "backgroundColor": "rgba(192, 132, 252, 0.1)",
                                            "borderRadius": "8px"
                                        },
                                        "animationIn": {
                                            "preset": "fadeIn",
                                            "duration": "0.4s",
                                            "delay": "0.05s"
                                        }
                                    }
                                ]
                            }
                        ]
                    },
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
                                    {
                                        "tag": "span",
                                        "content": "CINEMATIC 16:9",
                                        "style": {
                                            "color": "#38bdf8",
                                            "fontSize": "13px",
                                            "fontWeight": 800
                                        }
                                    },
                                    {
                                        "tag": "h3",
                                        "content": "aspectRatio: 1.777",
                                        "style": {
                                            "color": "#ffffff",
                                            "fontSize": "22px",
                                            "fontWeight": 800
                                        }
                                    },
                                    {
                                        "tag": "span",
                                        "content": "width: 380px -> height: 214px auto",
                                        "style": {
                                            "color": "#94a3b8",
                                            "fontSize": "13px"
                                        }
                                    }
                                ],
                                "animationIn": {
                                    "preset": "fadeInUp",
                                    "duration": "0.5s",
                                    "delay": "0.1s"
                                }
                            },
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
                                    {
                                        "tag": "span",
                                        "content": "SQUARE 1:1",
                                        "style": {
                                            "color": "#ec4899",
                                            "fontSize": "13px",
                                            "fontWeight": 800
                                        }
                                    },
                                    {
                                        "tag": "h3",
                                        "content": "1.0",
                                        "style": {
                                            "color": "#ffffff",
                                            "fontSize": "32px",
                                            "fontWeight": 900,
                                            "marginTop": "6px"
                                        }
                                    },
                                    {
                                        "tag": "span",
                                        "content": "minWidth/Height 200px",
                                        "style": {
                                            "color": "#fbcfe8",
                                            "fontSize": "11px",
                                            "marginTop": "4px"
                                        }
                                    }
                                ],
                                "animationIn": {
                                    "preset": "slideInLeft",
                                    "duration": "0.5s",
                                    "delay": "0.2s"
                                }
                            },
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
                                    {
                                        "tag": "span",
                                        "content": "CLASSIC 4:3",
                                        "style": {
                                            "color": "#10b981",
                                            "fontSize": "13px",
                                            "fontWeight": 800
                                        }
                                    },
                                    {
                                        "tag": "h3",
                                        "content": "aspectRatio: 1.333",
                                        "style": {
                                            "color": "#ffffff",
                                            "fontSize": "22px",
                                            "fontWeight": 800
                                        }
                                    },
                                    {
                                        "tag": "span",
                                        "content": "maxWidth / maxHeight clamping",
                                        "style": {
                                            "color": "#a7f3d0",
                                            "fontSize": "12px"
                                        }
                                    }
                                ],
                                "animationIn": {
                                    "preset": "zoomIn",
                                    "duration": "0.5s",
                                    "delay": "0.3s"
                                }
                            },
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
                                    {
                                        "tag": "span",
                                        "content": "PORTRAIT 9:16",
                                        "style": {
                                            "color": "#f59e0b",
                                            "fontSize": "11px",
                                            "fontWeight": 800
                                        }
                                    },
                                    {
                                        "tag": "h3",
                                        "content": "0.5625",
                                        "style": {
                                            "color": "#ffffff",
                                            "fontSize": "20px",
                                            "fontWeight": 800
                                        }
                                    },
                                    {
                                        "tag": "span",
                                        "content": "Reels / Shorts",
                                        "style": {
                                            "color": "#fde68a",
                                            "fontSize": "11px"
                                        }
                                    }
                                ],
                                "animationIn": {
                                    "preset": "popIn",
                                    "duration": "0.5s",
                                    "delay": "0.4s"
                                }
                            }
                        ]
                    }
                ]
            }
        ]
    }

def scene_05_spacing_matrix():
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
                    {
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
                                        "content": "Spacing Matrix: Padding, Margin & Gaps",
                                        "style": {
                                            "color": "#f8fafc",
                                            "fontSize": "40px",
                                            "fontWeight": 900,
                                            "letterSpacing": -0.5
                                        }
                                    },
                                    {
                                        "tag": "span",
                                        "content": "Demonstrating directional padding, directional margins, margin auto centering, and row/column gaps",
                                        "style": {
                                            "color": "#94a3b8",
                                            "fontSize": "17px",
                                            "fontWeight": 500
                                        },
                                        "animationIn": {
                                            "preset": "fadeIn",
                                            "duration": "0.4s",
                                            "delay": "0.05s"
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
                                        "content": "BOX MODEL SPACING",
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
                                        },
                                        "animationIn": {
                                            "preset": "fadeIn",
                                            "duration": "0.4s",
                                            "delay": "0.05s"
                                        }
                                    },
                                    {
                                        "tag": "span",
                                        "content": "padding[T/R/B/L] | margin[T/R/B/L, auto] | gap | rowGap | columnGap",
                                        "style": {
                                            "color": "#c084fc",
                                            "fontSize": "12px",
                                            "fontFamily": "Fira Code",
                                            "fontWeight": 600,
                                            "padding": "4px 10px",
                                            "backgroundColor": "rgba(192, 132, 252, 0.1)",
                                            "borderRadius": "8px"
                                        },
                                        "animationIn": {
                                            "preset": "fadeIn",
                                            "duration": "0.4s",
                                            "delay": "0.05s"
                                        }
                                    }
                                ]
                            }
                        ]
                    },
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
                                    {
                                        "tag": "span",
                                        "content": "CONCENTRIC BOX MODEL (MARGIN -> BORDER -> PADDING)",
                                        "style": {
                                            "color": "#818cf8",
                                            "fontSize": "13px",
                                            "fontWeight": 800,
                                            "marginBottom": "12px"
                                        }
                                    },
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
                                            {
                                                "tag": "span",
                                                "content": "paddingTop: 28px | paddingLeft: 36px",
                                                "style": {
                                                    "color": "#a5b4fc",
                                                    "fontSize": "12px",
                                                    "fontWeight": 700
                                                }
                                            },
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
                                                    {
                                                        "tag": "span",
                                                        "content": "Inner Content Box (margin: 14px)",
                                                        "style": {
                                                            "color": "#34d399",
                                                            "fontSize": "13px",
                                                            "fontWeight": 800
                                                        }
                                                    }
                                                ]
                                            }
                                        ]
                                    }
                                ],
                                "animationIn": {
                                    "preset": "fadeInUp",
                                    "duration": "0.5s",
                                    "delay": "0.1s"
                                }
                            },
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
                                    {
                                        "tag": "span",
                                        "content": "MARGIN AUTO & INDEPENDENT ROW / COLUMN GAPS",
                                        "style": {
                                            "color": "#f43f5e",
                                            "fontSize": "13px",
                                            "fontWeight": 800,
                                            "marginBottom": "12px"
                                        }
                                    },
                                    {
                                        "tag": "div",
                                        "style": {
                                            "display": "flex",
                                            "flexDirection": "row",
                                            "padding": "12px",
                                            "backgroundColor": "rgba(30, 41, 59, 0.8)",
                                            "borderRadius": "12px",
                                            "marginBottom": "16px"
                                        },
                                        "children": [
                                            {
                                                "tag": "span",
                                                "content": "Left Edge",
                                                "style": {
                                                    "backgroundColor": "#3b82f6",
                                                    "color": "#fff",
                                                    "padding": "6px 12px",
                                                    "borderRadius": "6px",
                                                    "fontSize": "12px",
                                                    "fontWeight": 700
                                                }
                                            },
                                            {
                                                "tag": "span",
                                                "content": "marginLeft: auto -> Pushed Right",
                                                "style": {
                                                    "marginLeft": "auto",
                                                    "backgroundColor": "#ec4899",
                                                    "color": "#fff",
                                                    "padding": "6px 12px",
                                                    "borderRadius": "6px",
                                                    "fontSize": "12px",
                                                    "fontWeight": 700
                                                }
                                            }
                                        ]
                                    },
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
                                            {
                                                "tag": "div",
                                                "style": {
                                                    "backgroundColor": "#8b5cf6",
                                                    "padding": "10px",
                                                    "borderRadius": "8px",
                                                    "textAlign": "center"
                                                },
                                                "children": [
                                                    {
                                                        "tag": "span",
                                                        "content": "rowGap: 20px",
                                                        "style": {
                                                            "color": "#fff",
                                                            "fontSize": "11px",
                                                            "fontWeight": 700
                                                        }
                                                    }
                                                ]
                                            },
                                            {
                                                "tag": "div",
                                                "style": {
                                                    "backgroundColor": "#8b5cf6",
                                                    "padding": "10px",
                                                    "borderRadius": "8px",
                                                    "textAlign": "center"
                                                },
                                                "children": [
                                                    {
                                                        "tag": "span",
                                                        "content": "columnGap: 10px",
                                                        "style": {
                                                            "color": "#fff",
                                                            "fontSize": "11px",
                                                            "fontWeight": 700
                                                        }
                                                    }
                                                ]
                                            },
                                            {
                                                "tag": "div",
                                                "style": {
                                                    "backgroundColor": "#10b981",
                                                    "padding": "10px",
                                                    "borderRadius": "8px",
                                                    "textAlign": "center"
                                                },
                                                "children": [
                                                    {
                                                        "tag": "span",
                                                        "content": "Lower Left",
                                                        "style": {
                                                            "color": "#fff",
                                                            "fontSize": "11px",
                                                            "fontWeight": 700
                                                        }
                                                    }
                                                ]
                                            },
                                            {
                                                "tag": "div",
                                                "style": {
                                                    "backgroundColor": "#10b981",
                                                    "padding": "10px",
                                                    "borderRadius": "8px",
                                                    "textAlign": "center"
                                                },
                                                "children": [
                                                    {
                                                        "tag": "span",
                                                        "content": "Lower Right",
                                                        "style": {
                                                            "color": "#fff",
                                                            "fontSize": "11px",
                                                            "fontWeight": 700
                                                        }
                                                    }
                                                ]
                                            }
                                        ]
                                    }
                                ],
                                "animationIn": {
                                    "preset": "slideInLeft",
                                    "duration": "0.5s",
                                    "delay": "0.2s"
                                }
                            }
                        ]
                    }
                ]
            }
        ]
    }

def scene_06_positioning_stacking():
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
                    {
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
                                        "content": "Positioning & Stacking Context (Z-Index)",
                                        "style": {
                                            "color": "#f8fafc",
                                            "fontSize": "40px",
                                            "fontWeight": 900,
                                            "letterSpacing": -0.5
                                        }
                                    },
                                    {
                                        "tag": "span",
                                        "content": "Demonstrating absolute positioning, directional offsets, and depth layering via zIndex",
                                        "style": {
                                            "color": "#94a3b8",
                                            "fontSize": "17px",
                                            "fontWeight": 500
                                        },
                                        "animationIn": {
                                            "preset": "fadeIn",
                                            "duration": "0.4s",
                                            "delay": "0.05s"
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
                                        "content": "SPATIAL OVERLAYS",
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
                                        },
                                        "animationIn": {
                                            "preset": "fadeIn",
                                            "duration": "0.4s",
                                            "delay": "0.05s"
                                        }
                                    },
                                    {
                                        "tag": "span",
                                        "content": "position: relative / absolute | top | right | bottom | left | zIndex",
                                        "style": {
                                            "color": "#c084fc",
                                            "fontSize": "12px",
                                            "fontFamily": "Fira Code",
                                            "fontWeight": 600,
                                            "padding": "4px 10px",
                                            "backgroundColor": "rgba(192, 132, 252, 0.1)",
                                            "borderRadius": "8px"
                                        },
                                        "animationIn": {
                                            "preset": "fadeIn",
                                            "duration": "0.4s",
                                            "delay": "0.05s"
                                        }
                                    }
                                ]
                            }
                        ]
                    },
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
                                    {
                                        "tag": "span",
                                        "content": "BASE LAYER (zIndex: 1)",
                                        "style": {
                                            "color": "#94a3b8",
                                            "fontSize": "13px",
                                            "fontWeight": 800
                                        }
                                    },
                                    {
                                        "tag": "h3",
                                        "content": "Card #1",
                                        "style": {
                                            "color": "#fff",
                                            "fontSize": "26px",
                                            "fontWeight": 800,
                                            "marginTop": "6px"
                                        }
                                    },
                                    {
                                        "tag": "span",
                                        "content": "top: 60px | left: 80px",
                                        "style": {
                                            "color": "#64748b",
                                            "fontSize": "13px"
                                        }
                                    }
                                ],
                                "animationIn": {
                                    "preset": "fadeInUp",
                                    "duration": "0.5s",
                                    "delay": "0.1s"
                                }
                            },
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
                                    {
                                        "tag": "span",
                                        "content": "MIDDLE LAYER (zIndex: 10)",
                                        "style": {
                                            "color": "#a5b4fc",
                                            "fontSize": "13px",
                                            "fontWeight": 800
                                        }
                                    },
                                    {
                                        "tag": "h3",
                                        "content": "Card #2 (Overlaps #1)",
                                        "style": {
                                            "color": "#fff",
                                            "fontSize": "26px",
                                            "fontWeight": 800,
                                            "marginTop": "6px"
                                        }
                                    },
                                    {
                                        "tag": "span",
                                        "content": "top: 110px | left: 240px",
                                        "style": {
                                            "color": "#c7d2fe",
                                            "fontSize": "13px"
                                        }
                                    }
                                ],
                                "animationIn": {
                                    "preset": "slideInLeft",
                                    "duration": "0.5s",
                                    "delay": "0.2s"
                                }
                            },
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
                                    {
                                        "tag": "span",
                                        "content": "TOP LAYER (zIndex: 20)",
                                        "style": {
                                            "color": "#a7f3d0",
                                            "fontSize": "13px",
                                            "fontWeight": 800
                                        }
                                    },
                                    {
                                        "tag": "h3",
                                        "content": "Card #3 (Dominant)",
                                        "style": {
                                            "color": "#fff",
                                            "fontSize": "26px",
                                            "fontWeight": 800,
                                            "marginTop": "6px"
                                        }
                                    },
                                    {
                                        "tag": "span",
                                        "content": "top: 160px | left: 420px",
                                        "style": {
                                            "color": "#d1fae5",
                                            "fontSize": "13px"
                                        }
                                    }
                                ],
                                "animationIn": {
                                    "preset": "zoomIn",
                                    "duration": "0.5s",
                                    "delay": "0.3s"
                                }
                            },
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
                                    {
                                        "tag": "span",
                                        "content": "top: 24px | right: 32px (zIndex: 50)",
                                        "style": {
                                            "color": "#fff",
                                            "fontSize": "13px",
                                            "fontWeight": 800
                                        }
                                    }
                                ],
                                "animationIn": {
                                    "preset": "popIn",
                                    "duration": "0.5s",
                                    "delay": "0.4s"
                                }
                            },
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
                                    {
                                        "tag": "span",
                                        "content": "bottom: 24px | left: 32px (zIndex: 100)",
                                        "style": {
                                            "color": "#fff",
                                            "fontSize": "13px",
                                            "fontWeight": 800
                                        }
                                    }
                                ],
                                "animationIn": {
                                    "preset": "slideInRight",
                                    "duration": "0.5s",
                                    "delay": "0.5s"
                                }
                            }
                        ]
                    }
                ]
            }
        ]
    }

def scene_07_typography_formatting():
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
                    {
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
                                        "content": "Typography Engine & Font Formatting",
                                        "style": {
                                            "color": "#f8fafc",
                                            "fontSize": "40px",
                                            "fontWeight": 900,
                                            "letterSpacing": -0.5
                                        }
                                    },
                                    {
                                        "tag": "span",
                                        "content": "Demonstrating font families, numeric & named weights, slants, leading, and tracking",
                                        "style": {
                                            "color": "#94a3b8",
                                            "fontSize": "17px",
                                            "fontWeight": 500
                                        },
                                        "animationIn": {
                                            "preset": "fadeIn",
                                            "duration": "0.4s",
                                            "delay": "0.05s"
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
                                        "content": "TEXT RENDERING",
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
                                        },
                                        "animationIn": {
                                            "preset": "fadeIn",
                                            "duration": "0.4s",
                                            "delay": "0.05s"
                                        }
                                    },
                                    {
                                        "tag": "span",
                                        "content": "color | fontSize | fontFamily | fontWeight | fontStyle | lineHeight | letterSpacing",
                                        "style": {
                                            "color": "#c084fc",
                                            "fontSize": "12px",
                                            "fontFamily": "Fira Code",
                                            "fontWeight": 600,
                                            "padding": "4px 10px",
                                            "backgroundColor": "rgba(192, 132, 252, 0.1)",
                                            "borderRadius": "8px"
                                        },
                                        "animationIn": {
                                            "preset": "fadeIn",
                                            "duration": "0.4s",
                                            "delay": "0.05s"
                                        }
                                    }
                                ]
                            }
                        ]
                    },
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
                                    {
                                        "tag": "span",
                                        "content": "FONT WEIGHTS & STYLES",
                                        "style": {
                                            "color": "#818cf8",
                                            "fontSize": "13px",
                                            "fontWeight": 800,
                                            "marginBottom": "6px"
                                        },
                                        "animations": [
                                            {
                                                "trigger": "0.6s",
                                                "duration": "1.2s",
                                                "easing": "easeInOut",
                                                "properties": {
                                                    "letterSpacing": {
                                                        "from": "0.5px",
                                                        "to": "4px"
                                                    }
                                                }
                                            }
                                        ]
                                    },
                                    {
                                        "tag": "p",
                                        "content": "Weight 100 Thin",
                                        "style": {
                                            "color": "#fff",
                                            "fontSize": "18px",
                                            "fontWeight": 100
                                        },
                                        "animations": [
                                            {
                                                "trigger": "0.6s",
                                                "duration": "1.2s",
                                                "easing": "easeInOut",
                                                "properties": {
                                                    "letterSpacing": {
                                                        "from": "0.5px",
                                                        "to": "4px"
                                                    }
                                                }
                                            }
                                        ]
                                    },
                                    {
                                        "tag": "p",
                                        "content": "Weight 300 Light",
                                        "style": {
                                            "color": "#fff",
                                            "fontSize": "18px",
                                            "fontWeight": 300
                                        },
                                        "animations": [
                                            {
                                                "trigger": "0.6s",
                                                "duration": "1.2s",
                                                "easing": "easeInOut",
                                                "properties": {
                                                    "letterSpacing": {
                                                        "from": "0.5px",
                                                        "to": "4px"
                                                    }
                                                }
                                            }
                                        ]
                                    },
                                    {
                                        "tag": "p",
                                        "content": "Weight 400 Normal",
                                        "style": {
                                            "color": "#fff",
                                            "fontSize": "18px",
                                            "fontWeight": "normal"
                                        },
                                        "animations": [
                                            {
                                                "trigger": "0.6s",
                                                "duration": "1.2s",
                                                "easing": "easeInOut",
                                                "properties": {
                                                    "letterSpacing": {
                                                        "from": "0.5px",
                                                        "to": "4px"
                                                    }
                                                }
                                            }
                                        ]
                                    },
                                    {
                                        "tag": "p",
                                        "content": "Weight 700 Bold",
                                        "style": {
                                            "color": "#fff",
                                            "fontSize": "18px",
                                            "fontWeight": "bold"
                                        },
                                        "animations": [
                                            {
                                                "trigger": "0.6s",
                                                "duration": "1.2s",
                                                "easing": "easeInOut",
                                                "properties": {
                                                    "letterSpacing": {
                                                        "from": "0.5px",
                                                        "to": "4px"
                                                    }
                                                }
                                            }
                                        ]
                                    },
                                    {
                                        "tag": "p",
                                        "content": "Weight 900 Black",
                                        "style": {
                                            "color": "#fff",
                                            "fontSize": "18px",
                                            "fontWeight": 900
                                        },
                                        "animations": [
                                            {
                                                "trigger": "0.6s",
                                                "duration": "1.2s",
                                                "easing": "easeInOut",
                                                "properties": {
                                                    "letterSpacing": {
                                                        "from": "0.5px",
                                                        "to": "4px"
                                                    }
                                                }
                                            }
                                        ]
                                    },
                                    {
                                        "tag": "p",
                                        "content": "fontStyle: italic",
                                        "style": {
                                            "color": "#38bdf8",
                                            "fontSize": "18px",
                                            "fontStyle": "italic"
                                        },
                                        "animations": [
                                            {
                                                "trigger": "0.6s",
                                                "duration": "1.2s",
                                                "easing": "easeInOut",
                                                "properties": {
                                                    "letterSpacing": {
                                                        "from": "0.5px",
                                                        "to": "4px"
                                                    }
                                                }
                                            }
                                        ]
                                    },
                                    {
                                        "tag": "p",
                                        "content": "fontStyle: oblique",
                                        "style": {
                                            "color": "#ec4899",
                                            "fontSize": "18px",
                                            "fontStyle": "oblique"
                                        },
                                        "animations": [
                                            {
                                                "trigger": "0.6s",
                                                "duration": "1.2s",
                                                "easing": "easeInOut",
                                                "properties": {
                                                    "letterSpacing": {
                                                        "from": "0.5px",
                                                        "to": "4px"
                                                    }
                                                }
                                            }
                                        ]
                                    }
                                ],
                                "animationIn": {
                                    "preset": "fadeInUp",
                                    "duration": "0.5s",
                                    "delay": "0.1s"
                                }
                            },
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
                                    {
                                        "tag": "span",
                                        "content": "FONT FAMILIES & COLORS",
                                        "style": {
                                            "color": "#38bdf8",
                                            "fontSize": "13px",
                                            "fontWeight": 800,
                                            "marginBottom": "6px"
                                        },
                                        "animations": [
                                            {
                                                "trigger": "0.6s",
                                                "duration": "1.2s",
                                                "easing": "easeInOut",
                                                "properties": {
                                                    "letterSpacing": {
                                                        "from": "0.5px",
                                                        "to": "4px"
                                                    }
                                                }
                                            }
                                        ]
                                    },
                                    {
                                        "tag": "p",
                                        "content": "Inter Sans-Serif",
                                        "style": {
                                            "color": "#ffffff",
                                            "fontFamily": "Inter",
                                            "fontSize": "20px",
                                            "fontWeight": 600
                                        },
                                        "animations": [
                                            {
                                                "trigger": "0.6s",
                                                "duration": "1.2s",
                                                "easing": "easeInOut",
                                                "properties": {
                                                    "letterSpacing": {
                                                        "from": "0.5px",
                                                        "to": "4px"
                                                    }
                                                }
                                            }
                                        ]
                                    },
                                    {
                                        "tag": "p",
                                        "content": "Fira Code Monospace",
                                        "style": {
                                            "color": "#38bdf8",
                                            "fontFamily": "Fira Code",
                                            "fontSize": "19px",
                                            "fontWeight": 600
                                        },
                                        "animations": [
                                            {
                                                "trigger": "0.6s",
                                                "duration": "1.2s",
                                                "easing": "easeInOut",
                                                "properties": {
                                                    "letterSpacing": {
                                                        "from": "0.5px",
                                                        "to": "4px"
                                                    }
                                                }
                                            }
                                        ]
                                    },
                                    {
                                        "tag": "p",
                                        "content": "Editorial Serif Headline",
                                        "style": {
                                            "color": "#fbcfe8",
                                            "fontFamily": "serif",
                                            "fontSize": "22px",
                                            "fontWeight": 700
                                        },
                                        "animations": [
                                            {
                                                "trigger": "0.6s",
                                                "duration": "1.2s",
                                                "easing": "easeInOut",
                                                "properties": {
                                                    "letterSpacing": {
                                                        "from": "0.5px",
                                                        "to": "4px"
                                                    }
                                                }
                                            }
                                        ]
                                    },
                                    {
                                        "tag": "p",
                                        "content": "color: Hex #38bdf8",
                                        "style": {
                                            "color": "#38bdf8",
                                            "fontSize": "16px",
                                            "fontWeight": 700
                                        },
                                        "animations": [
                                            {
                                                "trigger": "0.6s",
                                                "duration": "1.2s",
                                                "easing": "easeInOut",
                                                "properties": {
                                                    "letterSpacing": {
                                                        "from": "0.5px",
                                                        "to": "4px"
                                                    }
                                                }
                                            }
                                        ]
                                    },
                                    {
                                        "tag": "p",
                                        "content": "color: rgb(244, 63, 94)",
                                        "style": {
                                            "color": "rgb(244, 63, 94)",
                                            "fontSize": "16px",
                                            "fontWeight": 700
                                        },
                                        "animations": [
                                            {
                                                "trigger": "0.6s",
                                                "duration": "1.2s",
                                                "easing": "easeInOut",
                                                "properties": {
                                                    "letterSpacing": {
                                                        "from": "0.5px",
                                                        "to": "4px"
                                                    }
                                                }
                                            }
                                        ]
                                    },
                                    {
                                        "tag": "p",
                                        "content": "color: rgba(168, 85, 247, 0.8)",
                                        "style": {
                                            "color": "rgba(168, 85, 247, 0.8)",
                                            "fontSize": "16px",
                                            "fontWeight": 700
                                        },
                                        "animations": [
                                            {
                                                "trigger": "0.6s",
                                                "duration": "1.2s",
                                                "easing": "easeInOut",
                                                "properties": {
                                                    "letterSpacing": {
                                                        "from": "0.5px",
                                                        "to": "4px"
                                                    }
                                                }
                                            }
                                        ]
                                    }
                                ],
                                "animationIn": {
                                    "preset": "slideInLeft",
                                    "duration": "0.5s",
                                    "delay": "0.2s"
                                }
                            },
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
                                    {
                                        "tag": "span",
                                        "content": "LINE HEIGHT & KERNING",
                                        "style": {
                                            "color": "#10b981",
                                            "fontSize": "13px",
                                            "fontWeight": 800,
                                            "marginBottom": "6px"
                                        },
                                        "animations": [
                                            {
                                                "trigger": "0.6s",
                                                "duration": "1.2s",
                                                "easing": "easeInOut",
                                                "properties": {
                                                    "letterSpacing": {
                                                        "from": "0.5px",
                                                        "to": "4px"
                                                    }
                                                }
                                            }
                                        ]
                                    },
                                    {
                                        "tag": "p",
                                        "content": "Tight Leading (lineHeight: 1.1)<br>Compacts vertical text stack cleanly.",
                                        "style": {
                                            "color": "#ffffff",
                                            "fontSize": "15px",
                                            "lineHeight": 1.1
                                        },
                                        "animations": [
                                            {
                                                "trigger": "0.6s",
                                                "duration": "1.2s",
                                                "easing": "easeInOut",
                                                "properties": {
                                                    "letterSpacing": {
                                                        "from": "0.5px",
                                                        "to": "4px"
                                                    }
                                                }
                                            }
                                        ]
                                    },
                                    {
                                        "tag": "p",
                                        "content": "Comfortable Leading (lineHeight: 1.8)<br>Expands reading cadence with natural breathing room.",
                                        "style": {
                                            "color": "#a7f3d0",
                                            "fontSize": "15px",
                                            "lineHeight": 1.8
                                        },
                                        "animations": [
                                            {
                                                "trigger": "0.6s",
                                                "duration": "1.2s",
                                                "easing": "easeInOut",
                                                "properties": {
                                                    "letterSpacing": {
                                                        "from": "0.5px",
                                                        "to": "4px"
                                                    }
                                                }
                                            }
                                        ]
                                    },
                                    {
                                        "tag": "p",
                                        "content": "TRACKING: +4.0px",
                                        "style": {
                                            "color": "#f59e0b",
                                            "fontSize": "14px",
                                            "fontWeight": 800,
                                            "letterSpacing": 4.0
                                        },
                                        "animations": [
                                            {
                                                "trigger": "0.6s",
                                                "duration": "1.2s",
                                                "easing": "easeInOut",
                                                "properties": {
                                                    "letterSpacing": {
                                                        "from": "0.5px",
                                                        "to": "4px"
                                                    }
                                                }
                                            }
                                        ]
                                    },
                                    {
                                        "tag": "p",
                                        "content": "EXPANDED: +8.0px",
                                        "style": {
                                            "color": "#ec4899",
                                            "fontSize": "14px",
                                            "fontWeight": 900,
                                            "letterSpacing": 8.0
                                        },
                                        "animations": [
                                            {
                                                "trigger": "0.6s",
                                                "duration": "1.2s",
                                                "easing": "easeInOut",
                                                "properties": {
                                                    "letterSpacing": {
                                                        "from": "0.5px",
                                                        "to": "4px"
                                                    }
                                                }
                                            }
                                        ]
                                    }
                                ],
                                "animationIn": {
                                    "preset": "zoomIn",
                                    "duration": "0.5s",
                                    "delay": "0.3s"
                                }
                            }
                        ]
                    }
                ]
            }
        ]
    }

def scene_08_text_alignments_rtl():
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
                    {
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
                                        "content": "Alignments, BiDi RTL & Rich Text Spans",
                                        "style": {
                                            "color": "#f8fafc",
                                            "fontSize": "40px",
                                            "fontWeight": 900,
                                            "letterSpacing": -0.5
                                        }
                                    },
                                    {
                                        "tag": "span",
                                        "content": "Demonstrating text alignment modes, HarfBuzz Arabic/Hebrew BiDi shaping, text decorations, and inline tokens",
                                        "style": {
                                            "color": "#94a3b8",
                                            "fontSize": "17px",
                                            "fontWeight": 500
                                        },
                                        "animationIn": {
                                            "preset": "fadeIn",
                                            "duration": "0.4s",
                                            "delay": "0.05s"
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
                                        "content": "INTERNATIONALIZATION",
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
                                        },
                                        "animationIn": {
                                            "preset": "fadeIn",
                                            "duration": "0.4s",
                                            "delay": "0.05s"
                                        }
                                    },
                                    {
                                        "tag": "span",
                                        "content": "textAlign | direction: rtl/ltr | textDecoration | <b><i><u><s><mark><span>",
                                        "style": {
                                            "color": "#c084fc",
                                            "fontSize": "12px",
                                            "fontFamily": "Fira Code",
                                            "fontWeight": 600,
                                            "padding": "4px 10px",
                                            "backgroundColor": "rgba(192, 132, 252, 0.1)",
                                            "borderRadius": "8px"
                                        },
                                        "animationIn": {
                                            "preset": "fadeIn",
                                            "duration": "0.4s",
                                            "delay": "0.05s"
                                        }
                                    }
                                ]
                            }
                        ]
                    },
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
                                    {
                                        "tag": "span",
                                        "content": "PARAGRAPH ALIGNMENT MODES (textAlign)",
                                        "style": {
                                            "color": "#818cf8",
                                            "fontSize": "13px",
                                            "fontWeight": 800,
                                            "marginBottom": "6px"
                                        }
                                    },
                                    {
                                        "tag": "p",
                                        "content": "Left: Standard start edge alignment.",
                                        "style": {
                                            "color": "#fff",
                                            "fontSize": "14px",
                                            "textAlign": "left"
                                        }
                                    },
                                    {
                                        "tag": "p",
                                        "content": "Center: Balanced symmetric alignment.",
                                        "style": {
                                            "color": "#38bdf8",
                                            "fontSize": "14px",
                                            "textAlign": "center"
                                        }
                                    },
                                    {
                                        "tag": "p",
                                        "content": "Right: End edge margin alignment.",
                                        "style": {
                                            "color": "#ec4899",
                                            "fontSize": "14px",
                                            "textAlign": "right"
                                        }
                                    },
                                    {
                                        "tag": "p",
                                        "content": "Justify: Stretches full line width evenly across paragraph margins for professional editorial formatting.",
                                        "style": {
                                            "color": "#cbd5e1",
                                            "fontSize": "13px",
                                            "textAlign": "justify",
                                            "lineHeight": 1.5
                                        }
                                    }
                                ],
                                "animationIn": {
                                    "preset": "fadeInUp",
                                    "duration": "0.5s",
                                    "delay": "0.1s"
                                }
                            },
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
                                    {
                                        "tag": "span",
                                        "content": "HARFBUZZ BiDi RTL (direction: rtl)",
                                        "style": {
                                            "color": "#10b981",
                                            "fontSize": "13px",
                                            "fontWeight": 800,
                                            "marginBottom": "6px"
                                        }
                                    },
                                    {
                                        "tag": "p",
                                        "content": "\u0645\u0631\u062d\u0628\u0627 \u0628\u0643\u0645 \u0641\u064a \u0645\u062d\u0631\u0643 \u0627\u0644\u0641\u064a\u062f\u064a\u0648 \u0627\u0644\u0623\u0635\u0644\u064a J2V",
                                        "style": {
                                            "color": "#ffffff",
                                            "fontSize": "22px",
                                            "direction": "rtl",
                                            "textAlign": "right",
                                            "fontWeight": 700
                                        }
                                    },
                                    {
                                        "tag": "p",
                                        "content": "\u0623\u062f\u0627\u0621 \u0641\u0627\u0626\u0642 \u0627\u0644\u0633\u0631\u0639\u0629 \u0628\u062f\u0639\u0645 \u0643\u0627\u0645\u0644 \u0644\u0644\u063a\u0629 \u0627\u0644\u0639\u0631\u0628\u064a\u0629",
                                        "style": {
                                            "color": "#34d399",
                                            "fontSize": "18px",
                                            "direction": "rtl",
                                            "textAlign": "right"
                                        }
                                    },
                                    {
                                        "tag": "p",
                                        "content": "\u05e9\u05dc\u05d5\u05dd \u05e2\u05d5\u05dc\u05dd \u2014 \u05ea\u05de\u05d9\u05db\u05d4 \u05de\u05dc\u05d0\u05d4 \u05d1\u05e2\u05d1\u05e8\u05d9\u05ea",
                                        "style": {
                                            "color": "#38bdf8",
                                            "fontSize": "20px",
                                            "direction": "rtl",
                                            "textAlign": "right",
                                            "fontWeight": 700
                                        }
                                    }
                                ],
                                "animationIn": {
                                    "preset": "slideInLeft",
                                    "duration": "0.5s",
                                    "delay": "0.2s"
                                }
                            },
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
                                    {
                                        "tag": "span",
                                        "content": "TEXT DECORATIONS (textDecoration)",
                                        "style": {
                                            "color": "#f43f5e",
                                            "fontSize": "13px",
                                            "fontWeight": 800,
                                            "marginBottom": "6px"
                                        }
                                    },
                                    {
                                        "tag": "p",
                                        "content": "textDecoration: underline",
                                        "style": {
                                            "color": "#ffffff",
                                            "fontSize": "17px",
                                            "textDecoration": "underline"
                                        }
                                    },
                                    {
                                        "tag": "p",
                                        "content": "textDecoration: line-through",
                                        "style": {
                                            "color": "#94a3b8",
                                            "fontSize": "17px",
                                            "textDecoration": "line-through"
                                        }
                                    },
                                    {
                                        "tag": "p",
                                        "content": "textDecoration: overline",
                                        "style": {
                                            "color": "#38bdf8",
                                            "fontSize": "17px",
                                            "textDecoration": "overline"
                                        }
                                    },
                                    {
                                        "tag": "p",
                                        "content": "textDecoration: none",
                                        "style": {
                                            "color": "#10b981",
                                            "fontSize": "17px",
                                            "textDecoration": "none"
                                        }
                                    }
                                ],
                                "animationIn": {
                                    "preset": "zoomIn",
                                    "duration": "0.5s",
                                    "delay": "0.3s"
                                }
                            },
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
                                    {
                                        "tag": "span",
                                        "content": "INLINE HTML TAGS & SPAN SHAPING",
                                        "style": {
                                            "color": "#c084fc",
                                            "fontSize": "13px",
                                            "fontWeight": 800,
                                            "marginBottom": "6px"
                                        }
                                    },
                                    {
                                        "tag": "p",
                                        "content": "Inline <b>bold weight</b> and <i>italic slant</i>.",
                                        "style": {
                                            "color": "#ffffff",
                                            "fontSize": "16px"
                                        }
                                    },
                                    {
                                        "tag": "p",
                                        "content": "Inline <u>underlined</u> and <s>strikethrough</s> words.",
                                        "style": {
                                            "color": "#cbd5e1",
                                            "fontSize": "16px"
                                        }
                                    },
                                    {
                                        "tag": "p",
                                        "content": "Keyword <mark>highlight badge</mark> with golden tint.",
                                        "style": {
                                            "color": "#ffffff",
                                            "fontSize": "16px"
                                        }
                                    },
                                    {
                                        "tag": "p",
                                        "content": "Token <span color=\"#38bdf8\">cyan</span>, <span color=\"#ec4899\">magenta</span>, and <span color=\"#10b981\">emerald</span>.",
                                        "style": {
                                            "color": "#ffffff",
                                            "fontSize": "16px"
                                        }
                                    }
                                ],
                                "animationIn": {
                                    "preset": "popIn",
                                    "duration": "0.5s",
                                    "delay": "0.4s"
                                }
                            }
                        ]
                    }
                ]
            }
        ]
    }

def scene_09_backgrounds_radii():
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
                    {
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
                                        "content": "Background Fills, Gradients & Radii",
                                        "style": {
                                            "color": "#f8fafc",
                                            "fontSize": "40px",
                                            "fontWeight": 900,
                                            "letterSpacing": -0.5
                                        }
                                    },
                                    {
                                        "tag": "span",
                                        "content": "Demonstrating solid colors, directional linear & radial gradients, uniform & asymmetrical corner radii",
                                        "style": {
                                            "color": "#94a3b8",
                                            "fontSize": "17px",
                                            "fontWeight": 500
                                        },
                                        "animationIn": {
                                            "preset": "fadeIn",
                                            "duration": "0.4s",
                                            "delay": "0.05s"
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
                                        "content": "SURFACE RENDERING",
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
                                        },
                                        "animationIn": {
                                            "preset": "fadeIn",
                                            "duration": "0.4s",
                                            "delay": "0.05s"
                                        }
                                    },
                                    {
                                        "tag": "span",
                                        "content": "backgroundColor | background: linear/radial-gradient | borderRadius | border[TL/TR/BL/BR]Radius",
                                        "style": {
                                            "color": "#c084fc",
                                            "fontSize": "12px",
                                            "fontFamily": "Fira Code",
                                            "fontWeight": 600,
                                            "padding": "4px 10px",
                                            "backgroundColor": "rgba(192, 132, 252, 0.1)",
                                            "borderRadius": "8px"
                                        },
                                        "animationIn": {
                                            "preset": "fadeIn",
                                            "duration": "0.4s",
                                            "delay": "0.05s"
                                        }
                                    }
                                ]
                            }
                        ]
                    },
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
                                    {
                                        "tag": "span",
                                        "content": "LINEAR GRADIENT",
                                        "style": {
                                            "color": "rgba(255,255,255,0.8)",
                                            "fontSize": "12px",
                                            "fontWeight": 800
                                        }
                                    },
                                    {
                                        "tag": "h3",
                                        "content": "135deg Multi-Stop",
                                        "style": {
                                            "color": "#ffffff",
                                            "fontSize": "22px",
                                            "fontWeight": 800
                                        }
                                    },
                                    {
                                        "tag": "span",
                                        "content": "Indigo to Pink",
                                        "style": {
                                            "color": "rgba(255,255,255,0.9)",
                                            "fontSize": "13px"
                                        }
                                    }
                                ],
                                "animationIn": {
                                    "preset": "fadeInUp",
                                    "duration": "0.5s",
                                    "delay": "0.1s"
                                }
                            },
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
                                    {
                                        "tag": "span",
                                        "content": "RADIAL GRADIENT",
                                        "style": {
                                            "color": "#38bdf8",
                                            "fontSize": "12px",
                                            "fontWeight": 800
                                        }
                                    },
                                    {
                                        "tag": "h3",
                                        "content": "Circular Core Glow",
                                        "style": {
                                            "color": "#ffffff",
                                            "fontSize": "22px",
                                            "fontWeight": 800
                                        }
                                    },
                                    {
                                        "tag": "span",
                                        "content": "Cyan Core to Slate",
                                        "style": {
                                            "color": "#94a3b8",
                                            "fontSize": "13px"
                                        }
                                    }
                                ],
                                "animationIn": {
                                    "preset": "slideInLeft",
                                    "duration": "0.5s",
                                    "delay": "0.2s"
                                }
                            },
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
                                    {
                                        "tag": "span",
                                        "content": "ASYMMETRICAL RADII",
                                        "style": {
                                            "color": "#10b981",
                                            "fontSize": "12px",
                                            "fontWeight": 800
                                        }
                                    },
                                    {
                                        "tag": "h3",
                                        "content": "TL: 40px | BR: 40px",
                                        "style": {
                                            "color": "#ffffff",
                                            "fontSize": "20px",
                                            "fontWeight": 800
                                        }
                                    },
                                    {
                                        "tag": "span",
                                        "content": "TR: 8px | BL: 8px",
                                        "style": {
                                            "color": "#6ee7b7",
                                            "fontSize": "13px"
                                        }
                                    }
                                ],
                                "animationIn": {
                                    "preset": "zoomIn",
                                    "duration": "0.5s",
                                    "delay": "0.3s"
                                }
                            },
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
                                        "children": [
                                            {
                                                "tag": "span",
                                                "content": "50%",
                                                "style": {
                                                    "color": "#fff",
                                                    "fontSize": "20px",
                                                    "fontWeight": 900
                                                }
                                            }
                                        ]
                                    },
                                    {
                                        "tag": "span",
                                        "content": "borderRadius: 50%",
                                        "style": {
                                            "color": "#f59e0b",
                                            "fontSize": "13px",
                                            "fontWeight": 800
                                        }
                                    },
                                    {
                                        "tag": "span",
                                        "content": "overflow: hidden clip",
                                        "style": {
                                            "color": "#94a3b8",
                                            "fontSize": "11px"
                                        }
                                    }
                                ],
                                "animationIn": {
                                    "preset": "popIn",
                                    "duration": "0.5s",
                                    "delay": "0.4s"
                                }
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
                    {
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
                                        "content": "Borders, Opacity & Box Shadow Systems",
                                        "style": {
                                            "color": "#f8fafc",
                                            "fontSize": "40px",
                                            "fontWeight": 900,
                                            "letterSpacing": -0.5
                                        }
                                    },
                                    {
                                        "tag": "span",
                                        "content": "Demonstrating border widths, border colors, opacity stepping, multi-tier neon halos, and inset vignettes",
                                        "style": {
                                            "color": "#94a3b8",
                                            "fontSize": "17px",
                                            "fontWeight": 500
                                        },
                                        "animationIn": {
                                            "preset": "fadeIn",
                                            "duration": "0.4s",
                                            "delay": "0.05s"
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
                                        "content": "STROKES & SHADOWS",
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
                                        },
                                        "animationIn": {
                                            "preset": "fadeIn",
                                            "duration": "0.4s",
                                            "delay": "0.05s"
                                        }
                                    },
                                    {
                                        "tag": "span",
                                        "content": "borderWidth | borderColor | opacity | boxShadow (multi-tier & inset) | overflow",
                                        "style": {
                                            "color": "#c084fc",
                                            "fontSize": "12px",
                                            "fontFamily": "Fira Code",
                                            "fontWeight": 600,
                                            "padding": "4px 10px",
                                            "backgroundColor": "rgba(192, 132, 252, 0.1)",
                                            "borderRadius": "8px"
                                        },
                                        "animationIn": {
                                            "preset": "fadeIn",
                                            "duration": "0.4s",
                                            "delay": "0.05s"
                                        }
                                    }
                                ]
                            }
                        ]
                    },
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
                                    {
                                        "tag": "span",
                                        "content": "MULTI-TIER NEON GLOW HALO",
                                        "style": {
                                            "color": "#38bdf8",
                                            "fontSize": "13px",
                                            "fontWeight": 800
                                        }
                                    },
                                    {
                                        "tag": "h3",
                                        "content": "Comma-Separated Glows",
                                        "style": {
                                            "color": "#ffffff",
                                            "fontSize": "22px",
                                            "fontWeight": 800,
                                            "marginTop": "6px"
                                        }
                                    },
                                    {
                                        "tag": "p",
                                        "content": "Tight core emission (20px) + ambient atmospheric halo (60px) + deep drop-shadow (40px) rendered natively via Skia blur masks.",
                                        "style": {
                                            "color": "#cbd5e1",
                                            "fontSize": "13px",
                                            "lineHeight": 1.4,
                                            "marginTop": "6px"
                                        }
                                    }
                                ],
                                "animationIn": {
                                    "preset": "fadeInUp",
                                    "duration": "0.5s",
                                    "delay": "0.1s"
                                },
                                "animations": [
                                    {
                                        "trigger": "0.5s",
                                        "duration": "1.2s",
                                        "easing": "easeInOut",
                                        "properties": {
                                            "boxShadow": {
                                                "from": "0 0 10px rgba(56, 189, 248, 0.3)",
                                                "to": "0 0 35px rgba(56, 189, 248, 0.9)"
                                            },
                                            "borderColor": {
                                                "from": "#0284c7",
                                                "to": "#38bdf8"
                                            }
                                        }
                                    }
                                ]
                            },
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
                                    {
                                        "tag": "span",
                                        "content": "INSET VIGNETTE & INNER BEVEL",
                                        "style": {
                                            "color": "#f43f5e",
                                            "fontSize": "13px",
                                            "fontWeight": 800
                                        }
                                    },
                                    {
                                        "tag": "h3",
                                        "content": "boxShadow: inset ...",
                                        "style": {
                                            "color": "#ffffff",
                                            "fontSize": "22px",
                                            "fontWeight": 800,
                                            "marginTop": "6px"
                                        }
                                    },
                                    {
                                        "tag": "p",
                                        "content": "Mathematical even-odd reverse-clipped inner shadow simulates recessed instrument cockpit panels and deep camera vignettes.",
                                        "style": {
                                            "color": "#cbd5e1",
                                            "fontSize": "13px",
                                            "lineHeight": 1.4,
                                            "marginTop": "6px"
                                        }
                                    }
                                ],
                                "animationIn": {
                                    "preset": "slideInLeft",
                                    "duration": "0.5s",
                                    "delay": "0.2s"
                                },
                                "animations": [
                                    {
                                        "trigger": "0.5s",
                                        "duration": "1.2s",
                                        "easing": "easeInOut",
                                        "properties": {
                                            "boxShadow": {
                                                "from": "0 0 10px rgba(56, 189, 248, 0.3)",
                                                "to": "0 0 35px rgba(56, 189, 248, 0.9)"
                                            },
                                            "borderColor": {
                                                "from": "#0284c7",
                                                "to": "#38bdf8"
                                            }
                                        }
                                    }
                                ]
                            },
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
                                    {
                                        "tag": "span",
                                        "content": "LAYER OPACITY STEPPING (opacity: 0.25 to 1.0)",
                                        "style": {
                                            "color": "#c084fc",
                                            "fontSize": "13px",
                                            "fontWeight": 800,
                                            "marginBottom": "12px"
                                        }
                                    },
                                    {
                                        "tag": "div",
                                        "style": {
                                            "display": "flex",
                                            "flexDirection": "row",
                                            "gap": "10px"
                                        },
                                        "children": [
                                            {
                                                "tag": "div",
                                                "style": {
                                                    "opacity": 0.25,
                                                    "backgroundColor": "#a855f7",
                                                    "padding": "12px",
                                                    "borderRadius": "8px",
                                                    "flexGrow": 1.0,
                                                    "textAlign": "center"
                                                },
                                                "children": [
                                                    {
                                                        "tag": "span",
                                                        "content": "25%",
                                                        "style": {
                                                            "color": "#fff",
                                                            "fontSize": "12px",
                                                            "fontWeight": 700
                                                        }
                                                    }
                                                ],
                                                "animations": [
                                                    {
                                                        "trigger": "0.6s",
                                                        "duration": "1.2s",
                                                        "easing": "easeInOut",
                                                        "properties": {
                                                            "boxShadow": {
                                                                "from": "0 0 10px rgba(56, 189, 248, 0.3)",
                                                                "to": "0 0 35px rgba(56, 189, 248, 0.85)"
                                                            },
                                                            "borderColor": {
                                                                "from": "#0284c7",
                                                                "to": "#38bdf8"
                                                            }
                                                        }
                                                    }
                                                ]
                                            },
                                            {
                                                "tag": "div",
                                                "style": {
                                                    "opacity": 0.5,
                                                    "backgroundColor": "#a855f7",
                                                    "padding": "12px",
                                                    "borderRadius": "8px",
                                                    "flexGrow": 1.0,
                                                    "textAlign": "center"
                                                },
                                                "children": [
                                                    {
                                                        "tag": "span",
                                                        "content": "50%",
                                                        "style": {
                                                            "color": "#fff",
                                                            "fontSize": "12px",
                                                            "fontWeight": 700
                                                        }
                                                    }
                                                ],
                                                "animations": [
                                                    {
                                                        "trigger": "0.6s",
                                                        "duration": "1.2s",
                                                        "easing": "easeInOut",
                                                        "properties": {
                                                            "boxShadow": {
                                                                "from": "0 0 10px rgba(56, 189, 248, 0.3)",
                                                                "to": "0 0 35px rgba(56, 189, 248, 0.85)"
                                                            },
                                                            "borderColor": {
                                                                "from": "#0284c7",
                                                                "to": "#38bdf8"
                                                            }
                                                        }
                                                    }
                                                ]
                                            },
                                            {
                                                "tag": "div",
                                                "style": {
                                                    "opacity": 0.75,
                                                    "backgroundColor": "#a855f7",
                                                    "padding": "12px",
                                                    "borderRadius": "8px",
                                                    "flexGrow": 1.0,
                                                    "textAlign": "center"
                                                },
                                                "children": [
                                                    {
                                                        "tag": "span",
                                                        "content": "75%",
                                                        "style": {
                                                            "color": "#fff",
                                                            "fontSize": "12px",
                                                            "fontWeight": 700
                                                        }
                                                    }
                                                ],
                                                "animations": [
                                                    {
                                                        "trigger": "0.6s",
                                                        "duration": "1.2s",
                                                        "easing": "easeInOut",
                                                        "properties": {
                                                            "boxShadow": {
                                                                "from": "0 0 10px rgba(56, 189, 248, 0.3)",
                                                                "to": "0 0 35px rgba(56, 189, 248, 0.85)"
                                                            },
                                                            "borderColor": {
                                                                "from": "#0284c7",
                                                                "to": "#38bdf8"
                                                            }
                                                        }
                                                    }
                                                ]
                                            },
                                            {
                                                "tag": "div",
                                                "style": {
                                                    "opacity": 1.0,
                                                    "backgroundColor": "#a855f7",
                                                    "padding": "12px",
                                                    "borderRadius": "8px",
                                                    "flexGrow": 1.0,
                                                    "textAlign": "center"
                                                },
                                                "children": [
                                                    {
                                                        "tag": "span",
                                                        "content": "100%",
                                                        "style": {
                                                            "color": "#fff",
                                                            "fontSize": "12px",
                                                            "fontWeight": 700
                                                        }
                                                    }
                                                ],
                                                "animations": [
                                                    {
                                                        "trigger": "0.6s",
                                                        "duration": "1.2s",
                                                        "easing": "easeInOut",
                                                        "properties": {
                                                            "boxShadow": {
                                                                "from": "0 0 10px rgba(56, 189, 248, 0.3)",
                                                                "to": "0 0 35px rgba(56, 189, 248, 0.85)"
                                                            },
                                                            "borderColor": {
                                                                "from": "#0284c7",
                                                                "to": "#38bdf8"
                                                            }
                                                        }
                                                    }
                                                ]
                                            }
                                        ]
                                    }
                                ],
                                "animationIn": {
                                    "preset": "zoomIn",
                                    "duration": "0.5s",
                                    "delay": "0.3s"
                                }
                            },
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
                                    {
                                        "tag": "span",
                                        "content": "BORDER STROKE WEIGHTS (borderWidth: 1px to 5px)",
                                        "style": {
                                            "color": "#10b981",
                                            "fontSize": "13px",
                                            "fontWeight": 800,
                                            "marginBottom": "12px"
                                        }
                                    },
                                    {
                                        "tag": "div",
                                        "style": {
                                            "display": "flex",
                                            "flexDirection": "row",
                                            "gap": "12px"
                                        },
                                        "children": [
                                            {
                                                "tag": "div",
                                                "style": {
                                                    "borderWidth": 1.0,
                                                    "borderColor": "#10b981",
                                                    "padding": "10px",
                                                    "borderRadius": "8px",
                                                    "flexGrow": 1.0,
                                                    "textAlign": "center"
                                                },
                                                "children": [
                                                    {
                                                        "tag": "span",
                                                        "content": "1.0px Stroke",
                                                        "style": {
                                                            "color": "#fff",
                                                            "fontSize": "11px"
                                                        }
                                                    }
                                                ],
                                                "animations": [
                                                    {
                                                        "trigger": "0.6s",
                                                        "duration": "1.2s",
                                                        "easing": "easeInOut",
                                                        "properties": {
                                                            "boxShadow": {
                                                                "from": "0 0 10px rgba(56, 189, 248, 0.3)",
                                                                "to": "0 0 35px rgba(56, 189, 248, 0.85)"
                                                            },
                                                            "borderColor": {
                                                                "from": "#0284c7",
                                                                "to": "#38bdf8"
                                                            }
                                                        }
                                                    }
                                                ]
                                            },
                                            {
                                                "tag": "div",
                                                "style": {
                                                    "borderWidth": 2.5,
                                                    "borderColor": "#34d399",
                                                    "padding": "10px",
                                                    "borderRadius": "8px",
                                                    "flexGrow": 1.0,
                                                    "textAlign": "center"
                                                },
                                                "children": [
                                                    {
                                                        "tag": "span",
                                                        "content": "2.5px Stroke",
                                                        "style": {
                                                            "color": "#fff",
                                                            "fontSize": "11px",
                                                            "fontWeight": 700
                                                        }
                                                    }
                                                ],
                                                "animations": [
                                                    {
                                                        "trigger": "0.6s",
                                                        "duration": "1.2s",
                                                        "easing": "easeInOut",
                                                        "properties": {
                                                            "boxShadow": {
                                                                "from": "0 0 10px rgba(56, 189, 248, 0.3)",
                                                                "to": "0 0 35px rgba(56, 189, 248, 0.85)"
                                                            },
                                                            "borderColor": {
                                                                "from": "#0284c7",
                                                                "to": "#38bdf8"
                                                            }
                                                        }
                                                    }
                                                ]
                                            },
                                            {
                                                "tag": "div",
                                                "style": {
                                                    "borderWidth": 5.0,
                                                    "borderColor": "#6ee7b7",
                                                    "padding": "10px",
                                                    "borderRadius": "8px",
                                                    "flexGrow": 1.0,
                                                    "textAlign": "center"
                                                },
                                                "children": [
                                                    {
                                                        "tag": "span",
                                                        "content": "5.0px Stroke",
                                                        "style": {
                                                            "color": "#fff",
                                                            "fontSize": "11px",
                                                            "fontWeight": 900
                                                        }
                                                    }
                                                ],
                                                "animations": [
                                                    {
                                                        "trigger": "0.6s",
                                                        "duration": "1.2s",
                                                        "easing": "easeInOut",
                                                        "properties": {
                                                            "boxShadow": {
                                                                "from": "0 0 10px rgba(56, 189, 248, 0.3)",
                                                                "to": "0 0 35px rgba(56, 189, 248, 0.85)"
                                                            },
                                                            "borderColor": {
                                                                "from": "#0284c7",
                                                                "to": "#38bdf8"
                                                            }
                                                        }
                                                    }
                                                ]
                                            }
                                        ]
                                    }
                                ],
                                "animationIn": {
                                    "preset": "popIn",
                                    "duration": "0.5s",
                                    "delay": "0.4s"
                                }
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
                    {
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
                                        "content": "Phase 1: Cinematic Frosted Glassmorphism",
                                        "style": {
                                            "color": "#f8fafc",
                                            "fontSize": "40px",
                                            "fontWeight": 900,
                                            "letterSpacing": -0.5
                                        }
                                    },
                                    {
                                        "tag": "span",
                                        "content": "Real-time backdrop filtering blurring underlying geometry through rounded glass panels",
                                        "style": {
                                            "color": "#94a3b8",
                                            "fontSize": "17px",
                                            "fontWeight": 500
                                        },
                                        "animationIn": {
                                            "preset": "fadeIn",
                                            "duration": "0.4s",
                                            "delay": "0.05s"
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
                                        "content": "SKIA BACKDROP BLUR",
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
                                        },
                                        "animationIn": {
                                            "preset": "fadeIn",
                                            "duration": "0.4s",
                                            "delay": "0.05s"
                                        }
                                    },
                                    {
                                        "tag": "span",
                                        "content": "backdropFilter: 'blur(20px) brightness(1.1)' | SaveLayerRec::backdrop",
                                        "style": {
                                            "color": "#c084fc",
                                            "fontSize": "12px",
                                            "fontFamily": "Fira Code",
                                            "fontWeight": 600,
                                            "padding": "4px 10px",
                                            "backgroundColor": "rgba(192, 132, 252, 0.1)",
                                            "borderRadius": "8px"
                                        },
                                        "animationIn": {
                                            "preset": "fadeIn",
                                            "duration": "0.4s",
                                            "delay": "0.05s"
                                        }
                                    }
                                ]
                            }
                        ]
                    },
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
                                },
                                "animationIn": {
                                    "preset": "fadeInUp",
                                    "duration": "0.5s",
                                    "delay": "0.1s"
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
                                },
                                "animationIn": {
                                    "preset": "slideInLeft",
                                    "duration": "0.5s",
                                    "delay": "0.2s"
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
                                },
                                "animationIn": {
                                    "preset": "zoomIn",
                                    "duration": "0.5s",
                                    "delay": "0.3s"
                                }
                            },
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
                                            {
                                                "tag": "span",
                                                "content": "FROSTED GLASS #1",
                                                "style": {
                                                    "color": "#ffffff",
                                                    "fontSize": "13px",
                                                    "fontWeight": 800
                                                }
                                            },
                                            {
                                                "tag": "h3",
                                                "content": "blur(20px)",
                                                "style": {
                                                    "color": "#ffffff",
                                                    "fontSize": "26px",
                                                    "fontWeight": 900,
                                                    "marginTop": "8px"
                                                }
                                            },
                                            {
                                                "tag": "p",
                                                "content": "Diffuses sunset red orb beneath with crystal-clear frosted glass.",
                                                "style": {
                                                    "color": "#f1f5f9",
                                                    "fontSize": "14px",
                                                    "lineHeight": 1.5,
                                                    "marginTop": "8px"
                                                }
                                            }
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
                                            {
                                                "tag": "span",
                                                "content": "FROSTED GLASS #2",
                                                "style": {
                                                    "color": "#ffffff",
                                                    "fontSize": "13px",
                                                    "fontWeight": 800
                                                }
                                            },
                                            {
                                                "tag": "h3",
                                                "content": "blur(32px) saturate",
                                                "style": {
                                                    "color": "#ffffff",
                                                    "fontSize": "26px",
                                                    "fontWeight": 900,
                                                    "marginTop": "8px"
                                                }
                                            },
                                            {
                                                "tag": "p",
                                                "content": "Intensifies cyan/blue light rays with deep optical diffusion.",
                                                "style": {
                                                    "color": "#f1f5f9",
                                                    "fontSize": "14px",
                                                    "lineHeight": 1.5,
                                                    "marginTop": "8px"
                                                }
                                            }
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
                                            {
                                                "tag": "span",
                                                "content": "FROSTED GLASS #3",
                                                "style": {
                                                    "color": "#ffffff",
                                                    "fontSize": "13px",
                                                    "fontWeight": 800
                                                }
                                            },
                                            {
                                                "tag": "h3",
                                                "content": "blur(24px) contrast",
                                                "style": {
                                                    "color": "#ffffff",
                                                    "fontSize": "26px",
                                                    "fontWeight": 900,
                                                    "marginTop": "8px"
                                                }
                                            },
                                            {
                                                "tag": "p",
                                                "content": "Smooth edge clipping preserves rounded corners automatically.",
                                                "style": {
                                                    "color": "#f1f5f9",
                                                    "fontSize": "14px",
                                                    "lineHeight": 1.5,
                                                    "marginTop": "8px"
                                                }
                                            }
                                        ]
                                    }
                                ],
                                "animationIn": {
                                    "preset": "popIn",
                                    "duration": "0.5s",
                                    "delay": "0.4s"
                                }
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
                    {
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
                                        "content": "Phase 1: Gradient Shaded Typography",
                                        "style": {
                                            "color": "#f8fafc",
                                            "fontSize": "40px",
                                            "fontWeight": 900,
                                            "letterSpacing": -0.5
                                        }
                                    },
                                    {
                                        "tag": "span",
                                        "content": "Linear gradient fills applied directly across glyph vector contours via backgroundClip: text",
                                        "style": {
                                            "color": "#94a3b8",
                                            "fontSize": "17px",
                                            "fontWeight": 500
                                        },
                                        "animationIn": {
                                            "preset": "fadeIn",
                                            "duration": "0.4s",
                                            "delay": "0.05s"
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
                                        "content": "TEXT FOREGROUND SHADERS",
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
                                        },
                                        "animationIn": {
                                            "preset": "fadeIn",
                                            "duration": "0.4s",
                                            "delay": "0.05s"
                                        }
                                    },
                                    {
                                        "tag": "span",
                                        "content": "backgroundClip: 'text' | linear-gradient(...) text shader",
                                        "style": {
                                            "color": "#c084fc",
                                            "fontSize": "12px",
                                            "fontFamily": "Fira Code",
                                            "fontWeight": 600,
                                            "padding": "4px 10px",
                                            "backgroundColor": "rgba(192, 132, 252, 0.1)",
                                            "borderRadius": "8px"
                                        },
                                        "animationIn": {
                                            "preset": "fadeIn",
                                            "duration": "0.4s",
                                            "delay": "0.05s"
                                        }
                                    }
                                ]
                            }
                        ]
                    },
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
                            {
                                "tag": "div",
                                "style": {
                                    "display": "flex",
                                    "flexDirection": "column"
                                },
                                "children": [
                                    {
                                        "tag": "span",
                                        "content": "SUNSET FIRE SHADER",
                                        "style": {
                                            "color": "#f43f5e",
                                            "fontSize": "13px",
                                            "fontWeight": 800,
                                            "marginBottom": "4px"
                                        }
                                    },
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
                                ],
                                "animationIn": {
                                    "preset": "fadeInUp",
                                    "duration": "0.5s",
                                    "delay": "0.1s"
                                }
                            },
                            {
                                "tag": "div",
                                "style": {
                                    "display": "flex",
                                    "flexDirection": "column"
                                },
                                "children": [
                                    {
                                        "tag": "span",
                                        "content": "CYAN HOLOGRAPHIC SHADER",
                                        "style": {
                                            "color": "#38bdf8",
                                            "fontSize": "13px",
                                            "fontWeight": 800,
                                            "marginBottom": "4px"
                                        }
                                    },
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
                                ],
                                "animationIn": {
                                    "preset": "slideInLeft",
                                    "duration": "0.5s",
                                    "delay": "0.2s"
                                }
                            },
                            {
                                "tag": "div",
                                "style": {
                                    "display": "flex",
                                    "flexDirection": "column"
                                },
                                "children": [
                                    {
                                        "tag": "span",
                                        "content": "AURORA EMERALD SHADER",
                                        "style": {
                                            "color": "#10b981",
                                            "fontSize": "13px",
                                            "fontWeight": 800,
                                            "marginBottom": "4px"
                                        }
                                    },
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
                                ],
                                "animationIn": {
                                    "preset": "zoomIn",
                                    "duration": "0.5s",
                                    "delay": "0.3s"
                                }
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
                    {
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
                                        "content": "Phase 1: Post-Processing Filter Pipeline",
                                        "style": {
                                            "color": "#f8fafc",
                                            "fontSize": "40px",
                                            "fontWeight": 900,
                                            "letterSpacing": -0.5
                                        }
                                    },
                                    {
                                        "tag": "span",
                                        "content": "Demonstrating blur, grayscale, sepia, invert, hue-rotate, contrast, and drop-shadow",
                                        "style": {
                                            "color": "#94a3b8",
                                            "fontSize": "17px",
                                            "fontWeight": 500
                                        },
                                        "animationIn": {
                                            "preset": "fadeIn",
                                            "duration": "0.4s",
                                            "delay": "0.05s"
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
                                        "content": "SKIA COLOR FILTERS",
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
                                        },
                                        "animationIn": {
                                            "preset": "fadeIn",
                                            "duration": "0.4s",
                                            "delay": "0.05s"
                                        }
                                    },
                                    {
                                        "tag": "span",
                                        "content": "filter: blur | grayscale | sepia | invert | hue-rotate | contrast | saturate | drop-shadow",
                                        "style": {
                                            "color": "#c084fc",
                                            "fontSize": "12px",
                                            "fontFamily": "Fira Code",
                                            "fontWeight": 600,
                                            "padding": "4px 10px",
                                            "backgroundColor": "rgba(192, 132, 252, 0.1)",
                                            "borderRadius": "8px"
                                        },
                                        "animationIn": {
                                            "preset": "fadeIn",
                                            "duration": "0.4s",
                                            "delay": "0.05s"
                                        }
                                    }
                                ]
                            }
                        ]
                    },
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
                                    {
                                        "tag": "h3",
                                        "content": "filter: blur(6px)",
                                        "style": {
                                            "color": "#ffffff",
                                            "fontSize": "22px",
                                            "fontWeight": 900
                                        }
                                    }
                                ],
                                "animationIn": {
                                    "preset": "fadeInUp",
                                    "duration": "0.5s",
                                    "delay": "0.1s"
                                },
                                "animations": [
                                    {
                                        "trigger": "0.5s",
                                        "duration": "1.2s",
                                        "easing": "easeInOut",
                                        "properties": {
                                            "filter": {
                                                "from": "blur(0px)",
                                                "to": "blur(6px)"
                                            }
                                        }
                                    }
                                ]
                            },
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
                                    {
                                        "tag": "h3",
                                        "content": "filter: grayscale(100%)",
                                        "style": {
                                            "color": "#ffffff",
                                            "fontSize": "22px",
                                            "fontWeight": 900
                                        }
                                    }
                                ],
                                "animationIn": {
                                    "preset": "slideInLeft",
                                    "duration": "0.5s",
                                    "delay": "0.2s"
                                }
                            },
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
                                    {
                                        "tag": "h3",
                                        "content": "filter: sepia(90%)",
                                        "style": {
                                            "color": "#ffffff",
                                            "fontSize": "22px",
                                            "fontWeight": 900
                                        }
                                    }
                                ],
                                "animationIn": {
                                    "preset": "zoomIn",
                                    "duration": "0.5s",
                                    "delay": "0.3s"
                                }
                            },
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
                                    {
                                        "tag": "h3",
                                        "content": "filter: invert(90%)",
                                        "style": {
                                            "color": "#ffffff",
                                            "fontSize": "22px",
                                            "fontWeight": 900
                                        }
                                    }
                                ],
                                "animationIn": {
                                    "preset": "popIn",
                                    "duration": "0.5s",
                                    "delay": "0.4s"
                                }
                            },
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
                                    {
                                        "tag": "h3",
                                        "content": "filter: hue-rotate(180deg)",
                                        "style": {
                                            "color": "#ffffff",
                                            "fontSize": "22px",
                                            "fontWeight": 900
                                        }
                                    }
                                ],
                                "animationIn": {
                                    "preset": "slideInRight",
                                    "duration": "0.5s",
                                    "delay": "0.5s"
                                },
                                "animations": [
                                    {
                                        "trigger": "0.5s",
                                        "duration": "1.2s",
                                        "easing": "easeInOut",
                                        "properties": {
                                            "filter": {
                                                "from": "hue-rotate(0deg)",
                                                "to": "hue-rotate(180deg)"
                                            }
                                        }
                                    }
                                ]
                            },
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
                                    {
                                        "tag": "h3",
                                        "content": "filter: drop-shadow(...) contrast",
                                        "style": {
                                            "color": "#ffffff",
                                            "fontSize": "20px",
                                            "fontWeight": 900
                                        }
                                    }
                                ],
                                "animationIn": {
                                    "preset": "fadeInUp",
                                    "duration": "0.5s",
                                    "delay": "0.6s"
                                },
                                "animations": [
                                    {
                                        "trigger": "0.5s",
                                        "duration": "1.2s",
                                        "easing": "easeInOut",
                                        "properties": {
                                            "filter": {
                                                "from": "drop-shadow(0 0 4px #38bdf8)",
                                                "to": "drop-shadow(0 0 22px #38bdf8)"
                                            }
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
                    {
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
                                        "content": "Phase 1: Cinematic Mix Blend Modes",
                                        "style": {
                                            "color": "#f8fafc",
                                            "fontSize": "40px",
                                            "fontWeight": 900,
                                            "letterSpacing": -0.5
                                        }
                                    },
                                    {
                                        "tag": "span",
                                        "content": "Demonstrating screen, multiply, overlay, color-dodge, difference, and hard-light blend modes",
                                        "style": {
                                            "color": "#94a3b8",
                                            "fontSize": "17px",
                                            "fontWeight": 500
                                        },
                                        "animationIn": {
                                            "preset": "fadeIn",
                                            "duration": "0.4s",
                                            "delay": "0.05s"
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
                                        "content": "COMPOSITING MODES",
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
                                        },
                                        "animationIn": {
                                            "preset": "fadeIn",
                                            "duration": "0.4s",
                                            "delay": "0.05s"
                                        }
                                    },
                                    {
                                        "tag": "span",
                                        "content": "mixBlendMode: screen | multiply | overlay | color-dodge | difference | hard-light",
                                        "style": {
                                            "color": "#c084fc",
                                            "fontSize": "12px",
                                            "fontFamily": "Fira Code",
                                            "fontWeight": 600,
                                            "padding": "4px 10px",
                                            "backgroundColor": "rgba(192, 132, 252, 0.1)",
                                            "borderRadius": "8px"
                                        },
                                        "animationIn": {
                                            "preset": "fadeIn",
                                            "duration": "0.4s",
                                            "delay": "0.05s"
                                        }
                                    }
                                ]
                            }
                        ]
                    },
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
                                    {
                                        "tag": "div",
                                        "style": {
                                            "position": "absolute",
                                            "width": "140px",
                                            "height": "140px",
                                            "borderRadius": "50%",
                                            "backgroundColor": "#f43f5e",
                                            "transform": "translateX(-30px)"
                                        }
                                    },
                                    {
                                        "tag": "div",
                                        "style": {
                                            "position": "absolute",
                                            "width": "140px",
                                            "height": "140px",
                                            "borderRadius": "50%",
                                            "backgroundColor": "#06b6d4",
                                            "mixBlendMode": "screen",
                                            "transform": "translateX(30px)"
                                        },
                                        "animations": [
                                            {
                                                "trigger": "0.5s",
                                                "duration": "1.2s",
                                                "easing": "easeInOut",
                                                "properties": {
                                                    "transform": {
                                                        "from": "translateX(-28px)",
                                                        "to": "translateX(28px)"
                                                    }
                                                }
                                            }
                                        ]
                                    },
                                    {
                                        "tag": "span",
                                        "content": "mixBlendMode: screen",
                                        "style": {
                                            "position": "absolute",
                                            "bottom": "16px",
                                            "color": "#fff",
                                            "fontSize": "13px",
                                            "fontWeight": 800
                                        }
                                    }
                                ],
                                "animationIn": {
                                    "preset": "fadeInUp",
                                    "duration": "0.5s",
                                    "delay": "0.1s"
                                }
                            },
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
                                    {
                                        "tag": "div",
                                        "style": {
                                            "position": "absolute",
                                            "width": "140px",
                                            "height": "140px",
                                            "borderRadius": "50%",
                                            "backgroundColor": "#3b82f6",
                                            "transform": "translateX(-30px)"
                                        }
                                    },
                                    {
                                        "tag": "div",
                                        "style": {
                                            "position": "absolute",
                                            "width": "140px",
                                            "height": "140px",
                                            "borderRadius": "50%",
                                            "backgroundColor": "#ec4899",
                                            "mixBlendMode": "multiply",
                                            "transform": "translateX(30px)"
                                        },
                                        "animations": [
                                            {
                                                "trigger": "0.5s",
                                                "duration": "1.2s",
                                                "easing": "easeInOut",
                                                "properties": {
                                                    "transform": {
                                                        "from": "translateX(-28px)",
                                                        "to": "translateX(28px)"
                                                    }
                                                }
                                            }
                                        ]
                                    },
                                    {
                                        "tag": "span",
                                        "content": "mixBlendMode: multiply",
                                        "style": {
                                            "position": "absolute",
                                            "bottom": "16px",
                                            "color": "#0f172a",
                                            "fontSize": "13px",
                                            "fontWeight": 800
                                        }
                                    }
                                ],
                                "animationIn": {
                                    "preset": "slideInLeft",
                                    "duration": "0.5s",
                                    "delay": "0.2s"
                                }
                            },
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
                                    {
                                        "tag": "div",
                                        "style": {
                                            "position": "absolute",
                                            "width": "140px",
                                            "height": "140px",
                                            "borderRadius": "50%",
                                            "backgroundColor": "#8b5cf6",
                                            "transform": "translateX(-30px)"
                                        }
                                    },
                                    {
                                        "tag": "div",
                                        "style": {
                                            "position": "absolute",
                                            "width": "140px",
                                            "height": "140px",
                                            "borderRadius": "50%",
                                            "backgroundColor": "#f59e0b",
                                            "mixBlendMode": "color-dodge",
                                            "transform": "translateX(30px)"
                                        },
                                        "animations": [
                                            {
                                                "trigger": "0.5s",
                                                "duration": "1.2s",
                                                "easing": "easeInOut",
                                                "properties": {
                                                    "transform": {
                                                        "from": "translateX(-28px)",
                                                        "to": "translateX(28px)"
                                                    }
                                                }
                                            }
                                        ]
                                    },
                                    {
                                        "tag": "span",
                                        "content": "mixBlendMode: color-dodge",
                                        "style": {
                                            "position": "absolute",
                                            "bottom": "16px",
                                            "color": "#fff",
                                            "fontSize": "13px",
                                            "fontWeight": 800
                                        }
                                    }
                                ],
                                "animationIn": {
                                    "preset": "zoomIn",
                                    "duration": "0.5s",
                                    "delay": "0.3s"
                                }
                            },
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
                                    {
                                        "tag": "div",
                                        "style": {
                                            "position": "absolute",
                                            "width": "140px",
                                            "height": "140px",
                                            "borderRadius": "50%",
                                            "backgroundColor": "#10b981",
                                            "transform": "translateX(-30px)"
                                        }
                                    },
                                    {
                                        "tag": "div",
                                        "style": {
                                            "position": "absolute",
                                            "width": "140px",
                                            "height": "140px",
                                            "borderRadius": "50%",
                                            "backgroundColor": "#f43f5e",
                                            "mixBlendMode": "difference",
                                            "transform": "translateX(30px)"
                                        },
                                        "animations": [
                                            {
                                                "trigger": "0.5s",
                                                "duration": "1.2s",
                                                "easing": "easeInOut",
                                                "properties": {
                                                    "transform": {
                                                        "from": "translateX(-28px)",
                                                        "to": "translateX(28px)"
                                                    }
                                                }
                                            }
                                        ]
                                    },
                                    {
                                        "tag": "span",
                                        "content": "mixBlendMode: difference",
                                        "style": {
                                            "position": "absolute",
                                            "bottom": "16px",
                                            "color": "#fff",
                                            "fontSize": "13px",
                                            "fontWeight": 800
                                        }
                                    }
                                ],
                                "animationIn": {
                                    "preset": "popIn",
                                    "duration": "0.5s",
                                    "delay": "0.4s"
                                }
                            },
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
                                    {
                                        "tag": "div",
                                        "style": {
                                            "position": "absolute",
                                            "width": "140px",
                                            "height": "140px",
                                            "borderRadius": "50%",
                                            "backgroundColor": "#6366f1",
                                            "transform": "translateX(-30px)"
                                        }
                                    },
                                    {
                                        "tag": "div",
                                        "style": {
                                            "position": "absolute",
                                            "width": "140px",
                                            "height": "140px",
                                            "borderRadius": "50%",
                                            "backgroundColor": "#a855f7",
                                            "mixBlendMode": "overlay",
                                            "transform": "translateX(30px)"
                                        },
                                        "animations": [
                                            {
                                                "trigger": "0.5s",
                                                "duration": "1.2s",
                                                "easing": "easeInOut",
                                                "properties": {
                                                    "transform": {
                                                        "from": "translateX(-28px)",
                                                        "to": "translateX(28px)"
                                                    }
                                                }
                                            }
                                        ]
                                    },
                                    {
                                        "tag": "span",
                                        "content": "mixBlendMode: overlay",
                                        "style": {
                                            "position": "absolute",
                                            "bottom": "16px",
                                            "color": "#fff",
                                            "fontSize": "13px",
                                            "fontWeight": 800
                                        }
                                    }
                                ],
                                "animationIn": {
                                    "preset": "slideInRight",
                                    "duration": "0.5s",
                                    "delay": "0.5s"
                                }
                            },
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
                                    {
                                        "tag": "div",
                                        "style": {
                                            "position": "absolute",
                                            "width": "140px",
                                            "height": "140px",
                                            "borderRadius": "50%",
                                            "backgroundColor": "#0ea5e9",
                                            "transform": "translateX(-30px)"
                                        }
                                    },
                                    {
                                        "tag": "div",
                                        "style": {
                                            "position": "absolute",
                                            "width": "140px",
                                            "height": "140px",
                                            "borderRadius": "50%",
                                            "backgroundColor": "#10b981",
                                            "mixBlendMode": "hard-light",
                                            "transform": "translateX(30px)"
                                        },
                                        "animations": [
                                            {
                                                "trigger": "0.5s",
                                                "duration": "1.2s",
                                                "easing": "easeInOut",
                                                "properties": {
                                                    "transform": {
                                                        "from": "translateX(-28px)",
                                                        "to": "translateX(28px)"
                                                    }
                                                }
                                            }
                                        ]
                                    },
                                    {
                                        "tag": "span",
                                        "content": "mixBlendMode: hard-light",
                                        "style": {
                                            "position": "absolute",
                                            "bottom": "16px",
                                            "color": "#fff",
                                            "fontSize": "13px",
                                            "fontWeight": 800
                                        }
                                    }
                                ],
                                "animationIn": {
                                    "preset": "fadeInUp",
                                    "duration": "0.5s",
                                    "delay": "0.6s"
                                }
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
                    {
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
                                        "content": "2D Transforms, Object-Fit & Visibility",
                                        "style": {
                                            "color": "#f8fafc",
                                            "fontSize": "40px",
                                            "fontWeight": 900,
                                            "letterSpacing": -0.5
                                        }
                                    },
                                    {
                                        "tag": "span",
                                        "content": "Demonstrating 4x4 matrix transforms (translate, rotate, scale), media object-fit modes, and display: none",
                                        "style": {
                                            "color": "#94a3b8",
                                            "fontSize": "17px",
                                            "fontWeight": 500
                                        },
                                        "animationIn": {
                                            "preset": "fadeIn",
                                            "duration": "0.4s",
                                            "delay": "0.05s"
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
                                        "content": "SPATIAL MATRICES & MEDIA",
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
                                        },
                                        "animationIn": {
                                            "preset": "fadeIn",
                                            "duration": "0.4s",
                                            "delay": "0.05s"
                                        }
                                    },
                                    {
                                        "tag": "span",
                                        "content": "transform: rotate / scale / translate | objectFit: contain / cover / fill | display: none",
                                        "style": {
                                            "color": "#c084fc",
                                            "fontSize": "12px",
                                            "fontFamily": "Fira Code",
                                            "fontWeight": 600,
                                            "padding": "4px 10px",
                                            "backgroundColor": "rgba(192, 132, 252, 0.1)",
                                            "borderRadius": "8px"
                                        },
                                        "animationIn": {
                                            "preset": "fadeIn",
                                            "duration": "0.4s",
                                            "delay": "0.05s"
                                        }
                                    }
                                ]
                            }
                        ]
                    },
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
                                    {
                                        "tag": "span",
                                        "content": "2D MATRIX TRANSFORMS (transform)",
                                        "style": {
                                            "color": "#818cf8",
                                            "fontSize": "13px",
                                            "fontWeight": 800,
                                            "marginBottom": "16px"
                                        }
                                    },
                                    {
                                        "tag": "div",
                                        "style": {
                                            "display": "flex",
                                            "flexDirection": "row",
                                            "justifyContent": "spaceAround",
                                            "alignItems": "center",
                                            "height": "220px"
                                        },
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
                                                "children": [
                                                    {
                                                        "tag": "span",
                                                        "content": "rotate(-10deg)",
                                                        "style": {
                                                            "color": "#fff",
                                                            "fontSize": "13px",
                                                            "fontWeight": 800
                                                        }
                                                    }
                                                ],
                                                "animations": [
                                                    {
                                                        "trigger": "0.5s",
                                                        "duration": "1.2s",
                                                        "easing": "easeInOut",
                                                        "properties": {
                                                            "transform": {
                                                                "from": "rotate(-15deg) scale(0.92)",
                                                                "to": "rotate(15deg) scale(1.1)"
                                                            }
                                                        }
                                                    }
                                                ]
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
                                                "children": [
                                                    {
                                                        "tag": "span",
                                                        "content": "translate + scale",
                                                        "style": {
                                                            "color": "#fff",
                                                            "fontSize": "13px",
                                                            "fontWeight": 800
                                                        }
                                                    }
                                                ],
                                                "animations": [
                                                    {
                                                        "trigger": "0.6s",
                                                        "duration": "1.2s",
                                                        "easing": "easeInOut",
                                                        "properties": {
                                                            "transform": {
                                                                "from": "rotate(-12deg) scale(0.92)",
                                                                "to": "rotate(16deg) scale(1.1)"
                                                            }
                                                        }
                                                    }
                                                ]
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
                                                "children": [
                                                    {
                                                        "tag": "span",
                                                        "content": "rotate(12deg)",
                                                        "style": {
                                                            "color": "#fff",
                                                            "fontSize": "13px",
                                                            "fontWeight": 800
                                                        }
                                                    }
                                                ],
                                                "animations": [
                                                    {
                                                        "trigger": "0.5s",
                                                        "duration": "1.2s",
                                                        "easing": "easeInOut",
                                                        "properties": {
                                                            "transform": {
                                                                "from": "rotate(-15deg) scale(0.92)",
                                                                "to": "rotate(15deg) scale(1.1)"
                                                            }
                                                        }
                                                    }
                                                ]
                                            }
                                        ]
                                    },
                                    {
                                        "tag": "div",
                                        "style": {
                                            "display": "none"
                                        },
                                        "children": [
                                            {
                                                "tag": "span",
                                                "content": "Hidden element (display: none)"
                                            }
                                        ]
                                    },
                                    {
                                        "tag": "span",
                                        "content": "Sibling rendered normally \u2014 display: none element skipped cleanly by Taffy",
                                        "style": {
                                            "color": "#94a3b8",
                                            "fontSize": "12px",
                                            "marginTop": "10px"
                                        }
                                    }
                                ],
                                "animationIn": {
                                    "preset": "fadeInUp",
                                    "duration": "0.5s",
                                    "delay": "0.1s"
                                }
                            },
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
                                    {
                                        "tag": "span",
                                        "content": "MEDIA SCALE FITTING (objectFit: contain / cover / fill)",
                                        "style": {
                                            "color": "#38bdf8",
                                            "fontSize": "13px",
                                            "fontWeight": 800,
                                            "marginBottom": "16px"
                                        }
                                    },
                                    {
                                        "tag": "div",
                                        "style": {
                                            "display": "flex",
                                            "flexDirection": "row",
                                            "gap": "16px",
                                            "justifyContent": "spaceBetween"
                                        },
                                        "children": [
                                            {
                                                "tag": "div",
                                                "style": {
                                                    "display": "flex",
                                                    "flexDirection": "column",
                                                    "alignItems": "center"
                                                },
                                                "children": [
                                                    {
                                                        "tag": "img",
                                                        "attrs": {
                                                            "src": "assets/logo.png"
                                                        },
                                                        "style": {
                                                            "width": "140px",
                                                            "height": "140px",
                                                            "objectFit": "contain",
                                                            "backgroundColor": "#0f172a",
                                                            "borderRadius": "12px",
                                                            "borderWidth": 1.0,
                                                            "borderColor": "#334155"
                                                        }
                                                    },
                                                    {
                                                        "tag": "span",
                                                        "content": "contain",
                                                        "style": {
                                                            "color": "#38bdf8",
                                                            "fontSize": "12px",
                                                            "fontWeight": 700,
                                                            "marginTop": "8px"
                                                        }
                                                    }
                                                ]
                                            },
                                            {
                                                "tag": "div",
                                                "style": {
                                                    "display": "flex",
                                                    "flexDirection": "column",
                                                    "alignItems": "center"
                                                },
                                                "children": [
                                                    {
                                                        "tag": "img",
                                                        "attrs": {
                                                            "src": "assets/logo.png"
                                                        },
                                                        "style": {
                                                            "width": "140px",
                                                            "height": "140px",
                                                            "objectFit": "cover",
                                                            "backgroundColor": "#0f172a",
                                                            "borderRadius": "12px",
                                                            "borderWidth": 1.0,
                                                            "borderColor": "#334155"
                                                        }
                                                    },
                                                    {
                                                        "tag": "span",
                                                        "content": "cover",
                                                        "style": {
                                                            "color": "#10b981",
                                                            "fontSize": "12px",
                                                            "fontWeight": 700,
                                                            "marginTop": "8px"
                                                        }
                                                    }
                                                ]
                                            },
                                            {
                                                "tag": "div",
                                                "style": {
                                                    "display": "flex",
                                                    "flexDirection": "column",
                                                    "alignItems": "center"
                                                },
                                                "children": [
                                                    {
                                                        "tag": "img",
                                                        "attrs": {
                                                            "src": "assets/logo.png"
                                                        },
                                                        "style": {
                                                            "width": "140px",
                                                            "height": "140px",
                                                            "objectFit": "fill",
                                                            "backgroundColor": "#0f172a",
                                                            "borderRadius": "12px",
                                                            "borderWidth": 1.0,
                                                            "borderColor": "#334155"
                                                        }
                                                    },
                                                    {
                                                        "tag": "span",
                                                        "content": "fill",
                                                        "style": {
                                                            "color": "#ec4899",
                                                            "fontSize": "12px",
                                                            "fontWeight": 700,
                                                            "marginTop": "8px"
                                                        }
                                                    }
                                                ]
                                            }
                                        ]
                                    }
                                ],
                                "animationIn": {
                                    "preset": "slideInLeft",
                                    "duration": "0.5s",
                                    "delay": "0.2s"
                                }
                            }
                        ]
                    }
                ]
            }
        ]
    }

def scene_16_kinetic_typography():
    return {
        "id": "scene_16_kinetic_typography",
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
                    {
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
                                        "content": "Phase 2: Kinetic Typography & Viral Captions",
                                        "style": {
                                            "fontSize": 38.0,
                                            "fontWeight": 900,
                                            "color": "#ffffff",
                                            "letterSpacing": -0.5
                                        }
                                    },
                                    {
                                        "tag": "p",
                                        "content": "textStroke caption outlines, multi-layer textShadow glow, tabular-nums ticker, textTransform",
                                        "style": {
                                            "fontSize": 17.0,
                                            "color": "#94a3b8"
                                        },
                                        "animationIn": {
                                            "preset": "fadeIn",
                                            "duration": "0.4s",
                                            "delay": "0.05s"
                                        }
                                    }
                                ]
                            },
                            {
                                "tag": "span",
                                "content": "PHASE 2 \u2022 KINETIC TYPE",
                                "style": {
                                    "padding": "8px 18px",
                                    "backgroundColor": "rgba(99, 102, 241, 0.2)",
                                    "borderRadius": 20.0,
                                    "borderWidth": 1.0,
                                    "borderColor": "#6366f1",
                                    "color": "#a5b4fc",
                                    "fontSize": 14.0,
                                    "fontWeight": 700,
                                    "letterSpacing": 1.0
                                },
                                "animationIn": {
                                    "preset": "fadeIn",
                                    "duration": "0.4s",
                                    "delay": "0.05s"
                                }
                            }
                        ]
                    },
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
                            {
                                "tag": "div",
                                "style": {
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "backgroundColor": "rgba(15, 23, 42, 0.85)",
                                    "borderRadius": 18.0,
                                    "padding": "32px",
                                    "borderWidth": 1.0,
                                    "borderColor": "rgba(255, 255, 255, 0.1)",
                                    "justifyContent": "spaceBetween",
                                    "minWidth": "0px",
                                    "width": "auto"
                                },
                                "children": [
                                    {
                                        "tag": "span",
                                        "content": "VIRAL SUBTITLE STROKE",
                                        "style": {
                                            "fontSize": 13.0,
                                            "fontWeight": 700,
                                            "color": "#f59e0b",
                                            "letterSpacing": 1.5
                                        }
                                    },
                                    {
                                        "tag": "div",
                                        "style": {
                                            "display": "flex",
                                            "flexDirection": "column",
                                            "gap": "14px",
                                            "alignItems": "center"
                                        },
                                        "children": [
                                            {
                                                "tag": "h2",
                                                "content": "VIRAL CAPTION",
                                                "style": {
                                                    "fontSize": 48.0,
                                                    "fontWeight": 900,
                                                    "color": "#ffffff",
                                                    "textStroke": "4px #000000",
                                                    "letterSpacing": 2.0
                                                }
                                            },
                                            {
                                                "tag": "h3",
                                                "content": "OUTLINED BADGE",
                                                "style": {
                                                    "fontSize": 32.0,
                                                    "fontWeight": 800,
                                                    "color": "#fbbf24",
                                                    "textStroke": "3px #78350f"
                                                }
                                            }
                                        ]
                                    },
                                    {
                                        "tag": "p",
                                        "content": "High-contrast dual-pass outlines for viral TikTok / Reels subtitle readability.",
                                        "style": {
                                            "fontSize": 14.0,
                                            "color": "#64748b",
                                            "lineHeight": 1.4
                                        }
                                    }
                                ],
                                "animationIn": {
                                    "preset": "fadeInUp",
                                    "duration": "0.5s",
                                    "delay": "0.1s"
                                }
                            },
                            {
                                "tag": "div",
                                "style": {
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "backgroundColor": "rgba(15, 23, 42, 0.85)",
                                    "borderRadius": 18.0,
                                    "padding": "32px",
                                    "borderWidth": 1.0,
                                    "borderColor": "rgba(255, 255, 255, 0.1)",
                                    "justifyContent": "spaceBetween",
                                    "minWidth": "0px",
                                    "width": "auto"
                                },
                                "children": [
                                    {
                                        "tag": "span",
                                        "content": "MULTI-LAYER TEXT SHADOW",
                                        "style": {
                                            "fontSize": 13.0,
                                            "fontWeight": 700,
                                            "color": "#38bdf8",
                                            "letterSpacing": 1.5
                                        }
                                    },
                                    {
                                        "tag": "div",
                                        "style": {
                                            "display": "flex",
                                            "flexDirection": "column",
                                            "gap": "18px",
                                            "alignItems": "center"
                                        },
                                        "children": [
                                            {
                                                "tag": "h2",
                                                "content": "CYBERPUNK GLOW",
                                                "style": {
                                                    "fontSize": 40.0,
                                                    "fontWeight": 900,
                                                    "color": "#38bdf8",
                                                    "textShadow": "0 0 10px #38bdf8, 0 0 25px #0284c7, 0 0 50px #0369a1"
                                                }
                                            },
                                            {
                                                "tag": "h3",
                                                "content": "CINEMATIC DEPTH",
                                                "style": {
                                                    "fontSize": 34.0,
                                                    "fontWeight": 800,
                                                    "color": "#ffffff",
                                                    "textShadow": "0 10px 25px rgba(0, 0, 0, 0.95)"
                                                }
                                            }
                                        ]
                                    },
                                    {
                                        "tag": "p",
                                        "content": "Multi-halo glowing neon luminescence & cinematic ambient drop-shadows.",
                                        "style": {
                                            "fontSize": 14.0,
                                            "color": "#64748b",
                                            "lineHeight": 1.4
                                        }
                                    }
                                ],
                                "animationIn": {
                                    "preset": "slideInLeft",
                                    "duration": "0.5s",
                                    "delay": "0.2s"
                                }
                            },
                            {
                                "tag": "div",
                                "style": {
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "backgroundColor": "rgba(15, 23, 42, 0.85)",
                                    "borderRadius": 18.0,
                                    "padding": "32px",
                                    "borderWidth": 1.0,
                                    "borderColor": "rgba(255, 255, 255, 0.1)",
                                    "justifyContent": "spaceBetween",
                                    "minWidth": "0px",
                                    "width": "auto"
                                },
                                "children": [
                                    {
                                        "tag": "span",
                                        "content": "TABULAR NUMS & CASING",
                                        "style": {
                                            "fontSize": 13.0,
                                            "fontWeight": 700,
                                            "color": "#10b981",
                                            "letterSpacing": 1.5
                                        }
                                    },
                                    {
                                        "tag": "div",
                                        "style": {
                                            "display": "flex",
                                            "flexDirection": "column",
                                            "gap": "12px",
                                            "alignItems": "center"
                                        },
                                        "children": [
                                            {
                                                "tag": "h2",
                                                "content": "$4,892,150.80",
                                                "style": {
                                                    "fontSize": 42.0,
                                                    "fontWeight": 800,
                                                    "color": "#10b981",
                                                    "fontVariantNumeric": "tabular-nums",
                                                    "letterSpacing": 1.0
                                                },
                                                "animations": [
                                                    {
                                                        "trigger": "0.6s",
                                                        "duration": "1.2s",
                                                        "easing": "easeInOut",
                                                        "properties": {
                                                            "content": {
                                                                "from": "128450",
                                                                "to": "984210"
                                                            }
                                                        }
                                                    }
                                                ]
                                            },
                                            {
                                                "tag": "span",
                                                "content": "automated uppercase transform",
                                                "style": {
                                                    "fontSize": 14.0,
                                                    "fontWeight": 700,
                                                    "color": "#94a3b8",
                                                    "textTransform": "uppercase",
                                                    "letterSpacing": 2.0
                                                }
                                            },
                                            {
                                                "tag": "span",
                                                "content": "harfbuzz opentype feature metrics",
                                                "style": {
                                                    "fontSize": 16.0,
                                                    "fontWeight": 600,
                                                    "color": "#cbd5e1",
                                                    "textTransform": "capitalize"
                                                }
                                            }
                                        ]
                                    },
                                    {
                                        "tag": "p",
                                        "content": "Jitter-free financial ticker animations with monospaced OpenType tnum metrics.",
                                        "style": {
                                            "fontSize": 14.0,
                                            "color": "#64748b",
                                            "lineHeight": 1.4
                                        }
                                    }
                                ],
                                "animationIn": {
                                    "preset": "zoomIn",
                                    "duration": "0.5s",
                                    "delay": "0.3s"
                                }
                            }
                        ]
                    }
                ]
            }
        ]
    }

def scene_17_subtitles_line_control():
    return {
        "id": "scene_17_subtitles_line_control",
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
                    {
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
                                        "content": "Phase 2: Subtitle Clamping & Editorial Control",
                                        "style": {
                                            "fontSize": 38.0,
                                            "fontWeight": 900,
                                            "color": "#ffffff",
                                            "letterSpacing": -0.5
                                        }
                                    },
                                    {
                                        "tag": "p",
                                        "content": "lineClamp: 2 with ellipsis truncation, textWrap: balance, whiteSpace: nowrap & wavy underlines",
                                        "style": {
                                            "fontSize": 17.0,
                                            "color": "#94a3b8"
                                        },
                                        "animationIn": {
                                            "preset": "fadeIn",
                                            "duration": "0.4s",
                                            "delay": "0.05s"
                                        }
                                    }
                                ]
                            },
                            {
                                "tag": "span",
                                "content": "PHASE 2 \u2022 EDITORIAL",
                                "style": {
                                    "padding": "8px 18px",
                                    "backgroundColor": "rgba(244, 63, 94, 0.2)",
                                    "borderRadius": 20.0,
                                    "borderWidth": 1.0,
                                    "borderColor": "#f43f5e",
                                    "color": "#fda4af",
                                    "fontSize": 14.0,
                                    "fontWeight": 700,
                                    "letterSpacing": 1.0
                                },
                                "animationIn": {
                                    "preset": "fadeIn",
                                    "duration": "0.4s",
                                    "delay": "0.05s"
                                }
                            }
                        ]
                    },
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
                            {
                                "tag": "div",
                                "style": {
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "backgroundColor": "rgba(15, 23, 42, 0.85)",
                                    "borderRadius": 18.0,
                                    "padding": "32px",
                                    "borderWidth": 1.0,
                                    "borderColor": "rgba(255, 255, 255, 0.1)",
                                    "justifyContent": "spaceBetween",
                                    "minWidth": "0px",
                                    "width": "auto"
                                },
                                "children": [
                                    {
                                        "tag": "span",
                                        "content": "LINE-CLAMP: 2 + ELLIPSIS",
                                        "style": {
                                            "fontSize": 13.0,
                                            "fontWeight": 700,
                                            "color": "#f43f5e",
                                            "letterSpacing": 1.5
                                        }
                                    },
                                    {
                                        "tag": "div",
                                        "style": {
                                            "display": "flex",
                                            "flexDirection": "column",
                                            "gap": "8px"
                                        },
                                        "children": [
                                            {
                                                "tag": "p",
                                                "content": "J2V Native Rust dynamically clamps multi-line user subtitles and speech captions to exactly two lines with an automatic Unicode ellipsis whenever content overflows the allocated container.",
                                                "style": {
                                                    "fontSize": 24.0,
                                                    "fontWeight": 600,
                                                    "color": "#f8fafc",
                                                    "lineClamp": 2,
                                                    "textOverflow": "ellipsis",
                                                    "lineHeight": 1.45
                                                }
                                            }
                                        ]
                                    },
                                    {
                                        "tag": "p",
                                        "content": "Guarantees dynamic user speech transcriptions never push layout boundaries.",
                                        "style": {
                                            "fontSize": 14.0,
                                            "color": "#64748b",
                                            "lineHeight": 1.4
                                        }
                                    }
                                ],
                                "animationIn": {
                                    "preset": "fadeInUp",
                                    "duration": "0.5s",
                                    "delay": "0.1s"
                                }
                            },
                            {
                                "tag": "div",
                                "style": {
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "backgroundColor": "rgba(15, 23, 42, 0.85)",
                                    "borderRadius": 18.0,
                                    "padding": "32px",
                                    "borderWidth": 1.0,
                                    "borderColor": "rgba(255, 255, 255, 0.1)",
                                    "justifyContent": "spaceBetween",
                                    "minWidth": "0px",
                                    "width": "auto"
                                },
                                "children": [
                                    {
                                        "tag": "span",
                                        "content": "TEXT-WRAP: BALANCE",
                                        "style": {
                                            "fontSize": 13.0,
                                            "fontWeight": 700,
                                            "color": "#818cf8",
                                            "letterSpacing": 1.5
                                        }
                                    },
                                    {
                                        "tag": "div",
                                        "style": {
                                            "display": "flex",
                                            "flexDirection": "column",
                                            "alignItems": "center"
                                        },
                                        "children": [
                                            {
                                                "tag": "h2",
                                                "content": "Editorial Headlines Balanced Across Multiple Lines Preventing Orphan Words",
                                                "style": {
                                                    "fontSize": 30.0,
                                                    "fontWeight": 800,
                                                    "color": "#e0e7ff",
                                                    "textWrap": "balance",
                                                    "textAlign": "center",
                                                    "lineHeight": 1.35
                                                }
                                            }
                                        ]
                                    },
                                    {
                                        "tag": "p",
                                        "content": "Balanced line breaking algorithm eliminates single-word hanging tails on headlines.",
                                        "style": {
                                            "fontSize": 14.0,
                                            "color": "#64748b",
                                            "lineHeight": 1.4
                                        }
                                    }
                                ],
                                "animationIn": {
                                    "preset": "slideInLeft",
                                    "duration": "0.5s",
                                    "delay": "0.2s"
                                }
                            },
                            {
                                "tag": "div",
                                "style": {
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "backgroundColor": "rgba(15, 23, 42, 0.85)",
                                    "borderRadius": 18.0,
                                    "padding": "32px",
                                    "borderWidth": 1.0,
                                    "borderColor": "rgba(255, 255, 255, 0.1)",
                                    "justifyContent": "spaceBetween",
                                    "minWidth": "0px",
                                    "width": "auto"
                                },
                                "children": [
                                    {
                                        "tag": "span",
                                        "content": "DECORATION & WORD SPACING",
                                        "style": {
                                            "fontSize": 13.0,
                                            "fontWeight": 700,
                                            "color": "#ec4899",
                                            "letterSpacing": 1.5
                                        }
                                    },
                                    {
                                        "tag": "div",
                                        "style": {
                                            "display": "flex",
                                            "flexDirection": "column",
                                            "gap": "16px",
                                            "alignItems": "center"
                                        },
                                        "children": [
                                            {
                                                "tag": "span",
                                                "content": "Wavy Error Highlight",
                                                "style": {
                                                    "fontSize": 28.0,
                                                    "fontWeight": 700,
                                                    "color": "#ffffff",
                                                    "textDecoration": "underline",
                                                    "textDecorationStyle": "wavy",
                                                    "textDecorationColor": "#f43f5e",
                                                    "textDecorationThickness": 2.5
                                                }
                                            },
                                            {
                                                "tag": "span",
                                                "content": "Dashed Wide Spacing",
                                                "style": {
                                                    "fontSize": 26.0,
                                                    "fontWeight": 700,
                                                    "color": "#e2e8f0",
                                                    "textDecoration": "underline",
                                                    "textDecorationStyle": "dashed",
                                                    "textDecorationColor": "#38bdf8",
                                                    "wordSpacing": 14.0
                                                }
                                            },
                                            {
                                                "tag": "span",
                                                "content": "NOWRAP BADGE \u2022 NEVER BREAKS",
                                                "style": {
                                                    "fontSize": 13.0,
                                                    "fontWeight": 800,
                                                    "color": "#f59e0b",
                                                    "backgroundColor": "rgba(245, 158, 11, 0.15)",
                                                    "padding": "6px 14px",
                                                    "borderRadius": 8.0,
                                                    "whiteSpace": "nowrap"
                                                }
                                            }
                                        ]
                                    },
                                    {
                                        "tag": "p",
                                        "content": "Custom wavy & dashed stroke decorations with custom thickness and tracking.",
                                        "style": {
                                            "fontSize": 14.0,
                                            "color": "#64748b",
                                            "lineHeight": 1.4
                                        }
                                    }
                                ],
                                "animationIn": {
                                    "preset": "zoomIn",
                                    "duration": "0.5s",
                                    "delay": "0.3s"
                                }
                            }
                        ]
                    }
                ]
            }
        ]
    }

def scene_18_transforms_3d_pivots():
    return {
        "id": "scene_18_transforms_3d_pivots",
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
                    {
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
                                        "content": "Phase 3: Transform Pivots & 3D Spatial Depth",
                                        "style": {
                                            "fontSize": 38.0,
                                            "fontWeight": 900,
                                            "color": "#ffffff",
                                            "letterSpacing": -0.5
                                        }
                                    },
                                    {
                                        "tag": "p",
                                        "content": "Custom transformOrigin pivots, 3D rotations, perspective camera, and backfaceVisibility culling",
                                        "style": {
                                            "fontSize": 17.0,
                                            "color": "#94a3b8"
                                        },
                                        "animationIn": {
                                            "preset": "fadeIn",
                                            "duration": "0.4s",
                                            "delay": "0.05s"
                                        }
                                    }
                                ]
                            },
                            {
                                "tag": "span",
                                "content": "PHASE 3 \u2022 3D DEPTH",
                                "style": {
                                    "padding": "8px 18px",
                                    "backgroundColor": "rgba(99, 102, 241, 0.2)",
                                    "borderRadius": 20.0,
                                    "borderWidth": 1.0,
                                    "borderColor": "#6366f1",
                                    "color": "#a5b4fc",
                                    "fontSize": 14.0,
                                    "fontWeight": 700,
                                    "letterSpacing": 1.0
                                },
                                "animationIn": {
                                    "preset": "fadeIn",
                                    "duration": "0.4s",
                                    "delay": "0.05s"
                                }
                            }
                        ]
                    },
                    {
                        "tag": "div",
                        "style": {
                            "display": "flex",
                            "flexDirection": "row",
                            "gap": "24px",
                            "flexGrow": 1.0
                        },
                        "children": [
                            {
                                "tag": "div",
                                "style": {
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "flexGrow": 1.0,
                                    "backgroundColor": "rgba(15, 23, 42, 0.65)",
                                    "borderRadius": 20.0,
                                    "padding": "24px",
                                    "borderWidth": 1.0,
                                    "borderColor": "rgba(255, 255, 255, 0.1)",
                                    "justifyContent": "spaceBetween",
                                    "minWidth": "0px",
                                    "width": "auto"
                                },
                                "children": [
                                    {
                                        "tag": "span",
                                        "content": "3D ISOMETRIC TILT",
                                        "style": {
                                            "fontSize": 13.0,
                                            "fontWeight": 700,
                                            "color": "#38bdf8",
                                            "letterSpacing": 1.5
                                        }
                                    },
                                    {
                                        "tag": "div",
                                        "style": {
                                            "display": "flex",
                                            "flexDirection": "column",
                                            "alignItems": "center",
                                            "justifyContent": "center",
                                            "height": "220px",
                                            "perspective": "700px"
                                        },
                                        "children": [
                                            {
                                                "tag": "div",
                                                "style": {
                                                    "width": "200px",
                                                    "height": "140px",
                                                    "backgroundColor": "rgba(30, 41, 59, 0.9)",
                                                    "borderRadius": 16.0,
                                                    "borderWidth": 2.0,
                                                    "borderColor": "#38bdf8",
                                                    "boxShadow": "0 15px 35px rgba(0, 0, 0, 0.6), 0 0 20px rgba(56, 189, 248, 0.4)",
                                                    "transform": "rotateY(-24deg) rotateX(18deg)",
                                                    "display": "flex",
                                                    "flexDirection": "column",
                                                    "justifyContent": "center",
                                                    "alignItems": "center",
                                                    "gap": "8px"
                                                },
                                                "children": [
                                                    {
                                                        "tag": "span",
                                                        "content": "3D TILTED CARD",
                                                        "style": {
                                                            "fontSize": 16.0,
                                                            "fontWeight": 800,
                                                            "color": "#ffffff"
                                                        }
                                                    },
                                                    {
                                                        "tag": "span",
                                                        "content": "rotateY(-24\u00b0) rotateX(18\u00b0)",
                                                        "style": {
                                                            "fontSize": 11.0,
                                                            "fontWeight": 600,
                                                            "color": "#38bdf8",
                                                            "fontVariantNumeric": "tabular-nums"
                                                        }
                                                    }
                                                ],
                                                "animations": [
                                                    {
                                                        "trigger": "0.5s",
                                                        "duration": "1.2s",
                                                        "easing": "easeInOut",
                                                        "properties": {
                                                            "transform": {
                                                                "from": "rotateY(-24deg) rotateX(18deg)",
                                                                "to": "rotateY(24deg) rotateX(-18deg)"
                                                            }
                                                        }
                                                    }
                                                ]
                                            }
                                        ]
                                    },
                                    {
                                        "tag": "p",
                                        "content": "True projective 3D matrix transformations via Skia M44 canvas projection.",
                                        "style": {
                                            "fontSize": 14.0,
                                            "color": "#64748b",
                                            "lineHeight": 1.4
                                        }
                                    }
                                ],
                                "animationIn": {
                                    "preset": "fadeInUp",
                                    "duration": "0.5s",
                                    "delay": "0.1s"
                                }
                            },
                            {
                                "tag": "div",
                                "style": {
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "flexGrow": 1.0,
                                    "backgroundColor": "rgba(15, 23, 42, 0.65)",
                                    "borderRadius": 20.0,
                                    "padding": "24px",
                                    "borderWidth": 1.0,
                                    "borderColor": "rgba(255, 255, 255, 0.1)",
                                    "justifyContent": "spaceBetween",
                                    "minWidth": "0px",
                                    "width": "auto"
                                },
                                "children": [
                                    {
                                        "tag": "span",
                                        "content": "BACKFACE CULLING",
                                        "style": {
                                            "fontSize": 13.0,
                                            "fontWeight": 700,
                                            "color": "#a855f7",
                                            "letterSpacing": 1.5
                                        }
                                    },
                                    {
                                        "tag": "div",
                                        "style": {
                                            "display": "flex",
                                            "flexDirection": "row",
                                            "justifyContent": "center",
                                            "alignItems": "center",
                                            "gap": "16px",
                                            "height": "220px",
                                            "perspective": "800px"
                                        },
                                        "children": [
                                            {
                                                "tag": "div",
                                                "style": {
                                                    "width": "110px",
                                                    "height": "140px",
                                                    "backgroundColor": "rgba(99, 102, 241, 0.85)",
                                                    "borderRadius": 14.0,
                                                    "borderWidth": 1.5,
                                                    "borderColor": "#a5b4fc",
                                                    "transform": "rotateY(0deg)",
                                                    "backfaceVisibility": "hidden",
                                                    "display": "flex",
                                                    "flexDirection": "column",
                                                    "justifyContent": "center",
                                                    "alignItems": "center"
                                                },
                                                "children": [
                                                    {
                                                        "tag": "span",
                                                        "content": "FRONT",
                                                        "style": {
                                                            "fontSize": 16.0,
                                                            "fontWeight": 800,
                                                            "color": "#ffffff",
                                                            "backfaceVisibility": "hidden"
                                                        },
                                                        "animations": [
                                                            {
                                                                "trigger": "0.5s",
                                                                "duration": "1.2s",
                                                                "easing": "easeInOut",
                                                                "properties": {
                                                                    "transform": {
                                                                        "from": "rotateY(0deg)",
                                                                        "to": "rotateY(180deg)"
                                                                    }
                                                                }
                                                            }
                                                        ]
                                                    },
                                                    {
                                                        "tag": "span",
                                                        "content": "Visible",
                                                        "style": {
                                                            "fontSize": 11.0,
                                                            "color": "#c7d2fe",
                                                            "backfaceVisibility": "hidden"
                                                        },
                                                        "animations": [
                                                            {
                                                                "trigger": "0.5s",
                                                                "duration": "1.2s",
                                                                "easing": "easeInOut",
                                                                "properties": {
                                                                    "transform": {
                                                                        "from": "rotateY(0deg)",
                                                                        "to": "rotateY(180deg)"
                                                                    }
                                                                }
                                                            }
                                                        ]
                                                    }
                                                ],
                                                "animations": [
                                                    {
                                                        "trigger": "0.5s",
                                                        "duration": "1.2s",
                                                        "easing": "easeInOut",
                                                        "properties": {
                                                            "transform": {
                                                                "from": "rotateY(0deg)",
                                                                "to": "rotateY(180deg)"
                                                            }
                                                        }
                                                    }
                                                ]
                                            },
                                            {
                                                "tag": "div",
                                                "style": {
                                                    "width": "110px",
                                                    "height": "140px",
                                                    "backgroundColor": "rgba(236, 72, 153, 0.85)",
                                                    "borderRadius": 14.0,
                                                    "borderWidth": 1.5,
                                                    "borderColor": "#f472b6",
                                                    "transform": "rotateY(60deg)",
                                                    "backfaceVisibility": "visible",
                                                    "display": "flex",
                                                    "flexDirection": "column",
                                                    "justifyContent": "center",
                                                    "alignItems": "center"
                                                },
                                                "children": [
                                                    {
                                                        "tag": "span",
                                                        "content": "FLIP 60\u00b0",
                                                        "style": {
                                                            "fontSize": 15.0,
                                                            "fontWeight": 800,
                                                            "color": "#ffffff",
                                                            "backfaceVisibility": "visible"
                                                        },
                                                        "animations": [
                                                            {
                                                                "trigger": "0.5s",
                                                                "duration": "1.2s",
                                                                "easing": "easeInOut",
                                                                "properties": {
                                                                    "transform": {
                                                                        "from": "rotateY(0deg)",
                                                                        "to": "rotateY(180deg)"
                                                                    }
                                                                }
                                                            }
                                                        ]
                                                    },
                                                    {
                                                        "tag": "span",
                                                        "content": "Flipping",
                                                        "style": {
                                                            "fontSize": 11.0,
                                                            "color": "#fbcfe8",
                                                            "backfaceVisibility": "visible"
                                                        },
                                                        "animations": [
                                                            {
                                                                "trigger": "0.5s",
                                                                "duration": "1.2s",
                                                                "easing": "easeInOut",
                                                                "properties": {
                                                                    "transform": {
                                                                        "from": "rotateY(0deg)",
                                                                        "to": "rotateY(180deg)"
                                                                    }
                                                                }
                                                            }
                                                        ]
                                                    }
                                                ],
                                                "animations": [
                                                    {
                                                        "trigger": "0.5s",
                                                        "duration": "1.2s",
                                                        "easing": "easeInOut",
                                                        "properties": {
                                                            "transform": {
                                                                "from": "rotateY(0deg)",
                                                                "to": "rotateY(180deg)"
                                                            }
                                                        }
                                                    }
                                                ]
                                            }
                                        ]
                                    },
                                    {
                                        "tag": "p",
                                        "content": "backfaceVisibility: hidden mathematically culls rear surfaces rotated past 90 degrees.",
                                        "style": {
                                            "fontSize": 14.0,
                                            "color": "#64748b",
                                            "lineHeight": 1.4
                                        }
                                    }
                                ],
                                "animationIn": {
                                    "preset": "slideInLeft",
                                    "duration": "0.5s",
                                    "delay": "0.2s"
                                }
                            },
                            {
                                "tag": "div",
                                "style": {
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "flexGrow": 1.0,
                                    "backgroundColor": "rgba(15, 23, 42, 0.65)",
                                    "borderRadius": 20.0,
                                    "padding": "24px",
                                    "borderWidth": 1.0,
                                    "borderColor": "rgba(255, 255, 255, 0.1)",
                                    "justifyContent": "spaceBetween",
                                    "minWidth": "0px",
                                    "width": "auto"
                                },
                                "children": [
                                    {
                                        "tag": "span",
                                        "content": "CUSTOM PIVOT ORIGINS",
                                        "style": {
                                            "fontSize": 13.0,
                                            "fontWeight": 700,
                                            "color": "#22c55e",
                                            "letterSpacing": 1.5
                                        }
                                    },
                                    {
                                        "tag": "div",
                                        "style": {
                                            "display": "flex",
                                            "flexDirection": "row",
                                            "justifyContent": "center",
                                            "alignItems": "center",
                                            "gap": "20px",
                                            "height": "220px"
                                        },
                                        "children": [
                                            {
                                                "tag": "div",
                                                "style": {
                                                    "width": "24px",
                                                    "height": "120px",
                                                    "backgroundColor": "#22c55e",
                                                    "borderRadius": 12.0,
                                                    "transformOrigin": "top center",
                                                    "transform": "rotate(30deg)",
                                                    "boxShadow": "0 8px 20px rgba(34, 197, 94, 0.4)"
                                                },
                                                "animations": [
                                                    {
                                                        "trigger": "0.5s",
                                                        "duration": "1.2s",
                                                        "easing": "easeInOut",
                                                        "properties": {
                                                            "transform": {
                                                                "from": "rotate(-35deg)",
                                                                "to": "rotate(35deg)"
                                                            }
                                                        }
                                                    }
                                                ]
                                            },
                                            {
                                                "tag": "div",
                                                "style": {
                                                    "width": "24px",
                                                    "height": "120px",
                                                    "backgroundColor": "#eab308",
                                                    "borderRadius": 12.0,
                                                    "transformOrigin": "bottom center",
                                                    "transform": "rotate(-40deg)",
                                                    "boxShadow": "0 8px 20px rgba(234, 179, 8, 0.4)"
                                                },
                                                "animations": [
                                                    {
                                                        "trigger": "0.5s",
                                                        "duration": "1.2s",
                                                        "easing": "easeInOut",
                                                        "properties": {
                                                            "transform": {
                                                                "from": "rotate(40deg)",
                                                                "to": "rotate(-40deg)"
                                                            }
                                                        }
                                                    }
                                                ]
                                            },
                                            {
                                                "tag": "div",
                                                "style": {
                                                    "width": "60px",
                                                    "height": "60px",
                                                    "backgroundColor": "#3b82f6",
                                                    "borderRadius": 12.0,
                                                    "transformOrigin": "top left",
                                                    "transform": "rotate(25deg)",
                                                    "display": "flex",
                                                    "alignItems": "center",
                                                    "justifyContent": "center"
                                                },
                                                "children": [
                                                    {
                                                        "tag": "span",
                                                        "content": "TL",
                                                        "style": {
                                                            "fontSize": 14.0,
                                                            "fontWeight": 800,
                                                            "color": "#fff"
                                                        },
                                                        "animations": [
                                                            {
                                                                "trigger": "0.6s",
                                                                "duration": "1.2s",
                                                                "easing": "easeInOut",
                                                                "properties": {
                                                                    "transform": {
                                                                        "from": "rotate(-35deg)",
                                                                        "to": "rotate(35deg)"
                                                                    }
                                                                }
                                                            }
                                                        ]
                                                    }
                                                ],
                                                "animations": [
                                                    {
                                                        "trigger": "0.5s",
                                                        "duration": "1.2s",
                                                        "easing": "easeInOut",
                                                        "properties": {
                                                            "transform": {
                                                                "from": "rotate(-25deg)",
                                                                "to": "rotate(25deg)"
                                                            }
                                                        }
                                                    }
                                                ]
                                            }
                                        ]
                                    },
                                    {
                                        "tag": "p",
                                        "content": "transformOrigin: 'top center', 'bottom center', and 'top left' pivots for pendulums and gauges.",
                                        "style": {
                                            "fontSize": 14.0,
                                            "color": "#64748b",
                                            "lineHeight": 1.4
                                        }
                                    }
                                ],
                                "animationIn": {
                                    "preset": "zoomIn",
                                    "duration": "0.5s",
                                    "delay": "0.3s"
                                }
                            },
                            {
                                "tag": "div",
                                "style": {
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "flexGrow": 1.0,
                                    "backgroundColor": "rgba(15, 23, 42, 0.65)",
                                    "borderRadius": 20.0,
                                    "padding": "24px",
                                    "borderWidth": 1.0,
                                    "borderColor": "rgba(255, 255, 255, 0.1)",
                                    "justifyContent": "spaceBetween",
                                    "minWidth": "0px",
                                    "width": "auto"
                                },
                                "children": [
                                    {
                                        "tag": "span",
                                        "content": "CAMERA PERSPECTIVE",
                                        "style": {
                                            "fontSize": 13.0,
                                            "fontWeight": 700,
                                            "color": "#f97316",
                                            "letterSpacing": 1.5
                                        }
                                    },
                                    {
                                        "tag": "div",
                                        "style": {
                                            "display": "flex",
                                            "flexDirection": "column",
                                            "justifyContent": "center",
                                            "alignItems": "center",
                                            "height": "220px",
                                            "perspective": "500px",
                                            "perspectiveOrigin": "50% 50%"
                                        },
                                        "children": [
                                            {
                                                "tag": "div",
                                                "style": {
                                                    "width": "180px",
                                                    "height": "130px",
                                                    "background": "linear-gradient(135deg, rgba(249, 115, 22, 0.8), rgba(236, 72, 153, 0.8))",
                                                    "borderRadius": 18.0,
                                                    "borderWidth": 2.0,
                                                    "borderColor": "rgba(255, 255, 255, 0.4)",
                                                    "boxShadow": "0 20px 40px rgba(0, 0, 0, 0.7)",
                                                    "transform": "rotateX(25deg) rotateY(-20deg) translateZ(20px)",
                                                    "display": "flex",
                                                    "flexDirection": "column",
                                                    "justifyContent": "center",
                                                    "alignItems": "center",
                                                    "gap": "6px"
                                                },
                                                "children": [
                                                    {
                                                        "tag": "span",
                                                        "content": "DEPTH 3D HUD",
                                                        "style": {
                                                            "fontSize": 15.0,
                                                            "fontWeight": 800,
                                                            "color": "#ffffff"
                                                        }
                                                    },
                                                    {
                                                        "tag": "span",
                                                        "content": "perspective: 500px",
                                                        "style": {
                                                            "fontSize": 11.0,
                                                            "fontWeight": 700,
                                                            "color": "#fed7aa"
                                                        }
                                                    }
                                                ]
                                            }
                                        ]
                                    },
                                    {
                                        "tag": "p",
                                        "content": "Dramatic 3D perspective vanishing point with perspectiveOrigin camera positioning.",
                                        "style": {
                                            "fontSize": 14.0,
                                            "color": "#64748b",
                                            "lineHeight": 1.4
                                        }
                                    }
                                ],
                                "animationIn": {
                                    "preset": "popIn",
                                    "duration": "0.5s",
                                    "delay": "0.4s"
                                }
                            }
                        ]
                    }
                ]
            }
        ]
    }

def scene_19_background_textures_patterns():
    return {
        "id": "scene_19_background_textures_patterns",
        "duration": "2.5s",
        "background": "radial-gradient(circle at 50% 20%, #0f172a 0%, #020617 90%)",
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
                    {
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
                                        "content": "Phase 4: Background Textures & Repeating Patterns",
                                        "style": {
                                            "fontSize": 38.0,
                                            "fontWeight": 900,
                                            "color": "#ffffff",
                                            "letterSpacing": -0.5
                                        }
                                    },
                                    {
                                        "tag": "p",
                                        "content": "Seamless tile repeating, backgroundSize fitting, backgroundPosition offsets, and blend mode compositing",
                                        "style": {
                                            "fontSize": 17.0,
                                            "color": "#94a3b8"
                                        },
                                        "animationIn": {
                                            "preset": "fadeIn",
                                            "duration": "0.4s",
                                            "delay": "0.05s"
                                        }
                                    }
                                ]
                            },
                            {
                                "tag": "span",
                                "content": "PHASE 4 \u2022 TEXTURES",
                                "style": {
                                    "padding": "8px 18px",
                                    "backgroundColor": "rgba(14, 165, 233, 0.2)",
                                    "borderRadius": 20.0,
                                    "borderWidth": 1.0,
                                    "borderColor": "#0ea5e9",
                                    "color": "#7dd3fc",
                                    "fontSize": 14.0,
                                    "fontWeight": 700,
                                    "letterSpacing": 1.0
                                },
                                "animationIn": {
                                    "preset": "fadeIn",
                                    "duration": "0.4s",
                                    "delay": "0.05s"
                                }
                            }
                        ]
                    },
                    {
                        "tag": "div",
                        "style": {
                            "display": "flex",
                            "flexDirection": "row",
                            "gap": "24px",
                            "flexGrow": 1.0
                        },
                        "children": [
                            {
                                "tag": "div",
                                "style": {
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "flexGrow": 1.0,
                                    "backgroundColor": "#022c43",
                                    "backgroundImage": "pattern:blueprint",
                                    "backgroundSize": "50px 50px",
                                    "backgroundRepeat": "repeat",
                                    "borderRadius": 20.0,
                                    "padding": "24px",
                                    "borderWidth": 1.0,
                                    "borderColor": "rgba(56, 189, 248, 0.4)",
                                    "boxShadow": "0 10px 30px rgba(0, 0, 0, 0.6)",
                                    "justifyContent": "spaceBetween",
                                    "minWidth": "0px",
                                    "width": "auto"
                                },
                                "children": [
                                    {
                                        "tag": "span",
                                        "content": "BLUEPRINT GRID TILE",
                                        "style": {
                                            "fontSize": 13.0,
                                            "fontWeight": 800,
                                            "color": "#38bdf8",
                                            "letterSpacing": 1.5
                                        }
                                    },
                                    {
                                        "tag": "div",
                                        "style": {
                                            "display": "flex",
                                            "flexDirection": "column",
                                            "alignItems": "center",
                                            "justifyContent": "center",
                                            "height": "200px"
                                        },
                                        "children": [
                                            {
                                                "tag": "div",
                                                "style": {
                                                    "padding": "12px 24px",
                                                    "backgroundColor": "rgba(15, 23, 42, 0.85)",
                                                    "borderRadius": 12.0,
                                                    "borderWidth": 1.5,
                                                    "borderColor": "#38bdf8"
                                                },
                                                "children": [
                                                    {
                                                        "tag": "span",
                                                        "content": "50px \u00d7 50px REPEAT",
                                                        "style": {
                                                            "fontSize": 15.0,
                                                            "fontWeight": 800,
                                                            "color": "#ffffff",
                                                            "fontVariantNumeric": "tabular-nums"
                                                        }
                                                    }
                                                ]
                                            }
                                        ]
                                    },
                                    {
                                        "tag": "p",
                                        "content": "backgroundRepeat: 'repeat' seamlessly tiles dual-axis blueprint coordinates.",
                                        "style": {
                                            "fontSize": 14.0,
                                            "color": "#94a3b8",
                                            "lineHeight": 1.4
                                        }
                                    }
                                ],
                                "animationIn": {
                                    "preset": "fadeInUp",
                                    "duration": "0.5s",
                                    "delay": "0.1s"
                                }
                            },
                            {
                                "tag": "div",
                                "style": {
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "flexGrow": 1.0,
                                    "backgroundColor": "#2e1065",
                                    "backgroundImage": "pattern:dots",
                                    "backgroundSize": "24px 24px",
                                    "backgroundRepeat": "repeat",
                                    "backgroundPosition": "center",
                                    "borderRadius": 20.0,
                                    "padding": "24px",
                                    "borderWidth": 1.0,
                                    "borderColor": "rgba(168, 85, 247, 0.4)",
                                    "boxShadow": "0 10px 30px rgba(0, 0, 0, 0.6)",
                                    "justifyContent": "spaceBetween",
                                    "minWidth": "0px",
                                    "width": "auto"
                                },
                                "children": [
                                    {
                                        "tag": "span",
                                        "content": "DOT MATRIX & POSITION",
                                        "style": {
                                            "fontSize": 13.0,
                                            "fontWeight": 800,
                                            "color": "#c084fc",
                                            "letterSpacing": 1.5
                                        }
                                    },
                                    {
                                        "tag": "div",
                                        "style": {
                                            "display": "flex",
                                            "flexDirection": "column",
                                            "alignItems": "center",
                                            "justifyContent": "center",
                                            "height": "200px"
                                        },
                                        "children": [
                                            {
                                                "tag": "div",
                                                "style": {
                                                    "padding": "12px 24px",
                                                    "backgroundColor": "rgba(15, 23, 42, 0.85)",
                                                    "borderRadius": 12.0,
                                                    "borderWidth": 1.5,
                                                    "borderColor": "#c084fc"
                                                },
                                                "children": [
                                                    {
                                                        "tag": "span",
                                                        "content": "CENTERED DOT PATTERN",
                                                        "style": {
                                                            "fontSize": 15.0,
                                                            "fontWeight": 800,
                                                            "color": "#ffffff"
                                                        }
                                                    }
                                                ]
                                            }
                                        ]
                                    },
                                    {
                                        "tag": "p",
                                        "content": "backgroundPosition: 'center' aligns pattern origin with container center.",
                                        "style": {
                                            "fontSize": 14.0,
                                            "color": "#94a3b8",
                                            "lineHeight": 1.4
                                        }
                                    }
                                ],
                                "animationIn": {
                                    "preset": "slideInLeft",
                                    "duration": "0.5s",
                                    "delay": "0.2s"
                                }
                            },
                            {
                                "tag": "div",
                                "style": {
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "flexGrow": 1.0,
                                    "backgroundColor": "#dc2626",
                                    "backgroundImage": "pattern:stripes",
                                    "backgroundSize": "32px 32px",
                                    "backgroundRepeat": "repeat",
                                    "backgroundBlendMode": "overlay",
                                    "borderRadius": 20.0,
                                    "padding": "24px",
                                    "borderWidth": 1.0,
                                    "borderColor": "rgba(239, 68, 68, 0.4)",
                                    "boxShadow": "0 10px 30px rgba(0, 0, 0, 0.6)",
                                    "justifyContent": "spaceBetween",
                                    "minWidth": "0px",
                                    "width": "auto"
                                },
                                "children": [
                                    {
                                        "tag": "span",
                                        "content": "BLEND MODE COMPOSITING",
                                        "style": {
                                            "fontSize": 13.0,
                                            "fontWeight": 800,
                                            "color": "#fca5a5",
                                            "letterSpacing": 1.5
                                        }
                                    },
                                    {
                                        "tag": "div",
                                        "style": {
                                            "display": "flex",
                                            "flexDirection": "column",
                                            "alignItems": "center",
                                            "justifyContent": "center",
                                            "height": "200px"
                                        },
                                        "children": [
                                            {
                                                "tag": "div",
                                                "style": {
                                                    "padding": "12px 24px",
                                                    "backgroundColor": "rgba(15, 23, 42, 0.85)",
                                                    "borderRadius": 12.0,
                                                    "borderWidth": 1.5,
                                                    "borderColor": "#fca5a5"
                                                },
                                                "children": [
                                                    {
                                                        "tag": "span",
                                                        "content": "STRIPES \u2022 OVERLAY",
                                                        "style": {
                                                            "fontSize": 15.0,
                                                            "fontWeight": 800,
                                                            "color": "#ffffff"
                                                        }
                                                    }
                                                ]
                                            }
                                        ]
                                    },
                                    {
                                        "tag": "p",
                                        "content": "backgroundBlendMode: 'overlay' blends high-contrast stripes with solid fill.",
                                        "style": {
                                            "fontSize": 14.0,
                                            "color": "#cbd5e1",
                                            "lineHeight": 1.4
                                        }
                                    }
                                ],
                                "animationIn": {
                                    "preset": "zoomIn",
                                    "duration": "0.5s",
                                    "delay": "0.3s"
                                }
                            },
                            {
                                "tag": "div",
                                "style": {
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "flexGrow": 1.0,
                                    "backgroundColor": "#1e293b",
                                    "backgroundImage": "pattern:grid",
                                    "backgroundSize": "120px 120px",
                                    "backgroundRepeat": "no-repeat",
                                    "backgroundPosition": "center 70px",
                                    "borderRadius": 20.0,
                                    "padding": "24px",
                                    "borderWidth": 1.0,
                                    "borderColor": "rgba(255, 255, 255, 0.15)",
                                    "boxShadow": "0 10px 30px rgba(0, 0, 0, 0.6)",
                                    "justifyContent": "spaceBetween",
                                    "minWidth": "0px",
                                    "width": "auto"
                                },
                                "children": [
                                    {
                                        "tag": "span",
                                        "content": "NO-REPEAT & CENTER",
                                        "style": {
                                            "fontSize": 13.0,
                                            "fontWeight": 800,
                                            "color": "#34d399",
                                            "letterSpacing": 1.5
                                        }
                                    },
                                    {
                                        "tag": "div",
                                        "style": {
                                            "display": "flex",
                                            "flexDirection": "column",
                                            "alignItems": "center",
                                            "justifyContent": "center",
                                            "height": "200px"
                                        },
                                        "children": [
                                            {
                                                "tag": "div",
                                                "style": {
                                                    "padding": "12px 24px",
                                                    "backgroundColor": "rgba(15, 23, 42, 0.85)",
                                                    "borderRadius": 12.0,
                                                    "borderWidth": 1.5,
                                                    "borderColor": "#34d399"
                                                },
                                                "children": [
                                                    {
                                                        "tag": "span",
                                                        "content": "SINGLE TILE BADGE",
                                                        "style": {
                                                            "fontSize": 15.0,
                                                            "fontWeight": 800,
                                                            "color": "#ffffff"
                                                        }
                                                    }
                                                ]
                                            }
                                        ]
                                    },
                                    {
                                        "tag": "p",
                                        "content": "backgroundRepeat: 'no-repeat' isolates single tile badge without grid tiling.",
                                        "style": {
                                            "fontSize": 14.0,
                                            "color": "#94a3b8",
                                            "lineHeight": 1.4
                                        }
                                    }
                                ],
                                "animationIn": {
                                    "preset": "popIn",
                                    "duration": "0.5s",
                                    "delay": "0.4s"
                                }
                            }
                        ]
                    }
                ]
            }
        ]
    }

def scene_20_borders_and_blueprints():
    return {
        "id": "scene_20_borders_and_blueprints",
        "duration": "2.5s",
        "background": "radial-gradient(circle at 50% 20%, #090d16 0%, #020408 90%)",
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
                    {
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
                                        "content": "Phase 5: Technical Borders, Blueprint Strokes & Outlines",
                                        "style": {
                                            "fontSize": 38.0,
                                            "fontWeight": 900,
                                            "color": "#ffffff",
                                            "letterSpacing": -0.5
                                        }
                                    },
                                    {
                                        "tag": "p",
                                        "content": "Dashed & dotted paths, directional HUD framing, double concentric strokes, and floating halos",
                                        "style": {
                                            "fontSize": 17.0,
                                            "color": "#94a3b8"
                                        },
                                        "animationIn": {
                                            "preset": "fadeIn",
                                            "duration": "0.4s",
                                            "delay": "0.05s"
                                        }
                                    }
                                ]
                            },
                            {
                                "tag": "span",
                                "content": "PHASE 5 \u2022 BORDERS",
                                "style": {
                                    "padding": "8px 18px",
                                    "backgroundColor": "rgba(56, 189, 248, 0.15)",
                                    "borderRadius": 20.0,
                                    "border": "1.5px dashed #38bdf8",
                                    "color": "#38bdf8",
                                    "fontSize": 14.0,
                                    "fontWeight": 700,
                                    "letterSpacing": 1.0
                                },
                                "animationIn": {
                                    "preset": "fadeIn",
                                    "duration": "0.4s",
                                    "delay": "0.05s"
                                }
                            }
                        ]
                    },
                    {
                        "tag": "div",
                        "style": {
                            "display": "flex",
                            "flexDirection": "row",
                            "gap": "28px",
                            "flexGrow": 1.0
                        },
                        "children": [
                            {
                                "tag": "div",
                                "style": {
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "flexGrow": 1.0,
                                    "backgroundColor": "#071a2e",
                                    "border": "2.5px dashed #38bdf8",
                                    "borderRadius": 20.0,
                                    "padding": "24px",
                                    "boxShadow": "0 10px 30px rgba(0, 0, 0, 0.6)",
                                    "justifyContent": "spaceBetween",
                                    "minWidth": "0px",
                                    "width": "auto"
                                },
                                "children": [
                                    {
                                        "tag": "span",
                                        "content": "DASHED & DOTTED STROKES",
                                        "style": {
                                            "fontSize": 13.0,
                                            "fontWeight": 800,
                                            "color": "#38bdf8",
                                            "letterSpacing": 1.5
                                        }
                                    },
                                    {
                                        "tag": "div",
                                        "style": {
                                            "display": "flex",
                                            "flexDirection": "column",
                                            "alignItems": "center",
                                            "justifyContent": "center",
                                            "height": "200px"
                                        },
                                        "children": [
                                            {
                                                "tag": "div",
                                                "style": {
                                                    "padding": "14px 24px",
                                                    "backgroundColor": "rgba(15, 23, 42, 0.9)",
                                                    "borderRadius": 14.0,
                                                    "border": "2.5px dotted #c084fc"
                                                },
                                                "children": [
                                                    {
                                                        "tag": "span",
                                                        "content": "2.5px DOTTED #c084fc",
                                                        "style": {
                                                            "fontSize": 14.0,
                                                            "fontWeight": 800,
                                                            "color": "#c084fc"
                                                        }
                                                    }
                                                ],
                                                "animations": [
                                                    {
                                                        "trigger": "0.6s",
                                                        "duration": "1.2s",
                                                        "easing": "easeInOut",
                                                        "properties": {
                                                            "borderRadius": {
                                                                "from": "10px",
                                                                "to": "28px"
                                                            }
                                                        }
                                                    }
                                                ]
                                            }
                                        ]
                                    },
                                    {
                                        "tag": "p",
                                        "content": "borderStyle: 'dashed' and 'dotted' rendered via Skia PathEffect::dash with rounded dot caps.",
                                        "style": {
                                            "fontSize": 14.0,
                                            "color": "#94a3b8",
                                            "lineHeight": 1.4
                                        }
                                    }
                                ],
                                "animationIn": {
                                    "preset": "fadeInUp",
                                    "duration": "0.5s",
                                    "delay": "0.1s"
                                },
                                "animations": [
                                    {
                                        "trigger": "0.5s",
                                        "duration": "1.2s",
                                        "easing": "easeInOut",
                                        "properties": {
                                            "borderRadius": {
                                                "from": "10px",
                                                "to": "32px"
                                            }
                                        }
                                    }
                                ]
                            },
                            {
                                "tag": "div",
                                "style": {
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "flexGrow": 1.0,
                                    "backgroundColor": "#0b1220",
                                    "borderTop": "3.5px solid #38bdf8",
                                    "borderBottom": "3.5px solid #38bdf8",
                                    "borderLeft": "none",
                                    "borderRight": "none",
                                    "borderRadius": 6.0,
                                    "padding": "24px",
                                    "boxShadow": "0 10px 30px rgba(0, 0, 0, 0.6)",
                                    "justifyContent": "spaceBetween",
                                    "minWidth": "0px",
                                    "width": "auto"
                                },
                                "children": [
                                    {
                                        "tag": "span",
                                        "content": "DIRECTIONAL HUD BRACKETS",
                                        "style": {
                                            "fontSize": 13.0,
                                            "fontWeight": 800,
                                            "color": "#67e8f9",
                                            "letterSpacing": 1.5
                                        }
                                    },
                                    {
                                        "tag": "div",
                                        "style": {
                                            "display": "flex",
                                            "flexDirection": "column",
                                            "alignItems": "center",
                                            "justifyContent": "center",
                                            "height": "200px"
                                        },
                                        "children": [
                                            {
                                                "tag": "div",
                                                "style": {
                                                    "padding": "14px 22px",
                                                    "backgroundColor": "rgba(15, 23, 42, 0.9)",
                                                    "borderLeft": "4.5px solid #f59e0b",
                                                    "borderRight": "1.5px solid rgba(255, 255, 255, 0.2)",
                                                    "borderRadius": 4.0
                                                },
                                                "children": [
                                                    {
                                                        "tag": "span",
                                                        "content": "TOP/BOTTOM BRACKETS + ACCENT",
                                                        "style": {
                                                            "fontSize": 13.0,
                                                            "fontWeight": 800,
                                                            "color": "#fcd34d"
                                                        }
                                                    }
                                                ]
                                            }
                                        ]
                                    },
                                    {
                                        "tag": "p",
                                        "content": "Independent borderTop/Bottom brackets and left status accent bar without uniform border boxes.",
                                        "style": {
                                            "fontSize": 14.0,
                                            "color": "#94a3b8",
                                            "lineHeight": 1.4
                                        }
                                    }
                                ],
                                "animationIn": {
                                    "preset": "slideInLeft",
                                    "duration": "0.5s",
                                    "delay": "0.2s"
                                }
                            },
                            {
                                "tag": "div",
                                "style": {
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "flexGrow": 1.0,
                                    "backgroundColor": "#05231c",
                                    "border": "1.5px solid #059669",
                                    "outline": "2.5px dashed #34d399",
                                    "outlineOffset": 8.0,
                                    "borderRadius": 20.0,
                                    "padding": "24px",
                                    "boxShadow": "0 10px 30px rgba(0, 0, 0, 0.6)",
                                    "justifyContent": "spaceBetween",
                                    "minWidth": "0px",
                                    "width": "auto"
                                },
                                "children": [
                                    {
                                        "tag": "span",
                                        "content": "FLOATING HALO OUTLINE",
                                        "style": {
                                            "fontSize": 13.0,
                                            "fontWeight": 800,
                                            "color": "#34d399",
                                            "letterSpacing": 1.5
                                        }
                                    },
                                    {
                                        "tag": "div",
                                        "style": {
                                            "display": "flex",
                                            "flexDirection": "column",
                                            "alignItems": "center",
                                            "justifyContent": "center",
                                            "height": "200px"
                                        },
                                        "children": [
                                            {
                                                "tag": "div",
                                                "style": {
                                                    "padding": "14px 24px",
                                                    "backgroundColor": "rgba(6, 78, 59, 0.7)",
                                                    "borderRadius": 12.0,
                                                    "border": "1px solid #34d399"
                                                },
                                                "children": [
                                                    {
                                                        "tag": "span",
                                                        "content": "OUTLINE OFFSET: 8px",
                                                        "style": {
                                                            "fontSize": 14.0,
                                                            "fontWeight": 800,
                                                            "color": "#a7f3d0"
                                                        }
                                                    }
                                                ],
                                                "animations": [
                                                    {
                                                        "trigger": "0.6s",
                                                        "duration": "1.2s",
                                                        "easing": "easeInOut",
                                                        "properties": {
                                                            "outlineOffset": {
                                                                "from": "2px",
                                                                "to": "14px"
                                                            }
                                                        }
                                                    }
                                                ]
                                            }
                                        ]
                                    },
                                    {
                                        "tag": "p",
                                        "content": "outline: '2.5px dashed' with outlineOffset: 8.0 projects a floating neon halo outside the border.",
                                        "style": {
                                            "fontSize": 14.0,
                                            "color": "#94a3b8",
                                            "lineHeight": 1.4
                                        }
                                    }
                                ],
                                "animationIn": {
                                    "preset": "zoomIn",
                                    "duration": "0.5s",
                                    "delay": "0.3s"
                                },
                                "animations": [
                                    {
                                        "trigger": "0.5s",
                                        "duration": "1.2s",
                                        "easing": "easeInOut",
                                        "properties": {
                                            "outlineOffset": {
                                                "from": "2px",
                                                "to": "16px"
                                            }
                                        }
                                    }
                                ]
                            },
                            {
                                "tag": "div",
                                "style": {
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "flexGrow": 1.0,
                                    "backgroundColor": "#1e0b14",
                                    "border": "6px double #f43f5e",
                                    "borderRadius": 20.0,
                                    "padding": "24px",
                                    "boxShadow": "0 10px 30px rgba(0, 0, 0, 0.6)",
                                    "justifyContent": "spaceBetween",
                                    "minWidth": "0px",
                                    "width": "auto"
                                },
                                "children": [
                                    {
                                        "tag": "span",
                                        "content": "DOUBLE STROKE CONCENTRIC",
                                        "style": {
                                            "fontSize": 13.0,
                                            "fontWeight": 800,
                                            "color": "#fb7185",
                                            "letterSpacing": 1.5
                                        }
                                    },
                                    {
                                        "tag": "div",
                                        "style": {
                                            "display": "flex",
                                            "flexDirection": "column",
                                            "alignItems": "center",
                                            "justifyContent": "center",
                                            "height": "200px"
                                        },
                                        "children": [
                                            {
                                                "tag": "div",
                                                "style": {
                                                    "padding": "14px 24px",
                                                    "backgroundColor": "rgba(76, 5, 25, 0.6)",
                                                    "borderTop": "2px dashed #fbbf24",
                                                    "borderBottom": "2px dashed #fbbf24",
                                                    "borderRadius": 8.0
                                                },
                                                "children": [
                                                    {
                                                        "tag": "span",
                                                        "content": "6px DOUBLE BORDER",
                                                        "style": {
                                                            "fontSize": 14.0,
                                                            "fontWeight": 800,
                                                            "color": "#ffffff"
                                                        }
                                                    }
                                                ],
                                                "animations": [
                                                    {
                                                        "trigger": "0.6s",
                                                        "duration": "1.2s",
                                                        "easing": "easeInOut",
                                                        "properties": {
                                                            "transform": {
                                                                "from": "scale(0.95)",
                                                                "to": "scale(1.05)"
                                                            }
                                                        }
                                                    }
                                                ]
                                            }
                                        ]
                                    },
                                    {
                                        "tag": "p",
                                        "content": "borderStyle: 'double' renders dual concentric outlines separated by an optical 1/3-width gap.",
                                        "style": {
                                            "fontSize": 14.0,
                                            "color": "#94a3b8",
                                            "lineHeight": 1.4
                                        }
                                    }
                                ],
                                "animationIn": {
                                    "preset": "popIn",
                                    "duration": "0.5s",
                                    "delay": "0.4s"
                                }
                            }
                        ]
                    }
                ]
            }
        ]
    }

def scene_21_clipping_and_masking():
    return {
        "id": "scene_21_clipping_and_masking",
        "duration": "2.5s",
        "background": "radial-gradient(circle at 50% 20%, #150d2a 0%, #030408 90%)",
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
                    {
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
                                        "content": "Phase 6: Vector Clipping, Conic Gradients & Advanced Masking",
                                        "style": {
                                            "fontSize": 38.0,
                                            "fontWeight": 900,
                                            "color": "#ffffff",
                                            "letterSpacing": -0.5
                                        }
                                    },
                                    {
                                        "tag": "p",
                                        "content": "clipPath polygon/circle/inset, conic-gradient angular color sweeps, and alpha mask feathering",
                                        "style": {
                                            "fontSize": 17.0,
                                            "color": "#94a3b8"
                                        },
                                        "animationIn": {
                                            "preset": "fadeIn",
                                            "duration": "0.4s",
                                            "delay": "0.05s"
                                        }
                                    }
                                ]
                            },
                            {
                                "tag": "span",
                                "content": "PHASE 6 \u2022 CLIPPING & MASKS",
                                "style": {
                                    "padding": "8px 18px",
                                    "backgroundColor": "rgba(168, 85, 247, 0.15)",
                                    "borderRadius": 20.0,
                                    "border": "1.5px solid #a855f7",
                                    "color": "#c084fc",
                                    "fontSize": 14.0,
                                    "fontWeight": 700,
                                    "letterSpacing": 1.0
                                },
                                "animationIn": {
                                    "preset": "fadeIn",
                                    "duration": "0.4s",
                                    "delay": "0.05s"
                                }
                            }
                        ]
                    },
                    {
                        "tag": "div",
                        "style": {
                            "display": "flex",
                            "flexDirection": "row",
                            "gap": "28px",
                            "flexGrow": 1.0
                        },
                        "children": [
                            {
                                "tag": "div",
                                "style": {
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "flexGrow": 1.0,
                                    "backgroundColor": "#120d24",
                                    "border": "1.5px solid rgba(168, 85, 247, 0.3)",
                                    "borderRadius": 20.0,
                                    "padding": "24px",
                                    "boxShadow": "0 10px 30px rgba(0, 0, 0, 0.6)",
                                    "justifyContent": "spaceBetween",
                                    "minWidth": "0px",
                                    "width": "auto"
                                },
                                "children": [
                                    {
                                        "tag": "span",
                                        "content": "GEOMETRIC SHAPE CLIPPING",
                                        "style": {
                                            "fontSize": 13.0,
                                            "fontWeight": 800,
                                            "color": "#c084fc",
                                            "letterSpacing": 1.5
                                        }
                                    },
                                    {
                                        "tag": "div",
                                        "style": {
                                            "display": "flex",
                                            "flexDirection": "column",
                                            "alignItems": "center",
                                            "justifyContent": "center",
                                            "height": "200px"
                                        },
                                        "children": [
                                            {
                                                "tag": "div",
                                                "style": {
                                                    "width": "180px",
                                                    "height": "180px",
                                                    "background": "linear-gradient(135deg, #a855f7 0%, #ec4899 100%)",
                                                    "clipPath": "polygon(50% 0%, 100% 50%, 50% 100%, 0% 50%)",
                                                    "display": "flex",
                                                    "alignItems": "center",
                                                    "justifyContent": "center"
                                                },
                                                "children": [
                                                    {
                                                        "tag": "span",
                                                        "content": "DIAMOND",
                                                        "style": {
                                                            "fontSize": 15.0,
                                                            "fontWeight": 900,
                                                            "color": "#ffffff",
                                                            "letterSpacing": 2.0
                                                        }
                                                    }
                                                ],
                                                "animations": [
                                                    {
                                                        "trigger": "0.5s",
                                                        "duration": "1.2s",
                                                        "easing": "easeInOut",
                                                        "properties": {
                                                            "transform": {
                                                                "from": "scale(0.9) rotate(0deg)",
                                                                "to": "scale(1.05) rotate(90deg)"
                                                            }
                                                        }
                                                    }
                                                ]
                                            }
                                        ]
                                    },
                                    {
                                        "tag": "p",
                                        "content": "clipPath: polygon(50% 0%, 100% 50%, 50% 100%, 0% 50%) clips vector shapes with subpixel antialiasing.",
                                        "style": {
                                            "fontSize": 14.0,
                                            "color": "#94a3b8",
                                            "lineHeight": 1.4
                                        }
                                    }
                                ],
                                "animationIn": {
                                    "preset": "popIn",
                                    "duration": "0.5s",
                                    "delay": "0.2s"
                                }
                            },
                            {
                                "tag": "div",
                                "style": {
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "flexGrow": 1.0,
                                    "backgroundColor": "#091528",
                                    "border": "1.5px solid rgba(56, 189, 248, 0.3)",
                                    "borderRadius": 20.0,
                                    "padding": "24px",
                                    "boxShadow": "0 10px 30px rgba(0, 0, 0, 0.6)",
                                    "justifyContent": "spaceBetween",
                                    "minWidth": "0px",
                                    "width": "auto"
                                },
                                "children": [
                                    {
                                        "tag": "span",
                                        "content": "CONIC & SWEEP GRADIENTS",
                                        "style": {
                                            "fontSize": 13.0,
                                            "fontWeight": 800,
                                            "color": "#38bdf8",
                                            "letterSpacing": 1.5
                                        }
                                    },
                                    {
                                        "tag": "div",
                                        "style": {
                                            "display": "flex",
                                            "flexDirection": "column",
                                            "alignItems": "center",
                                            "justifyContent": "center",
                                            "height": "200px"
                                        },
                                        "children": [
                                            {
                                                "tag": "div",
                                                "style": {
                                                    "width": "180px",
                                                    "height": "180px",
                                                    "borderRadius": 90.0,
                                                    "background": "conic-gradient(from 0deg at 50% 50%, #38bdf8 0deg, #ec4899 180deg, #a855f7 270deg, #38bdf8 360deg)",
                                                    "padding": "16px",
                                                    "display": "flex",
                                                    "alignItems": "center",
                                                    "justifyContent": "center"
                                                },
                                                "children": [
                                                    {
                                                        "tag": "div",
                                                        "style": {
                                                            "width": "110px",
                                                            "height": "110px",
                                                            "borderRadius": 55.0,
                                                            "backgroundColor": "#070c18",
                                                            "display": "flex",
                                                            "alignItems": "center",
                                                            "justifyContent": "center"
                                                        },
                                                        "children": [
                                                            {
                                                                "tag": "span",
                                                                "content": "RADAR",
                                                                "style": {
                                                                    "fontSize": 14.0,
                                                                    "fontWeight": 800,
                                                                    "color": "#38bdf8",
                                                                    "letterSpacing": 1.5
                                                                }
                                                            }
                                                        ]
                                                    }
                                                ],
                                                "animations": [
                                                    {
                                                        "trigger": "0.4s",
                                                        "duration": "1.5s",
                                                        "easing": "easeInOut",
                                                        "properties": {
                                                            "transform": {
                                                                "from": "rotate(0deg)",
                                                                "to": "rotate(360deg)"
                                                            }
                                                        }
                                                    }
                                                ]
                                            }
                                        ]
                                    },
                                    {
                                        "tag": "p",
                                        "content": "conic-gradient(from 0deg at 50% 50%, ...) creates 360-degree radial color sweeps for dials and radar sweeps.",
                                        "style": {
                                            "fontSize": 14.0,
                                            "color": "#94a3b8",
                                            "lineHeight": 1.4
                                        }
                                    }
                                ],
                                "animationIn": {
                                    "preset": "popIn",
                                    "duration": "0.5s",
                                    "delay": "0.3s"
                                }
                            },
                            {
                                "tag": "div",
                                "style": {
                                    "display": "flex",
                                    "flexDirection": "column",
                                    "flexGrow": 1.0,
                                    "backgroundColor": "#181205",
                                    "border": "1.5px solid rgba(245, 158, 11, 0.3)",
                                    "borderRadius": 20.0,
                                    "padding": "24px",
                                    "boxShadow": "0 10px 30px rgba(0, 0, 0, 0.6)",
                                    "justifyContent": "spaceBetween",
                                    "minWidth": "0px",
                                    "width": "auto"
                                },
                                "children": [
                                    {
                                        "tag": "span",
                                        "content": "ALPHA MASK FEATHERING",
                                        "style": {
                                            "fontSize": 13.0,
                                            "fontWeight": 800,
                                            "color": "#fbbf24",
                                            "letterSpacing": 1.5
                                        }
                                    },
                                    {
                                        "tag": "div",
                                        "style": {
                                            "display": "flex",
                                            "flexDirection": "column",
                                            "alignItems": "center",
                                            "justifyContent": "center",
                                            "height": "200px"
                                        },
                                        "children": [
                                            {
                                                "tag": "div",
                                                "style": {
                                                    "width": "220px",
                                                    "height": "150px",
                                                    "backgroundColor": "#f59e0b",
                                                    "backgroundImage": "pattern:grid",
                                                    "backgroundSize": "24px 24px",
                                                    "borderRadius": 14.0,
                                                    "maskImage": "linear-gradient(to bottom, rgba(0,0,0,1) 15%, rgba(0,0,0,0) 100%)",
                                                    "display": "flex",
                                                    "alignItems": "flexStart",
                                                    "justifyContent": "center",
                                                    "padding": "16px"
                                                },
                                                "children": [
                                                    {
                                                        "tag": "span",
                                                        "content": "FEATHERED FADE",
                                                        "style": {
                                                            "fontSize": 14.0,
                                                            "fontWeight": 900,
                                                            "color": "#ffffff",
                                                            "letterSpacing": 1.5
                                                        }
                                                    }
                                                ],
                                                "animations": [
                                                    {
                                                        "trigger": "0.5s",
                                                        "duration": "1.2s",
                                                        "easing": "easeInOut",
                                                        "properties": {
                                                            "transform": {
                                                                "from": "translateY(10px)",
                                                                "to": "translateY(-10px)"
                                                            }
                                                        }
                                                    }
                                                ]
                                            }
                                        ]
                                    },
                                    {
                                        "tag": "p",
                                        "content": "maskImage: linear-gradient(...) applies hardware-accelerated Skia DstIn alpha feathering stencils.",
                                        "style": {
                                            "fontSize": 14.0,
                                            "color": "#94a3b8",
                                            "lineHeight": 1.4
                                        }
                                    }
                                ],
                                "animationIn": {
                                    "preset": "popIn",
                                    "duration": "0.5s",
                                    "delay": "0.4s"
                                }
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
            scene_01_flexbox_flow(),
            scene_02_flex_mechanics(),
            scene_03_grid_engine(),
            scene_04_box_dimensions(),
            scene_05_spacing_matrix(),
            scene_06_positioning_stacking(),
            scene_07_typography_formatting(),
            scene_08_text_alignments_rtl(),
            scene_09_backgrounds_radii(),
            scene_10_borders_shadows(),
            scene_11_backdrop_filter(),
            scene_12_gradient_text(),
            scene_13_css_filters(),
            scene_14_mix_blend_modes(),
            scene_15_transforms_media(),
            scene_16_kinetic_typography(),
            scene_17_subtitles_line_control(),
            scene_18_transforms_3d_pivots(),
            scene_19_background_textures_patterns(),
            scene_20_borders_and_blueprints(),
            scene_21_clipping_and_masking()
        ]
    }

    out_file = os.path.join(os.path.dirname(os.path.abspath(__file__)), "css-styles-showcase.json")
    with open(out_file, "w") as f:
        json.dump(project, f, indent=2)
    print(f"Successfully generated {out_file} with {len(project['scenes'])} scenes.")

if __name__ == "__main__":
    main()
