# Step 4: Audit, Render, and Deliver

Never render blind. Visually audit settled keyframes first, then render, capture the poster, and write share copy.

## 1. Visual QA Gate (Settled Frames & Contact Sheet)

1. Call `capture_strip(projectId)` on the remote server (or `capture_strip(projectPath)` on local MCP / `j2v strip project.json ...` on the CLI) to inspect the visual arc across all scenes at a glance.
2. Call `capture_frame(projectId, time: "<scene-id>@75%")` on key scenes (especially the hook, the working-app centerpiece, and the outro); local MCP uses `projectPath`, the CLI uses `j2v frame project.json -t "<scene-id>@75%"`.
3. Verify on the returned images:
   - Frame 0 is intentionally composed (never a broken half-fade or blank error state).
   - Every text block has strong contrast against its background and zero awkward wrapping or clipping.
   - The working-app UI, code block, or visual centerpiece occupies clear visual hierarchy (~45%+ of the stage).
   - On `vertical` (1080x1920), critical text and UI stay inside the platform-safe vertical band (`y: 180px..1480px`) clear of Reels/Shorts/TikTok overlays.
4. Patch any layout, contrast, or timing issues in the individual `scenes/<file>.json` via `patch_project_file` or `write_project_file` on the remote server; on local MCP/CLI edit the file directly. Re-run `validate_project` (or `j2v validate`), and re-check the affected frame.

### Narration check

When narration is on, verify the voice actually made it into the cut before
rendering or delivering:

- `inspect_timeline` (remote) or `j2v inspect project.json` (local) shows a
  resolved narrator schedule and word table for every `narrator` node.
- `get_duration` / `j2v duration` reflects real speech lengths, not only
  estimated scene durations.
- After render, confirm the muxed file has voice audio, not just the music bed
  (listen to the first 3 seconds, or inspect the narrator cache WAVs).
- If a narrator is silent, switch providers (`Supertonic` ↔ `Sarvam`) and
  re-preview; if neither works, rerun with `--no-voice` and tell the user.

## 2. Render the Video

- **Remote J2V MCP Server**:
  1. Call `start_render(projectId, fps: 30, encoder: "auto", crf: 18)`.
  2. Poll `get_render_status(jobId)` until `status === "completed"` (or `"failed"`).
  3. Record the returned `videoUrl` (e.g. `/artifacts/<jobId>/<slug>.mp4`).
- **Local `j2v mcp` server**: Call `render_video(projectPath, outputPath, fps: 30, encoder: "auto", crf: 18)`. It renders synchronously and returns the saved path; there is no `start_render` / `get_render_status`.
- **Local `j2v` CLI**:
  - Run `j2v render project.json -o ../brag.mp4 --fps 30 --crf 18`.

## 3. Pick the Best Poster Frame (`brag.jpg`)

Do not settle for an arbitrary frame 0 fade or blank intro as the thumbnail. Pick the single strongest settled beat from the storyboard (hero reveal, peak working-app moment, or crisp final lockup):

- **Remote server / local MCP**: Call `capture_frame(projectId, time: "<strongest-settled-time>", format: "jpeg")` on the remote server, or `capture_frame(projectPath, time: ..., format: "jpeg", outputPath: "brag.jpg")` on local MCP (for example `"scene-02-reveal@75%"` or `"3.4s"`). Verify the frame is sharp, settled, and shareable on its own.
- **Local `j2v` CLI / FFmpeg**: Extract the chosen timestamp full-res:

```bash
ffmpeg -ss 3.4 -i brag.mp4 -frames:v 1 -q:v 2 brag.jpg
```

### Optional Frame-0 Poster Bake (Local FFmpeg Post-Processing)

Platforms like Slack, X/Twitter, and Discord ignore embedded MP4 cover art and grab frame 0 for the idle thumbnail. When you have local access to `brag.mp4` and `brag.jpg` with FFmpeg installed, replace frame 0's pixels with `brag.jpg` while keeping duration, frame count, and audio intact:

```bash
ffmpeg -y -i brag.mp4 -i brag.jpg \
  -filter_complex "[0:v][1:v]overlay=0:0:enable='eq(n,0)'[v]" \
  -map "[v]" -map "0:a?" -c:v libx264 -crf 18 -preset slow -pix_fmt yuv420p \
  -c:a copy -movflags +faststart brag.poster.mp4
mv brag.poster.mp4 brag.mp4
```

On Windows PowerShell, run the `ffmpeg` line as-is, then replace the file with `Move-Item -Force brag.poster.mp4 brag.mp4` (PowerShell also accepts `&&`, but separate commands are clearer). The poster must match the video resolution, or scale it first with `-vf "scale=<width>:<height>"`.

Keep `brag.jpg` alongside `brag.mp4` for platforms that accept a custom thumbnail upload (YouTube, Instagram, TikTok, LinkedIn) or `<video poster="brag.jpg">`.

## 4. Write Share Copy (`share-copy.txt`)

Write a single canonical launch caption (1-3 sentences max, postable as-is to X, LinkedIn, or Discord). No generic "Excited to share" or corporate fluff. Match the video's tone:

- **default**: `Made [App Name]. It's [what it does in the project's own terms]. [Best line from the product.]`
- **polished**: `Introducing [App Name]: [clean one-liner from the site]. Built with [notable stack].`
- **yc-parody**: `We built [App Name] to solve [problem stated completely seriously]. [Deadpan feature or stat.]`
- **chaotic**: `[ALL CAPS CLAIM]. [App Name] is [wildly overstated description]. Link below.`
- **deadpan**: `I made [App Name]. It [what it does].`
- **cinematic**: `[App Name]. [Tagline from the site, verbatim or lightly adapted.]`
- **app-store**: `[App Name] is now live. [Feature 1], [Feature 2], and [Feature 3] - all in one place.`

If multi-platform variants are requested, write them to a separate `share-copy-variants.md` rather than crowding `share-copy.txt`.

## 5. Final Handoff to the User

Report concisely:

- Video location (`videoUrl` from J2V server or `<output-dir>/brag.mp4`) and poster frame (`brag.jpg`).
- Total duration, format, and validation status (`0 errors, 0 warnings`).
- Narration status: service:model, voice, language, or why narration was disabled.
- The ready-to-post share copy.
- One sentence describing the creative angle, plus an optional offer to tweak a scene, switch tone, toggle narration (`--no-voice` / `--voice`), or export another aspect ratio (`vertical` / `square`).
