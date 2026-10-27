# Review & QA Gate

Run in order (MCP tool or CLI — same checks). Stop on failure, fix, re-run. Route all outputs to `.j2v/`.

## 1. Validate (0 errors, 0 warnings required)

`validate_project` · `j2v validate project.json --json`

Read the `path` (`/scenes/0/nodes/2/style/x`). Fuzzy hints fix `font-size→fontSize`, `fadein→fadeIn`, `heding→h1`. Common fails: `video` missing `src`, `content`+`children` mixed, `until:` cycles, narrator at root, bare numbers as times (need units: `"2.5s"`), kebab-case in style objects, `@word:` on non-narrators, bare duplicate words (add `#2`/`#last`/phrase/index).

When using `@word:` refs, also run `j2v inspect project.json --timings --json` — spans flagged `estimated: true` come from the heuristic, not measurement (aligner unreachable or no cache yet; first `render` writes the sidecar).

## 2. Strip (8-frame contact sheet)

`capture_strip` · `j2v strip project.json -n 8 -c 4 -o .j2v/strip.png`

Inspect: one clear idea per shot? Text readable at 360px? Titles inside 80% box? Branding via `overlays:` not corner logo? No banned defaults? Hook→payoff progression without repeats?

## 3. Frame spot-checks

`capture_frame` · `j2v frame project.json -t "hero@50%" -o .j2v/hero.png` (+ `-w 360 -o .j2v/mobile.png`)

Check contrast, alignment, code legibility, QR scannability at full res.

## 4. Render

`render_video` · `j2v render project.json -o .j2v/final.mp4` (transparent: project background transparent + `-o out.webm --alpha`). Needs FFmpeg on `PATH`.

## Defect Triage

| Symptom | Fix |
|---|---|
| Text tiny on mobile | bump to ≥28px, widen title-safe |
| Rushed scene | add reading hold `0.5+0.3×words`, split scene |
| Overlap/gap in VO | use `until:voice@end`, check `pace` |
| Punchline sliced by transition | boundary frames sit inside the shared overlap — add ~0.5s expendable handles (extend scene or move key frame earlier) |
| Next VO talks over long animation | anchor next trigger to `animNode@end + 0.3s`, not `voice@end` |
| `word 'x' occurs N times` error | disambiguate: `word:x#2`, `word:x#last`, `word:"x y"`, or `word:<index>` |
| `word 'x' not found` | check spelling/tokenization; numbers/symbols the aligner drops need `word:<index>` |
| Karaoke/highlights drift | `inspect --timings`: `estimated:true` = heuristic — check aligner endpoint or accept for previews (`--align-mode estimate`) |
| `@word:` refs + mode `off` | validation error by design — set `auto` or `required` |
| Banding | solid bg + pattern/grid, drop large gradient |
| Same fade everywhere | mix presets per motion-recipes |
| CycleDetected | replace one `triggerBy` with absolute `start` |
| TTS silence | check `SARVAM_API_KEY`/daemon, offline estimate still validates |
