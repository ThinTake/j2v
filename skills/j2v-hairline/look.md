# The look

The validators read text. This is what only eyes can check. Do it every
time the figure changes.

## The commands

```sh
# 1. mechanical rules on the figure itself
python3 <skill-dir>/scripts/validate.py <fig.svg>

# 2. standalone look (fastest; add --time <t> for morph cycles)
j2v svg-to-png <fig.svg> -o .j2v/fig.png --width 1000
j2v svg-to-png <fig.svg> --time 3.0 -o .j2v/fig-answer.png --width 1000

# 3. in-project: schema, then settled frames, then the lap
j2v validate project.json --json                        # 0 errors, 0 warnings
j2v frame project.json -t "<scene>@5%"  -o .j2v/rest.png    # rest composition
j2v frame project.json -t "<scene>@50%" -o .j2v/answer.png  # mid-lap pose
j2v strip project.json -n 8 -c 4 -o .j2v/strip.png          # whole lap, one sheet
```

(MCP equivalents: `preview_svg`, `validate_project`, `capture_frame`,
`capture_strip`.) Sample **settled** states, never a trigger instant: at a
beat's exact start an animation reads as blank. Use `@75%`/`@85%` or
`vo@word:…~end + 0.6s`.

## The shots (what the web's eight pictures become)

| Shot | Picture | How |
|---|---|---|
| `rest` | figure at rest | `svg-to-png` at t=0, or frame `@5%` |
| `answer` | figure answering | morph at its midpoint time (`--time dur/2` minus stagger), or frame at the beat's settled point |
| `small` | thumbnail readability | read the strip cells / downscale rest: can you name the object? |
| `low` / `high` | intensity extremes | frames at lap start and at full answer; nothing leaves the plate |
| `dark` / `light` | both themes | regenerate with `--dark` (or dark palette props) and preview both |

## What to see

Answer each yes/no. A no is fixed in the figure before hand-over.
`validate.py` + `j2v validate` answer the mechanical ones; the rest are
answered from the pictures.

1. **The silhouette reads small.** From the thumbnail/strip cell alone you
   can say what the object is. Check against the feature list from
   `concepts.md` step 2: point to each named feature in the small picture.
   A part showing none of them is a no.
2. **Rest is a composition** (rule 05). Not flat, not empty, not a regular
   grid; one bright mark says where the eye starts.
3. **The answer falls off or spreads from the beat** (rules 02–03). Not
   everything at once, not one part alone; stagger reads as one gesture.
4. **Settled states hold still** (rule 01). Frames 0.6s after a beat and
   2s apart differ by design (the lap), not by jitter; no flicker from
   geometry chasing its own trigger.
5. **Bright outside, dim inside** (rule 09). Every solid: silhouette + one
   crease; no vertical corner drawn; no sharp corner.
6. **Nothing shows through** (rule 06). No far edge crosses a near solid;
   no guide crosses its own plate.
7. **One highlight** (rule 04). At rest, one bright mark; at the answer,
   the bright is on the beat's target and the rest mark gave it up.
8. **The read-out names the beat's target** in a few characters and says
   `rest` before it. Check the actual frame pixels, not your intention.
9. **Nothing leaves the frame** at either end of the lap (rule 03); the
   rest pose covers a healthy share of the plate (examples ~36%+ of the
   400×320 box). A geometry box touching the plate edge is still a no.
10. **Both themes** (if the video uses both): nothing vanishes, nothing is
    the wrong colour, crease still visible but dimmer than silhouette.
11. **No words inside** (rule 10). Nothing in the drawing is a letter,
    digit, arrow or icon. Names live in nodes around the figure.
12. **Clean build.** `validate.py` ok, `j2v validate` 0/0. Console/render
    errors are failures, same as the web's clean-console check.
13. **Empty state says something is missing** (empty-state figures only):
    at thumbnail size, at rest, could a stranger say what the object would
    hold and that it holds none?
14. **Rest still reads as the source** (adopted figures only): beside the
    source picture, a person who knows the drawing names the figure
    unaided; proportions from `source.md` survive one by one.

Weights unsure? Regenerate an example (`examples/terrain-rest.svg`) the
same way and compare side by side.

## Without the binary

Answer the same questions from the spec/code, each with the line that makes
it true (rest values for 2, falloff/stagger for 3, paint order for 6,
fit points for 9). Run `validate.py` regardless — it needs only Python.
Then say at hand-over, in these words, that the figure was **not looked
at in a renderer**. Do not skip the list and do not guess a yes.
