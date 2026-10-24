# Tutorial 1: Getting Started with J2V

Welcome to J2V! In this hands-on tutorial, you will create your very first programmatic video project from scratch, validate its structure, inspect the timeline, preview keyframes, and render a broadcast-quality MP4 video.

---

## What You Will Build

You will create a clean 4-second introductory video featuring:
- A modern dark-slate canvas (`#0f172a`).
- A centered hero card container using Flexbox.
- An animated category badge.
- A bold headline text that animates into view with a smooth upward slide and fade (`fadeInUp`).
- A complementary subtitle that gracefully fades in sequentially.

---

## Prerequisites

Before starting, ensure you have:

1. **J2V CLI**: Installed and accessible on your system PATH (`j2v --version`).
2. **FFmpeg**: Installed and available on your PATH (`ffmpeg -version`). J2V uses FFmpeg to stream and mux high-performance MP4 video and audio.

---

## Step 1: Create Your Workspace

Create a dedicated folder for your video project:

```bash
mkdir my-first-video
cd my-first-video
```

---

## Step 2: Understand the Project Anatomy

A J2V video is defined as a declarative JSON document (`project.json`). At its root, every project defines:
- **`version`**: The engine schema version (`"1.0"`).
- **`meta`**: Canvas dimensions, frame rate, default background color, and metadata.
- **`scenes`**: An ordered list of scenes. Each scene has an `id`, an optional `duration`, background color, and a tree of `nodes`.
- **`nodes`**: The visual and auditory elements (such as `text`, `div`, `img`, `video`, `narrator`, `callout`).

---

## Step 3: Write Your First `project.json`

Create a file named `project.json` in your workspace and add the following JSON content:

```json
{
  "version": "1.0",
  "meta": {
    "title": "My First J2V Video",
    "width": 1920,
    "height": 1080,
    "fps": 30,
    "background": "#0f172a"
  },
  "scenes": [
    {
      "id": "scene-intro",
      "duration": "4s",
      "background": "#0f172a",
      "nodes": [
        {
          "tag": "div",
          "id": "hero-card",
          "start": "0s",
          "duration": "4s",
          "style": {
            "display": "flex",
            "flexDirection": "column",
            "alignItems": "center",
            "justifyContent": "center",
            "width": "100%",
            "height": "100%",
            "gap": "20px"
          },
          "children": [
            {
              "tag": "div",
              "id": "badge",
              "animationIn": {
                "preset": "zoomIn",
                "duration": "0.5s",
                "easing": "easeOut"
              },
              "style": {
                "backgroundColor": "#1e293b",
                "padding": "8px 20px",
                "borderRadius": "9999px",
                "border": "1px solid #334155"
              },
              "children": [
                {
                  "tag": "text",
                  "content": "J2V ENGINE",
                  "style": {
                    "fontSize": "16px",
                    "fontWeight": 700,
                    "color": "#38bdf8",
                    "letterSpacing": 2
                  }
                }
              ]
            },
            {
              "tag": "text",
              "id": "headline",
              "content": "Native JSON-to-Video in Rust",
              "animationIn": {
                "preset": "fadeInUp",
                "duration": "0.8s",
                "delay": "0.2s",
                "distance": 40.0,
                "easing": "easeOutCubic"
              },
              "style": {
                "fontSize": "64px",
                "fontWeight": 800,
                "color": "#ffffff",
                "textAlign": "center"
              }
            },
            {
              "tag": "text",
              "id": "subtitle",
              "content": "Ultra-fast headless Skia rendering without Chromium",
              "animationIn": {
                "preset": "fadeIn",
                "duration": "0.8s",
                "delay": "0.6s",
                "easing": "easeOut"
              },
              "style": {
                "fontSize": "26px",
                "fontWeight": 400,
                "color": "#94a3b8",
                "textAlign": "center"
              }
            }
          ]
        }
      ]
    }
  ]
}
```

### Key Elements to Note:
1. **`animationIn.preset`**: Directs the entrance motion. Here we used `zoomIn`, `fadeInUp`, and `fadeIn`.
2. **`delay`**: Offsets the animation start relative to the node's activation time, allowing sequential visual reveals.
3. **Flexbox Layout**: Just like modern web CSS, `display: "flex"`, `flexDirection: "column"`, and `gap` position children automatically using the integrated Taffy layout engine.

---

## Step 4: Validate Your Project

Before rendering, always run `j2v validate` to verify the schema, layout constraints, timing syntax, and style properties:

```bash
j2v validate project.json
```

If validation succeeds, you will see a confirmation summary:
```text
✓ Project validation passed: project.json
  Scenes: 1, Total nodes: 5
```

> [!TIP]
> When building automated AI pipelines or scripts, add the `--json` flag:
> ```bash
> j2v validate project.json --json
> ```
> This emits structured JSON diagnostics containing line numbers and RFC 6902 JSON Pointer paths for any errors or warnings.

---

## Step 5: Inspect the Project Timeline

To inspect durations, calculated frame counts, and active node intervals without rasterizing any pixels, run:

```bash
j2v duration project.json
```

Output:
```text
Project Duration Summary:
  Total Duration: 4.00s (120 frames @ 30 fps)
  Scenes:
    1. [scene-intro] 4.00s (head: 0.00s, tail: 4.00s)
```

You can also run `j2v inspect` to view the resolved Directed Acyclic Graph (DAG) of the timeline:
```bash
j2v inspect project.json
```

---

## Step 6: Preview Keyframes and Filmstrips

Rendering full video files during rapid design iterations can be slow. J2V allows you to instantly render individual frames or multi-frame contact sheets in milliseconds.

### A. Extract a Single Keyframe

Render a single PNG snapshot at `1.5s` (when all animations have completed their entrance):

```bash
j2v frame project.json --time 1.5s -o preview.png
```

Open `preview.png` in your image viewer to verify colors, typography, and positioning.

### B. Generate a Contact Sheet Filmstrip

To verify animation progressions over time, generate an evenly sampled filmstrip:

```bash
j2v strip project.json -n 6 -c 3 -o filmstrip.png
```

- `-n 6`: Samples 6 frames across the entire 4-second timeline.
- `-c 3`: Arranges the sampled frames into a 3-column grid.

This lets you visually inspect the entrance of each element across time on a single image.

---

## Step 7: Render Your MP4 Video

Now that the layout and animations look great, render the final MP4 video:

```bash
j2v render project.json -o output.mp4
```

J2V launches multi-threaded Skia render workers, rasters frames in parallel directly to planar YUV 4:2:0 memory buffers, and streams them into FFmpeg without writing temporary image files to disk.

### Rendering Options

You can customize the render process with flags:

```bash
# Render with maximum CPU compression speed
j2v render project.json -o output.mp4 --preset ultrafast

# Render with higher visual quality (lower CRF = higher quality, default is 18)
j2v render project.json -o output.mp4 --crf 14

# Probe and use hardware GPU acceleration (NVENC, QSV, AMF, or VideoToolbox)
j2v render project.json -o output.mp4 --encoder auto
```

---

## What You Learned

Congratulations! You have completed your first J2V video. You learned how to:
1. Define a declarative project with meta settings, scenes, and nodes.
2. Structure layouts with Flexbox and apply entrance animations (`fadeInUp`, `zoomIn`).
3. Validate and inspect project files using `j2v validate`, `j2v duration`, and `j2v inspect`.
4. Rapidly preview individual frames (`j2v frame`) and filmstrips (`j2v strip`).
5. Render a final broadcast-quality MP4 video with `j2v render`.

---

## Next Steps

- **[Tutorial 2: Adding Voice Narration & Speech Sync](02-narration-and-sync.md)**: Learn how to add neural Text-to-Speech narration and anchor visual elements dynamically to speech milestones.
- **[Tutorial 3: Components and Templates](03-components-and-templates.md)**: Learn how to build reusable design components with props and slots.
