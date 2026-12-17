use serde_json::{json, Value};

use crate::sfx::SFX_CATALOG;
use crate::validator::{
    KNOWN_ANIMATION_PRESETS, KNOWN_CSS_PROPERTIES, KNOWN_TAGS, KNOWN_TRANSITION_PRESETS,
    KNOWN_EASINGS,
};

/// Returns the consolidated J2V project specification and schema.
/// If `section` is provided ("project", "nodes", "animations", "timeline", "styles"),
/// only that section is returned. Otherwise ("all" or None), the complete specification is returned.
pub fn get_project_spec(section: Option<&str>) -> Value {
    let sec = section.unwrap_or("all").trim().to_ascii_lowercase();

    let project_structure = json!({
        "meta": {
            "title": "string (optional project title)",
            "author": "string (optional author/creator, default: 'ThinTake.in'; embedded into container metadata)",
            "description": "string (optional description/comment, default: 'Created using J2V by ThinTake.in'; embedded into container metadata)",
            "width": "u32 (canvas width in pixels, default: 1920)",
            "height": "u32 (canvas height in pixels, default: 1080)",
            "fps": "u32 (frames per second, default: 30)",
            "background": "string (canvas background color or gradient, e.g. '#0b0f19')",
            "rootFontSize": "number | string (base font size for rem units and root em cascade, e.g. 16 or '16px', default: 16)",
            "rootColor": "string (root text color inherited by text nodes, default: '#ffffff')",
            "tts": "TtsConfig (optional alternate location for TTS configuration)"
        },
        "scenes": [
            {
                "id": "string (unique scene ID required, e.g. 'intro')",
                "duration": "string (scene duration, e.g. '5s', '500ms', 'until:vo@end')",
                "transition": {
                    "preset": "string (cut, fade, dissolve, slideLeft, slideRight, slideUp, slideDown, wipeLeft, wipeRight, wipeUp, wipeDown, diagonalWipe, blinds, pixelate, paintBrush, liquidStreaks, liquidDrops, inkDrop, blockReveal, glitch, pageTurn, zoomIn)",
                    "duration": "string (default: '0.5s')"
                },
                "nodes": "array of visual/audio Node objects rendered in this scene"
            }
        ],
        "overlays": "array of persistent Node objects rendered on top across all scenes",
        "variables": "object mapping key-value strings for ${key} expansion at load time",
        "audio": [
            {
                "src": "string (path to background music / audio track, e.g. 'audio/bgm.mp3')",
                "volume": "number (0.0 to 1.0, default: 1.0)",
                "start": "string (playback start offset, default: '0s')",
                "loop": "boolean (default: false)",
                "ducking": "true (=defaults) or {depth 0..1 (target gain under voice, default 0.2), attack s (fade-down, default 0.4), release s (fade-up, default 0.9)} — music dips while any narrator is active"
            }
        ],
        "tts": {
            "defaultModel": "string strict 'service:model' fallback (e.g. 'supertonic-local:supertonic-3')",
            "defaultVoice": "string (default voice id within the active model)",
            "services": "map serviceId -> { kind ('openaiCompatible' | 'sarvam' | 'elevenlabs'), enabled (default true), displayName, baseUrl, apiKey, apiKeyEnv, timeoutMs, defaultModel, responseFormat ('wav' | 'mp3' | 'pcm', default 'wav'), pcmSampleRate (default 44100), pcmChannels (default 1), sendSpeed (default true), sendLanguage (default true), models[] (each model supports name, displayName, defaultVoice, languages[], voices[], audioTags[]) }",
            "cacheDir": "string (TTS WAV cache folder; unset defaults to the OS cache dir 'j2v/tts' — %LOCALAPPDATA%\\j2v\\tts on Windows, ~/Library/Caches/j2v/tts on macOS, $XDG_CACHE_HOME/j2v/tts on Linux. J2V_TTS_CACHE_DIR env overrides cacheDir; relative paths resolve against the project dir)",
            "noCache": "boolean (default: false)",
            "align": {
                "mode": "string ('auto', 'required', 'off', 'estimate')",
                "provider": "string ('auto', 'http', 'estimate')",
                "endpoint": "string (forced-aligner HTTP endpoint, e.g. 'http://127.0.0.1:7799/align')"
            }
        },
        "templates": "object containing reusable template definitions or fragments",
        "styles": "array of global CSS stylesheet strings compiled at load time"
    });

    let image_project = json!({
        "description": "Static multi-image project. Auto-detected by top-level 'images' (mutually exclusive with 'scenes'); each image lowers to its own single-frame Project and is rasterized natively without FFmpeg.",
        "meta": {
            "title": "string (default: 'j2v_image')",
            "width": "u32 (default canvas width in pixels, default: 1080)",
            "height": "u32 (default canvas height in pixels, default: 1080)",
            "background": "string (color, gradient, or 'transparent', default: '#000000')",
            "format": "png | jpeg (alias: jpg) | webp (default: png)",
            "quality": "u8 (1..=100, default: 92; used by JPEG/WebP encoders)",
            "scale": "f32 (0.1..=4.0, default: 1.0; HiDPI output multiplier)",
            "rootFontSize": "number | string (base font size for rem units, e.g. 16 or '16px', default: 16)",
            "rootColor": "string (root text color inherited by text nodes, default: '#ffffff')",
            "author": "string (optional author/creator metadata)",
            "description": "string (optional description metadata)"
        },
        "images": [
            {
                "id": "string (required, non-empty, unique; used for default output filename <id>.<ext>)",
                "width": "u32 (optional override of meta.width)",
                "height": "u32 (optional override of meta.height)",
                "background": "string (optional override of meta.background; color, gradient, or 'transparent')",
                "format": "png | jpeg | webp (optional override of meta.format)",
                "quality": "u8 (1..=100, optional override of meta.quality)",
                "scale": "f32 (0.1..=4.0, optional override of meta.scale)",
                "output": "string (optional safe relative filename override inside the output directory; validated with join_contained; no '..', absolute, or Windows drive prefixes)",
                "includeOverlays": "boolean (default: true; set false to omit project-level overlays for this image)",
                "at": "string (optional time/frame/percent selector: '1.5s', '500ms', '45f', '50%', '00:02.5'; omit for settled static mode)",
                "duration": "string (optional motion clock duration used only with 'at', default: '5s')",
                "fps": "u32 (optional motion clock fps used only with 'at', default: 30)",
                "nodes": "array of Node objects rendered in this image"
            }
        ],
        "imageReference": {
            "$ref": "string (relative path to an external image JSON file; alias: 'src'; resolved relative to the project file via join_contained)",
            "overrides": ["id", "width", "height", "background", "format", "quality", "scale", "output", "includeOverlays", "at", "duration", "fps"]
        },
        "overlays": "array of persistent Node objects rendered on top of each image unless that image sets includeOverlays: false",
        "variables": "object mapping key-value strings for ${key} expansion at load time",
        "fonts": "array of font family strings or custom font definitions",
        "theme": "theme preset name, {\"$ref\": \"brand.json\"}, or inline theme object",
        "templates": "object containing reusable template definitions or fragments",
        "styles": "string or array of global CSS stylesheet strings compiled at load time",
        "keyframes": "optional top-level @keyframes definitions used by 'at' motion-freeze mode",
        "settledVsAt": {
            "settled": "When 'at' is omitted: start/end/duration/triggerBy/animationIn/animationOut/animations are stripped recursively, each image lowers to one scene with duration '60s' at fps 1, and every stateful node renders at its 100% settled state without frame baking.",
            "at": "When 'at' is set: timing, animations, @keyframes, onFrame, and ={{ }} expressions are preserved; the motion clock uses image duration (default '5s') and fps (default 30), baking only up to the selected moment.",
            "videoOnlyRootFields": ["audio", "tts", "outro", "autoSfx"],
            "videoOnlyTags": ["narrator", "audio", "captions", "presenter"]
        }
    });

    let mut nodes = json!({
        "totalCount": KNOWN_TAGS.len(),
        "categories": {
            "typography": ["h1", "h2", "h3", "h4", "h5", "h6", "p", "span", "text", "strong", "em"],
            "layout": ["div", "flex", "grid", "row", "ul", "ol", "li", "hr", "menu"],
            "sectioning": ["body", "header", "footer", "main", "section", "article", "aside", "nav", "hgroup", "search", "address"],
            "blockText": ["blockquote", "figure", "figcaption", "dl", "dt", "dd", "pre"],
            "inlineText": ["a", "abbr", "b", "bdi", "bdo", "br", "cite", "code", "data", "dfn", "i", "kbd", "mark", "q", "s", "samp", "small", "sub", "sup", "time", "u", "var", "wbr", "del", "ins"],
            "formChrome": ["label", "button", "fieldset", "legend", "form", "meter", "details", "summary", "dialog"],
            "media": ["video", "img", "audio", "waveform", "chart", "kpi"],
            "code": ["rich-code", "terminal"],
            "dataGraphics": ["counter", "progress", "qrcode", "math", "typst", "3d", "lottie", "svg", "shape", "particles", "icon", "diagram", "flow"],
            "tables": ["table", "thead", "tbody", "tfoot", "caption", "colgroup", "col", "tr", "th", "td"],
            "specialized": ["narrator", "captions", "cursor", "ticker", "callout", "compare", "presenter"]
        },
        "allTags": KNOWN_TAGS,
        "keyAttributes": {
            "img": {
                "required": ["attrs.src"],
                "common": ["attrs.fit ('contain' | 'cover' | 'fill')", "attrs.width", "attrs.height"]
            },
            "video": {
                "required": ["attrs.src"],
                "common": ["attrs.playbackRate", "attrs.volume", "attrs.loop", "attrs.fit"]
            },
            "audio": {
                "required": ["attrs.src (file) or attrs.sfx (procedural)"],
                "common": ["attrs.sfx (see sfxCatalog: click, pop, tick, typing, whoosh, chime, success, error, thud, shutter, swoosh, ding, riser, notification, keypress)", "attrs.volume", "attrs.pan", "attrs.loop", "attrs.pitch (sfx frequency multiplier 0.25..4)", "attrs.seed", "attrs.cps (typing ticks/sec)", "attrs.syncTo (typing target node id)", "attrs.humanize", "attrs.duration (sfx length override)", "attrs.ducking"]
            },
            "narrator": {
                "required": ["attrs.text (for TTS speech; omit attrs.src — supports inline [tag] audio tags on models that declare audioTags) OR attrs.src (prerecorded audio file ONLY; setting src bypasses TTS)"],
                "common": ["attrs.model strict 'service:model' (e.g. 'sarvam:bulbul:v4-flash'; falls back to tts.defaultModel)", "attrs.voice", "attrs.speechDuration (explicit speech length override)", "attrs.pace (0.1 - 5.0, 1.0 is normal)", "attrs.pitch (-1.0 - 1.0, sarvam only)", "attrs.lang (e.g. 'en', 'hi')"],
                "notes": "For TTS narration, set text + model/voice and NEVER set attrs.src (setting src disables TTS synthesis). preview_voice is only for auditioning voice/language selection — do NOT copy its preview WAV path into attrs.src. Generated TTS WAVs persist in <project_dir>/assets/tts/<nodeId>-hash_<hash>.wav and unused files are pruned on render."
            },
            "rich-code": {
                "required": ["attrs.code or node content"],
                "common": ["attrs.lang (e.g. 'rust', 'json', 'python')", "attrs.theme ('dracula', 'github-dark', etc.)", "attrs.codeSteps", "attrs.highlightLines"]
            },
            "terminal": {
                "required": ["attrs.commands (array of {cmd, output}) or attrs.src (.cast URL) or attrs.events"],
                "common": ["attrs.theme"]
            },
            "qrcode": {
                "required": ["attrs.text, attrs.value, or node content"],
                "common": ["attrs.color", "attrs.backgroundColor", "attrs.errorCorrection ('L', 'M', 'Q', 'H')"]
            },
            "math": {
                "required": ["attrs.math, attrs.formula, attrs.code, node content, or attrs.mathStates"],
                "common": ["attrs.mathStates (array of LaTeX equations)", "attrs.mathState (fractional zero-based state selector)", "attrs.mathTransition ('morph' | 'crossfade' | 'slide' | 'none')", "attrs.display (boolean; default true)"],
                "notes": "Native RaTeX/KaTeX LaTeX rendering. Use '\\frac{a}{b}', '\\sqrt{x}', '\\sum', '\\int', '\\alpha', etc. Animate attrs.mathState with property animations or frame expressions to morph between equations."
            },
            "chart": {
                "required": ["attrs.data (array of { label, value, color })"],
                "common": ["attrs.chartType ('bar', 'line', 'pie', 'donut')", "attrs.drawDuration (animation length, e.g. '2s')"]
            },
            "counter": {
                "required": ["attrs.from", "attrs.to"],
                "common": ["attrs.rollDuration (count-up animation length)", "attrs.formatter (e.g. '$%d', '%d%%', '%.2f')"]
            },
            "progress": {
                "required": ["attrs.to or attrs.value"],
                "common": ["attrs.mode ('linear', 'circular', 'segmented')", "attrs.fillDuration (fill animation length)"]
            },
            "icon": {
                "required": ["attrs.name (e.g. 'terminal'); attrs.set defaults to 'lucide'"],
                "common": ["attrs.set ('lucide' | 'tabler' | 'simple' | 'material')", "attrs.variant (tabler: 'outline'|'filled'; material: 'outlined'|'rounded'|'sharp')", "attrs.size (e.g. 24)", "attrs.color ('#hex', '${var}', or 'brand' for Simple Icons)", "attrs.strokeWidth", "attrs.draw / attrs.step / attrs.progress (SVG reveal)"]
            },
            "svg": {
                "required": ["attrs.src (file/URL/data URI) or node content (inline SVG XML)"],
                "common": [
                    "attrs.smil (boolean, default true; false disables SMIL animations)",
                    "attrs.speed (number, default 1.0; SMIL playback multiplier)",
                    "attrs.timeOffset (number, default 0.0; seconds offset added to SMIL clock)",
                    "attrs.time / attrs.seek (number, explicit SMIL timestamp override in seconds)",
                    "attrs.step / attrs.progress / attrs.reveal ('cut' | 'fade')",
                    "attrs.draw / attrs.drawIds / attrs.visibleIds / attrs.highlightIds / attrs.dimOpacity"
                ],
                "notes": "Supports static SVG 1.1/2.0 plus declarative SVG SMIL elements (<animate>, <set>, <animateColor>, <animateTransform>, <animateMotion>) driven by local_time or attrs.time."
            },
            "diagram": {
                "required": ["attrs.nodes (array of { id, label, sublabel?, badge?, icon?, color?, start?, duration? })"],
                "common": [
                    "attrs.layout ('layered' | 'stack' | 'sequence' | 'waterfall' | 'mindmap' | 'radial', default 'layered')",
                    "attrs.edges (array of { from, to, label?, dashed?, color? })",
                    "attrs.groups (array of { label, nodes[], color? } for stack brackets)",
                    "attrs.steps (array of { at, reveal?, highlight? })",
                    "attrs.direction ('LR' | 'TB' | 'BT' | 'bilateral' | 'radial', default 'LR')",
                    "attrs.nodeGap (number, default 48)",
                    "attrs.layerGap (number, default 96)",
                    "attrs.edgeStyle ('curved' | 'orthogonal' | 'straight', default 'curved')",
                    "attrs.theme ('card' | 'minimal' | 'pill', default 'card')",
                    "attrs.unit (waterfall axis unit, default 'ms') / attrs.totalDuration"
                ],
                "notes": "Alias tag: 'flow'. Supports layered graphs, OSI stacks, sequence diagrams, latency waterfalls, and bilateral/radial mindmaps. Sub-nodes and edges are addressable via '#id:nodeId' and '#id:from->to'."
            },
            "table": {
                "structure": "Direct children must be <tr>, <thead>, <tbody>, <tfoot>, <caption>, <colgroup>, or <col>. Column spans use 'attrs.colspan' on <th> or <td> cells."
            },
            "a": {
                "common": ["attrs.href (non-interactive in rendered video; UA link color/underline)"]
            },
            "abbr": {
                "common": ["attrs.title (when present, UA dotted underline)"]
            },
            "bdo": {
                "common": ["attrs.dir ('ltr' | 'rtl'; sets style.direction when unset, plus Unicode bidi override controls in IFC runs)"]
            },
            "time": {
                "common": ["attrs.datetime"]
            },
            "data": {
                "common": ["attrs.value"]
            },
            "del": {
                "common": ["attrs.cite", "attrs.datetime"]
            },
            "ins": {
                "common": ["attrs.cite", "attrs.datetime"]
            },
            "button": {
                "common": ["attrs.disabled (truthy dims to 0.5 opacity)", "attrs.type ('button' | 'submit' | 'reset'; visual only)", "content or child nodes as the label"]
            },
            "meter": {
                "common": ["attrs.value (default 0; animatable via property animations on attrs.value)", "attrs.min (default 0)", "attrs.max (default 1)", "attrs.low", "attrs.high", "attrs.optimum (default (min+max)/2; band color: optimum #22c55e, one band away #f59e0b, two bands away #ef4444)"]
            },
            "details": {
                "common": ["attrs.open (truthy shows all children; closed shows only <summary> with a collapsed triangle)"]
            },
            "summary": {
                "common": ["child of <details>; triangle reflects the parent <details> open state"]
            },
            "dialog": {
                "common": ["attrs.open (truthy renders the modal box; closed behaves like display:none)"]
            },
            "fieldset": {
                "common": ["first <legend> child straddles the top border (border is cut behind it)"]
            },
            "legend": {
                "common": ["first child of <fieldset>"]
            },
            "label": {
                "common": ["attrs.for (visual association only in rendered video)"]
            },
            "form": {
                "common": ["semantic block container for form chrome"]
            }
        }
    });

    // HTML Phase 4 form controls are inserted after the macro above: the
    // `nodes` object is large enough that more inline entries exceed the
    // `json!` recursion limit.
    if let Some(categories) = nodes.get_mut("categories").and_then(|v| v.as_object_mut()) {
        categories.insert(
            "formControls".to_string(),
            json!(["input", "textarea", "select", "option", "optgroup", "output"]),
        );
    }
    if let Some(attrs) = nodes.get_mut("keyAttributes").and_then(|v| v.as_object_mut()) {
        attrs.insert(
            "input".to_string(),
            json!({
                "common": ["attrs.type (case-insensitive, default 'text': 'text'|'email'|'url'|'search'|'number'|'tel'|'date'|'password'|'checkbox'|'radio'|'range'|'color'|'button'|'submit'|'reset'|'hidden'; each type has its own intrinsic size, 'hidden' is 0x0 and renders nothing)", "attrs.value (animatable via property animations; masked as • bullets for type=password)", "attrs.placeholder (muted text shown when value is empty)", "attrs.checked (truthy: filled checkbox / dotted radio)", "attrs.min / attrs.max (range slider bounds, defaults 0 / 100)", "attrs.disabled (truthy dims the control to 0.5 opacity)"]
            }),
        );
        attrs.insert(
            "textarea".to_string(),
            json!({
                "common": ["node content or attrs.value (or muted attrs.placeholder when both empty)", "attrs.rows / attrs.cols (adjust the default 220x80 intrinsic size when style width/height are unset)", "attrs.disabled (truthy dims to 0.5 opacity)"]
            }),
        );
        attrs.insert(
            "select".to_string(),
            json!({
                "common": ["dropdown box displaying the first <option> with truthy attrs.selected, else the <option> matching attrs.value, else the first <option> (searching inside <optgroup> children too)", "attrs.value", "attrs.disabled (truthy dims to 0.5 opacity)", "child <option>/<optgroup> nodes are data carriers consumed by <select>, never painted as separate boxes"]
            }),
        );
        attrs.insert(
            "option".to_string(),
            json!({
                "common": ["attrs.value (option value matched against select attrs.value)", "attrs.selected (truthy marks this option as the displayed one)", "content, attrs.label, or attrs.value as the display text"]
            }),
        );
        attrs.insert(
            "optgroup".to_string(),
            json!({
                "common": ["attrs.label (group label)", "child <option> nodes are searched recursively by the parent <select>"]
            }),
        );
        attrs.insert(
            "output".to_string(),
            json!({
                "common": ["node content or attrs.value as inline result text (inline-level, flows in IFC runs)"]
            }),
        );
    }

    let animations = json!({
        "presets": KNOWN_ANIMATION_PRESETS,
        "sceneTransitions": KNOWN_TRANSITION_PRESETS,
        "easings": KNOWN_EASINGS,
        "easingsFunctional": {
            "spring": "spring(stiffness: 120, damping: 14) or spring(120, 14, 1) or spring(120, 14, 1, 2.5); aliases k/c/m/v, separators , or ;, e.g. spring(k=220; c=10)",
            "springPresets": ["springSoft (120, 20, 1)", "springSnappy (220, 14, 1)", "springBouncy (220, 10, 1)", "springMolasses (60, 18, 1)"],
            "cubicBezier": "cubic-bezier(x1, y1, x2, y2)",
            "steps": "steps(n[, start|end])"
        },
        "springSemantics": "A spring easing fills the animation's duration; it does not have an independent duration. duration controls wall-clock speed; stiffness/damping/mass control shape. evaluate(0)=0 and evaluate(1)=1 exactly."
    });

    let timeline_syntax = json!({
        "timeUnits": ["seconds ('1.5s', '12s')", "milliseconds ('500ms')", "frames ('45f')", "timecode ('01:23.45')", "percentage ('50%')"],
        "relativeAnchors": [
            "nodeId@start + 0.3s (starts 0.3s after nodeId starts)",
            "nodeId@end (starts when nodeId ends)",
            "nodeId@50% (starts halfway through nodeId lifecycle)",
            "narratorId@word:3 (starts at the exact timestamp of the 4th spoken word via forced aligner)"
        ],
        "dynamicDuration": "until:targetNode@start|1.5s (calculates node duration until targetNode starts, clamped to at least 1.5s)",
        "triggerBy": "Explicit speech sync or trigger anchor on nodes, e.g. 'vo@start + 0.8s'"
    });

    let styles = json!({
        "totalSupportedProperties": KNOWN_CSS_PROPERTIES.len(),
        "commonLayoutProperties": [
            "display", "flexDirection", "justifyContent", "alignItems", "gap", "columnGap", "rowGap",
            "width", "height", "minWidth", "minHeight", "maxWidth", "maxHeight",
            "padding", "paddingTop", "paddingBottom", "paddingLeft", "paddingRight",
            "margin", "marginTop", "marginBottom", "marginLeft", "marginRight",
            "position", "top", "bottom", "left", "right", "zIndex",
            "overflow", "border", "borderRadius", "boxShadow"
        ],
        "commonTypographyProperties": [
            "fontFamily", "fontSize", "fontWeight", "fontStyle", "color", "textAlign",
            "lineHeight", "letterSpacing", "textTransform", "textDecoration", "whiteSpace"
        ],
        "supportedUnits": ["px (or numeric literal)", "%", "em", "rem", "vh", "vw", "vmin", "vmax"]
    });

    let sfx_catalog: Value = Value::Array(
        SFX_CATALOG
            .iter()
            .map(|info| {
                json!({
                    "name": info.name,
                    "aliases": info.aliases,
                    "description": info.description,
                    "defaultDuration": info.default_duration,
                    "tags": info.tags,
                })
            })
            .collect(),
    );

    match sec.as_str() {
        "project" | "projectstructure" => json!({ "projectStructure": project_structure }),
        "image" | "imageproject" => json!({ "imageProject": image_project }),
        "nodes" => json!({ "nodes": nodes }),
        "animations" => json!({ "animations": animations }),
        "timeline" | "timelinesyntax" => json!({ "timelineSyntax": timeline_syntax }),
        "styles" => json!({ "styles": styles }),
        "sfx" | "sfxcatalog" => json!({ "sfxCatalog": sfx_catalog }),
        _ => json!({
            "version": env!("CARGO_PKG_VERSION"),
            "projectStructure": project_structure,
            "imageProject": image_project,
            "nodes": nodes,
            "animations": animations,
            "timelineSyntax": timeline_syntax,
            "styles": styles,
            "sfxCatalog": sfx_catalog
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_get_project_spec_all() {
        let spec = get_project_spec(None);
        assert!(spec.get("projectStructure").is_some());
        assert!(spec.get("nodes").is_some());
        assert!(spec.get("animations").is_some());
        assert!(spec.get("timelineSyntax").is_some());
        assert!(spec.get("styles").is_some());

        let proj = spec.get("projectStructure").unwrap();
        assert!(proj["meta"].get("author").is_some());
        assert!(proj["meta"].get("description").is_some());
        assert!(proj["meta"].get("rootFontSize").is_some());
        assert!(proj["meta"].get("rootColor").is_some());

        let nodes = spec.get("nodes").unwrap();
        assert_eq!(nodes["totalCount"], KNOWN_TAGS.len());

        let anims = spec.get("animations").unwrap();
        assert_eq!(anims["presets"].as_array().unwrap().len(), KNOWN_ANIMATION_PRESETS.len());
        assert_eq!(anims["sceneTransitions"].as_array().unwrap().len(), KNOWN_TRANSITION_PRESETS.len());
    }

    #[test]
    fn test_get_project_spec_section_filter() {
        let nodes_spec = get_project_spec(Some("nodes"));
        assert!(nodes_spec.get("nodes").is_some());
        assert!(nodes_spec.get("projectStructure").is_none());

        let anim_spec = get_project_spec(Some("animations"));
        assert!(anim_spec.get("animations").is_some());
        assert!(anim_spec.get("nodes").is_none());
    }
}
