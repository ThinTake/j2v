#!/usr/bin/env python3
"""Hairline geometry generator for J2V videos.

Integer-math port of the Hairline kernel (Cam / rrect / rings / prism) to
plain Python. It emits a standalone SVG in the 400x320 Hairline frame:
rounded solids as a silhouette path + one dim inset crease, ground-filled
plates painted back-to-front (ascending x+y), one stroke palette.

Output is a normal .svg file: embed it in a J2V project as an `svg` node's
`content` (paste the markup) or `attrs.src` (sidecar file). Animation tiers:
  * static      -> one figure, stepped by J2V layering / SvgAnim highlightIds
  * --morph-out -> SMIL `d` morphs rest->answer->rest per solid, staggered by
                   distance from the beat centre (rule 02). Silhouettes are
                   built by ring chains, so point counts are height-invariant
                   and morphs can never snap on a topology change.

Usage:
  python hairline_gen.py terrain --out rest.svg --answer-out answer.svg \
      [--morph-out morph.svg] [--cols 9] [--cell 14] [--foot 11] \
      [--centre 4,4] [--radius 3] [--dark] [--dur 6s]
  python hairline_gen.py spec --spec my.json --out figure.svg [--dark]

Spec JSON (spec mode):
  {"solids": [{"x0":0,"y0":0,"x1":40,"y1":30,"r":4,"b":1.2,"z0":0,"z1":18,"hi":false}],
   "dots":   [{"x":20,"y":15,"z":18,"r":0.8,"cls":"dot"}],
   "scale": 1.58, "centre": [200,166],
   "fit": [[x,y,z], ...]}   # optional; defaults to solid corners + extremes
"""
from __future__ import annotations

import argparse
import json
import math
import sys

VIEW_W, VIEW_H = 400, 320

LIGHT = {"plate": "#ffffff", "hi": "#232327", "sil": "#9a9aa2",
         "mid": "#b9b9c0", "lo": "#d3d3da"}
DARK = {"plate": "#0a0b0c", "hi": "#d0d6e0", "sil": "#6d6f77",
        "mid": "#494a51", "lo": "#303138"}


def _fmt(pts):
    return "M" + "L".join(f"{x:.2f} {y:.2f}" for x, y in pts)


class Cam:
    """Hairline camera: Cam(azimuth_deg, k=sin(elevation), S=scale)."""

    def __init__(self, az_deg=45.0, k=0.5, scale=1.58):
        self.az = math.radians(az_deg)
        self.k = k
        self.S = scale
        self.ox = self.oy = 0.0
        self.zf = math.sqrt(1 - k * k)

    def P(self, x, y, z):
        c, s = math.cos(self.az), math.sin(self.az)
        X, Y = x * c - y * s, x * s + y * c
        return (self.ox + self.S * X, self.oy + self.S * (Y * self.k - z * self.zf))

    def fit(self, pts, cx=200, cy=166):
        qs = [self.P(*p) for p in pts]
        self.ox = cx - (min(q[0] for q in qs) + max(q[0] for q in qs)) / 2
        self.oy = cy - (min(q[1] for q in qs) + max(q[1] for q in qs)) / 2
        return self


def rrect(u0, v0, u1, v1, r, n=4):
    """Rounded-rectangle ring of samples {x, y, nx, ny}."""
    r = max(0.0, min(r, (u1 - u0) / 2, (v1 - v0) / 2))
    out = []
    for cu, cv, a0 in [(u1 - r, v1 - r, 0), (u0 + r, v1 - r, 90),
                       (u0 + r, v0 + r, 180), (u1 - r, v0 + r, 270)]:
        for kk in range(n + 1):
            a = math.radians(a0 + 90 * kk / n)
            out.append((cu + r * math.cos(a), cv + r * math.sin(a),
                        math.cos(a), math.sin(a)))
    return out


def rings(x0, y0, x1, y1, r, b):
    return (rrect(x0, y0, x1, y1, r),
            rrect(x0 + b, y0 + b, x1 - b, y1 - b, max(0.3, r - b)))


def _front(cam):
    s, c = math.sin(cam.az), math.cos(cam.az)
    return lambda q: q[2] * s + q[3] * c >= -1e-6


def _run(ring, keep):
    n = len(ring)
    start = -1
    for i in range(n):
        if keep(ring[i]) and not keep(ring[(i + n - 1) % n]):
            start = i
            break
    if start < 0:
        return ring[:] if keep(ring[0]) else []
    out = []
    for kk in range(n):
        q = ring[(start + kk) % n]
        if not keep(q):
            break
        out.append(q)
    return out


def _chain(ring_screen, a, b, through):
    """Cyclic walk a->b containing index `through` (either direction)."""
    n = len(ring_screen)
    fwd, i = [], a
    while True:
        fwd.append(i)
        if i == b:
            break
        i = (i + 1) % n
    if through in fwd:
        return fwd
    bwd, i = [], a
    while True:
        bwd.append(i)
        if i == b:
            break
        i = (i - 1) % n
    return bwd


def prism(cam, ring, inner, z0, z1):
    """{sil, crease} path strings for a solid from z0 to z1.

    Silhouette by ring chains (top chain L->R over the top, bottom chain
    R->L underneath): identical to the convex hull for a convex ring shifted
    vertically, but the point count depends only on the ring, never on z1 --
    which is what makes SMIL `d` morphs between heights safe.
    """
    top = [cam.P(q[0], q[1], z1) for q in ring]
    bot = [cam.P(q[0], q[1], z0) for q in ring]
    left = min(range(len(top)), key=lambda i: top[i][0])
    right = max(range(len(top)), key=lambda i: top[i][0])
    up = min(range(len(top)), key=lambda i: top[i][1])
    down = max(range(len(bot)), key=lambda i: bot[i][1])
    top_chain = _chain(top, left, right, up)
    bot_chain = _chain(bot, right, left, down)  # opposite way round, under the base
    sil_pts = [top[i] for i in top_chain] + [bot[i] for i in bot_chain]
    sil = _fmt(sil_pts) + "Z"
    crease = ""
    if inner:
        run = _run(inner, _front(cam))
        if len(run) > 1:
            crease = _fmt([cam.P(q[0], q[1], z1) for q in run])
    return sil, crease


def solid_paths(cam, s):
    ring, inner = rings(s["x0"], s["y0"], s["x1"], s["y1"],
                        s.get("r", 2.5), s.get("b", 0.9))
    return prism(cam, ring, inner, s.get("z0", 0.0), s["z1"])


def _dot_circles(cam, dots, pal, morph_dots=None, dur="6s", splines=None):
    out = []
    for idx, d in enumerate(dots):
        cx, cy = cam.P(d["x"], d["y"], d["z"])
        r = d.get("r", 1.1)
        fill = pal["hi"] if d.get("cls", "dot") == "dot" else pal["sil"] \
            if d.get("cls") == "dot m" else pal["lo"]
        if morph_dots is not None:
            bx, by = morph_dots[idx]
            anim = (f'<animate attributeName="cx" values="{cx:.2f};{bx:.2f};{cx:.2f}" dur="{dur}" repeatCount="indefinite"/>'
                    f'<animate attributeName="cy" values="{cy:.2f};{by:.2f};{cy:.2f}" dur="{dur}" repeatCount="indefinite"/>')
            out.append(f'<circle cx="{cx:.2f}" cy="{cy:.2f}" r="{r:.2f}" fill="{fill}">{anim}</circle>')
        else:
            out.append(f'<circle cx="{cx:.2f}" cy="{cy:.2f}" r="{r:.2f}" fill="{fill}"/>')
    return "\n".join(out)


def build_svg(cam, solids, dots, pal, stroke=1.5, poses_b=None, dur="6s", stagger_s=0.06):
    """solids: spec dicts. poses_b: optional second z1 list for SMIL morphs."""
    ordered = sorted(solids, key=lambda s: (s["x0"] + s["y0"], s.get("z0", 0.0)))
    idx_of = {id(s): n for n, s in enumerate(solids)}
    lines = [
        f'<svg viewBox="0 0 {VIEW_W} {VIEW_H}" xmlns="http://www.w3.org/2000/svg">',
        f'<rect x="0" y="0" width="{VIEW_W}" height="{VIEW_H}" fill="{pal["plate"]}"/>',
    ]
    morph_dots = None
    for s in ordered:
        sil, crease = solid_paths(cam, s)
        # In morph mode the moving dot mark is the one highlight (rule 04);
        # a static hi stroke would strand the accent on the rest peak.
        hi = pal["sil"] if poses_b is not None else pal["hi"] if s.get("hi") else pal["sil"]
        common = (f'fill="{pal["plate"]}" stroke="{hi}" stroke-width="{stroke}" '
                  f'stroke-linejoin="round" stroke-linecap="round"')
        if poses_b is not None:
            sb = dict(s, z1=poses_b[idx_of[id(s)]])
            sil_b, crease_b = solid_paths(cam, sb)
            delay = s.get("delay", 0.0)
            begin = f"begin=\"{delay:.2f}s\"" if delay else ""
            sp = "0.32 0.72 0 1;0.32 0.72 0 1"
            anim = (f'<animate attributeName="d" values="{sil};{sil_b};{sil}" '
                    f'keyTimes="0;0.5;1" calcMode="spline" keySplines="{sp}" '
                    f'dur="{dur}" repeatCount="indefinite" {begin}/>')
            lines.append(f'<path d="{sil}" {common}>{anim}</path>')
            if crease:
                anim_c = (f'<animate attributeName="d" values="{crease};{crease_b};{crease}" '
                          f'keyTimes="0;0.5;1" calcMode="spline" keySplines="{sp}" '
                          f'dur="{dur}" repeatCount="indefinite" {begin}/>')
                lines.append(f'<path d="{crease}" fill="none" stroke="{pal["lo"]}" stroke-width="{stroke}" stroke-linecap="round">{anim_c}</path>')
            elif crease_b:
                lines.append(f'<path d="{crease_b}" fill="none" stroke="{pal["lo"]}" stroke-width="{stroke}" stroke-linecap="round"/>')
        else:
            lines.append(f'<path d="{sil}" {common}/>')
            if crease:
                lines.append(f'<path d="{crease}" fill="none" stroke="{pal["lo"]}" stroke-width="{stroke}" stroke-linecap="round"/>')
    if poses_b is not None and dots:
        morph_dots = []
        for d in dots:
            bd = dict(d)
            if "bx" in d:
                bd.update(x=d["bx"], y=d["by"], z=d["bz"])
            morph_dots.append(cam.P(bd["x"], bd["y"], bd["z"]))
    if dots:
        lines.append(_dot_circles(cam, dots, pal, morph_dots, dur))
    lines.append("</svg>")
    return "\n".join(lines) + "\n"


def _falloff(u):
    return 1.0 if u <= 0 else 1 - (u / 0.417) * 0.6875 if u <= 0.417 else \
        0.3125 - ((u - 0.417) / 0.583) * 0.2185 if u <= 1 else 0.094


def terrain_solids(cols=9, rows=9, cell=14, foot=11, pose="rest",
                   centre=None, radius_cells=3.0, hmax=58.0):
    """Terrain figure solids for one pose. Returns (solids, dots, extent)."""
    ext_x, ext_y = cols * cell, rows * cell
    solids = [{"x0": -6, "y0": -6, "x1": ext_x + 6, "y1": ext_y + 6,
               "r": 9, "b": 2.2, "z0": -5, "z1": 0}]
    dots = []
    peak = None
    cx = cy = None
    if centre is not None:
        cx, cy = (centre[0] + 0.5) * cell, (centre[1] + 0.5) * cell
    for i in range(cols):
        for j in range(rows):
            u, v = i / max(cols - 1, 1), j / max(rows - 1, 1)
            h0 = 4 + 25 * math.exp(-((u - 0.22) ** 2 + (v - 0.74) ** 2) / 0.07) \
                + 12 * math.exp(-((u - 0.8) ** 2 + (v - 0.26) ** 2) / 0.035)
            if pose == "answer" and cx is not None:
                dist = math.hypot((i + 0.5) * cell - cx, (j + 0.5) * cell - cy)
                h = hmax * _falloff(dist / (radius_cells * cell))
            else:
                h = h0
            x0 = i * cell + (cell - foot) / 2
            y0 = j * cell + (cell - foot) / 2
            s = {"x0": x0, "y0": y0, "x1": x0 + foot, "y1": y0 + foot,
                 "r": 2.6, "b": 0.9, "z0": 0, "z1": round(h, 2),
                 "hi": h > hmax * 0.5, "_i": i, "_j": j, "_h0": h0}
            solids.append(s)
            if peak is None or h > peak[0]:
                peak = (h, i, j)
    # 3x3 dot mark rides the peak pillar (rest) -- pose_b moves it in morph mode
    _, pi, pj = peak
    pcx, pcy = (pi + 0.5) * cell, (pj + 0.5) * cell
    ph = solids[1 + pi * rows + pj]["z1"]
    for k in range(9):
        dots.append({"x": pcx + ((k % 3) - 1) * 2.5, "y": pcy + ((k // 3) - 1) * 2.5,
                     "z": max(0.6, ph), "r": 0.55,
                     "cls": "dot" if k == 4 else "dot m"})
    return solids, dots, (ext_x, ext_y)


def _clean(solids):
    return [{k: v for k, v in s.items() if not k.startswith("_")} for s in solids]


def _terrain_cam(solids, scale):
    ext = max(s["x1"] for s in solids)
    cam = Cam(scale=scale)
    cam.fit([[-6, -6, -5], [ext + 6, ext + 6, -5], [ext + 6, -6, -5],
             [-6, ext + 6, -5], [0, 0, 44]], 200, 166)
    return cam


def cmd_terrain(args):
    pal = DARK if args.dark else LIGHT
    centre = [int(v) for v in args.centre.split(",")] if args.centre else None
    if centre is None:
        centre = [args.cols // 2, args.rows // 2]
    rest, rest_dots, _ = terrain_solids(args.cols, args.rows, args.cell, args.foot,
                                        "rest", centre, args.radius)
    if args.answer_out or args.morph_out:
        ans, ans_dots, _ = terrain_solids(args.cols, args.rows, args.cell, args.foot,
                                          "answer", centre, args.radius)
    else:
        ans = None
    cam = _terrain_cam(rest, args.scale)
    with open(args.out, "w") as f:
        f.write(build_svg(cam, _clean(rest), rest_dots, pal, args.stroke))
    print(f"wrote {args.out} ({len(rest) - 1} pillars)")
    if ans is not None:
        with open(args.answer_out or args.out.replace(".svg", "-answer.svg"), "w") as f:
            f.write(build_svg(cam, _clean(ans), ans_dots, pal, args.stroke))
        print("wrote answer pose")
    if args.morph_out:
        poses_b = [s["z1"] for s in ans]
        # rest dots ride rest peak; morph targets ride the centre pillar top
        ci, cj = centre
        ch = ans[1 + ci * args.rows + cj]["z1"]
        ccx, ccy = (ci + 0.5) * args.cell, (cj + 0.5) * args.cell
        mdots = []
        for k, d in enumerate(rest_dots):
            md = dict(d, bx=ccx + ((k % 3) - 1) * 2.5, by=ccy + ((k // 3) - 1) * 2.5,
                      bz=max(0.6, ch))
            mdots.append(md)
        # stagger by distance from centre (rule 02), 60ms steps
        msolids = _clean(rest)
        for s, orig in zip(msolids, rest):
            if "_i" in orig:
                s["delay"] = round(abs(orig["_i"] - ci) + abs(orig["_j"] - cj), 2) * 0.06
        svg = build_svg(cam, msolids, mdots, pal, args.stroke,
                        poses_b=poses_b, dur=args.dur)
        with open(args.morph_out, "w") as f:
            f.write(svg)
        print(f"wrote {args.morph_out} (SMIL morph, {args.dur}, stagger 60ms/cell)")


def cmd_spec(args):
    pal = DARK if args.dark else LIGHT
    spec = json.load(open(args.spec))
    solids = spec["solids"]
    cam = Cam(scale=spec.get("scale", 1.58))
    fit_pts = spec.get("fit")
    if not fit_pts:
        fit_pts = []
        for s in solids:
            fit_pts += [[s["x0"], s["y0"], s.get("z0", 0)], [s["x1"], s["y1"], s.get("z0", 0)],
                        [s["x1"], s["y0"], s["z1"]], [s["x0"], s["y1"], s["z1"]]]
    c = spec.get("centre", [200, 166])
    cam.fit(fit_pts, c[0], c[1])
    svg = build_svg(cam, solids, spec.get("dots", []), pal,
                    spec.get("stroke", 1.5))
    with open(args.out, "w") as f:
        f.write(svg)
    print(f"wrote {args.out} ({len(solids)} solids)")


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    sub = ap.add_subparsers(dest="cmd", required=True)
    t = sub.add_parser("terrain", help="Terrain exemplar (rest/answer/morph poses)")
    t.add_argument("--out", required=True)
    t.add_argument("--answer-out")
    t.add_argument("--morph-out")
    t.add_argument("--cols", type=int, default=9)
    t.add_argument("--rows", type=int, default=9)
    t.add_argument("--cell", type=float, default=14)
    t.add_argument("--foot", type=float, default=11)
    t.add_argument("--centre", help="i,j cell the beat centres on (default middle)")
    t.add_argument("--radius", type=float, default=3.0, help="falloff radius in cells")
    t.add_argument("--scale", type=float, default=1.58)
    t.add_argument("--stroke", type=float, default=1.5)
    t.add_argument("--dur", default="6s", help="SMIL morph cycle duration")
    t.add_argument("--dark", action="store_true")
    t.set_defaults(fn=cmd_terrain)
    s = sub.add_parser("spec", help="Build from a solids spec JSON")
    s.add_argument("--spec", required=True)
    s.add_argument("--out", required=True)
    s.add_argument("--dark", action="store_true")
    s.set_defaults(fn=cmd_spec)
    args = ap.parse_args(argv)
    args.fn(args)
    return 0


if __name__ == "__main__":
    sys.exit(main())
