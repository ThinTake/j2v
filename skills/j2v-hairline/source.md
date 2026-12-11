# From a drawing the person already has

The person has an SVG (icon, logo, illustration) and wants it as a Hairline
figure in their video. This skill reads the drawing, rebuilds its object as
solids, and gives it a beat. It never animates the SVG itself and never
traces it: the drawing gives the identity, the figure is built new with its
proportions and parts.

## See it, measure it

```sh
j2v svg-to-png <file.svg> -o .j2v/source.png --width 800   # or MCP preview_svg
```

Look at the picture first. Then read the SVG's own markup (`viewBox`,
`title`, ids, each shape's box) for proportions — a path in several pieces
counts as one part per piece. When picture and markup disagree, the picture
wins: ids are what the author typed, the picture is what they drew.

## Answer these, in order, before any concept

1. **What is the object?** One word, from the picture, before the markup.
2. **Which parts make it that object?** Two or three, each pointing at
   shapes in the file: "the body, the two fins, the flame". Keep the list:
   the spec draws from it and `look.md` item 14 checks rest against it.
3. **Which proportions must survive?** The ink box's ratio and the 2–3
   relations between parts that weigh most (fins each a third of the body
   width; flame a third of the height). These become numbers in the spec's
   solid boxes, radii and heights.
4. **What is decoration?** Shadows, glows, double outlines, colour-only
   detail. It stays out. What the SVG said with colour, the figure says
   with one bright mark (rule 04).
5. **What does the object answer?** If the request named the gesture/beat,
   it is fixed: concepts keep it and differ in form and read-out. If not,
   `concepts.md`'s six patterns are the menu — each concept takes a different
   answer from it.

Then write concepts per `SKILL.md` step 1, all with the same object and
parts, differing in gesture/read-out as above.

## What the drawing cannot say

- **Depth.** The SVG is flat; you decide what stands up and what lies down.
  The rest pose (rule 05) is where that decision shows.
- **Which part answers.** Prefer the concept whose answering part is also
  the one that gives the object away.
- **Whose it is.** Another company's mark is theirs to publish or not —
  say so at hand-over.

## Without the binary

No picture: read the SVG text for boxes/proportions as above. Say at
hand-over, in these words, that the source was **not seen in a renderer**.
