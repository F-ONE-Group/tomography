//! A map's values as they were written, before anything is made of them.

use saphyr::{LoadableYamlNode, Scalar, Yaml};
use serde_json::{Map, Number, Value};

/// Reads YAML into the same kind of value JSON gives, with a mapping's keys in the order they were written.
pub fn from_yaml(text: &str) -> Result<Value, String> {
    let mut documents = Yaml::load_from_str(text).map_err(|error| error.to_string())?;
    Ok(if documents.is_empty() { Value::Null } else { convert(documents.swap_remove(0)) })
}

fn scalar(value: Scalar) -> Value {
    match value {
        Scalar::Null => Value::Null,
        Scalar::Boolean(flag) => Value::Bool(flag),
        Scalar::Integer(number) => Value::Number(number.into()),
        Scalar::FloatingPoint(number) => Number::from_f64(number.into_inner()).map_or(Value::Null, Value::Number),
        Scalar::String(text) => Value::String(text.into_owned()),
    }
}

fn convert(node: Yaml) -> Value {
    match node {
        Yaml::Value(value) => scalar(value),
        Yaml::Representation(text, _, _) => Value::String(text.into_owned()),
        Yaml::Sequence(items) => Value::Array(items.into_iter().map(convert).collect()),
        Yaml::Mapping(entries) => {
            let mut object = Map::new();
            for (key, value) in entries {
                object.insert(text(&convert(key)), convert(value));
            }
            Value::Object(object)
        }
        Yaml::Tagged(_, inner) => convert(*inner),
        Yaml::Alias(_) | Yaml::BadValue => Value::Null,
    }
}

/// A value as text, where the map wants a name: a string as it is, and anything else as it would be written.
pub fn text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Null => "None".to_string(),
        Value::Bool(true) => "True".to_string(),
        Value::Bool(false) => "False".to_string(),
        other => show(other),
    }
}

/// A value as the message about it shows it: as JSON, with nothing between its parts.
pub fn show(value: &Value) -> String {
    serde_json::to_string(value).unwrap_or_default()
}

/// Whether a value says anything: null, false, zero and empty text, lists and mappings do not.
pub fn given(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::Bool(flag)) => *flag,
        Some(Value::Number(number)) => number.as_f64() != Some(0.0),
        Some(Value::String(text)) => !text.is_empty(),
        Some(Value::Array(items)) => !items.is_empty(),
        Some(Value::Object(entries)) => !entries.is_empty(),
    }
}

/// The value under a key, if it says anything.
pub fn get<'a>(entry: &'a Map<String, Value>, key: &str) -> Option<&'a Value> {
    entry.get(key).filter(|value| given(Some(value)))
}

/// One string or a list of them, as a list.
pub fn strings(value: Option<&Value>) -> Result<Vec<String>, String> {
    match value {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::String(one)) => Ok(vec![one.clone()]),
        Some(Value::Array(items)) => Ok(items.iter().map(text).collect()),
        Some(other) => Err(format!("expected a string or a list, got {}", show(other))),
    }
}
