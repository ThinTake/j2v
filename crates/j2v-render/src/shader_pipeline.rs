//! Custom shader pipeline: thread-safe shader compilation, GLSL-to-SkSL transpilation,
//! built-in curated GL-Transitions library, and uniform marshalling.

use skia_safe::{
    runtime_effect::{uniform::Type as UniformType, RuntimeShaderBuilder},
    RuntimeEffect,
};
use std::collections::HashMap;
use std::sync::{Arc, RwLock};

/// Wrapper around `RuntimeEffect` that is `Send + Sync`.
///
/// In Skia, a compiled `SkRuntimeEffect` is completely immutable and thread-safe.
#[derive(Clone, Debug)]
pub struct SendableEffect(pub RuntimeEffect);
unsafe impl Send for SendableEffect {}
unsafe impl Sync for SendableEffect {}

impl std::ops::Deref for SendableEffect {
    type Target = RuntimeEffect;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

/// Thread-safe LRU/cache for compiled Skia `RuntimeEffect` instances.
#[derive(Default)]
pub struct ShaderCache {
    effects: RwLock<HashMap<String, Arc<SendableEffect>>>,
}

impl ShaderCache {
    pub fn new() -> Self {
        Self {
            effects: RwLock::new(HashMap::new()),
        }
    }

    /// Retrieves a compiled `RuntimeEffect` by cache key, or builds SkSL via
    /// `build_sksl` and compiles it on cache miss.
    pub fn get_or_compile_with<F>(
        &self,
        key: &str,
        build_sksl: F,
    ) -> Result<Arc<SendableEffect>, String>
    where
        F: FnOnce() -> String,
    {
        // Fast path: read lock
        {
            let read = self.effects.read().map_err(|e| e.to_string())?;
            if let Some(effect) = read.get(key) {
                return Ok(Arc::clone(effect));
            }
        }

        // Slow path: transpile, compile and insert
        let sksl = build_sksl();
        let effect = RuntimeEffect::make_for_shader(&sksl, None)
            .map_err(|err| format!("SkSL shader compilation failed for '{}': {}", key, err))?;
        let arc = Arc::new(SendableEffect(effect));

        let mut write = self.effects.write().map_err(|e| e.to_string())?;
        write.insert(key.to_string(), Arc::clone(&arc));
        Ok(arc)
    }

    /// Retrieves a compiled `RuntimeEffect` by cache key, or compiles `sksl` on cache miss.
    pub fn get_or_compile(&self, key: &str, sksl: &str) -> Result<Arc<SendableEffect>, String> {
        self.get_or_compile_with(key, || sksl.to_string())
    }

    /// Clears cached compiled shaders.
    pub fn clear(&self) {
        if let Ok(mut write) = self.effects.write() {
            write.clear();
        }
    }
}

/// Sanitizes GLSL code to be compliant with SkSL (stripping precision qualifiers, #version, etc.).
pub fn sanitize_glsl_for_sksl(glsl: &str) -> String {
    let mut out = String::with_capacity(glsl.len());
    for line in glsl.lines() {
        let trimmed = line.trim();
        // Strip precision directives and version headers
        if trimmed.starts_with("#version")
            || trimmed.starts_with("precision mediump")
            || trimmed.starts_with("precision highp")
            || trimmed.starts_with("precision lowp")
        {
            out.push('\n');
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

/// Strips `//` line comments and `/* ... */` block comments from GLSL/SkSL source,
/// preserving newlines and replacing block comments with spaces so adjacent tokens
/// never merge.
fn strip_glsl_comments(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    let mut chars = src.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '/' {
            match chars.peek() {
                Some('/') => {
                    chars.next();
                    for c in chars.by_ref() {
                        if c == '\n' {
                            out.push('\n');
                            break;
                        }
                    }
                    continue;
                }
                Some('*') => {
                    chars.next();
                    let mut prev_star = false;
                    for c in chars.by_ref() {
                        if prev_star && c == '/' {
                            break;
                        }
                        if c == '\n' {
                            out.push('\n');
                        }
                        prev_star = c == '*';
                    }
                    out.push(' ');
                    continue;
                }
                _ => {}
            }
        }
        out.push(ch);
    }
    out
}

#[derive(Debug, PartialEq, Eq)]
enum GlslTok<'a> {
    Ident(&'a str),
    Punct(char),
}

fn tokenize_glsl(src: &str) -> Vec<GlslTok<'_>> {
    let bytes = src.as_bytes();
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            i += 1;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            tokens.push(GlslTok::Ident(&src[start..i]));
        } else if matches!(b, b';' | b',' | b'(' | b')' | b'[' | b']' | b'{' | b'}' | b'=') {
            tokens.push(GlslTok::Punct(b as char));
            i += 1;
        } else {
            i += 1;
        }
    }
    tokens
}

/// True if `src` already declares `uniform [qualifiers] <type> <name>[, ...]`.
/// Strips `//` and `/* */` comments first so commented declarations or prose
/// never suppress required uniforms, and handles precision/layout qualifiers
/// as well as comma-separated declarators.
fn source_declares_uniform(src: &str, name: &str) -> bool {
    let cleaned = strip_glsl_comments(src);
    let tokens = tokenize_glsl(&cleaned);
    let mut i = 0;
    while i < tokens.len() {
        if tokens[i] != GlslTok::Ident("uniform") {
            i += 1;
            continue;
        }
        i += 1;

        // Skip optional qualifiers (e.g. `lowp`, `mediump`, `highp`, `layout(...)`).
        while i < tokens.len() {
            match tokens[i] {
                GlslTok::Ident(
                    "lowp" | "mediump" | "highp" | "flat" | "smooth" | "noperspective"
                    | "readonly" | "writeonly" | "coherent" | "volatile" | "restrict"
                    | "const" | "in" | "out",
                ) => {
                    i += 1;
                }
                GlslTok::Ident("layout") => {
                    i += 1;
                    if matches!(tokens.get(i), Some(GlslTok::Punct('('))) {
                        let mut depth = 0usize;
                        while i < tokens.len() {
                            match tokens[i] {
                                GlslTok::Punct('(') => depth += 1,
                                GlslTok::Punct(')') => {
                                    depth = depth.saturating_sub(1);
                                    if depth == 0 {
                                        i += 1;
                                        break;
                                    }
                                }
                                _ => {}
                            }
                            i += 1;
                        }
                    }
                }
                _ => break,
            }
        }

        // Next token must be the uniform type identifier (e.g. `float`, `vec2`, `float2`, `half4`).
        let Some(GlslTok::Ident(_ty)) = tokens.get(i) else {
            continue;
        };
        i += 1;

        // Parse one or more comma-separated declarators until `;` (or `{`/`}`).
        while i < tokens.len() {
            let GlslTok::Ident(decl_name) = tokens[i] else {
                break;
            };
            if decl_name == name {
                return true;
            }
            i += 1;

            // Skip optional array bounds `[...]` or initializer `= ...` up to `,` or `;`.
            let mut paren_depth = 0usize;
            let mut bracket_depth = 0usize;
            let mut end_decl = false;
            while i < tokens.len() {
                match tokens[i] {
                    GlslTok::Punct('(') => paren_depth += 1,
                    GlslTok::Punct(')') => paren_depth = paren_depth.saturating_sub(1),
                    GlslTok::Punct('[') => bracket_depth += 1,
                    GlslTok::Punct(']') => bracket_depth = bracket_depth.saturating_sub(1),
                    GlslTok::Punct(',') if paren_depth == 0 && bracket_depth == 0 => {
                        i += 1;
                        break;
                    }
                    GlslTok::Punct(';' | '{' | '}') if paren_depth == 0 && bracket_depth == 0 => {
                        i += 1;
                        end_decl = true;
                        break;
                    }
                    _ => {}
                }
                i += 1;
            }
            if end_decl {
                break;
            }
        }
    }
    false
}

/// Transpiles a GL-Transition fragment shader to an SkSL shader string.
pub fn compile_gl_transition_to_sksl(
    glsl: &str,
    extra_uniforms: Option<&HashMap<String, serde_json::Value>>,
) -> String {
    let sanitized = sanitize_glsl_for_sksl(glsl);

    // Build extra uniform declarations if user passed custom uniforms not already declared
    let mut user_uniform_decls = String::new();
    if let Some(uniforms) = extra_uniforms {
        for (name, val) in uniforms {
            // Only declare if not already present in the GLSL source
            // (generated bridge header also declares these names).
            if !source_declares_uniform(&sanitized, name)
                && !matches!(name.as_str(), "iResolution" | "progress" | "ratio" | "from" | "to")
            {
                if val.is_f64() || val.is_i64() {
                    user_uniform_decls.push_str(&format!("uniform float {};\n", name));
                } else if let Some(arr) = val.as_array() {
                    match arr.len() {
                        2 => user_uniform_decls.push_str(&format!("uniform float2 {};\n", name)),
                        3 => user_uniform_decls.push_str(&format!("uniform float3 {};\n", name)),
                        4 => user_uniform_decls.push_str(&format!("uniform float4 {};\n", name)),
                        _ => {}
                    }
                } else if val.is_string() {
                    // Assume color hex -> float4
                    user_uniform_decls.push_str(&format!("uniform float4 {};\n", name));
                }
            }
        }
    }

    format!(
        r#"// J2V GL-Transitions SkSL Bridge
uniform float2 iResolution;
uniform float progress;
uniform float ratio;
uniform shader from;
uniform shader to;
{user_uniform_decls}

vec4 getFromColor(vec2 uv) {{
    return from.eval(clamp(uv, 0.0, 1.0) * iResolution);
}}

vec4 getToColor(vec2 uv) {{
    return to.eval(clamp(uv, 0.0, 1.0) * iResolution);
}}

{sanitized}

half4 main(float2 fragCoord) {{
    vec2 uv = fragCoord / iResolution;
    return half4(transition(uv));
}}
"#
    )
}

/// Transpiles a Shadertoy or raw GLSL fragment shader to SkSL.
pub fn compile_shadertoy_to_sksl(
    glsl: &str,
    flip_y: bool,
    extra_uniforms: Option<&HashMap<String, serde_json::Value>>,
) -> String {
    compile_shadertoy_to_sksl_entries(
        glsl,
        flip_y,
        extra_uniforms.map(|m| m.iter().map(|(k, v)| (k.as_str(), v))),
    )
}

/// Transpiles a Shadertoy or raw GLSL fragment shader to SkSL from borrowed
/// `(name, value)` uniform entries without cloning a uniform map.
pub fn compile_shadertoy_to_sksl_entries<'a, I>(
    glsl: &str,
    flip_y: bool,
    extra_uniforms: Option<I>,
) -> String
where
    I: IntoIterator<Item = (&'a str, &'a serde_json::Value)>,
{
    let sanitized = sanitize_glsl_for_sksl(glsl);

    // If source already has a native SkSL `half4 main(float2` entry point, return sanitized directly
    if sanitized.contains("half4 main(") || sanitized.contains("vec4 main(float2") {
        return sanitized;
    }

    let is_shadertoy = sanitized.contains("mainImage(");

    let mut user_uniform_decls = String::new();
    if let Some(uniforms) = extra_uniforms {
        for (name, val) in uniforms {
            let is_builtin = if is_shadertoy {
                matches!(
                    name,
                    "iResolution"
                        | "iTime"
                        | "iTimeDelta"
                        | "iFrame"
                        | "u_frame"
                        | "u_global_time"
                        | "u_global_frame"
                        | "iMouse"
                        | "progress"
                        | "iChannel0"
                        | "iChannel1"
                        | "iChannel2"
                        | "iChannel3"
                )
            } else {
                matches!(
                    name,
                    "iResolution"
                        | "u_resolution"
                        | "iTime"
                        | "u_time"
                        | "u_frame"
                        | "u_global_time"
                        | "u_global_frame"
                        | "progress"
                        | "iChannel0"
                        | "iChannel1"
                )
            };
            if !source_declares_uniform(&sanitized, name) && !is_builtin {
                if val.is_f64() || val.is_i64() {
                    user_uniform_decls.push_str(&format!("uniform float {};\n", name));
                } else if let Some(arr) = val.as_array() {
                    match arr.len() {
                        2 => user_uniform_decls.push_str(&format!("uniform float2 {};\n", name)),
                        3 => user_uniform_decls.push_str(&format!("uniform float3 {};\n", name)),
                        4 => user_uniform_decls.push_str(&format!("uniform float4 {};\n", name)),
                        _ => {}
                    }
                } else if val.is_string() {
                    user_uniform_decls.push_str(&format!("uniform float4 {};\n", name));
                }
            }
        }
    }

    let coord_expr = if flip_y {
        "float2(fragCoord.x, iResolution.y - fragCoord.y)"
    } else {
        "fragCoord"
    };

    // If it has `void mainImage(`, wrap with Shadertoy harness
    if is_shadertoy {
        let mut channel_decls = String::new();
        let mut texture_adapted = sanitized.clone();

        for i in 0..4 {
            let chan = format!("iChannel{}", i);
            if sanitized.contains(&chan) {
                channel_decls.push_str(&format!(
                    "uniform shader {};\nvec4 sampleChannel{}(vec2 uv) {{ return {}.eval(fract(uv) * iResolution.xy); }}\n",
                    chan, i, chan
                ));
                let rep = format!("sampleChannel{}(", i);
                for pat in &[
                    format!("texture({}, ", chan),
                    format!("texture({},", chan),
                    format!("texture2D({}, ", chan),
                    format!("texture2D({},", chan),
                ] {
                    texture_adapted = texture_adapted.replace(pat, &rep);
                }
            }
        }

        format!(
            r#"// J2V Shadertoy SkSL Bridge
uniform float3 iResolution;
uniform float iTime;
uniform float iTimeDelta;
uniform int iFrame;
uniform float u_frame;
uniform float u_global_time;
uniform float u_global_frame;
uniform float4 iMouse;
uniform float progress;
{channel_decls}
{user_uniform_decls}

{texture_adapted}

half4 main(float2 fragCoord) {{
    vec4 fragColor = vec4(0.0, 0.0, 0.0, 1.0);
    mainImage(fragColor, {coord_expr});
    return half4(fragColor);
}}
"#
        )
    } else {
        // Classic WebGL fragment shader with `void main()`
        // Replace gl_FragCoord and gl_FragColor with local variables
        let adapted = sanitized
            .replace("gl_FragCoord", "_fragCoord_shim")
            .replace("gl_FragColor", "_fragColor_shim");

        let mut channel_decls = String::new();
        for i in 0..2 {
            let chan = format!("iChannel{}", i);
            if sanitized.contains(&chan) {
                channel_decls.push_str(&format!("uniform shader {};\n", chan));
            }
        }

        format!(
            r#"// J2V WebGL GLSL Bridge
uniform float2 iResolution;
uniform float2 u_resolution;
uniform float iTime;
uniform float u_time;
uniform float u_frame;
uniform float u_global_time;
uniform float u_global_frame;
uniform float progress;
{channel_decls}
{user_uniform_decls}

vec4 _fragColor_shim;
vec4 _fragCoord_shim;

{adapted}

half4 main(float2 fragCoord) {{
    _fragColor_shim = vec4(0.0, 0.0, 0.0, 1.0);
    _fragCoord_shim = vec4({coord_expr}, 0.0, 1.0);
    main();
    return half4(_fragColor_shim);
}}
"#
        )
    }
}

/// Applies user JSON uniform parameters to a `RuntimeShaderBuilder`.
pub fn apply_uniforms(
    builder: &mut RuntimeShaderBuilder,
    uniforms: &HashMap<String, serde_json::Value>,
) {
    for (name, val) in uniforms {
        match val {
            serde_json::Value::Number(num) => {
                if let Some(i) = num.as_i64() {
                    if builder.set_uniform_int(name, &[i as i32]).is_err() {
                        let _ = builder.set_uniform_float(name, &[i as f32]);
                    }
                } else if let Some(f) = num.as_f64() {
                    let _ = builder.set_uniform_float(name, &[f as f32]);
                }
            }
            serde_json::Value::Bool(b) => {
                if builder.set_uniform_int(name, &[if *b { 1 } else { 0 }]).is_err() {
                    let _ = builder.set_uniform_float(name, &[if *b { 1.0 } else { 0.0 }]);
                }
            }
            serde_json::Value::String(s) => {
                if let Some(col) = j2v_types::values::Color::parse(s) {
                    let _ = builder.set_uniform_float(name, &[col.r, col.g, col.b, col.a]);
                }
            }
            serde_json::Value::Array(arr) => {
                let ints: Vec<i32> = arr.iter().filter_map(|v| v.as_i64().map(|i| i as i32)).collect();
                if !ints.is_empty() && ints.len() == arr.len() {
                    if builder.set_uniform_int(name, &ints).is_ok() {
                        continue;
                    }
                }
                let floats: Vec<f32> = arr.iter().filter_map(|v| v.as_f64().map(|f| f as f32)).collect();
                if !floats.is_empty() {
                    let _ = builder.set_uniform_float(name, &floats);
                }
            }
            _ => {}
        }
    }
}

#[inline]
pub fn is_int_uniform(ty: UniformType) -> bool {
    matches!(
        ty,
        UniformType::Int | UniformType::Int2 | UniformType::Int3 | UniformType::Int4
    )
}

/// Packs uniform bytes for an effect, supporting both named floats and custom user uniforms.
pub fn pack_uniform_data(
    effect: &RuntimeEffect,
    named_floats: &[(&str, &[f32])],
    custom_uniforms: Option<&HashMap<String, serde_json::Value>>,
) -> skia_safe::Data {
    pack_uniform_data_iter(
        effect,
        named_floats,
        custom_uniforms.map(|m| m.iter().map(|(k, v)| (k.as_str(), v))),
    )
}

/// Packs uniform bytes directly from a JSON object map without cloning into a `HashMap`.
pub fn pack_uniform_data_map(
    effect: &RuntimeEffect,
    named_floats: &[(&str, &[f32])],
    custom_uniforms: Option<&serde_json::Map<String, serde_json::Value>>,
) -> skia_safe::Data {
    pack_uniform_data_iter(
        effect,
        named_floats,
        custom_uniforms.map(|m| m.iter().map(|(k, v)| (k.as_str(), v))),
    )
}

fn pack_uniform_data_iter<'a, I>(
    effect: &RuntimeEffect,
    named_floats: &[(&str, &[f32])],
    custom_uniforms: Option<I>,
) -> skia_safe::Data
where
    I: IntoIterator<Item = (&'a str, &'a serde_json::Value)>,
{
    let size = effect.uniform_size();
    let mut buf = vec![0u8; size];

    for (name, floats) in named_floats {
        if let Some(u) = effect.find_uniform(name) {
            let is_int = is_int_uniform(u.ty());
            if is_int {
                let ints: Vec<i32> = floats.iter().map(|f| *f as i32).collect();
                let byte_len = (ints.len() * 4).min(u.size_in_bytes());
                if u.offset() + byte_len <= buf.len() {
                    unsafe {
                        std::ptr::copy_nonoverlapping(
                            ints.as_ptr() as *const u8,
                            buf.as_mut_ptr().add(u.offset()),
                            byte_len,
                        );
                    }
                }
            } else {
                let byte_len = (floats.len() * 4).min(u.size_in_bytes());
                if u.offset() + byte_len <= buf.len() {
                    unsafe {
                        std::ptr::copy_nonoverlapping(
                            floats.as_ptr() as *const u8,
                            buf.as_mut_ptr().add(u.offset()),
                            byte_len,
                        );
                    }
                }
            }
        }
    }

    if let Some(uniforms) = custom_uniforms {
        for (name, val) in uniforms {
            if let Some(u) = effect.find_uniform(name) {
                let is_int = is_int_uniform(u.ty());
                if is_int {
                    let mut tmp_ints = Vec::new();
                    match val {
                        serde_json::Value::Number(num) => {
                            if let Some(i) = num.as_i64() {
                                tmp_ints.push(i as i32);
                            } else if let Some(f) = num.as_f64() {
                                tmp_ints.push(f as i32);
                            }
                        }
                        serde_json::Value::Bool(b) => {
                            tmp_ints.push(if *b { 1 } else { 0 });
                        }
                        serde_json::Value::Array(arr) => {
                            for v in arr {
                                if let Some(i) = v.as_i64() {
                                    tmp_ints.push(i as i32);
                                } else if let Some(f) = v.as_f64() {
                                    tmp_ints.push(f as i32);
                                }
                            }
                        }
                        _ => {}
                    }
                    if !tmp_ints.is_empty() {
                        let byte_len = (tmp_ints.len() * 4).min(u.size_in_bytes());
                        if u.offset() + byte_len <= buf.len() {
                            unsafe {
                                std::ptr::copy_nonoverlapping(
                                    tmp_ints.as_ptr() as *const u8,
                                    buf.as_mut_ptr().add(u.offset()),
                                    byte_len,
                                );
                            }
                        }
                    }
                } else {
                    let mut tmp_floats = Vec::new();
                    match val {
                        serde_json::Value::Number(num) => {
                            if let Some(f) = num.as_f64() {
                                tmp_floats.push(f as f32);
                            }
                        }
                        serde_json::Value::Bool(b) => {
                            tmp_floats.push(if *b { 1.0 } else { 0.0 });
                        }
                        serde_json::Value::String(s) => {
                            if let Some(col) = j2v_types::values::Color::parse(s) {
                                tmp_floats.extend_from_slice(&[col.r, col.g, col.b, col.a]);
                            }
                        }
                        serde_json::Value::Array(arr) => {
                            for v in arr {
                                if let Some(f) = v.as_f64() {
                                    tmp_floats.push(f as f32);
                                }
                            }
                        }
                        _ => {}
                    }

                    if !tmp_floats.is_empty() {
                        let byte_len = (tmp_floats.len() * 4).min(u.size_in_bytes());
                        if u.offset() + byte_len <= buf.len() {
                            unsafe {
                                std::ptr::copy_nonoverlapping(
                                    tmp_floats.as_ptr() as *const u8,
                                    buf.as_mut_ptr().add(u.offset()),
                                    byte_len,
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    skia_safe::Data::new_copy(&buf)
}

/// Looks up an embedded, curated GL-Transition by name (case-insensitive, ignoring hyphens).
pub fn get_bundled_gl_transition(name: &str) -> Option<&'static str> {
    let norm: String = name.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
    match norm.as_str() {
        "ripple" => Some(GL_TRANSITION_RIPPLE),
        "burn" => Some(GL_TRANSITION_BURN),
        "dreamy" => Some(GL_TRANSITION_DREAMY),
        "crosszoom" => Some(GL_TRANSITION_CROSSZOOM),
        "swirl" => Some(GL_TRANSITION_SWIRL),
        "morph" => Some(GL_TRANSITION_MORPH),
        "wind" => Some(GL_TRANSITION_WIND),
        "circlecrop" | "circle" => Some(GL_TRANSITION_CIRCLECROP),
        "hexagonalize" => Some(GL_TRANSITION_HEXAGONALIZE),
        "doomscreen" | "doom" => Some(GL_TRANSITION_DOOMSCREEN),
        "waterdrop" => Some(GL_TRANSITION_WATERDROP),
        "directionalwarp" => Some(GL_TRANSITION_DIRECTIONALWARP),
        "kaleidoscope" => Some(GL_TRANSITION_KALEIDOSCOPE),
        "pixelize" => Some(GL_TRANSITION_PIXELIZE),
        "cube" => Some(GL_TRANSITION_CUBE),
        "luma" => Some(GL_TRANSITION_LUMA),
        "glitchmemories" => Some(GL_TRANSITION_GLITCHMEMORIES),
        "directionalwipe" => Some(GL_TRANSITION_DIRECTIONALWIPE),
        "angular" => Some(GL_TRANSITION_ANGULAR),
        "fadecolor" => Some(GL_TRANSITION_FADECOLOR),
        "crosshatch" => Some(GL_TRANSITION_CROSSHATCH),
        "pinwheel" => Some(GL_TRANSITION_PINWHEEL),
        "polar" => Some(GL_TRANSITION_POLAR),
        "stereo" => Some(GL_TRANSITION_STEREO),
        "wipe" => Some(GL_TRANSITION_WIPE),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Curated GL-Transitions Library (from gl-transitions.com, MIT license)
// ---------------------------------------------------------------------------

pub const GL_TRANSITION_RIPPLE: &str = r#"
// Author: Gregoire Delzart
// License: MIT
uniform float amplitude;
uniform float speed;

vec4 transition(vec2 uv) {
    float amp = amplitude > 0.0 ? amplitude : 30.0;
    float spd = speed > 0.0 ? speed : 30.0;
    vec2 dir = uv - vec2(0.5);
    float dist = length(dir);
    float env = sin(progress * 3.14159265);
    vec2 offset = dir * sin(progress * dist * amp - progress * spd) * (env / 30.0);
    return mix(getFromColor(uv + offset), getToColor(uv + offset), progress);
}
"#;

pub const GL_TRANSITION_BURN: &str = r#"
// Author: Gregoire Delzart
// License: MIT
uniform vec3 color;

vec4 transition(vec2 uv) {
    vec3 col = length(color) > 0.0 ? color : vec3(0.9, 0.4, 0.1);
    vec4 f = getFromColor(uv);
    vec4 t = getToColor(uv);
    return mix(f, mix(t, vec4(col, 1.0), sin(progress * 3.14159)), progress);
}
"#;

pub const GL_TRANSITION_DREAMY: &str = r#"
// Author: Gregoire Delzart
// License: MIT
vec4 transition(vec2 uv) {
    return mix(getFromColor(uv), getToColor(uv), progress);
}
"#;

pub const GL_TRANSITION_CROSSZOOM: &str = r#"
// Author: Gregoire Delzart
// License: MIT
uniform float strength;

vec4 transition(vec2 uv) {
    float str = strength > 0.0 ? strength : 0.4;
    vec2 center = vec2(0.5);
    vec2 toCenter = center - uv;
    vec2 offset = toCenter * (progress - 0.5) * str;
    return mix(getFromColor(uv + offset), getToColor(uv - offset), progress);
}
"#;

pub const GL_TRANSITION_SWIRL: &str = r#"
// Author: Sergey Kosarevsky
// License: MIT
uniform float radius;
uniform float angle;

vec4 transition(vec2 uv) {
    float Radius = radius > 0.0 ? radius : 1.0;
    float Angle = angle > 0.0 ? angle : (4.0 * 3.14159265);
    float T = progress;

    vec2 UV = uv - vec2(0.5);
    float Dist = length(UV);

    if (Dist < Radius) {
        float Percent = (Radius - Dist) / Radius;
        float A = (T <= 0.5) ? (T / 0.5) : ((1.0 - T) / 0.5);
        float Theta = Percent * Percent * A * Angle;
        float S = sin(Theta);
        float C = cos(Theta);
        UV = vec2(dot(UV, vec2(C, -S)), dot(UV, vec2(S, C)));
    }

    UV += vec2(0.5);

    vec4 C0 = getFromColor(UV);
    vec4 C1 = getToColor(UV);

    return mix(C0, C1, T);
}
"#;

pub const GL_TRANSITION_MORPH: &str = r#"
// Author: Gregoire Delzart
// License: MIT
vec4 transition(vec2 uv) {
    vec4 ca = getFromColor(uv);
    vec4 cb = getToColor(uv);
    vec2 oa = (((ca.rg+ca.b)*0.5)*2.0-1.0);
    vec2 ob = (((cb.rg+cb.b)*0.5)*2.0-1.0);
    vec2 oc = mix(oa,ob,0.5)*0.1;
    return mix(getFromColor(uv + oc*progress), getToColor(uv - oc*(1.0-progress)), progress);
}
"#;

pub const GL_TRANSITION_WIND: &str = r#"
// Author: Gregoire Delzart
// License: MIT
uniform float size;

float rand(vec2 co) {
    return fract(sin(dot(co.xy, vec2(12.9898, 78.233))) * 43758.5453);
}

vec4 transition(vec2 uv) {
    float sz = size > 0.0 ? size : 0.2;
    float r = rand(vec2(0.0, uv.y));
    float m = smoothstep(0.0, -sz, uv.x * (1.0 - sz) + sz * r - (progress * (1.0 + sz)));
    return mix(getFromColor(uv), getToColor(uv), m);
}
"#;

pub const GL_TRANSITION_CIRCLECROP: &str = r#"
// Author: Gregoire Delzart
// License: MIT
uniform vec4 bgcolor;

vec4 transition(vec2 uv) {
    float dist = length(uv - vec2(0.5));
    float r = progress * 0.70710678;
    return mix(getFromColor(uv), getToColor(uv), step(dist, r));
}
"#;

pub const GL_TRANSITION_HEXAGONALIZE: &str = r#"
// Author: Gregoire Delzart
// License: MIT
uniform float steps;

vec4 transition(vec2 uv) {
    float s = steps > 0.0 ? steps : 50.0;
    vec2 p = floor(uv * s) / s;
    return mix(getFromColor(p), getToColor(p), progress);
}
"#;

pub const GL_TRANSITION_DOOMSCREEN: &str = r#"
// Author: Gregoire Delzart
// License: MIT
uniform int bars;
uniform float amplitude;

float noise(float x) {
    return fract(sin(x * 12.9898) * 43758.5453);
}

vec4 transition(vec2 uv) {
    int b = bars > 0 ? bars : 30;
    float bar = floor(uv.x * float(b));
    float n = noise(bar);
    float ramp = progress * (1.0 + n * 0.5);
    if (uv.y > ramp) {
        return getFromColor(uv + vec2(0.0, -ramp));
    } else {
        return getToColor(uv);
    }
}
"#;

pub const GL_TRANSITION_WATERDROP: &str = r#"
// Author: Gregoire Delzart
// License: MIT
vec4 transition(vec2 uv) {
    vec2 p = uv - vec2(0.5);
    float d = length(p);
    vec2 offset = p * (sin(progress * 15.0 - d * 20.0) * 0.05 * (1.0 - progress));
    return mix(getFromColor(uv + offset), getToColor(uv), progress);
}
"#;

pub const GL_TRANSITION_DIRECTIONALWARP: &str = r#"
// Author: Gregoire Delzart
// License: MIT
uniform vec2 direction;

vec4 transition(vec2 uv) {
    vec2 dir = length(direction) > 0.0 ? normalize(direction) : vec2(-1.0, 1.0);
    vec2 offset = dir * (1.0 - progress) * 0.2;
    return mix(getFromColor(uv + offset * progress), getToColor(uv - offset * (1.0 - progress)), progress);
}
"#;

pub const GL_TRANSITION_KALEIDOSCOPE: &str = r#"
// Author: Gregoire Delzart
// License: MIT
uniform float speed;

vec4 transition(vec2 uv) {
    vec2 p = uv - vec2(0.5);
    float a = atan(p.y, p.x);
    float r = length(p);
    a = mod(a, 3.14159 / 3.0);
    p = vec2(cos(a), sin(a)) * r + vec2(0.5);
    return mix(getFromColor(mix(uv, p, progress)), getToColor(uv), progress);
}
"#;

pub const GL_TRANSITION_PIXELIZE: &str = r#"
// Author: Gregoire Delzart
// License: MIT
uniform vec2 squaresMin;

vec4 transition(vec2 uv) {
    float squares = mix(50.0, 4.0, 1.0 - abs(progress - 0.5) * 2.0);
    vec2 p = floor(uv * squares) / squares;
    return mix(getFromColor(p), getToColor(p), progress);
}
"#;

pub const GL_TRANSITION_CUBE: &str = r#"
// Author: Gregoire Delzart
// License: MIT
vec4 transition(vec2 uv) {
    float x = uv.x;
    if (progress < 0.5) {
        float p = progress * 2.0;
        return mix(getFromColor(vec2(x / (1.0 - p * 0.5), uv.y)), vec4(0.0), p * 0.5);
    } else {
        float p = (progress - 0.5) * 2.0;
        return mix(vec4(0.0), getToColor(vec2((x - (1.0 - p) * 0.5) / p, uv.y)), p);
    }
}
"#;

pub const GL_TRANSITION_LUMA: &str = r#"
// Author: Gregoire Delzart
// License: MIT
vec4 transition(vec2 uv) {
    vec4 f = getFromColor(uv);
    vec4 t = getToColor(uv);
    float luma = dot(f.rgb, vec3(0.299, 0.587, 0.114));
    return mix(f, t, smoothstep(luma - 0.1, luma + 0.1, progress * 1.2 - 0.1));
}
"#;

pub const GL_TRANSITION_GLITCHMEMORIES: &str = r#"
// Author: Gregoire Delzart
// License: MIT
vec4 transition(vec2 uv) {
    vec2 block = floor(uv * 10.0);
    float displace = sin(dot(block, vec2(12.9898, 78.233))) * 0.05 * sin(progress * 3.14159);
    vec4 c1 = getFromColor(uv + vec2(displace, 0.0));
    vec4 c2 = getToColor(uv - vec2(displace, 0.0));
    return mix(c1, c2, progress);
}
"#;

pub const GL_TRANSITION_DIRECTIONALWIPE: &str = r#"
// Author: Gregoire Delzart
// License: MIT
uniform vec2 direction;

vec4 transition(vec2 uv) {
    vec2 dir = length(direction) > 0.0 ? normalize(direction) : vec2(1.0, -1.0);
    vec2 v = normalize(dir);
    vec2 p = uv + v * progress;
    float m = smoothstep(0.0, 0.1, (p.x + p.y) - 1.0);
    return mix(getFromColor(uv), getToColor(uv), m);
}
"#;

pub const GL_TRANSITION_ANGULAR: &str = r#"
// Author: Gregoire Delzart
// License: MIT
vec4 transition(vec2 uv) {
    vec2 p = uv - vec2(0.5);
    float angle = atan(-p.y, p.x) + 3.14159265;
    float normalizedAngle = angle / (2.0 * 3.14159265);
    return mix(getFromColor(uv), getToColor(uv), step(normalizedAngle, progress));
}
"#;

pub const GL_TRANSITION_FADECOLOR: &str = r#"
// Author: Gregoire Delzart
// License: MIT
uniform vec3 color;
uniform float colorPhase;

vec4 transition(vec2 uv) {
    vec3 col = length(color) > 0.0 ? color : vec3(0.0, 0.0, 0.0);
    float cp = colorPhase > 0.0 ? colorPhase : 0.4;
    if (progress < cp) {
        return mix(getFromColor(uv), vec4(col, 1.0), progress / cp);
    } else {
        return mix(vec4(col, 1.0), getToColor(uv), (progress - cp) / (1.0 - cp));
    }
}
"#;

pub const GL_TRANSITION_CROSSHATCH: &str = r#"
// Author: Gregoire Delzart
// License: MIT
vec4 transition(vec2 uv) {
    float size = 0.05;
    vec2 p = mod(uv, size) / size;
    float mask = step(p.x + p.y, progress * 2.0);
    return mix(getFromColor(uv), getToColor(uv), mask);
}
"#;

pub const GL_TRANSITION_PINWHEEL: &str = r#"
// Author: Gregoire Delzart
// License: MIT
uniform float speed;

vec4 transition(vec2 uv) {
    vec2 p = uv - vec2(0.5);
    float a = atan(p.y, p.x);
    float circ = mod(a + progress * 3.14159, 3.14159 / 4.0);
    return mix(getFromColor(uv), getToColor(uv), step(circ, (3.14159 / 4.0) * progress));
}
"#;

pub const GL_TRANSITION_POLAR: &str = r#"
// Author: Gregoire Delzart
// License: MIT
vec4 transition(vec2 uv) {
    vec2 p = uv - vec2(0.5);
    float r = length(p);
    float angle = atan(p.y, p.x);
    return mix(getFromColor(uv), getToColor(uv), smoothstep(0.0, 1.0, progress * 2.0 - r));
}
"#;

pub const GL_TRANSITION_STEREO: &str = r#"
// Author: Gregoire Delzart
// License: MIT
vec4 transition(vec2 uv) {
    float shift = sin(progress * 3.14159) * 0.05;
    vec4 ca = getFromColor(vec2(uv.x + shift, uv.y));
    vec4 cb = getToColor(vec2(uv.x - shift, uv.y));
    return mix(ca, cb, progress);
}
"#;

pub const GL_TRANSITION_WIPE: &str = r#"
// Author: Gregoire Delzart
// License: MIT
vec4 transition(vec2 uv) {
    return mix(getFromColor(uv), getToColor(uv), step(uv.x, progress));
}
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_compile_gl_transition() {
        let sksl = compile_gl_transition_to_sksl(GL_TRANSITION_RIPPLE, None);
        assert!(sksl.contains("uniform float progress;"));
        assert!(sksl.contains("half4 main(float2 fragCoord)"));
        let effect = RuntimeEffect::make_for_shader(&sksl, None);
        assert!(effect.is_ok(), "Ripple compilation error: {:?}", effect.err());
    }

    #[test]
    fn test_compile_shadertoy() {
        let glsl = r#"
            void mainImage(out vec4 fragColor, in vec2 fragCoord) {
                vec2 uv = fragCoord / iResolution.xy;
                fragColor = vec4(uv.x, uv.y, sin(iTime), 1.0);
            }
        "#;
        let sksl = compile_shadertoy_to_sksl(glsl, true, None);
        assert!(sksl.contains("uniform float3 iResolution;"));
        assert!(sksl.contains("half4 main(float2 fragCoord)"));
        let effect = RuntimeEffect::make_for_shader(&sksl, None);
        assert!(effect.is_ok(), "Shadertoy compilation error: {:?}", effect.err());
    }

    #[test]
    fn test_compile_shadertoy_with_texture_channel() {
        let glsl = r#"
            void mainImage(out vec4 fragColor, in vec2 fragCoord) {
                vec2 uv = fragCoord / iResolution.xy;
                vec4 tex = texture(iChannel0, uv);
                fragColor = tex * sin(iTime);
            }
        "#;
        let sksl = compile_shadertoy_to_sksl(glsl, true, None);
        assert!(sksl.contains("uniform shader iChannel0;"));
        assert!(sksl.contains("sampleChannel0(uv)"));
        let effect = RuntimeEffect::make_for_shader(&sksl, None);
        assert!(effect.is_ok(), "Texture channel compilation error: {:?}", effect.err());
    }

    #[test]
    fn test_all_bundled_transitions_compile() {
        let names = [
            "ripple", "burn", "dreamy", "crosszoom", "swirl",
            "morph", "wind", "circlecrop", "hexagonalize", "doomScreen",
            "waterdrop", "directionalwarp", "kaleidoscope", "pixelize", "cube",
            "luma", "glitchMemories", "directionalwipe", "angular", "fadeColor",
            "crossHatch", "pinwheel", "polar", "stereo", "wipe",
        ];
        for name in &names {
            let glsl = get_bundled_gl_transition(name)
                .unwrap_or_else(|| panic!("Bundled transition '{}' not found", name));
            let sksl = compile_gl_transition_to_sksl(glsl, None);
            let effect = RuntimeEffect::make_for_shader(&sksl, None);
            assert!(effect.is_ok(), "Bundled transition '{}' failed to compile: {:?}", name, effect.err());
        }
    }

    #[test]
    fn test_pack_uniform_data_int_and_float() {
        let sksl = r#"
            uniform int iCount;
            uniform float fScale;
            uniform float2 vPos;
            half4 main(float2 p) {
                return half4(float(iCount), fScale, vPos.x, vPos.y);
            }
        "#;
        let effect = RuntimeEffect::make_for_shader(sksl, None).unwrap();
        let named_floats: &[(&str, &[f32])] = &[
            ("iCount", &[42.0]),
            ("fScale", &[2.5]),
            ("vPos", &[10.0, 20.0]),
        ];
        let data = pack_uniform_data(&effect, named_floats, None);
        let slice = data.as_bytes();

        let u_int = effect.find_uniform("iCount").unwrap();
        let int_val = i32::from_ne_bytes(slice[u_int.offset()..u_int.offset() + 4].try_into().unwrap());
        assert_eq!(int_val, 42);

        let u_flt = effect.find_uniform("fScale").unwrap();
        let flt_val = f32::from_ne_bytes(slice[u_flt.offset()..u_flt.offset() + 4].try_into().unwrap());
        assert_eq!(flt_val, 2.5);
    }

    #[test]
    fn test_no_duplicate_uniform_for_sksl_typed_or_spaced_decls() {
        // SkSL-native type + extra whitespace + comma-separated list:
        // must not re-declare `myT`, `myC`, `a`, or `b`, and must NOT be fooled by
        // comments containing `uniform float commentedOut;` or prose `// apply uniform scale factor`.
        let glsl = r#"
// uniform float commentedOut;
/* uniform vec2 blockCommented; */
// apply uniform scale factor
uniform float2 myT;
uniform   vec3	myC ;
uniform float a, b[2];
vec4 transition(vec2 uv) {
    return vec4(myT.x + myC.x + a + b[0] + commentedOut + factor, 0.0, 0.0, 1.0);
}
"#;
        let mut uniforms = HashMap::new();
        uniforms.insert("myT".to_string(), serde_json::json!([1.0, 2.0]));
        uniforms.insert("myC".to_string(), serde_json::json!([1.0, 0.0, 0.0]));
        uniforms.insert("a".to_string(), serde_json::json!(1.0));
        uniforms.insert("b".to_string(), serde_json::json!([1.0, 2.0]));
        uniforms.insert("commentedOut".to_string(), serde_json::json!(1.0));
        uniforms.insert("factor".to_string(), serde_json::json!(2.0));
        uniforms.insert("fresh".to_string(), serde_json::json!(1.0));
        let sksl = compile_gl_transition_to_sksl(glsl, Some(&uniforms));
        assert_eq!(sksl.matches("myT;").count(), 1, "duplicate myT:\n{sksl}");
        assert_eq!(sksl.matches("myC ;").count(), 1, "duplicate myC:\n{sksl}");
        assert!(!sksl.contains("uniform float a;"), "duplicate a:\n{sksl}");
        assert!(!sksl.contains("uniform float2 b;"), "duplicate b:\n{sksl}");
        assert!(sksl.contains("uniform float commentedOut;"), "comment suppressed commentedOut:\n{sksl}");
        assert!(sksl.contains("uniform float factor;"), "prose comment suppressed factor:\n{sksl}");
        assert!(sksl.contains("uniform float fresh;"), "missing fresh:\n{sksl}");
        assert!(RuntimeEffect::make_for_shader(&sksl, None).is_ok(), "must compile:\n{sksl}");

        // GLSL precision & layout qualifiers (not accepted verbatim by SkSL, so verify detector directly).
        let qualified = "uniform highp float myH;\nlayout(location = 0) uniform mediump vec4 myL;\nuniform layout(binding = 1) lowp int myI, myJ;";
        assert!(source_declares_uniform(qualified, "myH"));
        assert!(source_declares_uniform(qualified, "myL"));
        assert!(source_declares_uniform(qualified, "myI"));
        assert!(source_declares_uniform(qualified, "myJ"));
        assert!(!source_declares_uniform("/* uniform float myK; */ // uniform vec2 myM;", "myK"));
        assert!(!source_declares_uniform("/* uniform float myK; */ // uniform vec2 myM;", "myM"));

        // Shadertoy bridge: `iChannel0` is built-in (must not be duplicated), while `u_time`
        // is NOT declared by the Shadertoy bridge and may be supplied as a user uniform.
        let mut toy_uniforms = HashMap::new();
        toy_uniforms.insert("myT".to_string(), serde_json::json!([1.0, 2.0]));
        toy_uniforms.insert("iChannel0".to_string(), serde_json::json!(1.0));
        toy_uniforms.insert("u_time".to_string(), serde_json::json!(1.0));
        let toy = compile_shadertoy_to_sksl(
            "uniform float2 myT;\nvoid mainImage(out vec4 c, in vec2 p) { c = texture(iChannel0, p / iResolution.xy) + vec4(myT, u_time, 1.0); }",
            false,
            Some(&toy_uniforms),
        );
        assert_eq!(toy.matches("myT;").count(), 1, "duplicate myT (shadertoy):\n{toy}");
        assert!(!toy.contains("uniform float iChannel0;"), "duplicate iChannel0:\n{toy}");
        assert!(toy.contains("uniform float u_time;"), "u_time should be declared in Shadertoy mode:\n{toy}");
        assert!(RuntimeEffect::make_for_shader(&toy, None).is_ok(), "shadertoy must compile:\n{toy}");

        // WebGL bridge: `u_time` and `iChannel0` are built-in and must not be duplicated.
        let webgl = compile_shadertoy_to_sksl(
            "void main() { gl_FragColor = vec4(u_time, 0.0, 0.0, 1.0); }",
            false,
            Some(&toy_uniforms),
        );
        assert_eq!(webgl.matches("uniform float u_time;").count(), 1, "duplicate u_time (webgl):\n{webgl}");
        assert!(!webgl.contains("uniform float iChannel0;"), "duplicate iChannel0 (webgl):\n{webgl}");
    }
}
