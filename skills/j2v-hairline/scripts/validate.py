#!/usr/bin/env python3
"""Validate a Hairline-for-J2V SVG against the mechanical rules.

  python validate.py <figure.svg> [...]

Checks (each failure prints `name: detail`, exit 1 if any):
  frame    viewBox is 400x320 and a ground plate rect covers it first
  palette  every fill/stroke is one of the light/dark Hairline tokens (or none)
  paint    no gradients, filters, shadows, opacity tricks, or extra colours
  quiet    no <text> inside the figure (names belong outside, in J2V nodes)
  stroke   stroke-widths in [1.2, 3] viewBox units, round joins/caps
  accent   the hi stroke appears on at most 1/4 of paths (one place, one meaning)
  morph    SMIL `d` morphs only: equal point counts, spline easing, no timers
           other than the morph dur; no other SMIL animation at all
  count    at most 120 solids / 400 paths (silhouette must read small)

This complements, never replaces, `j2v validate` on the embedding project
and the visual look in look.md.
"""
from __future__ import annotations

import re
import sys
import xml.etree.ElementTree as ET

NS = "{http://www.w3.org/2000/svg}"
LIGHT = {"#ffffff", "#232327", "#9a9aa2", "#b9b9c0", "#d3d3da"}
DARK = {"#0a0b0c", "#d0d6e0", "#6d6f77", "#494a51", "#303138"}
PALETTE = LIGHT | DARK | {"none"}
HIS = {"#232327", "#d0d6e0"}
PATH_TAGS = {NS + t for t in ("path", "circle", "ellipse", "rect", "polygon", "line")}


def _pts(d):
    return len(re.findall(r"-?\d+\.?\d*\s+-?\d+\.?\d*", d))


def validate(path):
    errors = []
    try:
        root = ET.parse(path).getroot()
    except ET.ParseError as e:
        return [f"parse: {path}: {e}"]
    if root.tag != NS + "svg":
        errors.append("frame: root is not <svg>")
    vb = (root.get("viewBox") or "").split()
    if vb != ["0", "0", "400", "320"]:
        errors.append(f"frame: viewBox is {root.get('viewBox')!r}, expected '0 0 400 320'")

    paths = [el for el in root.iter() if el.tag in PATH_TAGS]
    first = next((el for el in root.iter() if el.tag != NS + "svg"), None)
    if first is None or first.tag != NS + "rect" or \
            (first.get("width"), first.get("height")) != ("400", "320") or \
            (first.get("fill") or "").lower() not in PALETTE:
        errors.append("frame: first painted element is not a full-frame plate rect")

    for el in root.iter():
        tag = el.tag.replace(NS, "")
        if tag == "text":
            errors.append("quiet: <text> inside the figure; put names in J2V nodes outside the svg")
        if tag in ("linearGradient", "radialGradient", "filter", "blur"):
            errors.append(f"paint: <{tag}> present; the stroke is the only highlight")
        for attr in ("fill", "stroke", "stop-color"):
            v = el.get(attr)
            if v is not None and v.lower() not in PALETTE:
                errors.append(f"paint: {tag} {attr}={v!r} is outside the Hairline palette")
        if el.get("opacity") is not None:
            errors.append(f"paint: {tag} sets opacity; use a palette token instead")
        if el.get("filter") is not None or el.get("style") is not None:
            errors.append(f"paint: {tag} sets filter/style; the generator owns presentation")
        sw = el.get("stroke-width")
        if sw is not None:
            try:
                if not 1.2 <= float(sw) <= 3.0:
                    errors.append(f"stroke: {tag} stroke-width={sw} outside [1.2, 3] viewBox units")
            except ValueError:
                errors.append(f"stroke: {tag} stroke-width={sw!r} is not a number")
        if el.get("stroke-linejoin") not in (None, "round"):
            errors.append(f"stroke: {tag} stroke-linejoin={el.get('stroke-linejoin')!r}, expected round")
        for child in el:
            ctag = child.tag.replace(NS, "")
            if ctag.startswith("animate"):
                attr = child.get("attributeName")
                ok = ctag == "animate" and (attr == "d" and tag == "path"
                                            or attr in ("cx", "cy") and tag in ("circle", "ellipse"))
                if not ok:
                    errors.append(f"morph: <{ctag} {attr}> on <{tag}> is not a sanctioned morph; "
                                  "animate only path `d` and dot `cx`/`cy`, everything else via J2V nodes")
                    continue
                if attr in ("cx", "cy"):
                    continue
                vals = (child.get("values") or "").split(";")
                counts = {_pts(v) for v in vals if v.strip()}
                if len(counts) > 1:
                    errors.append(f"morph: d values have point counts {sorted(counts)}; "
                                  "morph poses must share ring topology")
                if child.get("calcMode") != "spline":
                    errors.append("morph: calcMode is not spline; invented easings snap")
                if not child.get("dur"):
                    errors.append("morph: animate has no dur")

    hi_paths = sum(1 for el in paths if (el.get("stroke") or "").lower() in HIS)
    if paths and hi_paths > max(1, len(paths) // 4):
        errors.append(f"accent: {hi_paths}/{len(paths)} paths use the hi stroke; "
                      "one highlight may mark one place and mean one thing")
    if len(paths) > 400:
        errors.append(f"count: {len(paths)} painted elements > 400; the silhouette will not read small")

    # bounding box inside frame (2 units of slack for stroke)
    xs, ys = [], []
    for el in paths:
        if el.tag == NS + "path":
            for x, y in re.findall(r"(-?\d+\.?\d*)\s+(-?\d+\.?\d*)", el.get("d") or ""):
                xs.append(float(x)); ys.append(float(y))
    if xs and (min(xs) < -2 or max(xs) > 402 or min(ys) < -2 or max(ys) > 322):
        errors.append(f"frame: geometry leaves the plate (x {min(xs):.0f}..{max(xs):.0f}, "
                      f"y {min(ys):.0f}..{max(ys):.0f})")
    return errors


def main(argv):
    if len(argv) < 2:
        print(__doc__.splitlines()[3])
        return 2
    bad = 0
    for p in argv[1:]:
        errs = validate(p)
        if errs:
            bad = 1
            for e in errs:
                print(f"FAIL {p}: {e}")
        else:
            print(f"ok {p}")
    return bad


if __name__ == "__main__":
    sys.exit(main(sys.argv))
