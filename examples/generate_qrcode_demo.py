#!/usr/bin/env python3
"""
Generates `qrcode-node-demo.json` for J2V Native Rust.

Six scenes covering every option of the `<qrcode>` node:

  1. payloads            attrs.text           URL / WiFi / vCard / mailto / tel / geo / UTF-8 / long
  2. dotsType            6 body-module shapes
  3. corner styles       cornersSquareType x cornersDotType + cornersColor
  4. margin + background margin 0..16 and backgroundColor incl. "transparent"
  5. logo                file path, data URI, logoSize and logoMargin sweeps
  6. error correction    L / M / Q / H plus the implicit H auto-bump when a logo is set

Only the encoder is external; every visual detail (module shapes, finder
patterns, quiet zone, logo backdrop) is drawn by j2v itself, so the styling is
vector-crisp at any output resolution.

Run:  python3 examples/generate_qrcode_demo.py
"""

import base64
import json
import os

HERE = os.path.dirname(os.path.abspath(__file__))
ASSETS = os.path.join(HERE, "assets")
OUT = os.path.join(HERE, "qrcode-node-demo.json")

BG = "#07090e"
CARD = "#111827"
CARD_BORDER = "1px solid #1f2937"
MUTED = "#94a3b8"

# A small payload per scene keeps the symbol compact and fast to scan on video.
URL = "https://thintake.in"

# `logo` is resolved relative to the project file (the CLI's base_dir), so a
# bare relative path works as-is.
LOGO_FILE = "assets/logo.png"

# The same logo inlined, to demo the data-URI path.
with open(os.path.join(ASSETS, "logo.png"), "rb") as fh:
    LOGO_DATA_URI = "data:image/png;base64," + base64.b64encode(fh.read()).decode()


# ---------------------------------------------------------------------------
# layout helpers
# ---------------------------------------------------------------------------


def header(title, subtitle):
    return {
        "tag": "div",
        "style": {
            "display": "flex",
            "flexDirection": "row",
            "justifyContent": "spaceBetween",
            "alignItems": "flexEnd",
            "marginBottom": "26px",
        },
        "children": [
            {
                "tag": "div",
                "style": {"display": "flex", "flexDirection": "column", "gap": "8px"},
                "children": [
                    {"tag": "h1", "content": title,
                     "style": {"color": "#f8fafc", "fontSize": "42px", "fontWeight": 900}},
                    {"tag": "p", "content": subtitle,
                     "style": {"color": MUTED, "fontSize": "20px"}},
                ],
            },
            {
                "tag": "div",
                "style": {
                    "display": "flex", "alignItems": "center", "gap": "10px",
                    "backgroundColor": "#1e293b", "borderRadius": "999px", "padding": "10px 20px",
                },
                "children": [
                    {"tag": "p", "content": "<qrcode>",
                     "style": {"color": "#7dd3fc", "fontSize": "20px", "fontWeight": 700,
                               "whiteSpace": "nowrap"}},
                ],
            },
        ],
    }


def grid(columns):
    """Wrapping row of cards."""
    return {
        "tag": "div",
        "style": {
            "display": "flex", "flexDirection": "row", "flexWrap": "wrap",
            "gap": "20px",
        },
        "children": [],
    }


def cell(label, attrs, size=210, note=None):
    """One demo tile: caption + <qrcode>."""
    kids = [
        {
            "tag": "p",
            "content": label,
            "style": {
                "color": "#e2e8f0", "fontSize": "17px", "fontWeight": 600,
                "textAlign": "center",
            },
        },
        {"tag": "qrcode", "attrs": attrs, "style": {"width": f"{size}px", "height": f"{size}px"}},
    ]
    if note:
        kids.append(
            {
                "tag": "p",
                "content": note,
                "style": {"color": MUTED, "fontSize": "14px", "textAlign": "center"},
            }
        )
    return {
        "tag": "div",
        "style": {
            "display": "flex", "flexDirection": "column", "alignItems": "center",
            "gap": "12px", "backgroundColor": CARD, "borderRadius": "18px",
            "border": CARD_BORDER, "padding": "18px", "boxShadow": "0 10px 30px rgba(0,0,0,0.35)",
        },
        "children": kids,
    }


def scene(sid, duration, title, subtitle, cells):
    g = grid(len(cells))
    g["children"] = cells
    return {
        "id": sid,
        "duration": duration,
        "background": BG,
        "nodes": [
            {
                "tag": "div",
                "style": {
                    "display": "flex", "flexDirection": "column",
                    "width": "100%", "height": "100%", "padding": "54px 64px",
                },
                "children": [header(title, subtitle), g],
            }
        ],
    }


# ---------------------------------------------------------------------------
# scenes
# ---------------------------------------------------------------------------

WIFI = "WIFI:T:WPA;S:AcmeGuest;P:hunter2hunter2;;"
VCARD = (
    "BEGIN:VCARD\nVERSION:3.0\nFN:Jane Doe\nORG:Acme, Inc.\n"
    "TITLE:CEO\nTEL:+15551234567\nEMAIL:jane@acme.example\nEND:VCARD"
)

s1 = scene(
    "s1_payloads", "6s",
    "Payloads \u00b7 attrs.text",
    "Any string: URLs, WiFi join codes, vCards, tel/mailto/geo, UTF-8 and long text.",
    [
        cell("URL", {"text": URL, "backgroundColor": "#ffffff"}),
        cell("WiFi join", {"text": WIFI, "backgroundColor": "#ffffff"}),
        cell("vCard", {"text": VCARD, "backgroundColor": "#ffffff"}, note="scans as a contact"),
        cell("mailto", {"text": "mailto:hello@thintake.in", "backgroundColor": "#ffffff"}),
        cell("tel", {"text": "tel:+15551234567", "backgroundColor": "#ffffff"}),
        cell("geo", {"text": "geo:37.7749,-122.4194?q=j2v", "backgroundColor": "#ffffff"}),
        cell("UTF-8", {"text": "caf\u00e9 \u2615 na\u00efve", "backgroundColor": "#ffffff"},
             note="emits an ECI header when needed"),
        cell("Long text", {"text": "j2v " * 60, "backgroundColor": "#ffffff", "errorCorrection": "L"},
             note="grows to a larger version"),
    ],
)

DOT_TYPES = [
    ("square", "#0f172a", "#2563eb", "the default \u2014 plain 1\u00d71 modules"),
    ("rounded", "#0f172a", "#7c3aed", "rx 0.3"),
    ("dots", "#0f172a", "#059669", "circles, r 0.42"),
    ("extra-rounded", "#0f172a", "#ea580c", "rx 0.5 \u2014 near-circular"),
    ("classy", "#0f172a", "#db2777", "inset 0.08, rx 0.14"),
    ("classy-rounded", "#0f172a", "#0891b2", "circles, r 0.38"),
]

s2 = scene(
    "s2_dots_type", "6s",
    "Body module shape \u00b7 dotsType",
    "Six module geometries. dotsColor fills the body; cornersColor is styled separately.",
    [
        cell(name,
             {"text": URL, "dotsType": name, "dotsColor": dots, "cornersColor": corners,
              "backgroundColor": "#ffffff"},
             note=note)
        for name, dots, corners, note in DOT_TYPES
    ],
)

s3 = scene(
    "s3_corners", "6s",
    "Finder patterns \u00b7 cornersSquareType \u00d7 cornersDotType",
    "The 7\u00d77 ring and the 3\u00d73 dot are styled independently of each other.",
    [
        cell(f"ring {ring} \u00b7 dot {dot}",
             {"text": URL, "cornersSquareType": ring, "cornersDotType": dot,
              "dotsColor": "#0f172a", "cornersColor": "#f97316", "backgroundColor": "#ffffff"},
             size=195)
        for ring in ["square", "rounded", "dots", "extra-rounded"]
        for dot in ["square", "extra-rounded"]
    ]
    + [
        cell("cornersColor override",
             {"text": URL, "cornersSquareType": "rounded", "cornersDotType": "dots",
              "dotsColor": "#334155", "cornersColor": "#f43f5e", "backgroundColor": "#ffffff"},
             size=195, note="ring + dot in one colour"),
    ],
)

s4 = scene(
    "s4_margin", "6s",
    "Quiet zone \u00b7 margin, backgroundColor",
    "margin is counted in modules (0\u201316). \"transparent\" draws no background rect.",
    [
        cell(f"margin {m}",
             {"text": URL, "margin": m, "backgroundColor": "#ffffff"},
             size=195,
             note="quiet zone" if m else "no quiet zone \u2014 unreliable")
        for m in [0, 1, 2, 4, 8, 16]
    ]
    + [
        cell("transparent",
             {"text": URL, "backgroundColor": "transparent", "dotsType": "classy-rounded",
              "cornersColor": "#22d3ee"},
             size=195, note="lets the page show through"),
        cell("omitted",
             {"text": URL, "dotsType": "rounded", "cornersColor": "#a78bfa"},
             size=195, note="same as transparent"),
        cell("tinted",
             {"text": URL, "backgroundColor": "#fef3c7", "dotsColor": "#78350f",
              "cornersColor": "#b45309"},
             size=195, note="any CSS colour"),
    ],
)

s5 = scene(
    "s5_logo", "6s",
    "Logo overlay \u00b7 logo, logoSize, logoMargin",
    "A logo hides modules, so j2v bumps error correction to H. "
    "The last two tiles are over-sized and no longer scan.",
    [
        cell("no logo",
             {"text": URL, "backgroundColor": "#ffffff"},
             size=185, note="errorCorrection: M"),
        cell("file path",
             {"text": URL, "logo": LOGO_FILE, "backgroundColor": "#ffffff"},
             size=185, note="assets/logo.png"),
        cell("data URI",
             {"text": URL, "logo": LOGO_DATA_URI, "backgroundColor": "#ffffff"},
             size=185, note="inline base64 PNG"),
        cell("logoSize 0.05",
             {"text": URL, "logo": LOGO_FILE, "logoSize": 0.05, "backgroundColor": "#ffffff"},
             size=185, note="the minimum"),
        cell("logoSize 0.20",
             {"text": URL, "logo": LOGO_FILE, "logoSize": 0.20, "backgroundColor": "#ffffff"},
             size=185, note="the default"),
        cell("logoSize 0.28",
             {"text": URL, "logo": LOGO_FILE, "logoSize": 0.28, "backgroundColor": "#ffffff"},
             size=185, note="largest that still scans here"),
        cell("logoMargin 0",
             {"text": URL, "logo": LOGO_FILE, "logoSize": 0.2, "logoMargin": 0,
              "backgroundColor": "#ffffff"},
             size=185, note="backdrop hugs the logo"),
        cell("logoMargin 0.06",
             {"text": URL, "logo": LOGO_FILE, "logoSize": 0.2, "logoMargin": 0.06,
              "backgroundColor": "#ffffff"},
             size=185, note="largest plate that still scans"),
        cell("logoSize 0.30 \u2014 fails",
             {"text": URL, "logo": LOGO_FILE, "logoSize": 0.30, "backgroundColor": "#ffffff"},
             size=185, note="logo swallows too many modules"),
        cell("logoMargin 0.12 \u2014 fails",
             {"text": URL, "logo": LOGO_FILE, "logoSize": 0.2, "logoMargin": 0.12,
              "backgroundColor": "#ffffff"},
             size=185, note="the white plate eats the code"),
    ],
)

EC_LONG = "https://thintake.in/" + "spec/" * 12

s6 = scene(
    "s6_ec", "6s",
    "Error correction \u00b7 errorCorrection",
    "Higher levels survive more damage but need more modules. A logo auto-bumps the level to H.",
    [
        cell(f"errorCorrection {ec}",
             {"text": EC_LONG, "errorCorrection": ec, "backgroundColor": "#ffffff"},
             size=195,
             note=note)
        for ec, note in [
            ("L", "~7% recovery, smallest symbol"),
            ("M", "~15% \u2014 the default"),
            ("Q", "~25% recovery"),
            ("H", "~30% recovery"),
        ]
    ]
    + [
        cell("logo forces H",
             {"text": EC_LONG, "errorCorrection": "M", "logo": LOGO_FILE,
              "logoSize": 0.18, "backgroundColor": "#ffffff"},
             size=195, note="asked for M, rendered H"),
    ],
)

project = {
    "version": "1.0",
    "meta": {
        "title": "QR code node demo - every feature",
        "width": 1920,
        "height": 1080,
        "fps": 30,
        "background": BG,
    },
    "scenes": [s1, s2, s3, s4, s5, s6],
}

with open(OUT, "w") as fh:
    json.dump(project, fh, indent=2, ensure_ascii=False)
    fh.write("\n")

total = sum(len(s["nodes"][0]["children"][1]["children"]) for s in project["scenes"])
print(f"wrote {OUT}")
print(f"  {len(project['scenes'])} scenes, {total} <qrcode> nodes")
