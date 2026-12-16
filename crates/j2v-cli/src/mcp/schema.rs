use std::sync::Arc;
use rmcp::model::Tool;
use serde_json::Value;

/// Sanitizes a JSON Schema value so that:
/// 1. Array-based types (e.g. `type: ["string", "null"]`) are converted to `anyOf: [{"type": "string"}, {"type": "null"}]`.
///    This resolves OpenAPI 3.0 / Gemini function declaration warnings and prevents client-side tool rejection.
/// 2. Properties without validation keywords (e.g. `project: {}`, `times: {}`, `patch: {}`) receive explicit type definitions
///    (e.g. `{"anyOf": [{"type": "object", "additionalProperties": true}, {"type": "string"}, {"type": "null"}]}`).
pub fn sanitize_json_schema(val: &mut Value) {
    match val {
        Value::Object(map) => {
            // 1. Convert array types to anyOf branches
            if let Some(type_val) = map.remove("type") {
                match type_val {
                    Value::Array(types) => {
                        if types.len() == 1 {
                            map.insert("type".to_string(), types[0].clone());
                        } else if !types.is_empty() {
                            let any_of: Vec<Value> = types
                                .into_iter()
                                .map(|t| serde_json::json!({ "type": t }))
                                .collect();
                            map.insert("anyOf".to_string(), Value::Array(any_of));
                        }
                    }
                    other => {
                        map.insert("type".to_string(), other);
                    }
                }
            }

            // 2. Check properties for missing validation keywords
            if let Some(Value::Object(props)) = map.get_mut("properties") {
                for (prop_name, prop_val) in props.iter_mut() {
                    if let Value::Object(prop_map) = prop_val {
                        let has_validation = prop_map.contains_key("type")
                            || prop_map.contains_key("anyOf")
                            || prop_map.contains_key("oneOf")
                            || prop_map.contains_key("allOf")
                            || prop_map.contains_key("$ref")
                            || prop_map.contains_key("enum")
                            || prop_map.contains_key("const");

                        if !has_validation {
                            match prop_name.as_str() {
                                "project" | "projectJson" => {
                                    prop_map.insert(
                                        "anyOf".to_string(),
                                        serde_json::json!([
                                            { "type": "object", "additionalProperties": true },
                                            { "type": "string" },
                                            { "type": "null" }
                                        ]),
                                    );
                                }
                                "times" => {
                                    prop_map.insert(
                                        "anyOf".to_string(),
                                        serde_json::json!([
                                            { "type": "array", "items": { "type": "string" } },
                                            { "type": "string" },
                                            { "type": "null" }
                                        ]),
                                    );
                                }
                                "patch" => {
                                    prop_map.insert(
                                        "anyOf".to_string(),
                                        serde_json::json!([
                                            {
                                                "type": "array",
                                                "items": { "type": "object", "additionalProperties": true }
                                            },
                                            { "type": "string" }
                                        ]),
                                    );
                                }
                                _ => {
                                    prop_map.insert(
                                        "type".to_string(),
                                        serde_json::json!("object"),
                                    );
                                    prop_map.insert(
                                        "additionalProperties".to_string(),
                                        serde_json::json!(true),
                                    );
                                }
                            }
                        }
                    }
                }
            }

            // 3. Recurse into all object fields (properties, items, anyOf, etc.)
            for child in map.values_mut() {
                sanitize_json_schema(child);
            }
        }
        Value::Array(arr) => {
            for child in arr {
                sanitize_json_schema(child);
            }
        }
        _ => {}
    }
}

/// Sanitizes a single Tool's input and output schemas.
pub fn sanitize_tool(tool: &mut Tool) {
    let mut schema_val = Value::Object((*tool.input_schema).clone());
    sanitize_json_schema(&mut schema_val);
    if let Value::Object(map) = schema_val {
        tool.input_schema = Arc::new(map);
    }

    if let Some(output_schema) = &tool.output_schema {
        let mut out_val = Value::Object((**output_schema).clone());
        sanitize_json_schema(&mut out_val);
        if let Value::Object(map) = out_val {
            tool.output_schema = Some(Arc::new(map));
        }
    }
}

/// Sanitizes a list of Tools.
pub fn sanitize_tools(mut tools: Vec<Tool>) -> Vec<Tool> {
    for tool in &mut tools {
        sanitize_tool(tool);
    }
    tools
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_sanitize_array_type() {
        let mut schema = json!({
            "type": "object",
            "properties": {
                "format": {
                    "type": ["string", "null"],
                    "description": "Image format"
                },
                "quality": {
                    "type": ["integer", "null"]
                }
            }
        });

        sanitize_json_schema(&mut schema);

        assert_eq!(
            schema["properties"]["format"]["anyOf"],
            json!([{"type": "string"}, {"type": "null"}])
        );
        assert!(schema["properties"]["format"].get("type").is_none());

        assert_eq!(
            schema["properties"]["quality"]["anyOf"],
            json!([{"type": "integer"}, {"type": "null"}])
        );
        assert!(schema["properties"]["quality"].get("type").is_none());
    }

    #[test]
    fn test_sanitize_missing_validation_keywords() {
        let mut schema = json!({
            "type": "object",
            "properties": {
                "project": {
                    "description": "Inline J2V video project JSON object or string."
                },
                "times": {
                    "description": "Explicit time selectors"
                },
                "patch": {
                    "description": "Array of patches"
                },
                "other": {
                    "description": "Something else"
                }
            }
        });

        sanitize_json_schema(&mut schema);

        assert_eq!(
            schema["properties"]["project"]["anyOf"],
            json!([
                { "type": "object", "additionalProperties": true },
                { "type": "string" },
                { "type": "null" }
            ])
        );
        assert_eq!(
            schema["properties"]["times"]["anyOf"],
            json!([
                { "type": "array", "items": { "type": "string" } },
                { "type": "string" },
                { "type": "null" }
            ])
        );
        assert_eq!(
            schema["properties"]["patch"]["anyOf"],
            json!([
                { "type": "array", "items": { "type": "object", "additionalProperties": true } },
                { "type": "string" }
            ])
        );
        assert_eq!(
            schema["properties"]["other"]["type"],
            json!("object")
        );
        assert_eq!(
            schema["properties"]["other"]["additionalProperties"],
            json!(true)
        );
    }
}
