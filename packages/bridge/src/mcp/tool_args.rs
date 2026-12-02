//! Checks a tool call's arguments against the JSON Schema core exports for that tool. Only the
//! keywords those schemas use are supported; a test fails if core starts using another one.

use serde_json::{Map, Value};

#[cfg(test)]
const KNOWN_KEYWORDS: [&str; 9] = [
    "$schema",
    "type",
    "properties",
    "required",
    "additionalProperties",
    "propertyNames",
    "minLength",
    "maxLength",
    "description",
];

fn length(text: &str) -> u64 {
    // Zod counts UTF-16 code units, like JavaScript's String.length.
    text.encode_utf16().count() as u64
}

fn check_string(schema: &Map<String, Value>, text: &str, at: &str) -> Result<(), String> {
    let size = length(text);
    if let Some(min) = schema.get("minLength").and_then(Value::as_u64)
        && size < min
    {
        return Err(format!("{at}: must be at least {min} characters"));
    }
    if let Some(max) = schema.get("maxLength").and_then(Value::as_u64)
        && size > max
    {
        return Err(format!("{at}: must be at most {max} characters"));
    }
    Ok(())
}

fn check_object(schema: &Map<String, Value>, object: &Map<String, Value>, at: &str) -> Result<(), String> {
    let empty = Map::new();
    let properties = schema.get("properties").and_then(Value::as_object).unwrap_or(&empty);
    for required in schema.get("required").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str) {
        if !object.contains_key(required) {
            return Err(format!("{at}.{required}: required"));
        }
    }
    for (key, value) in object {
        match properties.get(key) {
            Some(Value::Object(property)) => check(property, value, &format!("{at}.{key}"))?,
            Some(_) => {}
            None if schema.get("additionalProperties") == Some(&Value::Bool(false)) => {
                return Err(format!("{at}: unknown key '{key}'"));
            }
            None => {}
        }
    }
    Ok(())
}

/// Ok, or the first problem found, as "path: what's wrong".
pub fn check(schema: &Map<String, Value>, value: &Value, at: &str) -> Result<(), String> {
    match (schema.get("type").and_then(Value::as_str), value) {
        (None, _) => Ok(()),
        (Some("string"), Value::String(text)) => check_string(schema, text, at),
        (Some("object"), Value::Object(object)) => check_object(schema, object, at),
        (Some(expected), _) => Err(format!("{at}: expected {expected}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::SHARED;
    use serde_json::json;

    fn schema(tool: &str) -> &'static Map<String, Value> {
        &SHARED.tools.iter().find(|t| t.name == tool).unwrap().input_schema
    }

    fn walk_keywords(value: &Value, seen: &mut Vec<String>) {
        if let Value::Object(object) = value {
            for (key, child) in object {
                seen.push(key.clone());
                if key == "properties" {
                    for property in child.as_object().into_iter().flat_map(|p| p.values()) {
                        walk_keywords(property, seen);
                    }
                } else {
                    walk_keywords(child, seen);
                }
            }
        }
    }

    #[test]
    fn core_schemas_use_only_supported_keywords() {
        for tool in &SHARED.tools {
            let mut seen = vec![];
            walk_keywords(&Value::Object(tool.input_schema.clone()), &mut seen);
            for keyword in seen {
                assert!(KNOWN_KEYWORDS.contains(&keyword.as_str()), "{}: unsupported keyword {keyword}", tool.name);
            }
        }
    }

    #[test]
    fn accepts_valid_arguments() {
        assert!(check(schema("get_active_page"), &json!({}), "args").is_ok());
        assert!(check(schema("list_mods"), &json!({ "site": "example.com" }), "args").is_ok());
        assert!(check(schema("save_mod"), &json!({ "mod": { "name": "x" }, "replaces": "id" }), "args").is_ok());
    }

    #[test]
    fn rejects_invalid_arguments() {
        assert!(check(schema("get_active_page"), &json!({ "x": 1 }), "args").is_err());
        assert!(check(schema("get_mod_status"), &json!({}), "args").is_err());
        assert!(check(schema("get_mod_status"), &json!({ "id": "" }), "args").is_err());
        assert!(check(schema("list_mods"), &json!({ "site": "x".repeat(254) }), "args").is_err());
        assert!(check(schema("preview_mod"), &json!({ "mod": "css" }), "args").is_err());
        assert!(check(schema("list_mods"), &json!([]), "args").is_err());
    }
}
