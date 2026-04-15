//! Output formatters.
//!
//! Three modes:
//!   raw  — plain string for scalar leaves, compact JSON for tables/arrays.
//!          This is the default because shell users usually want to capture
//!          a scalar into a variable without quote-stripping.
//!   json — always JSON, always valid JSON output.
//!   toml — re-serialize the sub-value as TOML. Works for tables; for scalars
//!          we wrap them under a dummy `value = ...` key because TOML has no
//!          concept of a top-level bare scalar.

use serde_json::Value as JsonValue;
use toml::Value as TomlValue;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Raw,
    Json,
    Toml,
}

/// Format a `toml::Value` for output.
pub fn render(value: &TomlValue, format: Format) -> Result<String, String> {
    match format {
        Format::Raw => Ok(render_raw(value)),
        Format::Json => {
            let j = toml_to_json(value);
            serde_json::to_string(&j).map_err(|e| e.to_string())
        }
        Format::Toml => render_toml(value),
    }
}

/// Raw output: scalars print bare, composites print as compact JSON.
///
/// This is the "useful in shell scripts" default: `VERSION=$(toml-query ...)`
/// gives you `1.0` without surrounding quotes.
pub fn render_raw(value: &TomlValue) -> String {
    match value {
        TomlValue::String(s) => s.clone(),
        TomlValue::Integer(i) => i.to_string(),
        TomlValue::Float(f) => f.to_string(),
        TomlValue::Boolean(b) => b.to_string(),
        TomlValue::Datetime(d) => d.to_string(),
        TomlValue::Array(_) | TomlValue::Table(_) => {
            let j = toml_to_json(value);
            serde_json::to_string(&j).unwrap_or_default()
        }
    }
}

fn render_toml(value: &TomlValue) -> Result<String, String> {
    match value {
        TomlValue::Table(t) => toml::to_string(t).map_err(|e| e.to_string()),
        other => {
            // Wrap scalars in a dummy table so TOML round-trips.
            let mut wrap = toml::value::Table::new();
            wrap.insert("value".to_string(), other.clone());
            toml::to_string(&wrap).map_err(|e| e.to_string())
        }
    }
}

/// Convert `toml::Value` to `serde_json::Value`.
///
/// TOML datetimes map to JSON strings (their TOML textual form). TOML
/// integers are i64 which fits JSON number semantics via serde_json's Number.
pub fn toml_to_json(value: &TomlValue) -> JsonValue {
    match value {
        TomlValue::String(s) => JsonValue::String(s.clone()),
        TomlValue::Integer(i) => JsonValue::Number((*i).into()),
        TomlValue::Float(f) => serde_json::Number::from_f64(*f)
            .map(JsonValue::Number)
            .unwrap_or(JsonValue::Null),
        TomlValue::Boolean(b) => JsonValue::Bool(*b),
        TomlValue::Datetime(d) => JsonValue::String(d.to_string()),
        TomlValue::Array(a) => JsonValue::Array(a.iter().map(toml_to_json).collect()),
        TomlValue::Table(t) => {
            let mut obj = serde_json::Map::new();
            for (k, v) in t {
                obj.insert(k.clone(), toml_to_json(v));
            }
            JsonValue::Object(obj)
        }
    }
}

/// Parse an `--edit` RHS string into a `toml::Value` based on a type hint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditType {
    String,
    Int,
    Float,
    Bool,
    Json,
}

pub fn parse_edit_value(raw: &str, ty: EditType) -> Result<TomlValue, String> {
    match ty {
        EditType::String => Ok(TomlValue::String(raw.to_string())),
        EditType::Int => raw
            .parse::<i64>()
            .map(TomlValue::Integer)
            .map_err(|e| format!("bad int: {}", e)),
        EditType::Float => raw
            .parse::<f64>()
            .map(TomlValue::Float)
            .map_err(|e| format!("bad float: {}", e)),
        EditType::Bool => match raw {
            "true" => Ok(TomlValue::Boolean(true)),
            "false" => Ok(TomlValue::Boolean(false)),
            _ => Err(format!("bad bool: '{}'", raw)),
        },
        EditType::Json => {
            let j: JsonValue = serde_json::from_str(raw).map_err(|e| format!("bad json: {}", e))?;
            json_to_toml(&j).ok_or_else(|| "JSON value has no TOML equivalent (e.g. null)".into())
        }
    }
}

/// Convert `serde_json::Value` back to `toml::Value` (best-effort, since
/// TOML has no `null`).
pub fn json_to_toml(value: &JsonValue) -> Option<TomlValue> {
    match value {
        JsonValue::Null => None,
        JsonValue::Bool(b) => Some(TomlValue::Boolean(*b)),
        JsonValue::Number(n) => {
            if let Some(i) = n.as_i64() {
                Some(TomlValue::Integer(i))
            } else {
                n.as_f64().map(TomlValue::Float)
            }
        }
        JsonValue::String(s) => Some(TomlValue::String(s.clone())),
        JsonValue::Array(a) => {
            let arr: Option<Vec<TomlValue>> = a.iter().map(json_to_toml).collect();
            arr.map(TomlValue::Array)
        }
        JsonValue::Object(o) => {
            let mut t = toml::value::Table::new();
            for (k, v) in o {
                t.insert(k.clone(), json_to_toml(v)?);
            }
            Some(TomlValue::Table(t))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raw_string_is_bare() {
        let v = TomlValue::String("hello".into());
        assert_eq!(render_raw(&v), "hello");
    }

    #[test]
    fn raw_int_is_bare() {
        let v = TomlValue::Integer(42);
        assert_eq!(render_raw(&v), "42");
    }

    #[test]
    fn raw_bool_is_bare() {
        assert_eq!(render_raw(&TomlValue::Boolean(true)), "true");
    }

    #[test]
    fn raw_table_is_json() {
        let src = r#"name = "x"
version = 1
"#;
        let v: TomlValue = src.parse().unwrap();
        let out = render_raw(&v);
        assert!(out.contains("\"name\""));
        assert!(out.contains("\"x\""));
    }

    #[test]
    fn json_format_roundtrip() {
        let src = r#"
[pkg]
name = "x"
count = 3
"#;
        let v: TomlValue = src.parse().unwrap();
        let out = render(&v, Format::Json).unwrap();
        let j: JsonValue = serde_json::from_str(&out).unwrap();
        assert_eq!(j["pkg"]["name"], "x");
        assert_eq!(j["pkg"]["count"], 3);
    }

    #[test]
    fn toml_format_scalar_wraps() {
        let v = TomlValue::String("hi".into());
        let out = render(&v, Format::Toml).unwrap();
        assert!(out.contains("value"));
        assert!(out.contains("\"hi\""));
    }

    #[test]
    fn parse_edit_int() {
        assert_eq!(
            parse_edit_value("42", EditType::Int).unwrap(),
            TomlValue::Integer(42)
        );
    }

    #[test]
    fn parse_edit_bool() {
        assert_eq!(
            parse_edit_value("true", EditType::Bool).unwrap(),
            TomlValue::Boolean(true)
        );
        assert!(parse_edit_value("maybe", EditType::Bool).is_err());
    }

    #[test]
    fn parse_edit_json_array() {
        let v = parse_edit_value("[1, 2, 3]", EditType::Json).unwrap();
        match v {
            TomlValue::Array(a) => assert_eq!(a.len(), 3),
            _ => panic!("not an array"),
        }
    }
}
