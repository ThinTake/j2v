use serde_json::Value;
use std::collections::HashMap;

/// Recursively replaces `${key}` and `$key` patterns in string values within JSON AST.
pub fn substitute_variables(value: &mut Value, variables: &HashMap<String, String>) {
    if variables.is_empty() {
        return;
    }

    match value {
        Value::String(s) => {
            let mut resolved = s.clone();
            for (key, val) in variables {
                let curly_pattern = format!("${{{}}}", key);
                let bare_pattern = format!("${}", key);
                if resolved.contains(&curly_pattern) {
                    resolved = resolved.replace(&curly_pattern, val);
                }
                if resolved.contains(&bare_pattern) {
                    resolved = resolved.replace(&bare_pattern, val);
                }
            }
            *s = resolved;
        }
        Value::Array(arr) => {
            for item in arr {
                substitute_variables(item, variables);
            }
        }
        Value::Object(map) => {
            for (_, item) in map {
                substitute_variables(item, variables);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vars() -> HashMap<String, String> {
        HashMap::from([
            ("accent".to_string(), "#FF4F00".to_string()),
            ("bg".to_string(), "#0b0f19".to_string()),
        ])
    }

    #[test]
    fn substitutes_both_syntaxes_in_style_strings() {
        let mut v = serde_json::json!({
            "style": { "color": "${accent}", "background": "$bg" }
        });
        substitute_variables(&mut v, &vars());
        assert_eq!(v["style"]["color"], "#FF4F00");
        assert_eq!(v["style"]["background"], "#0b0f19");
    }

    #[test]
    fn substitutes_variables_inside_inline_svg_content() {
        // Inline `<svg content="...">` and `attrs.src="data:..."` are plain
        // JSON strings, so palette variables expand there exactly like they
        // do in style objects — diagram theming across palette shifts.
        let mut v = serde_json::json!({
            "tag": "svg",
            "content": "<svg viewBox=\"0 0 100 100\"><rect fill=\"${accent}\" stroke=\"$bg\"/></svg>",
            "attrs": { "src": "data:image/svg+xml,<circle fill='${accent}'/>" }
        });
        substitute_variables(&mut v, &vars());
        assert_eq!(
            v["content"],
            "<svg viewBox=\"0 0 100 100\"><rect fill=\"#FF4F00\" stroke=\"#0b0f19\"/></svg>"
        );
        assert_eq!(
            v["attrs"]["src"],
            "data:image/svg+xml,<circle fill='#FF4F00'/>"
        );
    }
}
