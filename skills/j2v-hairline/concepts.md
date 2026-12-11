# From an idea to a concept

A concept is three things: **an object**, **what the beat does to it**, and
**what the read-out says**. It fits on one line. If it doesn't, it isn't
ready to build. (In the web original the "beat" is the pointer; here the
subject's hand is replaced by narration-time.)

## Finding it

1. **Find the object.** Something you could put on a desk: a tray, a belt, a
   platter, a stack, a board of pegs. Not a diagram. A deploy pipeline is
   not boxes and arrows; it might be a flight of canal locks.
2. **Find what gives it away.** For each kind of part, name the 2–3 features
   that make it what it is, each something the object would really have.
   Car: cabin narrower than the body, sloped windscreen, wheels.
   Lighthouse: tapering tower, lantern, gallery. A part with none of them
   is a rounded block, and a row of rounded blocks is nothing in particular.
   Keep the list — `look.md` checks the small picture against it.
3. **Find the variable.** Every idea has one number or one choice that
   matters: how far, which one, how fast, how long. That is what the beat
   gets.
4. **Give the beat the variable.** A narration word lands → a position
   (continuous) or a choice (discrete). The answer should be what a hand
   would expect from the object.
5. **Design the rest.** What does the object look like before anything
   happens? It must already be a composition and already say what the
   figure is about (rule 05).
6. **Choose the read-out's words.** A few characters naming the beat's
   target: `cell 4·4`, `08`, `lock 3`. And `rest`.
7. **Choose the intensity.** One number that makes the answer weaker or
   stronger (a radius, a stagger, a gap, a rate). In video it becomes a
   generator parameter, not a slider.

## Six answers already proven (translated)

| Answer | Web original | Video mechanism | Intensity |
|---|---|---|---|
| **A field** | Terrain: pillars rise near the pointer | SMIL morph rest→answer, falloff by distance, staggered (generator `--morph-out`) | the radius |
| **One of many** | Riffle: card under pointer stands, neighbours part | layered `svg` nodes stepping via SvgAnim `highlightIds`, or per-card SMIL morphs with `begin` offsets | the stagger |
| **Scrub and pick** | Exploded: x scrubs gap, y picks layer | two synced beats: `progress` morph for the gap + `highlightIds` for the layer | the gap |
| **Paint and decay** | Phosphor: dot matrix drawn on, fading | one `svg` + `onFrame` state per dot (escape hatch) or SMIL opacity on dot groups | the afterglow |
| **Dilate time** | Slow: hover slows the belt | `camera` holds/pushes in while the subject keeps moving; beat highlights the part to read | the rate |
| **Push the camera** | Turntable: flick the platter, friction + detents | `camera` pan/zoom on a beat with spring easing; figure itself static | the coast |

`examples/terrain-*.svg` is the first, in full: rest (dune), answer
(falloff around cell 4·4), morph (the lap between them).

## An empty state

Asked for an empty state (no results, nothing here, not found), draw the
absence, not a sad face.

- **The subject is absence.** Pick the tool that holds things and show it
  holding none: a sieve with a bare mesh, a rail of bare hangers, a tray
  with twelve empty slots. The object is all there and composed; what is
  missing is what it would hold.
- **Rest is the whole figure.** It sits small beside the heading; judge the
  rest pose first, at thumbnail size.
- **The read-out counts to zero.** `sieve 2 · 0`, `row 4 · 0`; at rest, `rest`.
- **The lap may be short.** Two stops and back: rest poses, each stop reads
  a part out as empty.

## From a mark

Asked to draw from a company's mark, the mark is not a label on something
else. Build it as a solid (never trace it flat), take the idea from the
product ("No deployments yet" → show a gate with nothing passing), and give
it something to answer with — it lands, joins, opens. A glyph belonging to
the mark may be a relief on one face; nothing else in the figure is a
letter. If the mark is someone else's, say at hand-over that the video
shows another company's mark and its use is theirs to decide. See
`source.md`.

## A weak concept

Drop it or fix it before building when:

- **Dead at rest.** Nothing to look at until the beat lands.
- **Needs words.** Without a label nobody would know what it is.
- **Two ideas.** Two gestures, two variables, two objects.
- **The beat has no reason.** It would be the same as a loop.
- **It's a diagram.** Boxes, arrows and lines between them are not an object.
- **It's an icon.** The literal symbol (padlock for security) has nothing to
  answer with — a requested mark is the exception above.
- **Depends on colour.** The palette is one stroke in four weights.
- **Won't read small.** Too many parts, or parts too small.

## An example

For "a deploy pipeline":

> **Locks.** A flight of canal locks stepping down, each a basin. On the
> word "staging" the gates open and its water drops to the next lock,
> staggered from the beat. Read-out: `lock 3`.

> **Marble run.** Three zigzag ramps, marbles always rolling down and
> lifted back to the top. The run never stops; the camera pushes in on the
> ramp the narration names and that ramp takes the bright edge. Read-out:
> `ramp 2`.

> **Cabinet.** Twelve server blades, a few half out where the last update
> stopped. On the word "rollout" the blades near that height slide out, the
> farther the less, the named one bright. Read-out: `blade 7`.

Each has an object, a beat, a read-out; each is one idea; each works at rest.
