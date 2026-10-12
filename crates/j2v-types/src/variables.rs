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
