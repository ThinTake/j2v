use std::collections::HashMap;

use skia_safe::{
    Canvas, Color4f, Font, Paint, PaintStyle, Point, Rect, RRect,
};

use crate::filmstrip::get_mono_typeface;

// ---------------------------------------------------------------------------
// Themes & Palettes
// ---------------------------------------------------------------------------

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

        for ch in cmd.chars() {
            t += type_dt;
            chunks.push(TimedChunk {
                t,
                text: ch.to_string(),
            });
        }

        t += 0.25; // Enter pause
        chunks.push(TimedChunk {
            t,
            text: "\r\n".to_string(),
        });

        if let Some(out_str) = output {
            let normalized = out_str.replace("\r\n", "\n").replace('\n', "\r\n");
            for ch in normalized.chars() {
                t += out_dt;
                chunks.push(TimedChunk {
                    t,
                    text: ch.to_string(),
                });
            }
            if !normalized.ends_with("\r\n") {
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
            fg: None,
            bg: None,
            bold: false,
            dim: false,
            italic: false,
            underline: false,
            inverse: false,
        }
    }

    fn ensure_line(&mut self, y: usize) {
        while self.lines.len() <= y {
            self.lines.push(vec![VtCell::default(); self.cols]);
        }
    }

    pub fn write_str(&mut self, text: &str) {
        let chars: Vec<char> = text.chars().collect();
        let mut i = 0;
        let len = chars.len();

        while i < len {
            let c = chars[i];
            if c == '\x1b' {
                // Escape sequence
                if i + 1 < len && chars[i + 1] == '[' {
                    // CSI
                    i += 2;
                    let start = i;
                    while i < len && !chars[i].is_alphabetic() && chars[i] != '@' && chars[i] != '`' {
                        i += 1;
                    }
                    if i < len {
                        let final_char = chars[i];
                        let params_str: String = chars[start..i].iter().collect();
                        self.handle_csi(&params_str, final_char);
                        i += 1;
                    }
                    continue;
                } else if i + 1 < len && chars[i + 1] == ']' {
                    // OSC - skip until BEL or ST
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
                    continue;
                } else {
                    i += 1;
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
        let params: Vec<usize> = params_str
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

    pub fn get_viewport(&self) -> (Vec<Vec<VtCell>>, (usize, usize)) {
        let total_lines = self.lines.len().max(self.y + 1);
        let start_y = total_lines.saturating_sub(self.rows);
        let mut viewport = Vec::with_capacity(self.rows);

        for ry in 0..self.rows {
            let actual_y = start_y + ry;
            if actual_y < self.lines.len() {
                viewport.push(self.lines[actual_y].clone());
            } else {
                viewport.push(vec![VtCell::default(); self.cols]);
            }
        }

        let cursor_vy = self.y.saturating_sub(start_y);
        let cursor_pos = (self.x, cursor_vy);

        (viewport, cursor_pos)
    }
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

pub fn render_terminal_node(
    canvas: &Canvas,
    local_rect: Rect,
    attrs: &HashMap<String, serde_json::Value>,
    _style: Option<&j2v_types::style::Style>,
    element_time: f32,
    border_radius: f32,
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
        if let Ok(cast_text) = std::fs::read_to_string(src) {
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

    let (viewport, (cursor_x, cursor_y)) = vt.get_viewport();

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
    let mono_tf = get_mono_typeface();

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
        if let Some(ref tf) = mono_tf {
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

    // 5. Draw Terminal Buffer (Monospace grid)
    if let Some(ref tf) = mono_tf {
        let mut normal_font = Font::new(tf, font_size);
        normal_font.set_subpixel(true);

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

        for (ry, row) in viewport.iter().enumerate() {
            let baseline_y = body_top + (ry as f32 * line_height) + font_size;
            let row_top = body_top + (ry as f32 * line_height);

            // Find trailing spaces
            let mut end_x = row.len();
            while end_x > 0 && row[end_x - 1].ch == ' ' && row[end_x - 1].bg.is_none() {
                end_x -= 1;
            }

            for x in 0..end_x {
                let cell = &row[x];
                let cell_x = body_left + (x as f32 * char_advance);

                // Background if custom cell bg
                if let Some(ref bg_hex) = cell.bg {
                    let c = resolve_cell_color(Some(bg_hex), false, &theme);
                    let mut cell_bg_paint = Paint::default();
                    cell_bg_paint.set_color4f(c, None);
                    canvas.draw_rect(
                        Rect::from_xywh(cell_x, row_top, char_advance, line_height),
                        &cell_bg_paint,
                    );
                }

                let is_cursor = show_cursor && cursor_blink && cursor_y == ry && cursor_x == x;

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
                    let ch_str = cell.ch.to_string();
                    canvas.draw_str(&ch_str, Point::new(cell_x, baseline_y), &normal_font, &text_paint);
                } else if cell.ch != ' ' {
                    let cell_fg = if cell.inverse {
                        resolve_cell_color(cell.bg.as_deref(), false, &theme)
                    } else {
                        resolve_cell_color(cell.fg.as_deref(), true, &theme)
                    };

                    let mut text_paint = Paint::default();
                    text_paint.set_color4f(cell_fg, None);
                    text_paint.set_anti_alias(true);

                    let ch_str = cell.ch.to_string();
                    canvas.draw_str(&ch_str, Point::new(cell_x, baseline_y), &normal_font, &text_paint);
                }
            }

            // Draw cursor if it sits at or past end_x on this row
            if show_cursor && cursor_blink && cursor_y == ry && cursor_x >= end_x && cursor_x < cols {
                let cell_x = body_left + (cursor_x as f32 * char_advance);
                let mut c_paint = Paint::default();
                let cursor_color = resolve_cell_color(None, true, &theme);
                c_paint.set_color4f(cursor_color, None);
                canvas.draw_rect(
                    Rect::from_xywh(cell_x, row_top, char_advance, line_height),
                    &c_paint,
                );
            }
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
}
