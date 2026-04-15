//! Query walker and in-place edit.
//!
//! Given a parsed path (from `path::parse`) and a `toml::Value`, walk the tree
//! and return an immutable or mutable reference to the addressed sub-value.
//!
//! The walker is intentionally dumb: it only supports keys into tables and
//! integer indices into arrays. It does not support `*`, slicing, or
//! filtering — that's intentional scope discipline for v0.1.

use crate::path::Segment;
use toml::Value;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QueryError {
    NotFound(String),
    TypeMismatch(String),
}

impl std::fmt::Display for QueryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            QueryError::NotFound(s) => write!(f, "not found: {}", s),
            QueryError::TypeMismatch(s) => write!(f, "type mismatch: {}", s),
        }
    }
}

impl std::error::Error for QueryError {}

/// Walk the `Value` following `segments`, returning a shared reference to the
/// addressed sub-value.
///
/// `NotFound` is returned when a key is missing or an index is out of range.
/// `TypeMismatch` is returned when a key segment hits a non-table or an index
/// segment hits a non-array (e.g. `pkg[0]` against `pkg = "x"`).
pub fn get<'a>(root: &'a Value, segments: &[Segment]) -> Result<&'a Value, QueryError> {
    let mut cur = root;
    for (i, seg) in segments.iter().enumerate() {
        match seg {
            Segment::Key(k) => {
                let table = cur.as_table().ok_or_else(|| {
                    QueryError::TypeMismatch(format!(
                        "segment {} (key '{}'): parent is not a table",
                        i, k
                    ))
                })?;
                cur = table
                    .get(k)
                    .ok_or_else(|| QueryError::NotFound(format!("key '{}'", k)))?;
            }
            Segment::Index(n) => {
                let arr = cur.as_array().ok_or_else(|| {
                    QueryError::TypeMismatch(format!(
                        "segment {} ([{}]): parent is not an array",
                        i, n
                    ))
                })?;
                cur = arr
                    .get(*n)
                    .ok_or_else(|| QueryError::NotFound(format!("index {}", n)))?;
            }
        }
    }
    Ok(cur)
}

/// Return `true` if the path resolves.
pub fn exists(root: &Value, segments: &[Segment]) -> bool {
    get(root, segments).is_ok()
}

/// Set the value at `segments` to `new_value`.
///
/// Intermediate tables are auto-created when missing. Intermediate arrays are
/// NOT auto-extended (would be ambiguous — create them explicitly first).
///
/// Returns an error if an intermediate segment has the wrong type (e.g. trying
/// to descend into a string).
pub fn set(root: &mut Value, segments: &[Segment], new_value: Value) -> Result<(), QueryError> {
    if segments.is_empty() {
        *root = new_value;
        return Ok(());
    }

    let mut cur = root;
    for (i, seg) in segments.iter().enumerate() {
        let is_last = i == segments.len() - 1;
        match seg {
            Segment::Key(k) => {
                if !cur.is_table() {
                    return Err(QueryError::TypeMismatch(format!(
                        "segment {} (key '{}'): parent is not a table",
                        i, k
                    )));
                }
                let table = cur.as_table_mut().unwrap();
                if is_last {
                    table.insert(k.clone(), new_value);
                    return Ok(());
                }
                // Auto-create intermediate table if missing.
                if !table.contains_key(k) {
                    table.insert(k.clone(), Value::Table(toml::value::Table::new()));
                }
                cur = table.get_mut(k).unwrap();
            }
            Segment::Index(n) => {
                let arr = cur.as_array_mut().ok_or_else(|| {
                    QueryError::TypeMismatch(format!(
                        "segment {} ([{}]): parent is not an array",
                        i, n
                    ))
                })?;
                if *n >= arr.len() {
                    return Err(QueryError::NotFound(format!("index {}", n)));
                }
                if is_last {
                    arr[*n] = new_value;
                    return Ok(());
                }
                cur = &mut arr[*n];
            }
        }
    }
    Ok(())
}

/// List the keys of a table, sorted alphabetically.
pub fn keys(value: &Value) -> Result<Vec<String>, QueryError> {
    let t = value
        .as_table()
        .ok_or_else(|| QueryError::TypeMismatch("value is not a table".into()))?;
    let mut ks: Vec<String> = t.keys().cloned().collect();
    ks.sort();
    Ok(ks)
}

/// Length of an array, or number of keys in a table.
pub fn length(value: &Value) -> Result<usize, QueryError> {
    if let Some(a) = value.as_array() {
        return Ok(a.len());
    }
    if let Some(t) = value.as_table() {
        return Ok(t.len());
    }
    Err(QueryError::TypeMismatch(
        "value is neither an array nor a table".into(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::path::parse;

    fn sample() -> Value {
        r#"
[package]
name = "example"
version = "0.1.0"

[dependencies]
serde = { version = "1.0" }
toml = "0.8"

[[bin]]
name = "myapp"
path = "src/main.rs"

[[bin]]
name = "helper"
path = "src/helper.rs"
"#
        .parse()
        .unwrap()
    }

    #[test]
    fn get_string_leaf() {
        let v = sample();
        let s = get(&v, &parse("package.name").unwrap()).unwrap();
        assert_eq!(s.as_str(), Some("example"));
    }

    #[test]
    fn get_nested_string() {
        let v = sample();
        let s = get(&v, &parse("dependencies.serde.version").unwrap()).unwrap();
        assert_eq!(s.as_str(), Some("1.0"));
    }

    #[test]
    fn get_array_element() {
        let v = sample();
        let s = get(&v, &parse("bin[0].name").unwrap()).unwrap();
        assert_eq!(s.as_str(), Some("myapp"));
        let s = get(&v, &parse("bin[1].name").unwrap()).unwrap();
        assert_eq!(s.as_str(), Some("helper"));
    }

    #[test]
    fn get_missing_key() {
        let v = sample();
        let err = get(&v, &parse("package.nope").unwrap()).unwrap_err();
        assert!(matches!(err, QueryError::NotFound(_)));
    }

    #[test]
    fn get_out_of_range() {
        let v = sample();
        let err = get(&v, &parse("bin[99]").unwrap()).unwrap_err();
        assert!(matches!(err, QueryError::NotFound(_)));
    }

    #[test]
    fn get_type_mismatch() {
        let v = sample();
        let err = get(&v, &parse("package.name.inner").unwrap()).unwrap_err();
        assert!(matches!(err, QueryError::TypeMismatch(_)));
    }

    #[test]
    fn exists_true_false() {
        let v = sample();
        assert!(exists(&v, &parse("package.name").unwrap()));
        assert!(!exists(&v, &parse("package.nope").unwrap()));
    }

    #[test]
    fn keys_sorted() {
        let v = sample();
        let deps = get(&v, &parse("dependencies").unwrap()).unwrap();
        assert_eq!(keys(deps).unwrap(), vec!["serde", "toml"]);
    }

    #[test]
    fn length_array_and_table() {
        let v = sample();
        assert_eq!(length(get(&v, &parse("bin").unwrap()).unwrap()).unwrap(), 2);
        assert_eq!(
            length(get(&v, &parse("dependencies").unwrap()).unwrap()).unwrap(),
            2
        );
    }

    #[test]
    fn length_on_scalar_errors() {
        let v = sample();
        let leaf = get(&v, &parse("package.name").unwrap()).unwrap();
        assert!(length(leaf).is_err());
    }

    #[test]
    fn set_existing_leaf() {
        let mut v = sample();
        set(
            &mut v,
            &parse("package.name").unwrap(),
            Value::String("renamed".into()),
        )
        .unwrap();
        assert_eq!(
            get(&v, &parse("package.name").unwrap()).unwrap().as_str(),
            Some("renamed")
        );
    }

    #[test]
    fn set_creates_intermediate_table() {
        let mut v = sample();
        set(
            &mut v,
            &parse("profile.release.opt-level").unwrap(),
            Value::String("z".into()),
        )
        .unwrap();
        assert_eq!(
            get(&v, &parse("profile.release.opt-level").unwrap())
                .unwrap()
                .as_str(),
            Some("z")
        );
    }

    #[test]
    fn set_array_element() {
        let mut v = sample();
        set(
            &mut v,
            &parse("bin[0].name").unwrap(),
            Value::String("renamed-bin".into()),
        )
        .unwrap();
        assert_eq!(
            get(&v, &parse("bin[0].name").unwrap()).unwrap().as_str(),
            Some("renamed-bin")
        );
    }
}
