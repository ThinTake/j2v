# Tutorial 2: Adding Voice Narration & Speech Sync

In traditional video editors and script-based frameworks, synchronizing visual animations with speech requires calculating absolute timestamps (e.g., "start at 2.45s, end at 6.12s"). The moment the narration text changes, the speaker changes, or speech speed varies, every downstream timestamp breaks.

J2V eliminates this friction by treating speech narration as a **first-class timeline anchor**. In this tutorial, you will add neural Text-to-Speech (TTS) narration to a video and synchronize visual cards, titles, and audio waveforms to speech events dynamically.

---

## What You Will Build

You will create a dynamic product showcase scene where:
1. A `'narrator'` node speaks a script with a natural speaking voice.
2. An informative title card appears right as the speaker starts speaking (`narrator_id@start`).
3. An animated code card slides in at speech midpoint (`narrator_id@50%`).
4. An audio waveform visualizer pulses dynamically in real time to the voice audio.
5. All visual elements automatically stay on screen until narration concludes (`until:narrator_id@end`).

---

## Prerequisites

- Completed [Tutorial 1: Getting Started](01-getting-started.md).
- Access to a TTS service (such as Supertonic 3 local daemon or Sarvam AI cloud API), or offline duration estimation mode.

---

## Step 1: Discover Available Voices

Each narrator pins an explicit `model="service:model"`; `j2v voices` shows the valid pairs from your merged config catalog (built-in Sarvam + Supertonic-local when you configure nothing):

```bash
# List all English voices
j2v voices --language en

# List Hindi voices
j2v voices --language hi-IN

# Filter by service, model, gender
j2v voices --service sarvam --model bulbul:v4-flash --gender female

# Machine-readable (includes service, model, kind per voice)
j2v voices --language en --json
```

---

## Step 2: Configure TTS in `project.json`

At the root of your `project.json`, define the `tts` services catalog plus defaults. Narrator nodes with no `model`/`voice` use `defaultModel`/`defaultVoice`:

```json
{
  "version": "1.0",
  "meta": {
    "title": "Speech Synchronized Video",
    "width": 1920,
    "height": 1080,
    "fps": 30,
    "background": "#0b0f19"
  },
  "tts": {
    "defaultModel": "supertonic-local:supertonic-3",
    "defaultVoice": "M1",
    "services": {
      "sarvam": {
        "kind": "sarvam",
        "apiKeyEnv": "SARVAM_API_KEY",
        "defaultModel": "bulbul:v4-flash"
      },
      "supertonic-local": {
        "kind": "openaiCompatible",
        "baseUrl": "http://127.0.0.1:7788/v1"
      }
    }
  },
  "scenes": []
}
```

> [!NOTE]
> If a remote TTS server or API key is not configured, J2V automatically falls back to an offline conversational reading pace estimator (~150 words per minute / 2.5 words per second). Your timeline calculations and visual sync will remain 100% functional.

---

## Step 3: Add the `narrator` Node

Add your first scene with a `narrator` node. Note that `narrator` nodes are invisible audio timeline anchors:

```json
{
  "id": "scene-narration",
  "background": "#0b0f19",
  "nodes": [
    {
      "tag": "narrator",
      "id": "intro-voice",
      "start": "0.5s",
      "attrs": {
        "text": "Welcome to J2V. Notice how the visual elements in this scene trigger and conclude dynamically based on when I speak.",
        "lang": "en",
        "model": "supertonic-local:supertonic-3",
        "voice": "M1",
        "pace": 1.0,
        "volume": 1.0
      }
    }
  ]
}
```

### Explaining Narrator Attributes:
- **`text`**: The spoken script.
- **`model`**: Strict `"service:model"` (e.g. `"sarvam:bulbul:v4-flash"`). Omit to use `tts.defaultModel`.
- **`lang`**: The BCP-47 language tag (e.g., `"en"`, `"hi-IN"`). Forwarded to the provider; used for voice validation.
- **`voice`**: Chosen voice ID within the model (e.g., `"M1"`). Omit to use the model/global default voice.
- **`pace`**: Speech rate multiplier (e.g., `1.0` is standard speed, `1.2` is 20% faster, `0.9` is slightly slower).
- **`volume`**: Audio volume multiplier from `0.0` (mute) to `1.0` (full volume).

---

## Step 4: Anchor Visual Elements to Speech Milestones

Now, add visual elements that reference `intro-voice` using J2V's relative timeline grammar:

```
<node_id>@<anchor> [+- offset]
```

Where `<anchor>` can be:
- `@start`: The exact timestamp when speech begins.
- `@end`: The exact timestamp when speech finishes.
- `@<percentage>%`: A milestone during speech (e.g. `@50%`).

### Dynamic Duration Bounds:
To keep an element visible for the duration of the speech without calculating seconds, use:
```
"duration": "until:intro-voice@end"
```

Let's assemble the complete `project.json`:

```json
{
  "version": "1.0",
  "meta": {
    "title": "Speech Synchronized Video",
    "width": 1920,
    "height": 1080,
    "fps": 30,
    "background": "#0b0f19"
  },
  "tts": {
    "defaultModel": "supertonic-local:supertonic-3",
    "defaultVoice": "M1"
  },
  "scenes": [
    {
      "id": "scene-narration",
      "background": "#0b0f19",
      "nodes": [
        {
          "tag": "narrator",
          "id": "intro-voice",
          "start": "0.5s",
          "attrs": {
            "text": "Welcome to J2V. Notice how the visual elements in this scene trigger and conclude dynamically based on when I speak.",
            "lang": "en",
            "model": "supertonic-local:supertonic-3",
            "voice": "M1",
            "pace": 1.0,
            "volume": 1.0
          }
        },
        {
          "tag": "text",
          "id": "header-title",
          "triggerBy": "intro-voice@start",
          "duration": "until:intro-voice@end",
          "content": "DYNAMIC SPEECH SYNCHRONIZATION",
          "animationIn": {
            "preset": "fadeInDown",
            "duration": "0.6s"
          },
          "style": {
            "left": "100px",
            "top": "100px",
            "fontSize": "32px",
            "fontWeight": 700,
            "color": "#38bdf8",
            "letterSpacing": 2
          }
        },
        {
          "tag": "callout",
          "id": "speech-card",
          "triggerBy": "intro-voice@start + 0.3s",
          "duration": "until:intro-voice@end",
          "animationIn": {
            "preset": "fadeInUp",
            "duration": "0.6s"
          },
          "attrs": {
            "title": "Active Narration",
            "message": "Voice: M1 (Supertonic 3) | Pace: 1.0x",
            "preset": "info",
            "variant": "glass"
          },
          "style": {
            "left": "100px",
            "top": "180px",
            "width": "850px"
          }
        },
        {
          "tag": "rich-code",
          "id": "midpoint-code-block",
          "triggerBy": "intro-voice@50%",
          "duration": "until:intro-voice@end",
          "animationIn": {
            "preset": "zoomIn",
            "duration": "0.6s"
          },
          "attrs": {
            "showFrame": true,
            "lang": "json",
            "theme": "tokyo-night",
            "code": "{\n  \"triggerBy\": \"intro-voice@50%\",\n  \"duration\": \"until:intro-voice@end\"\n}"
          },
          "style": {
            "left": "100px",
            "top": "380px",
            "width": "850px",
            "height": "260px"
          }
        },
        {
          "tag": "waveform",
          "id": "live-waveform",
          "triggerBy": "intro-voice@start",
          "duration": "until:intro-voice@end",
          "attrs": {
            "audioId": "intro-voice",
            "mode": "bars",
            "bars": 48,
            "gap": 6,
            "radius": 4,
            "mirror": true,
            "gradient": ["#38bdf8", "#818cf8", "#c084fc"]
          },
          "style": {
            "left": "100px",
            "top": "680px",
            "width": "850px",
            "height": "160px"
          }
        }
      ]
    }
  ]
}
```

---

## Step 5: Inspect and Preview the Synchronized Timeline

Save the file as `narration-demo.json`. Let's inspect how the timeline engine solved the DAG:

```bash
j2v inspect narration-demo.json
```

Notice how `j2v` solved `intro-voice`'s duration, then automatically computed the exact global timestamps for `header-title`, `speech-card`, `midpoint-code-block`, and `live-waveform`.

### Extract Keyframe at Midpoint

To see the scene right when the code card appears, query a frame using relative time:

```bash
j2v frame narration-demo.json -t "intro-voice@50%" -o speech-midpoint.png
```

Open `speech-midpoint.png`: you will see the header title, callout card, code card, and waveform bars captured at that exact spoken syllable!

---

## Step 6: Render Full Video with Master Audio

Render the project into an MP4 video with synced audio:

```bash
j2v render narration-demo.json -o narration-demo.mp4
```

During rendering:
1. J2V retrieves the voice track (using disk-cached WAVs to avoid redundant TTS network requests).
2. It resamples the audio to 48,000 Hz stereo using Rubato FFT sinc resamplers.
3. The parallel Skia engine renders video frames in sync.
4. FFmpeg muxes the pristine audio and video into `narration-demo.mp4`.

---

## The Power of Declarative Speech Anchors

Now test the real superpower of J2V:
1. Edit `attrs.text` in `narration-demo.json` to make the script twice as long, or change `attrs.pace` from `1.0` to `1.3`.
2. Run `j2v duration narration-demo.json`.
3. Notice that the entire video duration, the scene length, the waveform duration, and the appearance of the midpoint code block all automatically adjusted without editing a single timestamp!

---

## Next Steps

- **[Tutorial 3: Components and Templates](03-components-and-templates.md)**: Encapsulate UI elements into reusable templates with slot routing.
- **[How-To: Project Audio and Background Music](../how-to/project-level-audio-and-music.md)**: Add background music and mix sound effects alongside narration.
