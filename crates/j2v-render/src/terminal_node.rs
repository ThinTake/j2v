use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{OnceLock, RwLock};

use skia_safe::{
    Canvas, Color4f, Data, Font, FontMgr, FontStyle, Paint, PaintStyle, Point, Rect, RRect, Typeface,
};

// ---------------------------------------------------------------------------
// Font Management & Fallback Resolution
// ---------------------------------------------------------------------------

pub struct TerminalFonts {
    pub primary: Option<Typeface>,
    pub fallbacks: Vec<Typeface>,
    // System (fontconfig) fallback results, incl. misses, so parallel
    // workers don't re-query fontconfig for every cell/frame.
    system_fallbacks: RwLock<HashMap<char, Option<Typeface>>>,
}

impl TerminalFonts {
    pub fn resolve_typeface(&self, c: char) -> Option<Typeface> {
        let code = c as i32;
        if let Some(ref p) = self.primary {
            if p.unichar_to_glyph(code) != 0 {
                return Some(p.clone());
            }
        }
        for fb in &self.fallbacks {
            if fb.unichar_to_glyph(code) != 0 {
                return Some(fb.clone());
            }
        }
        if let Ok(cache) = self.system_fallbacks.read() {
            if let Some(hit) = cache.get(&c) {
                return hit.clone().or_else(|| self.primary.clone());
            }
        }
        // System fallback if character not in bundled fonts. FontMgr
        // lookups hit Linux fontconfig, which is unsafe unlocked.
        let sys_tf = {
            let _guard = crate::fonts::font_lock();
            let font_mgr = FontMgr::default();
            font_mgr
                .match_family_style_character("monospace", FontStyle::normal(), &["en"], code)
                .or_else(|| {
                    font_mgr.match_family_style_character(
                        "sans-serif",
                        FontStyle::normal(),
                        &["en"],
                        code,
                    )
                })
        };
        if let Ok(mut cache) = self.system_fallbacks.write() {
            cache.insert(c, sys_tf.clone());
        }
        sys_tf.or_else(|| self.primary.clone())
    }
}

pub fn get_terminal_fonts() -> &'static TerminalFonts {
    static FONTS: OnceLock<TerminalFonts> = OnceLock::new();
    FONTS.get_or_init(|| {
        let _guard = crate::fonts::font_lock();
        let font_mgr = FontMgr::default();
        let mut primary = None;
        let mut fallbacks = Vec::new();

        if let Some(dir) = crate::asset_fonts::resolve_bundled_fonts_dir() {
            // 1. Primary: Noto Sans Mono
            let mono_path = dir.join("Noto_Sans_Mono/NotoSansMono-VariableFont_wdth,wght.ttf");
            if let Ok(data) = std::fs::read(&mono_path) {
                if let Some(tf) = font_mgr.new_from_data(Data::new_copy(&data), None) {
                    primary = Some(tf);
                }
            }

            // 2. Fallback: Noto Sans Symbols 2
            let sym2_path = dir.join("Noto_Sans_Symbols_2/NotoSansSymbols2-Regular.ttf");
            if let Ok(data) = std::fs::read(&sym2_path) {
                if let Some(tf) = font_mgr.new_from_data(Data::new_copy(&data), None) {
                    fallbacks.push(tf);
                }
            }

            // 3. Fallback: Noto Sans Symbols
            let sym_path = dir.join("Noto_Sans_Symbols/NotoSansSymbols-VariableFont_wght.ttf");
            if let Ok(data) = std::fs::read(&sym_path) {
                if let Some(tf) = font_mgr.new_from_data(Data::new_copy(&data), None) {
                    fallbacks.push(tf);
                }
            }

            // 4. Fallback: Noto Color Emoji
            let emoji_path = dir.join("Noto_Color_Emoji/NotoColorEmoji-Regular.ttf");
            if let Ok(data) = std::fs::read(&emoji_path) {
                if let Some(tf) = font_mgr.new_from_data(Data::new_copy(&data), None) {
                    fallbacks.push(tf);
                }
            }

            // 5. CJK Fallbacks (JP, SC, KR, TC)
            for cjk in &[
                "Noto_Sans_JP/NotoSansJP-VariableFont_wght.ttf",
                "Noto_Sans_SC/NotoSansSC-VariableFont_wght.ttf",
                "Noto_Sans_KR/NotoSansKR-VariableFont_wght.ttf",
                "Noto_Sans_TC/NotoSansTC-VariableFont_wght.ttf",
            ] {
                let p = dir.join(cjk);
                if let Ok(data) = std::fs::read(&p) {
                    if let Some(tf) = font_mgr.new_from_data(Data::new_copy(&data), None) {
                        fallbacks.push(tf);
                    }
                }
            }
        }

        if primary.is_none() {
            primary = font_mgr
                .match_family_style("Noto Sans Mono", FontStyle::normal())
                .or_else(|| font_mgr.match_family_style("monospace", FontStyle::normal()))
                .or_else(|| font_mgr.legacy_make_typeface(None, FontStyle::normal()));
        }

        TerminalFonts {
            primary,
            fallbacks,
            system_fallbacks: RwLock::new(HashMap::new()),
        }
    })
}

#[derive(Debug, Clone)]
pub struct TerminalTheme {
    pub fg: String,
    pub bg: String,
    pub header_bg: String,
    pub header_fg: String,
    pub palette: [String; 16],
}

const DEFAULT_PALETTE: [&str; 16] = [
    "#000000", "#e06c75", "#98c379", "#e5c07b", "#61afef", "#c678dd", "#56b6c2", "#abb2bf",
    "#5c6370", "#e06c75", "#98c379", "#e5c07b", "#61afef", "#c678dd", "#56b6c2", "#ffffff",
];

pub fn get_theme(name_or_obj: Option<&serde_json::Value>) -> TerminalTheme {
    let to_pal = |p: &[&str; 16]| -> [String; 16] {
        let mut out = std::array::from_fn(|_| String::new());
        for i in 0..16 {
            out[i] = p[i].to_string();
        }
        out
    };

    let dracula = TerminalTheme {
        fg: "#f8f8f2".to_string(),
        bg: "#282a36".to_string(),
        header_bg: "#343746".to_string(),
        header_fg: "#f8f8f2".to_string(),
        palette: to_pal(&[
            "#21222c", "#ff5555", "#50fa7b", "#f1fa8c", "#bd93f9", "#ff79c6", "#8be9fd", "#f8f8f2",
            "#6272a4", "#ff6e6e", "#69ff94", "#ffffa5", "#d6acff", "#ff92df", "#a4ffff", "#ffffff",
        ]),
    };

    let github_dark = TerminalTheme {
        fg: "#e6edf3".to_string(),
        bg: "#0d1117".to_string(),
        header_bg: "#161b22".to_string(),
        header_fg: "#e6edf3".to_string(),
        palette: to_pal(&DEFAULT_PALETTE),
    };

    let nord = TerminalTheme {
        fg: "#eceff4".to_string(),
        bg: "#2e3440".to_string(),
        header_bg: "#3b4252".to_string(),
        header_fg: "#eceff4".to_string(),
        palette: to_pal(&[
            "#3b4252", "#bf616a", "#a3be8c", "#ebcb8b", "#81a1c1", "#b48ead", "#88c0d0", "#e5e9f0",
            "#4c566a", "#bf616a", "#a3be8c", "#ebcb8b", "#81a1c1", "#b48ead", "#8fbcbb", "#eceff4",
        ]),
    };

    let monokai = TerminalTheme {
        fg: "#f8f8f2".to_string(),
        bg: "#272822".to_string(),
        header_bg: "#3e3d32".to_string(),
        header_fg: "#f8f8f2".to_string(),
        palette: to_pal(&[
            "#272822", "#f92672", "#a6e22e", "#f4bf75", "#66d9ef", "#ae81ff", "#a1efe4", "#f8f8f2",
            "#75715e", "#f92672", "#a6e22e", "#f4bf75", "#66d9ef", "#ae81ff", "#a1efe4", "#f9f8f5",
        ]),
    };

    let light = TerminalTheme {
        fg: "#24292f".to_string(),
        bg: "#ffffff".to_string(),
        header_bg: "#f6f8fa".to_string(),
        header_fg: "#24292f".to_string(),
        palette: to_pal(&[
            "#24292f", "#cf222e", "#1a7f37", "#9a6700", "#0969da", "#8250df", "#1b7c83", "#6e7781",
            "#57606a", "#cf222e", "#1a7f37", "#9a6700", "#0969da", "#8250df", "#1b7c83", "#24292f",
        ]),
    };

    match name_or_obj {
        Some(serde_json::Value::String(s)) => match s.as_str() {
            "dracula" => dracula,
            "nord" => nord,
            "monokai" => monokai,
            "light" => light,
            _ => github_dark,
        },
        Some(serde_json::Value::Object(obj)) => {
            let mut base = github_dark;
            if let Some(fg) = obj.get("fg").and_then(|v| v.as_str()) {
                base.fg = fg.to_string();
            }
            if let Some(bg) = obj.get("bg").and_then(|v| v.as_str()) {
                base.bg = bg.to_string();
            }
            base
        }
        _ => github_dark,
    }
}

pub fn xterm256_to_hex(i: usize) -> String {
    let base = [
        "#000000", "#cd0000", "#00cd00", "#cdcd00", "#0000cd", "#cd00cd", "#00cdcd", "#e5e5e5",
        "#7f7f7f", "#ff0000", "#00ff00", "#ffff00", "#5c5cff", "#ff00ff", "#00ffff", "#ffffff",
    ];
    if i < 16 {
        return base[i].to_string();
    }
    if i < 232 {
        let n = i - 16;
        let r = n / 36;
        let g = (n % 36) / 6;
        let b = n % 6;
        let conv = |v: usize| if v == 0 { 0 } else { 55 + v * 40 };
        return format!("#{:02x}{:02x}{:02x}", conv(r), conv(g), conv(b));
    }
    let gray = 8 + (i - 232) * 10;
    format!("#{:02x}{:02x}{:02x}", gray, gray, gray)
}

pub fn resolve_cell_color(raw: Option<&str>, is_fg: bool, theme: &TerminalTheme) -> Color4f {
    let hex_or_theme = match raw {
        Some(s) if s.starts_with("ansi:") => {
            if let Ok(idx) = s[5..].parse::<usize>() {
                if idx < 16 {
                    theme.palette[idx].clone()
                } else if is_fg {
                    theme.fg.clone()
                } else {
                    theme.bg.clone()
                }
            } else if is_fg {
                theme.fg.clone()
            } else {
                theme.bg.clone()
            }
        }
        Some(s) => s.to_string(),
        None => {
            if is_fg {
                theme.fg.clone()
            } else {
                theme.bg.clone()
            }
        }
    };

    j2v_types::values::Color::from_hex(&hex_or_theme)
        .or_else(|| j2v_types::values::Color::from_rgb_str(&hex_or_theme))
        .map(|c| Color4f::new(c.r, c.g, c.b, c.a))
        .unwrap_or_else(|| {
            if is_fg {
                Color4f::new(1.0, 1.0, 1.0, 1.0)
            } else {
                Color4f::new(0.0, 0.0, 0.0, 1.0)
            }
        })
}

// ---------------------------------------------------------------------------
// Timed Chunks & Script Compilation
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct TimedChunk {
    pub t: f64,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ScriptToken {
    Control(String),
    Newline,
    Char(char),
}

pub fn tokenize_script_text(text: &str) -> Vec<ScriptToken> {
    let chars: Vec<char> = text.chars().collect();
    let mut tokens = Vec::new();
    let mut i = 0;
    let len = chars.len();

    while i < len {
        let c = chars[i];
        if c == '\x1b' {
            if i + 1 < len && chars[i + 1] == '[' {
                // CSI: \x1b[ ... final_byte
                let start = i;
                i += 2;
                while i < len && !chars[i].is_alphabetic() && chars[i] != '@' && chars[i] != '`' {
                    i += 1;
                }
                if i < len {
                    i += 1;
                }
                let seq: String = chars[start..i].iter().collect();
                tokens.push(ScriptToken::Control(seq));
                continue;
            } else if i + 1 < len && chars[i + 1] == ']' {
                // OSC: \x1b] ... BEL or ST
                let start = i;
                i += 2;
                while i < len {
                    if chars[i] == '\x07' {
                        i += 1;
                        break;
                    }
                    if chars[i] == '\x1b' && i + 1 < len && chars[i + 1] == '\\' {
                        i += 2;
                        break;
                    }
                    i += 1;
                }
                let seq: String = chars[start..i].iter().collect();
                tokens.push(ScriptToken::Control(seq));
                continue;
            } else {
                let start = i;
                i += 1;
                if i < len {
                    i += 1;
                }
                let seq: String = chars[start..i].iter().collect();
                tokens.push(ScriptToken::Control(seq));
                continue;
            }
        }

        if c == '\r' {
            if i + 1 < len && chars[i + 1] == '\n' {
                i += 2;
                tokens.push(ScriptToken::Newline);
                continue;
            }
            i += 1;
            tokens.push(ScriptToken::Newline);
            continue;
        }

        if c == '\n' {
            i += 1;
            tokens.push(ScriptToken::Newline);
            continue;
        }

        tokens.push(ScriptToken::Char(c));
        i += 1;
    }

    tokens
}

pub fn compile_script(
    commands: &[serde_json::Value],
    prompt: &str,
    typing_speed: f64,
    output_speed: f64,
) -> Vec<TimedChunk> {
    let type_dt = 1.0 / typing_speed.max(1.0);
    let out_dt = 1.0 / output_speed.max(1.0);
    let mut chunks = Vec::new();
    let mut t = 0.0;

    for (idx, cmd_val) in commands.iter().enumerate() {
        let cmd = cmd_val.get("cmd").and_then(|v| v.as_str()).unwrap_or("");
        let output = cmd_val.get("output").and_then(|v| v.as_str());
        let pause_after = cmd_val
            .get("pauseAfter")
            .and_then(|v| {
                if let Some(n) = v.as_f64() {
                    Some(n)
                } else if let Some(s) = v.as_str() {
                    Some(j2v_animation::interpolate::parse_time_secs(s, 30.0) as f64)
                } else {
                    None
                }
            })
            .unwrap_or(if idx == commands.len() - 1 { 0.6 } else { 0.4 });

        chunks.push(TimedChunk {
            t,
            text: prompt.to_string(),
        });

        let cmd_tokens = tokenize_script_text(cmd);
        for token in cmd_tokens {
            match token {
                ScriptToken::Control(seq) => {
                    chunks.push(TimedChunk {
                        t,
                        text: seq,
                    });
                }
                ScriptToken::Newline => {
                    t += type_dt;
                    chunks.push(TimedChunk {
                        t,
                        text: "\r\n".to_string(),
                    });
                }
                ScriptToken::Char(ch) => {
                    t += type_dt;
                    chunks.push(TimedChunk {
                        t,
                        text: ch.to_string(),
                    });
                }
            }
        }

        t += 0.25; // Enter pause
        chunks.push(TimedChunk {
            t,
            text: "\r\n".to_string(),
        });

        if let Some(out_str) = output {
            let tokens = tokenize_script_text(out_str);
            let mut ends_with_newline = false;
            for token in tokens {
                match token {
                    ScriptToken::Control(seq) => {
                        chunks.push(TimedChunk {
                            t,
                            text: seq,
                        });
                    }
                    ScriptToken::Newline => {
                        t += out_dt;
                        chunks.push(TimedChunk {
                            t,
                            text: "\r\n".to_string(),
                        });
                        ends_with_newline = true;
                    }
                    ScriptToken::Char(ch) => {
                        t += out_dt;
                        chunks.push(TimedChunk {
                            t,
                            text: ch.to_string(),
                        });
                        ends_with_newline = false;
                    }
                }
            }
            if !ends_with_newline {
                t += 0.1;
                chunks.push(TimedChunk {
                    t,
                    text: "\r\n".to_string(),
                });
            }
        }

        t += pause_after;
    }

    chunks
}

pub fn parse_cast_events(events: &[serde_json::Value], speed: f64) -> Vec<TimedChunk> {
    let mut chunks = Vec::new();
    for ev in events {
        if let Some(arr) = ev.as_array() {
            if arr.len() >= 3 {
                let t_raw = arr[0].as_f64().unwrap_or(0.0);
                let code = arr[1].as_str().unwrap_or("");
                let data = arr[2].as_str().unwrap_or("");
                if code == "o" {
                    chunks.push(TimedChunk {
                        t: t_raw / speed.max(0.01),
                        text: data.to_string(),
                    });
                }
            }
        }
    }
    chunks.sort_by(|a, b| a.t.partial_cmp(&b.t).unwrap_or(std::cmp::Ordering::Equal));
    chunks
}

// ---------------------------------------------------------------------------
// Minimal VT100 / ANSI Emulator
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct VtCell {
    pub ch: char,
    pub fg: Option<String>,
    pub bg: Option<String>,
    pub bold: bool,
    pub dim: bool,
    pub italic: bool,
    pub underline: bool,
    pub inverse: bool,
}

impl Default for VtCell {
    fn default() -> Self {
        Self {
            ch: ' ',
            fg: None,
            bg: None,
            bold: false,
            dim: false,
            italic: false,
            underline: false,
            inverse: false,
        }
    }
}

pub struct CustomVt {
    pub cols: usize,
    pub rows: usize,
    pub lines: Vec<Vec<VtCell>>,
    pub x: usize,
    pub y: usize,
    pub pending_buf: String,
    pub saved: Option<(usize, usize)>,
    // Active pen
    pub fg: Option<String>,
    pub bg: Option<String>,
    pub bold: bool,
    pub dim: bool,
    pub italic: bool,
    pub underline: bool,
    pub inverse: bool,
}

impl CustomVt {
    pub fn new(cols: usize, rows: usize) -> Self {
        Self {
            cols: cols.max(1),
            rows: rows.max(1),
            lines: Vec::new(),
            x: 0,
            y: 0,
            pending_buf: String::new(),
            saved: None,
            fg: None,
            bg: None,
            bold: false,
            dim: false,
            italic: false,
            underline: false,
            inverse: false,
        }
    }

    pub fn reverse_index(&mut self) {
        if self.y > 0 {
            self.y -= 1;
        } else {
            self.lines.insert(0, vec![VtCell::default(); self.cols]);
        }
    }

    fn ensure_line(&mut self, y: usize) {
        while self.lines.len() <= y {
            self.lines.push(vec![VtCell::default(); self.cols]);
        }
    }

    pub fn write_str(&mut self, text: &str) {
        let combined = if self.pending_buf.is_empty() {
            text.to_string()
        } else {
            let mut s = std::mem::take(&mut self.pending_buf);
            s.push_str(text);
            s
        };

        let chars: Vec<char> = combined.chars().collect();
        let mut i = 0;
        let len = chars.len();

        while i < len {
            let c = chars[i];
            if c == '\x1b' {
                if i + 1 >= len {
                    // Buffer incomplete escape sequence until next chunk
                    self.pending_buf = chars[i..].iter().collect();
                    return;
                }

                if chars[i + 1] == '[' {
                    // CSI: \x1b[ ... final_byte
                    let start = i;
                    i += 2;
                    while i < len && !chars[i].is_alphabetic() && chars[i] != '@' && chars[i] != '`' {
                        i += 1;
                    }
                    if i >= len {
                        // Incomplete CSI sequence
                        self.pending_buf = chars[start..].iter().collect();
                        return;
                    }
                    let final_char = chars[i];
                    let params_str: String = chars[start + 2..i].iter().collect();
                    self.handle_csi(&params_str, final_char);
                    i += 1;
                    continue;
                } else if chars[i + 1] == ']' {
                    // OSC - skip until BEL or ST
                    let start = i;
                    i += 2;
                    let mut terminated = false;
                    while i < len {
                        if chars[i] == '\x07' {
                            i += 1;
                            terminated = true;
                            break;
                        }
                        if chars[i] == '\x1b' && i + 1 < len && chars[i + 1] == '\\' {
                            i += 2;
                            terminated = true;
                            break;
                        }
                        i += 1;
                    }
                    if !terminated {
                        // Incomplete OSC sequence
                        self.pending_buf = chars[start..].iter().collect();
                        return;
                    }
                    continue;
                } else if chars[i + 1] == 'M' {
                    // Reverse Index (RI) - scroll down if at top
                    self.reverse_index();
                    i += 2;
                    continue;
                } else if chars[i + 1] == 'D' {
                    // Index (IND) - move cursor down
                    self.y += 1;
                    self.ensure_line(self.y);
                    i += 2;
                    continue;
                } else if chars[i + 1] == 'E' {
                    // Next Line (NEL)
                    self.x = 0;
                    self.y += 1;
                    self.ensure_line(self.y);
                    i += 2;
                    continue;
                } else if chars[i + 1] == 'c' {
                    // Reset terminal
                    self.lines.clear();
                    self.x = 0;
                    self.y = 0;
                    self.reset_pen();
                    i += 2;
                    continue;
                } else {
                    // Other 2-character escape
                    i += 2;
                    continue;
                }
            }

            if c == '\r' {
                self.x = 0;
                i += 1;
                continue;
            }
            if c == '\n' {
                self.x = 0;
                self.y += 1;
                self.ensure_line(self.y);
                i += 1;
                continue;
            }
            if c == '\t' {
                self.x = ((self.x / 8) + 1) * 8;
                if self.x >= self.cols {
                    self.x = 0;
                    self.y += 1;
                    self.ensure_line(self.y);
                }
                i += 1;
                continue;
            }
            if c == '\x08' {
                self.x = self.x.saturating_sub(1);
                i += 1;
                continue;
            }
            if c == '\x07' || c == '\0' {
                i += 1;
                continue;
            }

            // Printable character
            if self.x >= self.cols {
                self.x = 0;
                self.y += 1;
            }
            self.ensure_line(self.y);
            let row = &mut self.lines[self.y];
            if self.x < row.len() {
                row[self.x] = VtCell {
                    ch: c,
                    fg: self.fg.clone(),
                    bg: self.bg.clone(),
                    bold: self.bold,
                    dim: self.dim,
                    italic: self.italic,
                    underline: self.underline,
                    inverse: self.inverse,
                };
            }
            self.x += 1;
            i += 1;
        }
    }

    fn handle_csi(&mut self, params_str: &str, cmd: char) {
        let normalized = params_str.replace(':', ";");
        let is_private = normalized.starts_with('?');
        let clean = if is_private { &normalized[1..] } else { &normalized };
        let params: Vec<usize> = clean
            .split(';')
            .filter_map(|s| s.trim().parse::<usize>().ok())
            .collect();

        match cmd {
            'm' => self.handle_sgr(&params),
            'A' => {
                let n = params.first().copied().unwrap_or(1).max(1);
                self.y = self.y.saturating_sub(n);
            }
            'B' => {
                let n = params.first().copied().unwrap_or(1).max(1);
                self.y += n;
                self.ensure_line(self.y);
            }
            'C' => {
                let n = params.first().copied().unwrap_or(1).max(1);
                self.x = (self.x + n).min(self.cols - 1);
            }
            'D' => {
                let n = params.first().copied().unwrap_or(1).max(1);
                self.x = self.x.saturating_sub(n);
            }
            'H' | 'f' => {
                let row = params.first().copied().unwrap_or(1).max(1) - 1;
                let col = params.get(1).copied().unwrap_or(1).max(1) - 1;
                self.y = row;
                self.x = col.min(self.cols - 1);
                self.ensure_line(self.y);
            }
            'G' => {
                let col = params.first().copied().unwrap_or(1).max(1) - 1;
                self.x = col.min(self.cols - 1);
            }
            'J' => {
                let mode = params.first().copied().unwrap_or(0);
                if mode == 2 {
                    // Clear all
                    self.lines.clear();
                    self.x = 0;
                    self.y = 0;
                } else if mode == 0 {
                    // Clear from cursor to end
                    self.ensure_line(self.y);
                    for col in self.x..self.cols {
                        if col < self.lines[self.y].len() {
                            self.lines[self.y][col] = VtCell::default();
                        }
                    }
                    for line_idx in (self.y + 1)..self.lines.len() {
                        for col in 0..self.cols {
                            self.lines[line_idx][col] = VtCell::default();
                        }
                    }
                }
            }
            'K' => {
                let mode = params.first().copied().unwrap_or(0);
                self.ensure_line(self.y);
                if mode == 0 {
                    for col in self.x..self.cols {
                        if col < self.lines[self.y].len() {
                            self.lines[self.y][col] = VtCell::default();
                        }
                    }
                } else if mode == 1 {
                    for col in 0..=self.x.min(self.cols - 1) {
                        self.lines[self.y][col] = VtCell::default();
                    }
                } else if mode == 2 {
                    for col in 0..self.cols {
                        self.lines[self.y][col] = VtCell::default();
                    }
                }
            }
            'E' => {
                let n = params.first().copied().unwrap_or(1).max(1);
                self.x = 0;
                self.y += n;
                self.ensure_line(self.y);
            }
            'F' => {
                let n = params.first().copied().unwrap_or(1).max(1);
                self.x = 0;
                self.y = self.y.saturating_sub(n);
            }
            'S' => {
                // Scroll Up (SU): shifts lines up, adds empty line at bottom
                let count = params.first().copied().unwrap_or(1).max(1);
                for _ in 0..count {
                    self.lines.push(vec![VtCell::default(); self.cols]);
                }
            }
            'T' => {
                // Scroll Down (SD): shifts lines down, adds empty line at top
                let count = params.first().copied().unwrap_or(1).max(1);
                for _ in 0..count {
                    self.lines.insert(0, vec![VtCell::default(); self.cols]);
                }
            }
            's' => {
                self.saved = Some((self.x, self.y));
            }
            'u' => {
                if let Some((sx, sy)) = self.saved {
                    self.x = sx;
                    self.y = sy;
                    self.ensure_line(self.y);
                }
            }
            _ => {}
        }
    }

    fn handle_sgr(&mut self, params: &[usize]) {
        if params.is_empty() {
            self.reset_pen();
            return;
        }

        let mut idx = 0;
        while idx < params.len() {
            match params[idx] {
                0 => self.reset_pen(),
                1 => self.bold = true,
                2 => self.dim = true,
                3 => self.italic = true,
                4 => self.underline = true,
                7 => self.inverse = true,
                22 => {
                    self.bold = false;
                    self.dim = false;
                }
                23 => self.italic = false,
                24 => self.underline = false,
                27 => self.inverse = false,
                p @ 30..=37 => self.fg = Some(format!("ansi:{}", p - 30)),
                39 => self.fg = None,
                p @ 40..=47 => self.bg = Some(format!("ansi:{}", p - 40)),
                49 => self.bg = None,
                p @ 90..=97 => self.fg = Some(format!("ansi:{}", 8 + p - 90)),
                p @ 100..=107 => self.bg = Some(format!("ansi:{}", 8 + p - 100)),
                38 => {
                    if idx + 2 < params.len() && params[idx + 1] == 5 {
                        self.fg = Some(xterm256_to_hex(params[idx + 2]));
                        idx += 2;
                    } else if idx + 4 < params.len() && params[idx + 1] == 2 {
                        let r = params[idx + 2];
                        let g = params[idx + 3];
                        let b = params[idx + 4];
                        self.fg = Some(format!("#{:02x}{:02x}{:02x}", r, g, b));
                        idx += 4;
                    }
                }
                48 => {
                    if idx + 2 < params.len() && params[idx + 1] == 5 {
                        self.bg = Some(xterm256_to_hex(params[idx + 2]));
                        idx += 2;
                    } else if idx + 4 < params.len() && params[idx + 1] == 2 {
                        let r = params[idx + 2];
                        let g = params[idx + 3];
                        let b = params[idx + 4];
                        self.bg = Some(format!("#{:02x}{:02x}{:02x}", r, g, b));
                        idx += 4;
                    }
                }
                _ => {}
            }
            idx += 1;
        }
    }

    fn reset_pen(&mut self) {
        self.fg = None;
        self.bg = None;
        self.bold = false;
        self.dim = false;
        self.italic = false;
        self.underline = false;
        self.inverse = false;
    }

    pub fn get_viewport_with_scroll(&self, scroll_y: Option<f32>) -> ViewportSnapshot {
        let total_lines = self.lines.len().max(self.y + 1);
        let max_scroll = (total_lines.saturating_sub(self.rows)) as f32;

        let effective_scroll = match scroll_y {
            Some(s) if s < 0.0 => (max_scroll + s).clamp(0.0, max_scroll),
            Some(s) => s.clamp(0.0, max_scroll),
            None => max_scroll,
        };

        let start_line = effective_scroll.floor() as usize;
        let frac_y = effective_scroll - start_line as f32;

        let needed_rows = if frac_y > 0.001 { self.rows + 1 } else { self.rows };
        let mut viewport = Vec::with_capacity(needed_rows);

        for ry in 0..needed_rows {
            let actual_y = start_line + ry;
            if actual_y < self.lines.len() {
                viewport.push(self.lines[actual_y].clone());
            } else {
                viewport.push(vec![VtCell::default(); self.cols]);
            }
        }

        let cursor_vy = (self.y as isize) - (start_line as isize);

        ViewportSnapshot {
            rows: viewport,
            cursor_x: self.x,
            cursor_vy,
            total_lines,
            max_scroll,
            scroll_offset: effective_scroll,
            frac_y,
        }
    }

    pub fn get_viewport(&self) -> (Vec<Vec<VtCell>>, (usize, usize)) {
        let snap = self.get_viewport_with_scroll(None);
        let cy = if snap.cursor_vy >= 0 { snap.cursor_vy as usize } else { 0 };
        (snap.rows, (snap.cursor_x, cy))
    }
}

#[derive(Debug, Clone)]
pub struct ViewportSnapshot {
    pub rows: Vec<Vec<VtCell>>,
    pub cursor_x: usize,
    pub cursor_vy: isize,
    pub total_lines: usize,
    pub max_scroll: f32,
    pub scroll_offset: f32,
    pub frac_y: f32,
}

// ---------------------------------------------------------------------------
// Main Terminal Renderer
// ---------------------------------------------------------------------------

/// Measures intrinsic dimensions for a terminal node if not explicitly sized in style.
pub fn measure_terminal_node(node: &j2v_timeline::types::ResolvedNode) -> (f32, f32) {
    let attrs = &node.node.attrs;
    let font_size = attrs
        .get("fontSize")
        .and_then(|v| v.as_f64())
        .map(|f| f as f32)
        .unwrap_or(15.0);
    let cols = attrs
        .get("cols")
        .and_then(|v| v.as_u64())
        .map(|u| u as usize)
        .unwrap_or(72);
    let rows = attrs
        .get("rows")
        .and_then(|v| v.as_u64())
        .map(|u| u as usize)
        .unwrap_or(14);
    let show_header = attrs
        .get("showHeader")
        .and_then(|v| v.as_bool())
        .unwrap_or(true);

    let header_h = if show_header { 38.0 } else { 0.0 };
    let char_advance = font_size * 0.6;
    let line_height = font_size * 1.35;
    let mut w = (cols as f32 * char_advance) + 32.0;
    let mut h = (rows as f32 * line_height) + header_h + 30.0;

    if let Some(style) = &node.node.style {
        if let Some(j2v_types::LengthPercentageAuto::Points(width_pts)) = style.width {
            w = width_pts;
        }
        if let Some(j2v_types::LengthPercentageAuto::Points(height_pts)) = style.height {
            h = height_pts;
        }
    }

    (w, h)
}

fn draw_cell_char(
    canvas: &Canvas,
    c: char,
    cell_x: f32,
    baseline_y: f32,
    char_advance: f32,
    font_size: f32,
    fonts: &TerminalFonts,
    paint: &Paint,
    bold: bool,
) {
    let Some(tf) = fonts.resolve_typeface(c) else {
        return;
    };

    let mut font = Font::new(&tf, font_size);
    font.set_subpixel(true);
    if bold {
        font.set_embolden(true);
    }

    let ch_str = c.to_string();
    let (gw, _) = font.measure_str(&ch_str, None);

    if gw > char_advance {
        // Fallback symbol or wide glyph: scale proportionally so it stays within the cell width
        let scale = (char_advance * 1.05 / gw).min(1.0);
        let sym_size = (font_size * scale).max(6.0);
        let mut scaled_font = Font::new(&tf, sym_size);
        scaled_font.set_subpixel(true);
        if bold {
            scaled_font.set_embolden(true);
        }
        let (scaled_w, _) = scaled_font.measure_str(&ch_str, None);
        let offset_x = (char_advance - scaled_w).max(0.0) * 0.5;
        canvas.draw_str(&ch_str, Point::new(cell_x + offset_x, baseline_y), &scaled_font, paint);
    } else {
        // Fits within cell advance; center horizontally
        let offset_x = (char_advance - gw).max(0.0) * 0.5;
        canvas.draw_str(&ch_str, Point::new(cell_x + offset_x, baseline_y), &font, paint);
    }
}

pub fn render_terminal_node(
    canvas: &Canvas,
    local_rect: Rect,
    attrs: &HashMap<String, serde_json::Value>,
    _style: Option<&j2v_types::style::Style>,
    element_time: f32,
    border_radius: f32,
    base_dir: Option<&Path>,
) {
    let w = local_rect.width();
    let h = local_rect.height();
    if w <= 0.0 || h <= 0.0 {
        return;
    }

    let theme = get_theme(attrs.get("theme"));
    let show_header = attrs
        .get("showHeader")
        .and_then(|v| v.as_bool())
        .unwrap_or(true);
    let title = attrs
        .get("title")
        .and_then(|v| v.as_str())
        .unwrap_or("terminal");
    let font_size = attrs
        .get("fontSize")
        .and_then(|v| v.as_f64())
        .map(|f| f as f32)
        .unwrap_or(15.0);
    let cols = attrs
        .get("cols")
        .and_then(|v| v.as_u64())
        .map(|u| u as usize)
        .unwrap_or(72);
    let rows = attrs
        .get("rows")
        .and_then(|v| v.as_u64())
        .map(|u| u as usize)
        .unwrap_or(14);
    let show_cursor = attrs
        .get("cursor")
        .and_then(|v| v.as_bool())
        .unwrap_or(true);

    let scroll_y_opt: Option<f32> = attrs
        .get("scrollY")
        .or_else(|| attrs.get("scrollTop"))
        .and_then(|v| {
            if let Some(n) = v.as_f64() {
                Some(n as f32)
            } else if let Some(s) = v.as_str() {
                s.parse::<f32>().ok()
            } else {
                None
            }
        });

    let show_scrollbar: bool = attrs
        .get("showScrollbar")
        .or_else(|| attrs.get("scrollbar"))
        .and_then(|v| v.as_bool())
        .or_else(|| {
            attrs.get("scroll").and_then(|v| {
                if let Some(b) = v.as_bool() {
                    Some(b)
                } else if let Some(obj) = v.as_object() {
                    obj.get("bar").and_then(|b| b.as_bool())
                } else {
                    None
                }
            })
        })
        .unwrap_or(true);

    // 1. Gather Timed Chunks
    let chunks = if let Some(serde_json::Value::Array(cmd_arr)) = attrs.get("commands") {
        let prompt = attrs
            .get("prompt")
            .and_then(|v| v.as_str())
            .unwrap_or("$ ");
        let typing_speed = attrs
            .get("typingSpeed")
            .and_then(|v| v.as_f64())
            .unwrap_or(30.0);
        let output_speed = attrs
            .get("outputSpeed")
            .and_then(|v| v.as_f64())
            .unwrap_or(240.0);
        compile_script(cmd_arr, prompt, typing_speed, output_speed)
    } else if let Some(serde_json::Value::Array(ev_arr)) = attrs.get("events") {
        let speed = attrs
            .get("speed")
            .and_then(|v| v.as_f64())
            .unwrap_or(1.0);
        parse_cast_events(ev_arr, speed)
    } else if let Some(src) = attrs.get("src").and_then(|v| v.as_str()) {
        let text = if src.starts_with("http://") || src.starts_with("https://") {
            reqwest::blocking::Client::builder()
                .timeout(std::time::Duration::from_secs(15))
                .build()
                .ok()
                .and_then(|c| c.get(src).send().ok()?.error_for_status().ok()?.text().ok())
        } else {
            let path = if let Some(base) = base_dir {
                let candidate = base.join(src);
                if candidate.exists() {
                    candidate
                } else {
                    PathBuf::from(src)
                }
            } else {
                PathBuf::from(src)
            };
            std::fs::read_to_string(&path).ok()
        };
        if let Some(cast_text) = text {
            let lines: Vec<&str> = cast_text.lines().collect();
            let mut ev_values = Vec::new();
            for l in lines.iter().skip(1) {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(l) {
                    ev_values.push(v);
                }
            }
            let speed = attrs.get("speed").and_then(|v| v.as_f64()).unwrap_or(1.0);
            parse_cast_events(&ev_values, speed)
        } else {
            Vec::new()
        }
    } else {
        Vec::new()
    };

    // 2. Replay chunks up to element_time
    let mut vt = CustomVt::new(cols, rows);
    let cur_time = element_time.max(0.0) as f64;
    for chunk in &chunks {
        if chunk.t <= cur_time {
            vt.write_str(&chunk.text);
        } else {
            break;
        }
    }

    let snapshot = vt.get_viewport_with_scroll(scroll_y_opt);

    // 3. Draw Window Background & Frame
    canvas.save();
    let r = if border_radius > 0.0 { border_radius } else { 10.0 };
    let rrect = RRect::new_rect_xy(local_rect, r, r);
    canvas.clip_rrect(rrect, skia_safe::ClipOp::Intersect, true);

    let bg_color = j2v_types::values::Color::from_hex(&theme.bg)
        .map(|c| Color4f::new(c.r, c.g, c.b, c.a))
        .unwrap_or_else(|| Color4f::new(0.05, 0.07, 0.1, 1.0));

    let mut bg_paint = Paint::default();
    bg_paint.set_style(PaintStyle::Fill);
    bg_paint.set_color4f(bg_color, None);
    canvas.draw_rect(local_rect, &bg_paint);

    // 4. Draw Header
    let header_h = if show_header { 38.0f32 } else { 0.0f32 };
    let terminal_fonts = get_terminal_fonts();

    if show_header {
        let header_rect = Rect::from_xywh(local_rect.left(), local_rect.top(), local_rect.width(), header_h);
        let header_bg = j2v_types::values::Color::from_hex(&theme.header_bg)
            .map(|c| Color4f::new(c.r, c.g, c.b, c.a))
            .unwrap_or_else(|| Color4f::new(0.1, 0.12, 0.16, 1.0));

        let mut h_paint = Paint::default();
        h_paint.set_style(PaintStyle::Fill);
        h_paint.set_color4f(header_bg, None);
        canvas.draw_rect(header_rect, &h_paint);

        // Traffic Light Dots
        let dot_cy = local_rect.top() + header_h * 0.5;
        let dot_colors = [
            Color4f::new(1.0, 0.37, 0.34, 1.0), // Red #ff5f56
            Color4f::new(1.0, 0.74, 0.18, 1.0), // Yellow #ffbd2e
            Color4f::new(0.15, 0.79, 0.25, 1.0), // Green #27c93f
        ];
        let mut dot_paint = Paint::default();
        dot_paint.set_style(PaintStyle::Fill);
        dot_paint.set_anti_alias(true);

        for (i, col) in dot_colors.iter().enumerate() {
            dot_paint.set_color4f(*col, None);
            let cx = local_rect.left() + 18.0 + (i as f32 * 18.0);
            canvas.draw_circle(Point::new(cx, dot_cy), 5.5, &dot_paint);
        }

        // Title
        if let Some(ref tf) = terminal_fonts.primary {
            let mut title_font = Font::new(tf, 13.0);
            title_font.set_subpixel(true);
            let header_fg = j2v_types::values::Color::from_hex(&theme.header_fg)
                .map(|c| Color4f::new(c.r, c.g, c.b, 0.75))
                .unwrap_or_else(|| Color4f::new(0.8, 0.85, 0.9, 0.75));

            let mut title_paint = Paint::default();
            title_paint.set_color4f(header_fg, None);
            title_paint.set_anti_alias(true);

            let (title_w, _) = title_font.measure_str(title, None);
            let title_x = (local_rect.left() + (local_rect.width() - title_w) * 0.5).max(local_rect.left() + 80.0);
            let title_y = dot_cy + 4.5;
            canvas.draw_str(title, Point::new(title_x, title_y), &title_font, &title_paint);
        }
    }

    // 5. Draw Terminal Buffer (Monospace grid with full fallback & ANSI styles)
    if let Some(ref primary_tf) = terminal_fonts.primary {
        let normal_font = Font::new(primary_tf, font_size);
        let char_advance = normal_font.measure_str("M", None).0;
        let line_height = font_size * 1.35;
        let body_pad_x = 16.0f32;
        let body_pad_y = 14.0f32;

        let body_left = local_rect.left() + body_pad_x;
        let body_top = local_rect.top() + header_h + body_pad_y;

        // Clip body
        let body_rect = Rect::from_xywh(
            local_rect.left(),
            local_rect.top() + header_h,
            local_rect.width(),
            local_rect.height() - header_h,
        );
        canvas.clip_rect(body_rect, skia_safe::ClipOp::Intersect, true);

        let cursor_blink = (element_time * 2.0).fract() < 0.5;

        for (ry, row) in snapshot.rows.iter().enumerate() {
            let row_top = body_top + (((ry as f32) - snapshot.frac_y) * line_height);
            let baseline_y = row_top + font_size;

            // Find trailing spaces (preserve inverse or cells with explicit background)
            let mut end_x = row.len();
            while end_x > 0 && row[end_x - 1].ch == ' ' && row[end_x - 1].bg.is_none() && !row[end_x - 1].inverse {
                end_x -= 1;
            }

            for x in 0..end_x {
                let cell = &row[x];
                let cell_x = body_left + (x as f32 * char_advance);

                // Background if custom cell bg or inverse video
                let has_bg = cell.bg.is_some() || cell.inverse;
                if has_bg {
                    let bg_color = if cell.inverse {
                        resolve_cell_color(cell.fg.as_deref(), true, &theme)
                    } else {
                        resolve_cell_color(cell.bg.as_deref(), false, &theme)
                    };
                    let mut cell_bg_paint = Paint::default();
                    cell_bg_paint.set_color4f(bg_color, None);
                    canvas.draw_rect(
                        Rect::from_xywh(cell_x, row_top, char_advance, line_height),
                        &cell_bg_paint,
                    );
                }

                let is_cursor = show_cursor && cursor_blink && snapshot.cursor_vy == (ry as isize) && snapshot.cursor_x == x;

                if is_cursor {
                    let mut c_paint = Paint::default();
                    let cursor_color = resolve_cell_color(None, true, &theme);
                    c_paint.set_color4f(cursor_color, None);
                    canvas.draw_rect(
                        Rect::from_xywh(cell_x, row_top, char_advance, line_height),
                        &c_paint,
                    );

                    // Character inside cursor is inverted
                    let inv_color = resolve_cell_color(None, false, &theme);
                    let mut text_paint = Paint::default();
                    text_paint.set_color4f(inv_color, None);
                    text_paint.set_anti_alias(true);
                    draw_cell_char(
                        canvas,
                        cell.ch,
                        cell_x,
                        baseline_y,
                        char_advance,
                        font_size,
                        terminal_fonts,
                        &text_paint,
                        cell.bold,
                    );
                } else if cell.ch != ' ' {
                    let mut cell_fg = if cell.inverse {
                        resolve_cell_color(cell.bg.as_deref(), false, &theme)
                    } else {
                        resolve_cell_color(cell.fg.as_deref(), true, &theme)
                    };

                    if cell.dim {
                        cell_fg.a *= 0.55;
                    }

                    let mut text_paint = Paint::default();
                    text_paint.set_color4f(cell_fg, None);
                    text_paint.set_anti_alias(true);

                    draw_cell_char(
                        canvas,
                        cell.ch,
                        cell_x,
                        baseline_y,
                        char_advance,
                        font_size,
                        terminal_fonts,
                        &text_paint,
                        cell.bold,
                    );

                    if cell.underline {
                        let mut line_paint = Paint::default();
                        line_paint.set_color4f(cell_fg, None);
                        line_paint.set_stroke_width(1.5);
                        line_paint.set_anti_alias(true);
                        let ul_y = baseline_y + 2.0;
                        canvas.draw_line(
                            Point::new(cell_x, ul_y),
                            Point::new(cell_x + char_advance, ul_y),
                            &line_paint,
                        );
                    }
                }
            }

            // Draw cursor if it sits at or past end_x on this row
            if show_cursor && cursor_blink && snapshot.cursor_vy == (ry as isize) && snapshot.cursor_x >= end_x && snapshot.cursor_x < cols {
                let cell_x = body_left + (snapshot.cursor_x as f32 * char_advance);
                let mut c_paint = Paint::default();
                let cursor_color = resolve_cell_color(None, true, &theme);
                c_paint.set_color4f(cursor_color, None);
                canvas.draw_rect(
                    Rect::from_xywh(cell_x, row_top, char_advance, line_height),
                    &c_paint,
                );
            }
        }

        // 6. Draw Scrollbar (when content exceeds rows and show_scrollbar is true)
        if show_scrollbar && snapshot.total_lines > rows {
            let bar_w = 5.0f32;
            let bar_margin_right = 6.0f32;
            let bar_right = local_rect.right() - bar_margin_right;
            let bar_left = bar_right - bar_w;

            let track_top = local_rect.top() + header_h + 4.0;
            let track_bottom = local_rect.bottom() - 6.0;
            let track_h = (track_bottom - track_top).max(1.0);

            // Subtle track background
            let track_rect = Rect::from_ltrb(bar_left, track_top, bar_right, track_bottom);
            let mut track_paint = Paint::default();
            track_paint.set_color4f(Color4f::new(0.0, 0.0, 0.0, 0.12), None);
            track_paint.set_anti_alias(true);
            let track_rrect = RRect::new_rect_xy(track_rect, bar_w * 0.5, bar_w * 0.5);
            canvas.draw_rrect(track_rrect, &track_paint);

            // Pill thumb
            let visible_ratio = (rows as f32 / snapshot.total_lines as f32).clamp(0.05, 1.0);
            let thumb_h = (track_h * visible_ratio).clamp(18.0, track_h);
            let thumb_travel = track_h - thumb_h;
            let progress = if snapshot.max_scroll > 0.0 {
                (snapshot.scroll_offset / snapshot.max_scroll).clamp(0.0, 1.0)
            } else {
                1.0
            };
            let thumb_y = track_top + (progress * thumb_travel);
            let thumb_rect = Rect::from_xywh(bar_left, thumb_y, bar_w, thumb_h);

            let mut thumb_paint = Paint::default();
            let mut thumb_color = resolve_cell_color(None, true, &theme);
            thumb_color.a = 0.35; // clean translucent pill
            thumb_paint.set_color4f(thumb_color, None);
            thumb_paint.set_anti_alias(true);
            let thumb_rrect = RRect::new_rect_xy(thumb_rect, bar_w * 0.5, bar_w * 0.5);
            canvas.draw_rrect(thumb_rrect, &thumb_paint);
        }
    }

    canvas.restore();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_script_compilation() {
        let commands = vec![
            serde_json::json!({
                "cmd": "echo hi",
                "output": "hi"
            })
        ];
        let chunks = compile_script(&commands, "$ ", 30.0, 240.0);
        assert!(!chunks.is_empty());
        assert_eq!(chunks[0].text, "$ ");
    }

    #[test]
    fn test_custom_vt_typing() {
        let mut vt = CustomVt::new(40, 10);
        vt.write_str("$ git status\r\nclean\r\n");
        let (viewport, (cx, cy)) = vt.get_viewport();
        assert!(!viewport.is_empty());
        let first_line: String = viewport[0].iter().map(|c| c.ch).collect();
        assert!(first_line.starts_with("$ git status"));
        let second_line: String = viewport[1].iter().map(|c| c.ch).collect();
        assert!(second_line.starts_with("clean"));
        assert_eq!(cx, 0);
        assert_eq!(cy, 2);
    }

    #[test]
    fn test_ansi_color_parsing() {
        let mut vt = CustomVt::new(40, 10);
        vt.write_str("\x1b[32mSUCCESS\x1b[0m");
        let (viewport, _) = vt.get_viewport();
        let cell = &viewport[0][0];
        assert_eq!(cell.ch, 'S');
        assert_eq!(cell.fg.as_deref(), Some("ansi:2"));
    }

    #[test]
    fn test_script_compilation_with_ansi() {
        let commands = vec![
            serde_json::json!({
                "cmd": "curl test",
                "output": "\x1b[1mBold\x1b[0m \x1b[4mUnderline\x1b[0m"
            })
        ];
        let chunks = compile_script(&commands, "$ ", 30.0, 240.0);
        assert!(!chunks.is_empty());
        // Check that escape sequences exist as whole chunks
        let has_bold_csi = chunks.iter().any(|c| c.text == "\x1b[1m");
        let has_underline_csi = chunks.iter().any(|c| c.text == "\x1b[4m");
        let has_reset_csi = chunks.iter().any(|c| c.text == "\x1b[0m");
        assert!(has_bold_csi, "Must have atomic bold escape sequence");
        assert!(has_underline_csi, "Must have atomic underline escape sequence");
        assert!(has_reset_csi, "Must have atomic reset escape sequence");

        // Ensure escape sequences do not leak as separate '[' or '4' or 'm' chunks
        let has_literal_csi_bracket = chunks.iter().any(|c| c.text == "[");
        assert!(!has_literal_csi_bracket, "Must not split escape sequences into literal '[' chunks");
    }

    #[test]
    fn test_custom_vt_sgr_styles() {
        let mut vt = CustomVt::new(80, 10);
        vt.write_str("\x1b[1mBold\x1b[0m \x1b[2mDim\x1b[0m \x1b[4mUnderline\x1b[0m \x1b[7mInverse\x1b[0m \x1b[38;2;56;189;248mRGB\x1b[0m");
        let (viewport, _) = vt.get_viewport();
        let row = &viewport[0];

        // Bold: 'B', 'o', 'l', 'd'
        assert_eq!(row[0].ch, 'B');
        assert!(row[0].bold);
        assert_eq!(row[3].ch, 'd');
        assert!(row[3].bold);

        // Space after Bold: reset
        assert_eq!(row[4].ch, ' ');
        assert!(!row[4].bold);

        // Dim: 'D', 'i', 'm'
        assert_eq!(row[5].ch, 'D');
        assert!(row[5].dim);

        // Underline: 'U', 'n', 'd', 'e', 'r', 'l', 'i', 'n', 'e'
        assert_eq!(row[8].ch, ' ');
        assert_eq!(row[9].ch, 'U');
        assert!(row[9].underline);

        // Inverse: 'I', 'n', 'v', 'e', 'r', 's', 'e'
        assert_eq!(row[18].ch, ' ');
        assert_eq!(row[19].ch, 'I');
        assert!(row[19].inverse);

        // 24-bit RGB: 'R', 'G', 'B'
        assert_eq!(row[26].ch, ' ');
        assert_eq!(row[27].ch, 'R');
        assert_eq!(row[27].fg.as_deref(), Some("#38bdf8"));

        // No literal '[4m' or '[7m' strings should exist anywhere
        let line_text: String = row.iter().map(|c| c.ch).collect();
        assert!(!line_text.contains("[1m"));
        assert!(!line_text.contains("[2m"));
        assert!(!line_text.contains("[4m"));
        assert!(!line_text.contains("[7m"));
    }

    #[test]
    fn test_custom_vt_chunk_buffering() {
        let mut vt = CustomVt::new(40, 5);
        // Feed an escape sequence split across two write_str calls
        vt.write_str("\x1b[");
        vt.write_str("31mRED\x1b[0m");

        let (viewport, _) = vt.get_viewport();
        let cell = &viewport[0][0];
        assert_eq!(cell.ch, 'R');
        assert_eq!(cell.fg.as_deref(), Some("ansi:1"));

        let line_text: String = viewport[0].iter().map(|c| c.ch).collect();
        assert!(!line_text.contains("[31m"));
    }

    #[test]
    fn test_font_fallback_symbols() {
        let fonts = get_terminal_fonts();
        assert!(fonts.primary.is_some(), "Must load primary monospace font");

        // 'A' should be in primary
        let primary_tf = fonts.primary.as_ref().unwrap();
        assert_ne!(primary_tf.unichar_to_glyph('A' as i32), 0);

        // '➜' (U+279C) is missing in Noto Sans Mono, must be resolved by fallback (Noto Sans Symbols 2)
        assert_eq!(primary_tf.unichar_to_glyph('➜' as i32), 0);
        let arrow_tf = fonts.resolve_typeface('➜');
        assert!(arrow_tf.is_some(), "Must resolve typeface for '➜'");
        let arrow_glyph = arrow_tf.unwrap().unichar_to_glyph('➜' as i32);
        assert_ne!(arrow_glyph, 0, "Resolved typeface must have valid glyph for '➜'");

        // '🚀' (U+1F680) should be resolved by Noto Color Emoji fallback
        let rocket_tf = fonts.resolve_typeface('🚀');
        assert!(rocket_tf.is_some(), "Must resolve typeface for '🚀'");
        let rocket_glyph = rocket_tf.unwrap().unichar_to_glyph('🚀' as i32);
        assert_ne!(rocket_glyph, 0, "Resolved typeface must have valid glyph for '🚀'");
    }

    #[test]
    fn test_custom_vt_scrolling_escapes() {
        let mut vt = CustomVt::new(20, 5);
        vt.write_str("line1\r\nline2\r\nline3\r\nline4\r\nline5");
        assert_eq!(vt.lines.len(), 5);

        // CSI 2 S: Scroll Up by 2 lines (pushes 2 blank lines at bottom)
        vt.write_str("\x1b[2S");
        assert_eq!(vt.lines.len(), 7);

        // CSI 1 T: Scroll Down by 1 line (inserts 1 blank line at top)
        vt.write_str("\x1b[1T");
        assert_eq!(vt.lines.len(), 8);

        // ESC M: Reverse Index when y = 0 inserts line at top
        vt.x = 0;
        vt.y = 0;
        vt.write_str("\x1bM");
        assert_eq!(vt.lines.len(), 9);

        // ESC M: Reverse Index when y > 0 decrements y
        vt.y = 3;
        vt.write_str("\x1bM");
        assert_eq!(vt.y, 2);
        assert_eq!(vt.lines.len(), 9);

        // CSI s / CSI u: Save and restore cursor
        vt.x = 7;
        vt.y = 3;
        vt.write_str("\x1b[s");
        vt.x = 0;
        vt.y = 0;
        vt.write_str("\x1b[u");
        assert_eq!(vt.x, 7);
        assert_eq!(vt.y, 3);
    }

    #[test]
    fn test_viewport_scrolling_and_clamping() {
        let mut vt = CustomVt::new(20, 5);
        for i in 0..20 {
            vt.write_str(&format!("item {}\r\n", i));
        }

        let total = vt.lines.len().max(vt.y + 1);
        assert!(total >= 20);

        // 1. Auto-scroll (None): scrolls to bottom (max_scroll)
        let snap_auto = vt.get_viewport_with_scroll(None);
        assert_eq!(snap_auto.max_scroll, (total - 5) as f32);
        assert_eq!(snap_auto.scroll_offset, snap_auto.max_scroll);
        assert_eq!(snap_auto.rows.len(), 5);

        // 2. Explicit top scroll (0.0)
        let snap_top = vt.get_viewport_with_scroll(Some(0.0));
        assert_eq!(snap_top.scroll_offset, 0.0);
        let first_line: String = snap_top.rows[0].iter().map(|c| c.ch).collect();
        assert!(first_line.starts_with("item 0"));

        // 3. Explicit mid scroll (5.0)
        let snap_mid = vt.get_viewport_with_scroll(Some(5.0));
        assert_eq!(snap_mid.scroll_offset, 5.0);
        let mid_line: String = snap_mid.rows[0].iter().map(|c| c.ch).collect();
        assert!(mid_line.starts_with("item 5"));

        // 4. Fractional smooth scroll (2.5): rows + 1 lines fetched
        let snap_frac = vt.get_viewport_with_scroll(Some(2.5));
        assert_eq!(snap_frac.scroll_offset, 2.5);
        assert_eq!(snap_frac.frac_y, 0.5);
        assert_eq!(snap_frac.rows.len(), 6); // 5 + 1 for smooth fractional shift

        // 5. Negative scroll (-3.0): 3 lines from bottom
        let snap_neg = vt.get_viewport_with_scroll(Some(-3.0));
        assert_eq!(snap_neg.scroll_offset, snap_auto.max_scroll - 3.0);

        // 6. Overscroll clamping
        let snap_over = vt.get_viewport_with_scroll(Some(999.0));
        assert_eq!(snap_over.scroll_offset, snap_auto.max_scroll);
    }

    struct TempDir(PathBuf);
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn test_render_terminal_node_with_base_dir() {
        let unique_dir = std::env::temp_dir().join(format!(
            "j2v_terminal_test_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&unique_dir).unwrap();
        let _guard = TempDir(unique_dir.clone());

        let cast_content = "{\"version\": 2, \"width\": 80, \"height\": 24}\n[0.1, \"o\", \"Hello from relative cast!\"]\n";
        let file_path = unique_dir.join("session.cast");
        std::fs::write(&file_path, cast_content).unwrap();

        let mut surface = skia_safe::surfaces::raster_n32_premul((400, 300)).unwrap();
        let mut attrs = HashMap::new();
        attrs.insert("src".to_string(), serde_json::Value::String("session.cast".to_string()));

        // Should not crash and resolves file with base_dir
        render_terminal_node(
            surface.canvas(),
            Rect::from_wh(400.0, 300.0),
            &attrs,
            None,
            1.0,
            8.0,
            Some(&unique_dir),
        );

        // Without base_dir, handles non-existent file gracefully without crashing
        render_terminal_node(
            surface.canvas(),
            Rect::from_wh(400.0, 300.0),
            &attrs,
            None,
            1.0,
            8.0,
            None,
        );
    }
}
