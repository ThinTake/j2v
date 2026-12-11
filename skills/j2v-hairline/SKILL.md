---
name: j2v-hairline
description: Create Hairline-style isometric line figures inside J2V videos — rounded solids drawn as a silhouette plus one dim crease, in a single 4-tone stroke palette, answering a narration beat instead of a pointer. Use whenever the user asks for a hairline figure, an isometric line drawing/illustration, a terrain of pillars, a tray of cards, or says /hairline, or wants a J2V centerpiece in the style of @lucasmarkes/hairline. Ships a stdlib Python generator (solids spec + terrain poses + SMIL morphs), a validator, and a load-time Rhai template tier.
---

# J2V Hairline: an isometric line figure that answers a beat

You are making one figure in the Hairline style inside a J2V video: an isometric
line drawing of rounded solids in a single stroke, composed at rest, that
*answers* — in the original it answers the pointer; here it answers a
narration beat (`vo@word:…`), a scene `progress`, or a timed SMIL cycle. The
viewer never touches it. Everything else (geometry, palette, rules) is the
same discipline as `@lucasmarkes/hairline`.

This skill is repo-distributed (like `j2v-brag`): it is **not** embedded in the
`j2v` binary and there are no MCP doc pages for it. The files next to this
SKILL.md are the skill. Resolution of the `j2v` binary follows the house
order: `J2V_BIN` → `j2v` on PATH → `./j2v` beside the project. The generator
and validator need only Python 3 stdlib. Scratch output goes in `.j2v/`.

## The three tiers (pick the smallest that fits)

| Tier | When | How |
|---|---|---|
| **A. Python spec** (default) | one-off figures, custom solids | `scripts/hairline_gen.py spec --spec fig.json --out fig.svg` — you write solid boxes/heights, it emits the SVG |
| **B. Python morph** | a figure that must move between two poses | `hairline_gen.py terrain --morph-out fig.svg` — SMIL `d` morphs, staggered by distance from the beat centre |
| **C. Rhai template** | heights/data already live in the project, or the figure must rebuild from props at load | copy `templates/hairline-terrain.{json,rhai}` into the project's `templates/` and instantiate `<hairline-terrain>` |

Hand-writing path strings is allowed for tiny figures, but the generator is
the kernel: never re-derive the projection, rings, or painter order by hand
when a tier above covers the figure. Worked examples: `examples/terrain-*.svg`,
`examples/crates.spec.json` → `crates.svg`, and a full embedding in
`examples/project/project.json` (bench chrome included).

## Workflow

### 0. Source (only with an SVG in hand)

Read `source.md`. Preview it (`j2v svg-to-png <file.svg> -o .j2v/source.png`,
or MCP `preview_svg`), read its shapes, and fix the object and its parts
before any concept. Never trace its paths.

### 1. Concept

Read `concepts.md`. A concept is **object + beat + caption**, in one line:

> **Name.** The object. What the beat does to it. What the read-out says.

Offer 2–3, wait for the pick (skip only if object and gesture arrived chosen,
or nobody can answer — then take the strongest rest pose and say so). One
figure, one idea. A concept that needs a label *inside* the drawing is not a
concept yet.

### 2. Build

1. Read `rules.md`. The ten rules are not advice.
2. Generate the figure (tiers above) into the project, e.g. `.j2v/fig.svg` or
   the project's asset folder. Terrain exemplar:
   `python3 <skill-dir>/scripts/hairline_gen.py terrain --out .j2v/rest.svg --answer-out .j2v/answer.svg --morph-out .j2v/morph.svg`
3. Embed it as an `svg` node. `attrs.src` (sidecar file, relative to the
   project) or paste the markup into `content`. Size it **≥1000px wide** at
   1920 canvas, keeping the 5:4 ratio of the 400×320 frame
   (`width: "1180px", height: "944px"`). The 1.5-unit stroke then lands at
   ~4.4px — above J2V's 3px floor after YUV.
4. Put the bench chrome **outside** the figure, as J2V nodes: figure name
   top-left, read-out top-right (`rest`, `cell 4·4`, `lock 3`), one-line
   "means" caption under the stage. See `examples/project/project.json` —
   its read-out steps via an `onFrame` content patch keyed to the beat.
5. Drive motion with the beat, not a timer of your own: SMIL morph cycles
   (tier B), layered `svg` nodes + `animationIn`, `SvgAnim` `highlightIds`
   stepping, or word-triggered `animations[]`. `concepts.md` maps each of
   the six proven patterns to its mechanism.

### 3. Check

Run `look.md` every time the figure changes:

```sh
python3 <skill-dir>/scripts/validate.py <fig.svg>          # palette/forms/topology
j2v validate project.json --json                           # 0 errors, 0 warnings
j2v svg-to-png <fig.svg> -o .j2v/fig.png --width 1000      # the look (add --time for morphs)
j2v frame project.json -t "<scene>@50%" -o .j2v/spot.png   # settled answer pose
j2v strip project.json -n 8 -c 4 -o .j2v/strip.png         # the lap, as a filmstrip
```

Fix every failure and re-run. Do not hand over a figure the validator rejects.
Do not say the look is done if you did not look.

### 4. Hand over

Leave the project and generated SVGs where the person can open them, then say,
one line each: the metaphor (object + what the beat does), the rules leaned
on, the beat stops in order (the "tour"), and anything not verified (no
binary, no look), plainly. Ask whether the lap tells the story.

### 5. Adjust

Edit only the spec / props / generator inputs, regenerate, re-look. A change
to the beat stops is a change to triggers/`begin` offsets alone.

## Non-negotiables (detail in `rules.md`)

- Solid = silhouette + one dim crease. Never a 12-edge box, never a sharp corner.
- One highlight only: palette `hi` stroke or the dot mark; it moves, it never doubles.
- No words, letters, arrows, or logos *inside* the figure. Names go to the read-out.
- Rest is a composition (a dune, a lean, a slight explode) — never a flat grid.
- Paint back-to-front (ascending x+y); plates filled with the ground colour.
- Fit the camera to the most extreme pose; nothing leaves the plate at either end.
- Stagger by distance from the beat centre, 60–100ms per step (video pace, not 30ms).

## Gotchas that bite

- **`fit` centres, never scales.** Pick `scale` for your subject size
  (terrain 9×9 @ cell 14 → 1.58; 5×5 @ cell 16 → ~2.3) or the figure sits tiny.
- **Rhai tier ops budget.** One giant `{{ }}` string build dies at ~3×3
  ("Too many operations") — string `+=` is charged per byte copied. The
  shipped template therefore emits one `<svg>` layer per solid via
  `fragment()`; verified to 7×7. Do not flatten it back into one string.
- **SMIL `d` morphs need identical point counts.** The generator's
  ring-chain silhouettes guarantee this across heights; hand-made morphs may
  not — `validate.py` checks (`morph:` failures).
- **Tokens are video-adjusted**, darker than the web palette (`lo` cream
  dies in YUV420p). Use the tokens in `rules.md`, not the web hexes.
- **`<3d>` is not a shortcut.** It renders filled/shaded WGPU solids — a
  different look that breaks every rule above. Hairline is 2D paths.
- **No `transition`/`animation` CSS, no pointer keys** in the embedding
  project — J2V rejects/ignores them; motion comes from beats (above).

## What goes wrong

| If you catch yourself | Do this instead |
|---|---|
| adding a label/number inside the drawing | say it with geometry; name it in the read-out node |
| reaching for a colour, fill, glow, gradient | move one stroke from `sil` to `hi` (rule 04) |
| writing a CSS animation or a per-frame JS-style loop | SMIL morph, SvgAnim stepping, or `animations[]` on a beat |
| drawing a box with twelve edges | prism of two rounded rings: silhouette + one crease (rule 09) |
| drawing a part as a plain rounded block | give it the features that make it what it is (`concepts.md`) |
| leaving rest flat/empty/symmetric | compose it: rest is the thumbnail (rule 05) |
| tracing the source SVG's paths | rebuild as solids with its proportions (`source.md`) |
| making the lap visit every part in turn | 3 stops that each show a different answer, then back to rest |
| editing the generator to make a figure work | the figure is wrong; change the spec |

## Files in this skill

| File | Purpose |
|---|---|
| `SKILL.md` | this entry point |
| `rules.md` | the ten rules, translated to video, + palette tokens |
| `concepts.md` | object/beat/caption method + six proven patterns |
| `look.md` | checks: validator + settled-frame + strip equivalents of the 8 shots |
| `source.md` | adopting an existing SVG/logo without tracing it |
| `scripts/hairline_gen.py` | generator (spec + terrain; rest/answer/morph poses) |
| `scripts/validate.py` | mechanical rule checks on a generated SVG |
| `templates/hairline-terrain.{json,rhai}` | load-time Rhai tier (fragment layers) |
| `examples/` | terrain rest/answer/morph SVGs, crates spec+SVG, embedding project |
