use std::collections::HashMap;

use regex::RegexBuilder;
use rhai::{Array, Dynamic, Engine, EvalAltResult, ImmutableString, Map};

const REGEX_SIZE_LIMIT: usize = 1 << 20;

fn rt_err(msg: impl Into<String>) -> Box<EvalAltResult> {
    Box::new(EvalAltResult::ErrorRuntime(
        msg.into().into(),
        rhai::Position::NONE,
    ))
}

fn compile_regex(pattern: &str) -> Result<regex::Regex, Box<EvalAltResult>> {
    RegexBuilder::new(pattern)
        .size_limit(REGEX_SIZE_LIMIT)
        .dfa_size_limit(REGEX_SIZE_LIMIT)
        .build()
        .map_err(|e| rt_err(format!("invalid regex '{}': {}", pattern, e)))
}

fn parse_json(text: ImmutableString) -> Result<Dynamic, Box<EvalAltResult>> {
    let val: serde_json::Value = serde_json::from_str(text.as_str())
        .map_err(|e| rt_err(format!("parse_json error: {}", e)))?;
    rhai::serde::to_dynamic(&val).map_err(|e| rt_err(format!("parse_json conversion error: {}", e)))
}

fn to_json(val: Dynamic) -> Result<ImmutableString, Box<EvalAltResult>> {
    let json_val: serde_json::Value = rhai::serde::from_dynamic(&val)
        .map_err(|e| rt_err(format!("to_json error: {}", e)))?;
    serde_json::to_string(&json_val)
        .map(Into::into)
        .map_err(|e| rt_err(format!("to_json serialize error: {}", e)))
}

fn to_json_pretty(val: Dynamic) -> Result<ImmutableString, Box<EvalAltResult>> {
    let json_val: serde_json::Value = rhai::serde::from_dynamic(&val)
        .map_err(|e| rt_err(format!("to_json_pretty error: {}", e)))?;
    serde_json::to_string_pretty(&json_val)
        .map(Into::into)
        .map_err(|e| rt_err(format!("to_json_pretty serialize error: {}", e)))
}

fn regex_match(pattern: ImmutableString, text: ImmutableString) -> Result<bool, Box<EvalAltResult>> {
    let re = compile_regex(pattern.as_str())?;
    Ok(re.is_match(text.as_str()))
}

fn regex_find_all(
    pattern: ImmutableString,
    text: ImmutableString,
) -> Result<Array, Box<EvalAltResult>> {
    let re = compile_regex(pattern.as_str())?;
    Ok(re
        .find_iter(text.as_str())
        .map(|m| Dynamic::from(m.as_str().to_string()))
        .collect())
}

fn regex_split(pattern: ImmutableString, text: ImmutableString) -> Result<Array, Box<EvalAltResult>> {
    let re = compile_regex(pattern.as_str())?;
    Ok(re
        .split(text.as_str())
        .map(|part| Dynamic::from(part.to_string()))
        .collect())
}

fn regex_replace_all(
    pattern: ImmutableString,
    text: ImmutableString,
    rep: ImmutableString,
) -> Result<ImmutableString, Box<EvalAltResult>> {
    let re = compile_regex(pattern.as_str())?;
    Ok(re.replace_all(text.as_str(), rep.as_str()).into_owned().into())
}

fn xml_escape(text: ImmutableString) -> ImmutableString {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c => out.push(c),
        }
    }
    out.into()
}

fn gcd(a: i64, b: i64) -> i64 {
    let mut x = a.wrapping_abs();
    let mut y = b.wrapping_abs();
    while y != 0 {
        let r = x % y;
        x = y;
        y = r;
    }
    x
}

fn word_count(text: ImmutableString) -> i64 {
    text.split_whitespace().count() as i64
}

#[derive(Clone)]
struct TokenEntry {
    index: i64,
    text: String,
    key: String,
    occurrence: i64,
    total_occurrences: i64,
}

fn tokenize_for_anchors(text: &str) -> Vec<TokenEntry> {
    let raw_tokens: Vec<&str> = text.split_whitespace().collect();
    let mut totals: HashMap<String, i64> = HashMap::new();
    let keys: Vec<String> = raw_tokens
        .iter()
        .map(|tok| {
            let k = j2v_timeline::words::token_key(tok);
            if !k.is_empty() {
                *totals.entry(k.clone()).or_insert(0) += 1;
            }
            k
        })
        .collect();

    let mut seen: HashMap<String, i64> = HashMap::new();
    raw_tokens
        .into_iter()
        .zip(keys)
        .enumerate()
        .map(|(i, (tok, key))| {
            let (occ, total) = if key.is_empty() {
                (0, 0)
            } else {
                let c = seen.entry(key.clone()).or_insert(0);
                *c += 1;
                (*c, totals.get(&key).copied().unwrap_or(*c))
            };
            TokenEntry {
                index: (i + 1) as i64,
                text: tok.to_string(),
                key,
                occurrence: occ,
                total_occurrences: total,
            }
        })
        .collect()
}

/// Tokenizes `text` using J2V's exact `split_whitespace()` + outer-punctuation-trim
/// rule (`j2v_timeline::words::token_key`). Returns `Array<Map>` with 1-based `index`,
/// `text`, `key`, `occurrence`, `totalOccurrences`, and `anchorToken`.
fn j2v_word_tokens(text: ImmutableString) -> Array {
    tokenize_for_anchors(text.as_str())
        .into_iter()
        .map(|t| {
            let anchor_token = if t.key.is_empty() {
                t.index.to_string()
            } else if t.total_occurrences > 1 {
                format!("{}#{}", t.key, t.occurrence)
            } else {
                t.key.clone()
            };
            let mut map = Map::new();
            map.insert("index".into(), Dynamic::from(t.index));
            map.insert("text".into(), Dynamic::from(t.text));
            map.insert("key".into(), Dynamic::from(t.key));
            map.insert("occurrence".into(), Dynamic::from(t.occurrence));
            map.insert("totalOccurrences".into(), Dynamic::from(t.total_occurrences));
            map.insert("anchorToken".into(), Dynamic::from(anchor_token));
            Dynamic::from(map)
        })
        .collect()
}

fn is_stop_word(key: &str) -> bool {
    matches!(
        key,
        "a" | "an"
            | "and"
            | "are"
            | "as"
            | "at"
            | "be"
            | "but"
            | "by"
            | "for"
            | "from"
            | "in"
            | "into"
            | "is"
            | "it"
            | "its"
            | "of"
            | "on"
            | "or"
            | "so"
            | "than"
            | "that"
            | "the"
            | "their"
            | "then"
            | "this"
            | "to"
            | "was"
            | "we"
            | "with"
            | "you"
            | "your"
    )
}

/// Computes exact `<narrator_id>@word:<token>[#<occ>]` anchor strings at normalized
/// fractional positions `targets` (e.g. `[0.16, 0.40, 0.64, 0.82]`), preferring
/// non-stop-word tokens nearest each target position.
fn j2v_word_anchors(
    text: ImmutableString,
    narrator_id: ImmutableString,
    targets: Array,
) -> Result<Array, Box<EvalAltResult>> {
    let entries = tokenize_for_anchors(text.as_str());
    let addressable: Vec<TokenEntry> = entries
        .into_iter()
        .filter(|e| !e.key.is_empty())
        .collect();
    if addressable.is_empty() {
        return Ok(Vec::new());
    }
    let last_idx = addressable.len() - 1;
    let mut result = Vec::with_capacity(targets.len());
    for raw_t in targets {
        let frac = if let Ok(f) = raw_t.as_float() {
            f
        } else if let Ok(i) = raw_t.as_int() {
            i as f64
        } else {
            return Err(rt_err("j2v_word_anchors targets must be numbers in 0.0..=1.0"));
        }
        .clamp(0.0, 1.0);

        let desired = (frac * (last_idx as f64)).round() as usize;
        // Prefer nearest non-stop-word token; fall back to desired token if all are stop words.
        let mut best = desired;
        for offset in 0..=addressable.len() {
            let right = desired + offset;
            if right < addressable.len() && !is_stop_word(&addressable[right].key) {
                best = right;
                break;
            }
            if offset > 0 && offset <= desired {
                let left = desired - offset;
                if !is_stop_word(&addressable[left].key) {
                    best = left;
                    break;
                }
            }
        }
        let tok = &addressable[best];
        let anchor = if tok.total_occurrences > 1 {
            format!("{}@word:{}#{}", narrator_id, tok.key, tok.occurrence)
        } else {
            format!("{}@word:{}", narrator_id, tok.key)
        };
        result.push(Dynamic::from(anchor));
    }
    Ok(result)
}

/// Registers JSON, regex, XML, math, and J2V word-anchor helpers on `engine`.
pub fn register_helpers(engine: &mut Engine) {
    engine.register_fn("parse_json", parse_json);
    engine.register_fn("to_json", to_json);
    engine.register_fn("to_json_pretty", to_json_pretty);

    engine.register_fn("regex_match", regex_match);
    engine.register_fn("regex_find_all", regex_find_all);
    engine.register_fn("regex_split", regex_split);
    engine.register_fn("regex_replace_all", regex_replace_all);

    engine.register_fn("xml_escape", xml_escape);
    engine.register_fn("gcd", gcd);
    engine.register_fn("word_count", word_count);
    engine.register_fn("j2v_word_tokens", j2v_word_tokens);
    engine.register_fn("j2v_word_anchors", j2v_word_anchors);
}
