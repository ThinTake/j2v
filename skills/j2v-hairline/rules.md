# The ten rules (video translation)

Hairline's rules, adapted from pointer interaction to beat-driven video.
Each rule keeps the original intent; the mechanism column is J2V's.

## Palette tokens (use these, not the web hexes)

The web palette's lightest tones die in YUV420p transcode, and J2V needs
`stroke-width ≥ 3px` on screen. These tokens are darkened one step and are
what `hairline_gen.py` and the Rhai template emit. One scene = one theme;
a dark scene reuses the same geometry with the dark set (a colour-chapter).

| Token | Light | Dark | Use |
|---|---|---|---|
| `plate` | `#ffffff` | `#0a0b0c` | ground + solid fill (occlusion) |
| `hi` | `#232327` | `#d0d6e0` | the one highlight |
| `sil` | `#9a9aa2` | `#6d6f77` | silhouette stroke |
| `mid` | `#b9b9c0` | `#494a51` | guides, secondary marks |
| `lo` | `#d3d3da` | `#303138` | the crease, dim dots |

Stroke `1.5` viewBox units, rendered ≥1000px wide → ≥3.75px at 1000px,
~4.4px at 1180px. Never below 1.2 units (`validate.py` enforces [1.2, 3]).

## 01 · anchor: beats don't chase the picture

*Original:* hit-test against the rest/target pose, never the pose on screen.

In video there is no hit test; the equivalent failure is a beat triggered
off a moving element's end, so timing feels like it's chasing the animation.
Anchor every beat to the narration (`@word:`), scene time, or the morph's
own clock — never to geometry that is itself mid-flight. The read-out names
the beat's target pose, which is fixed before the morph starts.

- **Rejected when:** a `triggerBy` chains off an animated node's end so the
  lap's pacing depends on render state; the read-out names where a part
  *is* mid-morph instead of where the beat sent it.

## 02 · order: stagger by distance

`delay = |i − a| × step`, spreading from the beat centre. The generator's
morph mode does this at 60ms/cell (video pace; the web's 30–60ms reads as a
queue at 30fps). For layered-node animation, put the same per-item `delay`
on `animationIn`/`animations[]`.

- **Rejected when:** items move in index order whatever the beat touched;
  everything moves at once in a spread concept; the last item starts after
  the first has landed.

## 03 · reach: clamp the reach, fit the extremes

The answer has a far end and the figure is still composed there. Fit the
camera (`fit` points) with the most extreme pose included — the generator
does this for terrain; in spec mode include the tallest/raised corners in
`fit`. Check both ends of the lap in `look.md` frames.

- **Rejected when:** at either end a part leaves the plate, overlaps itself,
  or the composition collapses.

## 04 · accent: the stroke is the only highlight

No fills (other than ground-filled plates), glows, shadows, gradients, or
opacity tricks. The active edge goes `sil → hi` and nothing else changes.
At rest, one bright mark (a `hi` pillar, or the dot mark) says where the
eye starts; when the beat chooses, the bright moves to the choice and the
rest mark gives it up. In morph mode the generator drops per-solid `hi`
entirely and lets the moving dot mark be the highlight — a static `hi`
would strand the accent on the rest peak.

- **Rejected when:** the figure sets any colour outside the tokens; two
  places are bright at once; bright is decoration.

## 05 · rest: rest is designed, never flat

The still frame is the thumbnail. Give every part a non-zero, non-uniform
rest value (terrain's dune is two Gaussians; a lean-back is −12°). This is
also J2V's law: Scene 1 opens composed, no faded spoilers.

- **Rejected when:** rest is a flat grid, an empty tray, or a regular row;
  rest looks like "nothing rendered yet".

## 06 · honesty: paint order is depth order

Plates are opaque, filled with `plate`. Append back-to-front: ascending
`x+y` (far corner first), so a nearer solid covers a farther one. The
generator sorts for you; in layered-node projects, document order = paint
order, so emit fragments in that order. Dashed guides go behind their plate.

- **Rejected when:** a far edge shows through a near solid; paint order is
  whatever order the code happened to build in.

## 07 · cost: motion lives inside its window

Only the beat's motion runs, only while the scene is on screen. J2V bakes
frames only inside `[start, end)`, so there is no offscreen loop to manage —
but don't simulate one: no scene-long ambient cycles on a figure that isn't
ambient, and no per-frame SVG rewrites (`onFrame` content) when a SMIL morph
or a layer transform does the job. Per-frame rewrites re-parse the SVG every
distinct frame; the generator's morphs and SvgAnim stepping exist so you
rarely need them.

- **Rejected when:** geometry is rewritten per frame for a two-pose move;
  an ambient loop runs the whole video under a figure that settled.

## 08 · clock: two clocks

A discrete change (which item) gets a long ease-out — `cubic-bezier(0.32, 0.72, 0, 1)`
over ~0.7s (SMIL `keySplines`, or `animations[]` easing). A continuous sweep
(where a value travels) gets a spring: native `spring(k, c)` easings, Rhai
`spring()`, or the stateful `onFrame` integrator. At 30fps, don't go below
~0.5s for a discrete pick — it reads as a snap.

- **Rejected when:** a timed ease chases a continuously moving target; a
  spring animates a discrete choice; durations are invented per figure.

## 09 · radius: round every corner, then draw less

A solid is the hull of two rounded rings (top + base), drawn as silhouette
+ one dim crease inset by `b` (0.6–2.2 units). Vertical corners are never
drawn. Bright outside, dim inside. The generator's ring-chain silhouette is
point-count-invariant across heights, which is what makes morphs safe.
Large radii need more ring samples (≥30° steps show past ~20 screen units;
the Python generator uses 22.5°, the Rhai template 30° — fine for pillars).

- **Rejected when:** a box shows twelve edges or any vertical corner line;
  a corner is sharp; the crease is as bright as the silhouette; a solid has
  more than silhouette + crease + the marks the real object would have.

## 10 · quiet: no words inside the figure

Geometry carries identity: a punched dot code, a bright edge, a missing
part. Names go outside — the read-out node (`cell 4·4`, `rest`, `lock 3`),
the name tag, the means caption. Anything decorative must be something the
object would really have. (This carves an explicit exception to the usual
J2V advice to label SVG diagrams internally: in a hairline figure, labels
live in nodes around the figure, never in the SVG.)

- **Rejected when:** the SVG holds text, letters, digits-as-paths, arrows or
  icons; the figure can't be understood without its read-out; the read-out
  is a sentence.

## The frame

- Fixed 400×320 viewBox, centre ≈ (200, 166). Camera `Cam(45, 0.5, S)` —
  leave the angle alone unless the camera is the concept.
- The silhouette must read at thumbnail size (check in a strip). Past ~120
  solids or parts under ~10 units, it won't.
- ≤200 lines of spec/code per figure. Longer is usually two ideas.
- The lap: 3–6 beat stops or a timed cycle, ending back at rest.
