# Captions Node

Timed subtitle pills in the Rust (`j2v`) engine: cue windows from inline cues or `.srt`/`.vtt` files, overlap stacking, and karaoke word highlighting. Behavioral port of the TypeScript `<captions>` node — same cue semantics, same pill styling, drawn with the standard shaped-paragraph text pipeline.

- Example project: `examples/waveform-captions-demo.json` (scenes `captions-plain`, `captions-karaoke`, `podcast-combo`)
- Implementation: `crates/j2v-render/src/captions_node.rs` (`parse_timestamp`, `parse_srt`, `parse_vtt`, `parse_captions`, `inline_cues_to_runtime`, `active_cues`, `render_captions_node`, …)
- Wiring: `crates/j2v-render/src/painter.rs` (`"captions"` arm), `crates/j2v-render/src/lib.rs` (re-exports)

## 1. Minimal usage

```json
{
    "tag": "captions",
    "attrs": {
        "cues": [
            { "start": "0.5s", "end": "2.5s", "text": "Welcome to the demo" },
            { "start": "2.5s", "duration": "2s", "text": "Two lines here<br>second line" }
        ]
    },
    "style": { "width": "760px", "height": "420px", "fontSize": "30px" }
}
```

Cues come from attrs — never `content` or `children` (the TS node rejects those). Typography comes from `style` (`fontFamily`, `fontSize`, `fontWeight`, `color`); when `style.width`/`height` are omitted the box fills the offered parent width with height for `maxLines` pill rows. Set an explicit box to reserve a larger overlay region (a bottom card, or the full scene).

## 2. Attr reference

| Attr | Type | Default | Meaning |
|---|---|---|---|
| `cues` | cue[] | — | Inline cues: `{start, end?, duration?, text}`. `end ?? start + (duration ?? 2s)`; `text` splits on newlines / `<br>`; empty texts are dropped. Times accept `"1.2s"` / `"500ms"` / `"90f"` strings or plain-second numbers. |
| `src` | string | — | Local `.srt`/`.vtt` file path (read synchronously). File wins over `cues` when readable. Remote URLs are unsupported offline → renders nothing. |
| `audioId` | string | — | Narrator binding is **unsupported** in the offline renderer (no instance registry) — cue times always read on node-local time (the TS no-match fallback). |
| `maxLines` | int 1–10 | `2` | Max simultaneously visible cues; overlaps stack, oldest on top, capped to the last `maxLines`. |
| `wordHighlight` | boolean | `false` | Karaoke mode: the currently spoken word gets `highlightColor` at weight 800, spoken words stay full color, unspoken words dim to 45% alpha. |
| `highlightColor` | color string | `"#38bdf8"` | Current-word color in karaoke mode. |

## 3. Cue model

- **Timing**: cue windows are `[start, end)` on the node-local clock — a cue appears exactly at `start` and is gone at `end`. Inline-cue word timings split the duration evenly (`word i: [i/n·dur, (i+1)/n·dur]`, 3-decimal rounded), matching the TS SRT fallback.
- **File parsing**: `parse_srt` (numeric counters, `HH:MM:SS,mmm` ranges, blank-line blocks) and `parse_vtt` (`WEBVTT` header, `NOTE`/`STYLE`/`REGION` skipping, cue identifiers, `MM:SS.mmm` ranges) are ports of `captions/parse.ts`, including VTT inline-timestamp word timings (`<00:01.000>Hello <00:02.000>world` → per-word `[0,1]`, `[1,2]`) and tag stripping (`<v Speaker>`, classes, `&lt;`/`&gt;`/`&amp;` entities). Malformed blocks are skipped, never fatal.
- **Karaoke line mapping**: words partition across the cue's logical lines by word count (like the TS `lineWordCounts`), then wrap into visual rows within 90% of the node width.

## 4. Rendering

One pill per active cue, stacked bottom-center inside the node box (12px bottom margin, 8px inter-pill gap), each horizontally centered:

- Fill `rgba(0,0,0,0.65)`, 10px radius, 8px vertical / 18px horizontal padding, max width 90% of the node box.
- Plain mode: lines centered, wrapped to the inner width via the shaper; pill height comes from the laid-out paragraph (+16px), so multi-line cues grow the pill instead of overflowing it.
- Karaoke mode: words drawn individually left-to-right per row (spoken → base color, current → highlight/800, unspoken → 45% alpha), rows centered; pill width hugs the widest row (+36px).
- Single-line measurement carries +8px wrap slack: laying out at exactly the intrinsic width can spill the last word through float rounding (caught during verification — `intrinsic 299.58px` laid out at `299.58px` wrapped).

## 5. Using the captions node from the CLI

```bash
# First cue visible (project clock 17.5s → cue at node-local 1.5s)
./target/debug/j2v frame project.json --time 17.5s -o cap.png

# Karaoke mid-cue (current word highlighted)
./target/debug/j2v frame project.json --time 27s -o karaoke.png

# Full render
./target/debug/j2v render project.json -o out.mp4
```

Determinism: cue selection and word states are pure functions of `local_time` — the same timestamp renders byte-identical pixels every run.

## 6. Authoring tips

1. **Cue times are node-local.** A cue at `"0.5s"` appears half a second after the *captions node* starts, not the scene — offset the node's `start` or the cue times to line up with narration.
2. **Box the overlay, not the text.** Give the node the full subtitle region (e.g. `760×420` card or scene-width strip); pills center and bottom-anchor themselves inside it.
3. **`end` vs `duration`.** Use `end` for back-to-back cues (`end: 2.5s` / `start: 2.5s` chains gaplessly — end-exclusive, start-inclusive); `duration` for fire-and-forget lengths.
4. **Karaoke needs enough words.** One-word cues flash highlight with no sweep; 4+ words per cue reads as karaoke. Even splits mean long words get the same time as short ones — split cues at natural pauses for better sync.
5. **`maxLines` is a cap, not a layout.** Two overlapping cues with `maxLines: 1` shows only the *latest* — the earlier cue is hidden, not queued.
6. **File cues want local paths.** `src: "./subs/intro.vtt"` works (read at render time, parsed by extension); `https://…` URLs render nothing offline — inline the cues instead.

## 7. Troubleshooting

| Symptom | Cause / fix |
|---|---|
| Nothing renders | No active cue at this timestamp (check node `start` + cue windows), or no `cues`/`src` at all, or a zero-size box. |
| Cue never appears | `start`/`end` parsed as node-local seconds — `"90f"` at 30fps is 3s, not 90s. Check units. |
| Overlapping cues hide each other | `maxLines` caps to the latest N — raise it (up to 10) or de-overlap the windows. |
| Karaoke highlights the wrong word | Word timings are even splits (§3) — a 10-word cue over 2s gives each word 0.2s. Shorten cues or split for accuracy. |
| Pill text wraps oddly / spills | Long single words exceed the 90% cap and wrap; shorten the cue or widen the node box. Single-line spill-through is a bug — file it with the cue text and font size. |
| `src` file ignored | Remote URLs unsupported; unreadable paths fall back to empty (TS parity: empty captions + warning). Verify the local path relative to the renderer workdir and the `.srt`/`.vtt` extension. |
| Styled `color` doesn't apply | `style.color` sets the base (plain text, spoken karaoke words); the *current* karaoke word always uses `highlightColor`. Set both. |
| Same timestamp, different pixels across runs | Should never happen — no RNG anywhere. File it with the project JSON and timestamp. |
