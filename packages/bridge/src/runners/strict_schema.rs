//! Codex's --output-schema uses OpenAI strict structured outputs, where every property must be
//! listed in "required". Optional properties become nullable instead; `strip_nulls` undoes that
//! on the answer so Claymod's own schema sees the original shape.

use serde_json::{Map, Value, json};

/// Not accepted by every strict-mode model; Claymod validates lengths itself afterwards.
const UNSUPPORTED: &[&str] = &["$schema", "minLength", "maxLength"];

pub fn to_strict_schema(schema: &Map<String, Value>) -> Map<String, Value> {
    let mut out = schema.clone();
    for key in UNSUPPORTED {
        out.remove(*key);
    }
    if let Some(Value::Object(properties)) = schema.get("properties") {
        let required: Vec<&str> = schema
            .get("required")
            .and_then(Value::as_array)
            .map(|list| list.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        let mut strict_properties = Map::new();
        for (key, value) in properties {
            let strict = match value {
                Value::Object(object) => {
                    let strict = to_strict_schema(object);
                    Value::Object(if required.contains(&key.as_str()) { strict } else { nullable(strict) })
                }
                // Boolean schemas (true/false) are kept as they are.
                other => other.clone(),
            };
            strict_properties.insert(key.clone(), strict);
        }
        let names: Vec<Value> = strict_properties.keys().map(|k| Value::String(k.clone())).collect();
        out.insert("properties".into(), Value::Object(strict_properties));
        out.insert("required".into(), Value::Array(names));
        out.insert("additionalProperties".into(), Value::Bool(false));
    }
    if let Some(Value::Object(items)) = schema.get("items") {
        out.insert("items".into(), Value::Object(to_strict_schema(items)));
    }
    out
}

fn nullable(schema: Map<String, Value>) -> Map<String, Value> {
    if let Some(Value::String(kind)) = schema.get("type") {
        let mut with_null = schema.clone();
        with_null.insert("type".into(), json!([kind, "null"]));
        if let Some(Value::Array(values)) = schema.get("enum") {
            let mut values = values.clone();
            values.push(Value::Null);
            with_null.insert("enum".into(), Value::Array(values));
        }
        return with_null;
    }
    let mut any_of = Map::new();
    any_of.insert("anyOf".into(), json!([schema, { "type": "null" }]));
    any_of
}

/// Removes top-level null fields from a JSON object answer; other text is returned unchanged.
pub fn strip_nulls(text: &str) -> String {
    match serde_json::from_str::<Value>(text) {
        Ok(Value::Object(object)) => {
            let kept: Map<String, Value> = object.into_iter().filter(|(_, v)| !v.is_null()).collect();
            Value::Object(kept).to_string()
        }
        _ => text.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::SHARED;

    #[test]
    fn every_property_required_with_optional_ones_nullable() {
        let strict = to_strict_schema(&SHARED.mod_draft_schema);
        let original: Vec<&String> = SHARED.mod_draft_schema["properties"].as_object().unwrap().keys().collect();
        let required: Vec<&str> = strict["required"].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect();
        assert_eq!(required, original.iter().map(|k| k.as_str()).collect::<Vec<_>>());
        let props = strict["properties"].as_object().unwrap();
        assert_eq!(props["css"]["type"], json!(["string", "null"]));
        assert_eq!(props["name"]["type"], json!("string"));
        assert!(strict.get("$schema").is_none());
        assert!(props["name"].get("minLength").is_none());
    }

    #[test]
    fn applies_to_nested_objects() {
        let strict = to_strict_schema(&SHARED.mod_draft_schema);
        let items = &strict["properties"]["checks"]["items"];
        assert_eq!(items["additionalProperties"], json!(false));
        assert_eq!(items["required"], json!(["selector", "expect"]));
    }

    #[test]
    fn strip_nulls_restores_the_optional_shape() {
        assert_eq!(strip_nulls(r#"{"a":1,"css":null,"js":null}"#), r#"{"a":1}"#);
        assert_eq!(strip_nulls("not json"), "not json");
    }
}
