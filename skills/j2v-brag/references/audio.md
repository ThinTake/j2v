# Audio Reference for J2V Brag

Use music and SFX by default unless the user passes `--no-music` or `--no-sfx`, or the plan explicitly chooses silence as the creative move. One clean music bed plus a small number of well-timed SFX almost always beats silence.

## 1. Bundled SFX Library: Brag CC0 Sound Pack (48kHz Stereo WAV)

The `j2v-brag` skill bundles the complete CC0 audio library from `latent-spaces/brag` (Kenney.nl + Keyboard Soundpack #1 by unicae_games) directly inside `<skill-dir>/assets/sfx/`. All files are normalized to 48kHz stereo WAV for native J2V Symphonia decoder compatibility. They are not pre-staged on the J2V server; upload/copy only the files a given video uses:

- **241 total SFX files**: 20 UI/interface, 90 impacts, 51 cards/casino/foley, 48 tactile UI switches/clicks, and 32 mechanical keypresses.
- **Pre-analyzed audio metadata**: Consult `<skill-dir>/assets/sfx/sfx-analysis.md` before picking sounds. Prefer sounds marked low or medium high-frequency risk for polished videos; reserve bright or high-risk files for tiny accents, chaotic tones, or deliberate glitches.
- **Staging rule**: Stage ONLY the specific chosen audio files into the project workspace's `assets/` directory (via `upload_asset` on the remote server, or a normal file copy on local MCP/CLI — `Copy-Item` on Windows, `cp` on macOS/Linux) so they resolve as `"src": "assets/<filename>"`. Do not copy all 241 files into an individual project.
- **Procedural fallback**: When external audio files are unavailable, fall back cleanly to Section 2 (J2V Built-In Procedural SFX).

### Approved Brag SFX Families

#### `keyboard/` - Individual Mechanical Keypresses (CC0)

32 single keypress WAV files (`keypress-001.wav` through `keypress-032.wav`), each at a slightly different velocity. Randomize across the set for per-character typing animations (or use J2V procedural `"sfx": "typing", "syncTo": "<code-id>"` for automatic code-node sync).

#### `interface/` - UI Sounds (CC0)

| Files | Character | Use for |
| :--- | :--- | :--- |
| `click_001.wav` to `click_005.wav` | Sharp, precise | Button tap, CTA, any tap action |
| `glitch_002.wav`, `glitch_004.wav` | Digital distortion | Tech/AI moment, chaotic accent |
| `error_005.wav`, `error_006.wav` | Negative buzz | Comedic fail, wrong answer |
| `switch_001.wav`, `switch_002.wav`, `switch_004.wav` to `switch_007.wav` | Toggle switch | Feature switching on, binary state |
| `drop_001.wav` to `drop_003.wav` | Soft drop | Element landing, gentle placement |
| `bong_001.wav` | Deep bell | Dramatic announcement (use sparingly) |
| `select_008.wav` | Selection click | Navigation, item focus |

#### `impact/` - Physical & Cinematic Impacts (CC0)

| Files | Character | Use for |
| :--- | :--- | :--- |
| `impactSoft_medium_000.wav` to `_004.wav` | Medium soft thud | Major reveal, hard transition (safest family) |
| `impactSoft_heavy_000.wav` to `_004.wav` | Heavy soft thud | Comedic bonk, weight, silly moment |
| `impactBell_heavy_000.wav`, `_003.wav`, `_004.wav` | Deep resonant bell | Cinematic reveal, logo slam, dramatic moment |
| `impactPunch_heavy_000.wav` to `_004.wav` | Heavy punch | Aggressive beat, chaotic tone |
| `impactPunch_medium_000.wav` to `_004.wav` | Medium punch | Impact emphasis |
| `impactWood_light_000.wav` to `_004.wav` | Light wood knock | Warm, organic tap |
| `impactWood_medium_000.wav` to `_004.wav` | Wood knock | Warmer accent |
| `impactWood_heavy_000.wav` to `_004.wav` | Heavy wood hit | Cinematic weight |
| `impactPlank_medium_000.wav` to `_004.wav` | Plank slap | Comic physical moment |
| `impactPlate_light_000.wav` to `_004.wav` | Light metal plate | Notification, crisp accent |
| `impactPlate_medium_000.wav` to `_004.wav` | Medium plate | Mid-weight accent |
| `impactPlate_heavy_000.wav` to `_004.wav` | Metal plate slam | Big hit, aggressive |
| `impactTin_medium_000.wav` to `_004.wav` | Tin can hit | Quirky, lo-fi moment |
| `impactGeneric_light_000.wav` to `_004.wav` | Generic light hit | Versatile small accent |
| `impactMetal_light_002.wav`, `_003.wav` | Light metal ping | Small notification |
| `impactMetal_medium_000.wav` to `_004.wav` | Metal tap | Medium accent |
| `impactMetal_heavy_000.wav`, `_002.wav`, `_004.wav` | Heavy metal clang | Aggressive hit |
| `impactGlass_light_001.wav` to `_003.wav` | Light glass clink | Sparkle, delicate achievement |
| `impactGlass_medium_000.wav`, `_002.wav`, `_004.wav` | Glass tap | Mid-weight accent |
| `impactGlass_heavy_002.wav` | Glass shatter | Chaotic hit |
| `impactMining_001.wav` | Mining strike | Industrial, heavy |
| `footstep_wood_000.wav`, `_001.wav`, `_002.wav`, `_004.wav` | Soft wood footstep | Light tap, step-through or scroll accent |

Note: Unapproved footstep files (`wood_003`, concrete, grass, snow, carpet) have been stripped from the bundled library to keep assets curated.

#### `casino/` - Card, Swipe & Chip Foley (CC0)

| Files | Character | Use for |
| :--- | :--- | :--- |
| `card-slide-1.wav` to `card-slide-8.wav` | Card sliding | Swipe action, content sliding in |
| `card-place-1.wav` to `card-place-4.wav` | Card placement | Item landing, card appearing |
| `card-fan-1.wav`, `card-fan-2.wav` | Cards fanning | Multiple items appearing in sequence |
| `card-shove-1.wav` to `card-shove-4.wav` | Card shoved | Forceful card motion |
| `card-shuffle.wav` | Shuffle | Transition with motion |
| `chip-lay-1.wav` to `chip-lay-3.wav` | Chip placed | Metric placed or confirmed |
| `chips-stack-1.wav` to `chips-stack-6.wav` | Chips stacking | Counter incrementing, stacking animation |
| `chips-collide-1.wav` to `chips-collide-4.wav` | Chips clinking | Celebratory, success with weight |
| `chips-handle-1.wav` to `chips-handle-4.wav`, `chips-handle-6.wav` | Chips handled | Casual chip movement |
| `dice-shake-1.wav` to `dice-shake-3.wav` | Dice shaking | Build-up, anticipation |
| `dice-grab-1.wav`, `dice-grab-2.wav` | Dice grabbed | Pick up, quick action |
| `dice-throw-1.wav` to `dice-throw-3.wav` | Dice thrown | Chaotic or random moment |
| `die-throw-1.wav` to `die-throw-4.wav` | Single die thrown | Lighter random accent |
| `cards-pack-open-1.wav`, `cards-pack-open-2.wav` | Pack opening | Reveal, product launch moment |

#### `ui/` - Clean Clicks & Switches (CC0)

| Files | Character | Use for |
| :--- | :--- | :--- |
| `click1.wav` to `click5.wav` | Various click tones | Button tap (cleaner than `interface/` clicks) |
| `mouseclick1.wav` | Mouse click | Simulated cursor interaction |
| `rollover1.wav`, `rollover2.wav`, `rollover4.wav`, `rollover5.wav` | Hover/rollover | Subtle hover feedback, very soft accent |
| `switch1.wav` to `switch38.wav` | Switch variants | Toggle, mode change (pick by character) |

### Wiring Brag SFX into J2V Scene JSON

Reference staged files with relative `assets/` paths (never absolute paths) and anchor to J2V node or animation events:

```json
{ "tag": "audio", "start": "hero-card@start", "attrs": { "src": "assets/sfx/casino/card-slide-2.wav", "volume": 0.65 } }
{ "tag": "audio", "start": "reveal-title@start", "attrs": { "src": "assets/sfx/impact/impactSoft_medium_001.wav", "volume": 0.75 } }
{ "tag": "audio", "start": "outro-logo@in:end", "attrs": { "src": "assets/sfx/impact/impactBell_heavy_000.wav", "volume": 0.70 } }
```

Timing rules:

- Align entry SFX to the start of the animation (or 0.0-0.1s before first visible frame).
- Align transition SFX to the transition start.
- Align success bells/dings to the moment the metric or badge settles (`node@in:end`).
- For staggered lists, accent the first, final, or strongest beat unless every-item rhythm feels clean.

## 2. Fallback: J2V Built-In Procedural SFX (Zero External Files)

If external audio files are not present or cannot be staged, fall back to J2V's built-in procedural SFX via `"attrs": { "sfx": "<name>" }`:

- **UI & interaction**: `click`, `keypress`, `typing` (with `"syncTo": "<code-id>"` for automatic per-character code typing), `notification`
- **Card & element arrivals**: `pop`, `tick`, `shutter`
- **Motion & transitions**: `swoosh`, `whoosh`, `riser`
- **Payoffs & impacts**: `thud`, `ding`, `chime`, `success`, `error`

```json
{ "tag": "audio", "start": "hero-card@in:end", "attrs": { "sfx": "pop", "volume": 0.55 } }
{ "tag": "audio", "start": "cli-demo@start", "attrs": { "sfx": "typing", "syncTo": "cli-demo", "volume": 0.35 } }
```

## 3. Moment -> Sound Heuristics

| Moment Type | Primary Brag SFX Families | J2V Procedural Fallback |
| :--- | :--- | :--- |
| Sequential cards/items | `casino/card-slide-*.wav`, `casino/card-place-*.wav`, `casino/card-fan-*.wav`, `interface/drop_*.wav` | `pop`, `tick` |
| Big reveal / payoff | `impact/impactBell_heavy_000.wav`, `_003.wav`, `_004.wav`, `impact/impactSoft_medium_*.wav`, `interface/bong_001.wav` | `thud`, `riser` + `ding` |
| Typed copy / CLI | `keyboard/keypress-*.wav` (randomized), `interface/drop_*.wav` | `typing` (`syncTo`), `keypress` |
| Simulated cursor / UI action | `ui/mouseclick1.wav`, `ui/click1.wav` to `click5.wav`, `interface/click_*.wav`, `interface/select_008.wav`, `ui/switch*.wav` | `click` |
| Success / completion | `impact/impactBell_heavy_000.wav`, `_003.wav`, `_004.wav`, `casino/chips-collide-*.wav`, `impact/impactGlass_light_*.wav` | `success`, `chime`, `ding` |
| Chaotic or comedic beat | `interface/glitch_002.wav`, `_004.wav`, `interface/error_005.wav`, `_006.wav`, `impact/impactPunch_heavy_*.wav`, `casino/dice-throw-*.wav` | `error`, `thud`, `shutter` |

## 4. Tone -> SFX Energy & Picks

| Tone | Energy | Approach |
| :--- | :--- | :--- |
| `default` | Moderate (3-5 cues) | `interface/click_*.wav` or `drop_*.wav` for pop-ins, `impactSoft_medium_*.wav` for reveals, `impactBell_heavy_000.wav` for payoff (`0.55-0.75`). |
| `polished` | Minimal (2-3 cues) | Subtle `interface/bong_001.wav`, `interface/drop_001.wav`, or `impactGlass_light_*.wav` (`0.40-0.60`). Nothing harsh. |
| `yc-parody` | Sparse (2-3 cues) | One dry `impactSoft_medium_*.wav` reveal, one `ui/click*.wav` or `casino/chip-lay-*.wav`, optional `bong_001.wav` on logo (`0.45-0.65`). |
| `chaotic` | Dense | Stack `impactPunch_heavy_*.wav`, `interface/glitch_002.wav`, `casino/dice-throw-*.wav`, `impactMetal_heavy_*.wav` (`0.65-0.85`). |
| `deadpan` | Very sparse (1-2 cues) | Quiet bed plus 1-2 dry `impactWood_light_*.wav` or `impactSoft_medium_*.wav` hits, or intentional silence (`0.35-0.55`). |
| `cinematic` | 2-3 big cues | `impactBell_heavy_000.wav` or `_004.wav` on hero, `impactSoft_medium_*.wav` on reveal, `impactBell_heavy_003.wav` on outro (`0.65-0.80`). |
| `app-store` | Light consistent | `interface/drop_*.wav` or `ui/click*.wav` per feature card, `impactBell_heavy_000.wav` on outro (`0.55-0.70`). |

## 5. Background Music Bed, Beat Sync & Ducking

The skill bundles 5 upbeat instrumental music beds in `<skill-dir>/assets/music/` (CC BY 4.0 by Sascha Ende, `ende.app`):

| Filename | Character | Best for |
| :--- | :--- | :--- |
| `happy-beats-business-moves-vol-1-by-ende-dot-app.mp3` | Full upbeat, most energetic | `default`, `app-store` |
| `happy-beats-business-moves-vol-9-by-ende-dot-app.mp3` | Mid-energy, laid-back | `default`, `yc-parody` |
| `happy-beats-business-moves-vol-10-by-ende-dot-app.mp3` | Compact, punchy | `default`, `chaotic` |
| `happy-beats-business-moves-vol-11-by-ende-dot-app.mp3` | Warm, business-y | `yc-parody`, `app-store` |
| `happy-beats-business-moves-vol-12-by-ende-dot-app.mp3` | Steady, clean | `polished`, `cinematic`, `deadpan` (at `0.12-0.18`) |

Attribution is preserved in `<skill-dir>/assets/music/README.md`.

### Beat-Sync Cue Presets

Each bundled music track has pre-computed beat timestamps in `<skill-dir>/assets/music/cues/<track-stem>.music-cues.md` and `.json`. Use these to snap animations to the rhythm:

- **Major reveals (`strongCues`)**: Snap 1-3 major reveals or scene transitions to the nearest `strongCue` timestamp within ±0.15s.
- **Card sequences (`beats`)**: Snap sequential card arrivals or counter rolls to `beat` timestamps within ±0.10s, always respecting the reading-time floor (minimum ~0.8s hold per label, ~1.2s per headline).
- **Custom music tracks**: If using a custom track, analyze cues with `<skill-dir>/scripts/analyze_music_cues.py`. From `<skill-dir>/scripts/`, run `uv run analyze_music_cues.py <track.mp3>` (or `uv run --project <skill-dir>/scripts <skill-dir>/scripts/analyze_music_cues.py <track.mp3>`).

### Volume & Ducking Rules

- **With narration (default)**: `0.12-0.16` base with sidechain ducking enabled:
- **Without narration (`--no-voice`)**: `0.15-0.18` for promo/launch and vertical shorts (`0.12-0.15` for explainer-style holds, `0.08-0.10` for data/code-forward edits, `0.06-0.08` for news). `deadpan` / restrained `yc-parody`: `0.10-0.14`. These follow J2V's genre mix levels in `docs/agent/sound-and-voice.md` §3; do not use the old Hyperframes-era `0.30-0.40` values. Do NOT set `"ducking": true` when there is no `narrator` node.

```json
"audio": {
  "src": "assets/music/happy-beats-business-moves-vol-1-by-ende-dot-app.mp3",
  "volume": 0.16,
  "loop": true,
  "ducking": { "depth": 0.15, "attack": 0.3, "release": 0.8 }
}
```

## 6. Subtle Audio-Reactive Visuals (Rhai)

When music is present and the tone is not `deadpan` or static, wire subtle energy-reactive motion on one brand element (hero backdrop glow or card presence) using J2V's `onFrame` / `={{ }}` `audio` scope. `audio.*` is all zeros unless the reactive node opts in with `"attrs": {"audioSrc": "assets/music/<track>.mp3"}` or `"attrs": {"audioId": "<audio-or-narrator-node-id>"}`; set that on the node the expression drives. Avoid waveform bars, equalizers, strobing, or scaling readable text.

## 7. Narration (On by Default; `--no-voice` to Disable)

Narration is the default brag soundtrack. Full provider/voice/anchor/caption
details live in `references/narration.md`.

- Use J2V's `narrator` node inside `scene.nodes[]` (`volume: 1.0`,
  `pace: 1.05-1.15` for energetic tones, `0.95-1.0` for
  `polished`/`cinematic`/`deadpan`).
- Pin `"tts": {"defaultModel": "supertonic-local:supertonic-3", "defaultVoice": "M1"}`
  (or a per-narrator `model="service:model"`) so an unpinned narrator never
  inherits a machine-global default. For Hindi/Indic, use a Sarvam model
  (e.g. `"sarvam:bulbul:v4-flash"`) and discover its voices with `list_voices` / `j2v voices -l <lang>`.
- **Ask the user to choose the voice** when they have not named one (or the video
  needs several — one per language or per character): offer 3–5 candidates with
  `id`, `service:model`, gender and character, recommend one, and wait (see
  `references/narration.md` §1a).
- Discover voices with `list_voices` / `j2v voices -l <lang> --project project.json`,
  then preview with `j2v assets preview-voice --text "..." --lang <lang> --model <service:model> --voice <voice-id> --project project.json`.
  Reuse the returned `narratorAttrs` verbatim.
- Write 40-60 spoken words for 15-25s, complement the visuals instead of
  reading headlines, and let `until:vo@end + 0.4s` drive scene length.
- If no provider is reachable, use `--no-voice` and tell the user. Do not ship
  silent narrator nodes or use `align.mode=estimate` for the final render.
