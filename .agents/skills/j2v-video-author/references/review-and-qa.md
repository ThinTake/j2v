# Review & QA Gate

Run in order. Stop on failure, fix, re-run.

## 1. Validate (0 errors, 0 warnings required)

```powershell
j2v validate project.json --json
```

Read RFC 6902 `path` (`/scenes/0/nodes/2/style/x`). Fuzzy hints fix `font-size→fontSize`, `fadein→fadeIn`, `heding→h1`. Common fails: `video` missing `src`, `content`+`children` mixed, `until:` cycle, narrator at root.

## 2. Strip (8-frame contact sheet)

```powershell
j2v strip project.json -n 8 -c 4 -o .j2v/out/strip.png
```

Inspect: one clear idea per shot? Text readable at 360px? Titles inside 80% box? Branding via `overlays:` not corner logo? No banned defaults? Progression hook→payoff without repeats?

## 3. Frame spot-checks

```powershell
j2v frame project.json -t "hero@50%" -o .j2v/out/hero.png
j2v frame project.json -t "demo@50%" -w 360 -o .j2v/out/mobile.png
```

Check contrast, alignment, code legibility, QR scannability at full res.

## 4. Render

```powershell
j2v render project.json -o .j2v/out/final.mp4
# transparent: meta.background transparent + -o out.webm --alpha
```

## Defect Triage

| Symptom | Fix |
|---|---|
| Text tiny on mobile | bump to ≥28px, widen title-safe |
| Rushed scene | add reading hold `0.5+0.3×words`, split scene |
| Overlap/gap in VO | use `until:voice@end`, check `pace` |
| Punchline sliced by transition | boundary frames sit inside the shared overlap — add ~0.5s expendable handles (extend scene or move key frame earlier) |
| Next VO talks over long animation | anchor next trigger to `animNode@end + 0.3s`, not `voice@end` |
| Banding | solid bg + pattern/grid, drop large gradient |
| Same fade everywhere | mix presets per motion-recipes |
| CycleDetected | replace one `triggerBy` with absolute `start` |
| TTS silence | check `SARVAM_API_KEY`/daemon, offline estimate still validates |
