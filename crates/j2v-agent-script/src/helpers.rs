use std::collections::HashMap;
use std::time::Instant;

use regex::RegexBuilder;
use rhai::{Array, Dynamic, Engine, EvalAltResult, ImmutableString, Map};

const REGEX_SIZE_LIMIT: usize = 1 << 20;
const MAX_REGEX_RESULTS: usize = 50_000;
const MAX_ANCHOR_TARGETS: usize = 256;

/// Shared execution budget checked inside potentially long-running native helpers.
#[derive(Debug, Clone, Copy)]
pub struct HelperBudget {
    pub deadline: Instant,
    pub timeout_ms: u64,
    pub max_string_bytes: usize,
}

fn rt_err(msg: impl Into<String>) -> Box<EvalAltResult> {
    Box::new(EvalAltResult::ErrorRuntime(
        msg.into().into(),
        rhai::Position::NONE,
    ))
}

fn check_deadline(budget: HelperBudget) -> Result<(), Box<EvalAltResult>> {
    if Instant::now() > budget.deadline {
        return Err(rt_err(format!(
            "script execution timed out after {}ms",
            budget.timeout_ms
        )));
    }
    Ok(())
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

fn regex_match(
    pattern: ImmutableString,
    text: ImmutableString,
    budget: HelperBudget,
) -> Result<bool, Box<EvalAltResult>> {
    check_deadline(budget)?;
    let re = compile_regex(pattern.as_str())?;
    Ok(re.is_match(text.as_str()))
}

fn regex_find_all(
    pattern: ImmutableString,
    text: ImmutableString,
    budget: HelperBudget,
) -> Result<Array, Box<EvalAltResult>> {
    check_deadline(budget)?;
    let re = compile_regex(pattern.as_str())?;
    let mut out = Vec::new();
    for (idx, m) in re.find_iter(text.as_str()).enumerate() {
        if idx & 255 == 0 {
            check_deadline(budget)?;
        }
        if out.len() >= MAX_REGEX_RESULTS {
            return Err(rt_err(format!(
                "regex_find_all exceeded maximum {} matches",
                MAX_REGEX_RESULTS
            )));
        }
        out.push(Dynamic::from(m.as_str().to_string()));
    }
    Ok(out)
}

fn regex_split(
    pattern: ImmutableString,
    text: ImmutableString,
    budget: HelperBudget,
) -> Result<Array, Box<EvalAltResult>> {
    check_deadline(budget)?;
    let re = compile_regex(pattern.as_str())?;
    let mut out = Vec::new();
    for (idx, part) in re.split(text.as_str()).enumerate() {
        if idx & 255 == 0 {
            check_deadline(budget)?;
        }
        if out.len() >= MAX_REGEX_RESULTS {
            return Err(rt_err(format!(
                "regex_split exceeded maximum {} segments",
                MAX_REGEX_RESULTS
            )));
        }
        out.push(Dynamic::from(part.to_string()));
    }
    Ok(out)
}

fn regex_replace_all(
    pattern: ImmutableString,
    text: ImmutableString,
    rep: ImmutableString,
    budget: HelperBudget,
) -> Result<ImmutableString, Box<EvalAltResult>> {
    check_deadline(budget)?;
    let re = compile_regex(pattern.as_str())?;
    let hay = text.as_str();
    let rep_str = rep.as_str();
    let mut out = String::with_capacity(hay.len().min(budget.max_string_bytes));
    let mut last_end = 0usize;
    let mut scratch = String::new();
    for (idx, caps) in re.captures_iter(hay).enumerate() {
        if idx & 255 == 0 {
            check_deadline(budget)?;
        }
        let m = caps.get(0).expect("capture 0 exists");
        let literal_len = m.start().saturating_sub(last_end);
        if out.len().saturating_add(literal_len) > budget.max_string_bytes {
            return Err(rt_err(format!(
                "regex_replace_all output exceeded maximum {} bytes",
                budget.max_string_bytes
            )));
        }
        out.push_str(&hay[last_end..m.start()]);
        scratch.clear();
        caps.expand(rep_str, &mut scratch);
        if out.len().saturating_add(scratch.len()) > budget.max_string_bytes {
            return Err(rt_err(format!(
                "regex_replace_all output exceeded maximum {} bytes",
                budget.max_string_bytes
            )));
        }
        out.push_str(&scratch);
        last_end = m.end();
    }
    let tail_len = hay.len().saturating_sub(last_end);
    if out.len().saturating_add(tail_len) > budget.max_string_bytes {
        return Err(rt_err(format!(
            "regex_replace_all output exceeded maximum {} bytes",
            budget.max_string_bytes
        )));
    }
    out.push_str(&hay[last_end..]);
    Ok(out.into())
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
    let mut x = a.unsigned_abs();
    let mut y = b.unsigned_abs();
    while y != 0 {
        let r = x % y;
        x = y;
        y = r;
    }
    x.min(i64::MAX as u64) as i64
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
/// non-stop-word tokens nearest each target position in O(n + m) time.
fn j2v_word_anchors(
    text: ImmutableString,
    narrator_id: ImmutableString,
    targets: Array,
    budget: HelperBudget,
) -> Result<Array, Box<EvalAltResult>> {
    check_deadline(budget)?;
    if targets.len() > MAX_ANCHOR_TARGETS {
        return Err(rt_err(format!(
            "j2v_word_anchors supports at most {} targets, got {}",
            MAX_ANCHOR_TARGETS,
            targets.len()
        )));
    }
    let entries = tokenize_for_anchors(text.as_str());
    let addressable: Vec<TokenEntry> = entries
        .into_iter()
        .filter(|e| !e.key.is_empty())
        .collect();
    if addressable.is_empty() {
        return Ok(Vec::new());
    }
    let n = addressable.len();
    let mut prev_content = vec![None; n];
    let mut next_content = vec![None; n];
    let mut last: Option<usize> = None;
    for i in 0..n {
        if !is_stop_word(&addressable[i].key) {
            last = Some(i);
        }
        prev_content[i] = last;
    }
    let mut next: Option<usize> = None;
    for i in (0..n).rev() {
        if !is_stop_word(&addressable[i].key) {
            next = Some(i);
        }
        next_content[i] = next;
    }

    let last_idx = n - 1;
    let mut result = Vec::with_capacity(targets.len());
    for raw_t in targets {
        let frac = if let Ok(f) = raw_t.as_float() {
            f
        } else if let Ok(i) = raw_t.as_int() {
            i as f64
        } else {
            return Err(rt_err("j2v_word_anchors targets must be finite numbers in 0.0..=1.0"));
        };
        if !frac.is_finite() {
            return Err(rt_err("j2v_word_anchors targets must be finite numbers in 0.0..=1.0"));
        }
        let frac = frac.clamp(0.0, 1.0);
        let desired = (frac * (last_idx as f64)).round() as usize;
        let best = match (next_content[desired], prev_content[desired]) {
            (Some(r), Some(l)) => {
                if r - desired <= desired - l {
                    r
                } else {
                    l
                }
            }
            (Some(r), None) => r,
            (None, Some(l)) => l,
            (None, None) => desired,
        };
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
pub fn register_helpers(engine: &mut Engine, budget: HelperBudget) {
    engine.register_fn("parse_json", parse_json);
    engine.register_fn("to_json", to_json);
    engine.register_fn("to_json_pretty", to_json_pretty);

    engine.register_fn("regex_match", move |pattern: ImmutableString, text: ImmutableString| {
        regex_match(pattern, text, budget)
    });
    engine.register_fn("regex_find_all", move |pattern: ImmutableString, text: ImmutableString| {
        regex_find_all(pattern, text, budget)
    });
    engine.register_fn("regex_split", move |pattern: ImmutableString, text: ImmutableString| {
        regex_split(pattern, text, budget)
    });
    engine.register_fn(
        "regex_replace_all",
        move |pattern: ImmutableString, text: ImmutableString, rep: ImmutableString| {
            regex_replace_all(pattern, text, rep, budget)
        },
    );

    engine.register_fn("xml_escape", xml_escape);
    engine.register_fn("gcd", gcd);
    engine.register_fn("word_count", word_count);
    engine.register_fn("j2v_word_tokens", j2v_word_tokens);
    engine.register_fn(
        "j2v_word_anchors",
        move |text: ImmutableString, narrator_id: ImmutableString, targets: Array| {
            j2v_word_anchors(text, narrator_id, targets, budget)
        },
    );
}
