//! Name normalization, scoring, and Levenshtein suggestions.

use crate::pack;

pub fn normalize_name(input: &str) -> String {
    // Split camelCase first (ArrowBack -> Arrow-Back), then kebab-case.
    let mut spaced = String::with_capacity(input.len() + 4);
    let mut prev_lower_or_digit = false;
    for c in input.trim().chars() {
        if c.is_uppercase() && prev_lower_or_digit {
            spaced.push('-');
        }
        spaced.push(c);
        prev_lower_or_digit = c.is_lowercase() || c.is_ascii_digit();
    }
    let mut s = spaced.to_lowercase().replace('_', "-").replace(' ', "-").replace('/', "-");
    if let Some(stripped) = s.strip_suffix(".svg") {
        s = stripped.to_string();
    }
    // collapse repeats
    let mut out = String::with_capacity(s.len());
    let mut prev_dash = false;
    for c in s.chars() {
        if c == '-' {
            if !prev_dash {
                out.push('-');
            }
            prev_dash = true;
        } else {
            out.push(c);
            prev_dash = false;
        }
    }
    out.trim_matches('-').to_string()
}

pub fn split_set_prefix(input: &str) -> (Option<&'static str>, &str) {
    if let Some((head, rest)) = input.split_once(':') {
        let key = head.trim().to_lowercase().replace('_', "-");
        let canonical: Option<&'static str> = match key.as_str() {
            "md" | "material-symbols" | "materialdesign" | "material-symbols-outlined" => Some("material"),
            "si" | "simpleicons" | "brands" => Some("simple"),
            "tabler-icons" => Some("tabler"),
            "lucide-icons" => Some("lucide"),
            "lucide" => Some("lucide"),
            "tabler" => Some("tabler"),
            "simple" => Some("simple"),
            "material" => Some("material"),
            _ => None,
        };
        if let Some(canonical) = canonical {
            if pack::SETS.contains(&canonical) {
                return (Some(canonical), rest.trim());
            }
        }
    }
    (None, input)
}

fn levenshtein(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    if a.is_empty() {
        return b.len();
    }
    if b.is_empty() {
        return a.len();
    }
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut cur = vec![0; b.len() + 1];
    for (i, &ca) in a.iter().enumerate() {
        cur[0] = i + 1;
        for (j, &cb) in b.iter().enumerate() {
            let cost = if ca == cb { 0 } else { 1 };
            cur[j + 1] = (prev[j] + cost).min((cur[j] + 1).min(prev[j + 1] + 1));
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[b.len()]
}

pub fn suggest_in<'a>(input: &str, candidates: impl Iterator<Item = &'a str>, max: usize) -> Vec<String> {
    let norm = normalize_name(input);
    let mut scored: Vec<(usize, &str)> = candidates
        .map(|c| (levenshtein(&norm, c), c))
        .filter(|(d, _)| *d <= 3)
        .collect();
    scored.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(b.1)));
    scored.into_iter().take(max).map(|(_, c)| c.to_string()).collect()
}

/// Score a (query, name, alias) triple. Higher is better.
pub fn score_match(query_norm: &str, name: &str, matched_alias: Option<&str>) -> Option<u32> {
    if query_norm.is_empty() {
        return Some(100);
    }
    if name == query_norm {
        return Some(1000);
    }
    if let Some(a) = matched_alias {
        if a == query_norm {
            return Some(700);
        }
    }
    if name.starts_with(query_norm) {
        return Some(800);
    }
    if let Some(a) = matched_alias {
        if a.starts_with(query_norm) {
            return Some(500);
        }
    }
    // token subset: "arrow left" -> "arrow-left"
    let qtok: Vec<&str> = query_norm.split('-').filter(|s| !s.is_empty()).collect();
    if qtok.len() > 1 {
        let name_tokens: Vec<&str> = name.split('-').collect();
        if qtok.iter().all(|t| name_tokens.contains(t)) {
            return Some(600);
        }
    }
    if name.contains(query_norm) {
        return Some(400);
    }
    if let Some(a) = matched_alias {
        if a.contains(query_norm) {
            return Some(300);
        }
    }
    let d = levenshtein(query_norm, name);
    if d <= 2 {
        return Some(200 - (d as u32) * 50);
    }
    None
}
