//! Token-level morph between code steps (shiki-magic-move style).
//!
//! Each step is highlighted once, split into keyed word tokens
//! (`scope + text + occurrence`), and matched across steps: movers lerp
//! position and color, leavers fade + slide down, enterers fade + slide up.
//! Geometry is measured, not queried: every token width comes from a
//! single-run Skia paragraph, and rows flow greedily — exact for the
//! monospace face, with no dependence on paragraph index units.

use std::collections::{HashMap, VecDeque};

use skia_safe::Color4f;

use crate::asset_fonts::DEFAULT_MONO;
use crate::code_node::{escape_markup, CodeToken};
use crate::fonts::FontRegistry;
use crate::text::{create_paragraph, TextRenderParams};

/// Staggered phasing (ports the shiki node feel): leavers finish in the
/// first 40% of the morph, enterers start at 60%.
pub fn leave_progress(p: f32) -> f32 {
    (p / 0.4).clamp(0.0, 1.0)
}
pub fn enter_progress(p: f32) -> f32 {
    ((p - 0.6) / 0.4).clamp(0.0, 1.0)
}

/// Vertical nudge (px) for leaving / entering tokens.
pub const MORPH_SLIDE_PX: f32 = 10.0;

/// Humanized per-token progress: staggers each token's sub-window by seeded
/// jitter so morphs ripple instead of moving in lockstep. `humanize = 0`
/// recovers the uniform morph; spread caps at 35% of the duration.
pub fn stagger_progress(p: f32, order: usize, seed: u32, humanize: f32) -> f32 {
    let spread = (humanize.clamp(0.0, 1.0) * 0.35).min(0.9);
    if spread <= 0.0 {
        return p.clamp(0.0, 1.0);
    }
    let s = j2v_animation::typing::hash01(order as u32, seed) as f32;
    ((p - s * spread) / (1.0 - spread)).clamp(0.0, 1.0)
}

pub fn lerp_color4f(a: Color4f, b: Color4f, t: f32) -> Color4f {
    Color4f::new(
        a.r + (b.r - a.r) * t,
        a.g + (b.g - a.g) * t,
        a.b + (b.b - a.b) * t,
        a.a + (b.a - a.a) * t,
    )
}

/// A word-level token carrying its source line for numbers/scroll math.
#[derive(Debug, Clone)]
pub struct WordToken {
    pub text: String,
    pub color: Color4f,
    pub bold: bool,
    pub italic: bool,
    pub scope: String,
    pub line_idx: usize,
}

/// Split per-line highlight runs into keyed word tokens. Newlines become
/// their own (zero-width) tokens: line boundaries in the input imply them
/// (`split_tokens_per_line` consumes the `\n` chars), except after the last
/// line — mirroring `str::lines()`. `\r` is stripped.
pub fn split_words(lines: &[Vec<CodeToken>]) -> Vec<WordToken> {
    fn class_of(c: char) -> u8 {
        if c == '\n' {
            0
        } else if c.is_ascii_alphanumeric() || c == '_' {
            1
        } else if c == ' ' {
            2
        } else {
            3
        }
    }

    let mut out = Vec::new();
    let last_line = lines.len().saturating_sub(1);
    for (line_idx, line) in lines.iter().enumerate() {
        for tok in line {
            let mut buf = String::new();
            let mut buf_class = 4u8;
            // Flush the pending run as one word token.
            let flush_buf = |out: &mut Vec<WordToken>, buf: &mut String| {
                if buf.is_empty() {
                    return;
                }
                let text = std::mem::take(buf);
                out.push(WordToken {
                    text,
                    color: tok.color,
                    bold: tok.bold,
                    italic: tok.italic,
                    scope: tok.scope.clone(),
                    line_idx,
                });
            };
            for c in tok.text.chars() {
                if c == '\r' {
                    continue;
                }
                // Tabs were expanded before highlighting; any survivor becomes spaces.
                let c = if c == '\t' { ' ' } else { c };
                let cl = class_of(c);
                if c == '\n' {
                    flush_buf(&mut out, &mut buf);
                    buf_class = 4;
                    out.push(WordToken {
                        text: "\n".to_string(),
                        color: tok.color,
                        bold: tok.bold,
                        italic: tok.italic,
                        scope: tok.scope.clone(),
                        line_idx,
                    });
                    continue;
                }
                if !buf.is_empty() && cl != buf_class {
                    flush_buf(&mut out, &mut buf);
                }
                buf_class = cl;
                buf.push(c);
            }
            flush_buf(&mut out, &mut buf);
        }
        // Line boundary implies a newline, except after the final line.
        if line_idx != last_line {
            let (color, bold, italic, scope) = line
                .last()
                .map(|t| (t.color, t.bold, t.italic, t.scope.clone()))
                .unwrap_or((
                    Color4f::new(1.0, 1.0, 1.0, 1.0),
                    false,
                    false,
                    String::new(),
                ));
            out.push(WordToken {
                text: "\n".to_string(),
                color,
                bold,
                italic,
                scope,
                line_idx,
            });
        }
    }
    out
}

/// Occurrence-qualified key, stable across steps for identical tokens.
pub fn token_key(scope: &str, text: &str, occurrence: usize) -> String {
    format!("{scope}\x1f{text}\x1f{occurrence}")
}

/// Greedy in-order match of `to` tokens against `from` queues.
pub struct MorphPlan {
    /// (from_idx, to_idx) pairs that glide.
    pub movers: Vec<(usize, usize)>,
    /// from_idx tokens that fade out.
    pub leavers: Vec<usize>,
    /// to_idx tokens that fade in.
    pub enterers: Vec<usize>,
}

pub fn plan_morph(from_words: &[WordToken], to_words: &[WordToken]) -> MorphPlan {
    let key_of = |w: &WordToken, occ: &mut HashMap<String, usize>| {
        let base = format!("{}\x1f{}", w.scope, w.text);
        let n = occ.entry(base.clone()).or_insert(0);
        let k = format!("{base}\x1f{n}");
        *n += 1;
        k
    };

    let mut from_occ: HashMap<String, usize> = HashMap::new();
    let mut from_queues: HashMap<String, VecDeque<usize>> = HashMap::new();
    for (i, w) in from_words.iter().enumerate() {
        let k = key_of(w, &mut from_occ);
        from_queues.entry(k).or_default().push_back(i);
    }

    let mut to_occ: HashMap<String, usize> = HashMap::new();
    let mut plan = MorphPlan {
        movers: Vec::new(),
        leavers: Vec::new(),
        enterers: Vec::new(),
    };
    for (j, w) in to_words.iter().enumerate() {
        let k = key_of(w, &mut to_occ);
        if let Some(q) = from_queues.get_mut(&k) {
            if let Some(i) = q.pop_front() {
                plan.movers.push((i, j));
                continue;
            }
        }
        plan.enterers.push(j);
    }
    for q in from_queues.values() {
        plan.leavers.extend(q.iter().copied());
    }
    plan.leavers.sort_unstable();
    plan
}

/// Measure distinct token texts once per layout (mono advance is style-stable,
// but fallback glyphs — emoji, CJK — are not, so measure exactly).
pub fn measure_words(
    words: &[WordToken],
    font_registry: &FontRegistry,
    font_size: f32,
    paragraph_cache: Option<&crate::text::ParagraphCache>,
) -> HashMap<(String, bool, bool), f32> {
    let mut map: HashMap<(String, bool, bool), f32> = HashMap::new();
    for w in words {
        let key = (w.text.clone(), w.bold, w.italic);
        if map.contains_key(&key) || w.text == "\n" {
            continue;
        }
        let params = TextRenderParams {
            text: &w.text,
            font_family: DEFAULT_MONO,
            font_size,
            font_weight: if w.bold { 700 } else { 500 },
            color: Color4f::new(1.0, 1.0, 1.0, 1.0),
            text_align: skia_safe::textlayout::TextAlign::Left,
            ..Default::default()
        };
        let width = if let Some(cache) = paragraph_cache {
            let p_key = crate::text::hash_paragraph_key("morph_word", &params, 100_000.0);
            cache.with_cached_or_create(p_key, &params, font_registry, 100_000.0, |p| p.max_intrinsic_width())
        } else {
            let p = create_paragraph(&params, font_registry, 100_000.0);
            p.max_intrinsic_width()
        };
        map.insert(key, width);
    }
    map
}

/// A token with resolved row geometry.
#[derive(Debug, Clone)]
pub struct PlacedWord {
    pub word_idx: usize,
    pub x: f32,
    pub width: f32,
    pub row: usize,
    pub y: f32,
    pub line_idx: usize,
    pub is_newline: bool,
    /// Char range of this piece within the word text (row-split leftovers).
    pub chars: (usize, usize),
}

/// Greedy row layout. Returns placements plus one entry per row with the
/// source line that starts it (continuation rows repeat the line).
pub fn layout_words(
    words: &[WordToken],
    widths: &HashMap<(String, bool, bool), f32>,
    max_width: f32,
    row_height: f32,
) -> (Vec<PlacedWord>, Vec<usize>) {
    let mut placed = Vec::with_capacity(words.len());
    let mut row_lines: Vec<usize> = vec![];
    let mut x = 0.0f32;
    let mut row = 0usize;

    let new_row = |row: &mut usize, x: &mut f32, line_idx: usize, row_lines: &mut Vec<usize>| {
        *row += 1;
        *x = 0.0;
        row_lines.push(line_idx);
    };
    if !words.is_empty() {
        row_lines.push(words[0].line_idx);
    }

    for (wi, w) in words.iter().enumerate() {
        if w.text == "\n" {
            placed.push(PlacedWord {
                word_idx: wi,
                x,
                width: 0.0,
                row,
                y: row as f32 * row_height,
                line_idx: w.line_idx,
                is_newline: true,
                chars: (0, 0),
            });
            let next_line = words.get(wi + 1).map(|n| n.line_idx).unwrap_or(w.line_idx + 1);
            new_row(&mut row, &mut x, next_line, &mut row_lines);
            continue;
        }
        let mut w_rem = widths
            .get(&(w.text.clone(), w.bold, w.italic))
            .copied()
            .unwrap_or(0.0);
        let mut text_off = 0usize;
        let chars: Vec<char> = w.text.chars().collect();
        // Split overlong tokens across rows (measure per char slice exactly).
        while text_off < chars.len() {
            let avail = max_width - x;
            let fits_all = x == 0.0 || w_rem <= avail;
            if fits_all {
                placed.push(PlacedWord {
                    word_idx: wi,
                    x,
                    width: w_rem,
                    row,
                    y: row as f32 * row_height,
                    line_idx: w.line_idx,
                    is_newline: false,
                    chars: (text_off, chars.len()),
                });
                x += w_rem;
                break;
            }
            // Split a fitting prefix by measured width. (Mono advance makes a
            // proportional estimate exact for the common case; fallback
            // glyphs stay within a char of exact.)
            let unit = if chars.is_empty() { 0.0 } else { w_rem / chars.len() as f32 };
            let take = ((avail / unit.max(0.01)).floor() as usize).clamp(1, chars.len() - text_off);
            let prefix_w = unit * take as f32;
            placed.push(PlacedWord {
                word_idx: wi,
                x,
                width: prefix_w,
                row,
                y: row as f32 * row_height,
                line_idx: w.line_idx,
                is_newline: false,
                chars: (text_off, text_off + take),
            });
            x += prefix_w;
            text_off += take;
            w_rem -= prefix_w;
            new_row(&mut row, &mut x, w.line_idx, &mut row_lines);
        }
    }
    // Trailing empty row after a final newline carries no tokens; drop it so
    // row counts mirror `str::lines()`.
    if row_lines.len() > 1 {
        let last_has_tokens = placed.iter().any(|p| p.row == row);
        if !last_has_tokens {
            row_lines.pop();
        }
    }
    (placed, row_lines)
}

/// Build a single-run paragraph for one token at an explicit alpha.
/// Alpha travels in the 8-digit span color (`#rrggbbaa` parses with alpha);
/// `<b>`/`<i>`-only spans inherit the base color.
pub fn word_paragraph(
    text: &str,
    color: Color4f,
    bold: bool,
    italic: bool,
    font_size: f32,
    font_registry: &FontRegistry,
) -> skia_safe::textlayout::Paragraph {
    let mut markup = format!("<span color=\"{}\">", super::code_node::color_to_hex_alpha(color));
    if bold {
        markup.push_str("<b>");
    }
    if italic {
        markup.push_str("<i>");
    }
    markup.push_str(&escape_markup(text));
    if italic {
        markup.push_str("</i>");
    }
    if bold {
        markup.push_str("</b>");
    }
    markup.push_str("</span>");
    let params = TextRenderParams {
        text: &markup,
        font_family: DEFAULT_MONO,
        font_size,
        font_weight: if bold { 700 } else { 500 },
        color,
        text_align: skia_safe::textlayout::TextAlign::Left,
        line_height: Some(1.55),
        ..Default::default()
    };
    create_paragraph(&params, font_registry, 100_000.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::code_node::CodeToken;

    fn wt(text: &str, scope: &str, line: usize) -> WordToken {
        WordToken {
            text: text.to_string(),
            color: Color4f::new(1.0, 1.0, 1.0, 1.0),
            bold: false,
            italic: false,
            scope: scope.to_string(),
            line_idx: line,
        }
    }

    #[test]
    fn test_split_words_grouping() {
        let line = |t: &str| {
            vec![CodeToken {
                text: t.to_string(),
                color: Color4f::new(1.0, 1.0, 1.0, 1.0),
                bold: false,
                italic: false,
                scope: "source".to_string(),
            }]
        };
        let lines = vec![line("let x_1 = foo(  a+b );")];
        let words: Vec<String> = split_words(&lines).iter().map(|w| w.text.clone()).collect();
        assert_eq!(
            words,
            vec!["let", " ", "x_1", " ", "=", " ", "foo", "(", "  ", "a", "+", "b", " ", ");"]
        );
    }

    #[test]
    fn test_split_words_inserts_line_breaks() {
        let mk = |t: &str| CodeToken {
            text: t.to_string(),
            color: Color4f::new(1.0, 1.0, 1.0, 1.0),
            bold: false,
            italic: false,
            scope: "source".to_string(),
        };
        // "a\n\nb" splits to ["a", "", "b"]: breaks after lines 0 and 1 only.
        let words = split_words(&[vec![mk("a")], vec![], vec![mk("b")]]);
        let texts: Vec<String> = words.iter().map(|w| w.text.clone()).collect();
        assert_eq!(texts, vec!["a", "\n", "\n", "b"]);
        assert_eq!(words[1].line_idx, 0);
        assert_eq!(words[2].line_idx, 1);
    }

    #[test]
    fn test_plan_morph_moved_added_removed() {
        let from = vec![wt("let", "kw", 0), wt(" ", "", 0), wt("x", "var", 0)];
        let to = vec![wt("let", "kw", 0), wt(" ", "", 0), wt("y", "var", 0)];
        let plan = plan_morph(&from, &to);
        assert_eq!(plan.movers.len(), 2);
        assert_eq!(plan.leavers, vec![2]);
        assert_eq!(plan.enterers, vec![2]);
    }

    #[test]
    fn test_plan_morph_repeated_tokens_match_in_order() {
        let from = vec![wt("a", "s", 0), wt("a", "s", 0)];
        let to = vec![wt("a", "s", 0), wt("a", "s", 0), wt("a", "s", 0)];
        let plan = plan_morph(&from, &to);
        assert_eq!(plan.movers, vec![(0, 0), (1, 1)]);
        assert_eq!(plan.enterers, vec![2]);
        assert!(plan.leavers.is_empty());
    }

    #[test]
    fn test_leave_enter_phasing() {
        assert_eq!(leave_progress(0.0), 0.0);
        assert!((leave_progress(0.4) - 1.0).abs() < 1e-6);
        assert_eq!(leave_progress(1.0), 1.0);
        assert_eq!(enter_progress(0.0), 0.0);
        assert_eq!(enter_progress(0.6), 0.0);
        assert!((enter_progress(1.0) - 1.0).abs() < 1e-6);
        assert!((enter_progress(0.8) - 0.5).abs() < 1e-6);
    }

    #[test]
    fn test_stagger_progress_bounds() {
        // Uniform at humanize 0, staggered but bounded otherwise.
        assert_eq!(stagger_progress(0.5, 3, 7, 0.0), 0.5);
        assert_eq!(stagger_progress(0.0, 3, 7, 0.9), 0.0);
        assert_eq!(stagger_progress(1.0, 3, 7, 0.9), 1.0);
        let a = stagger_progress(0.5, 0, 7, 0.9);
        let b = stagger_progress(0.5, 1, 7, 0.9);
        assert!((0.0..=1.0).contains(&a) && (0.0..=1.0).contains(&b));
    }

    #[test]
    fn test_lerp_color4f() {
        let a = Color4f::new(0.0, 0.0, 0.0, 1.0);
        let b = Color4f::new(1.0, 0.5, 0.0, 0.5);
        let m = lerp_color4f(a, b, 0.5);
        assert!((m.r - 0.5).abs() < 1e-6);
        assert!((m.g - 0.25).abs() < 1e-6);
        assert!((m.a - 0.75).abs() < 1e-6);
    }
}
