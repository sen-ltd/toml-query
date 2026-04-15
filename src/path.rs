//! Path parser.
//!
//! Dot-paths look like `a.b.c`, with optional `[N]` array indexing:
//!   package.name
//!   dependencies.serde.version
//!   bin[0].name
//!   workspace.members[2]
//!
//! Grammar (informal):
//!   path    := segment ( '.' segment )*
//!   segment := key index*
//!   key     := [A-Za-z0-9_-]+   (empty allowed via quoted keys — not supported)
//!   index   := '[' digits ']'
//!
//! Parse errors are returned as `PathError` and mapped to exit code 2 in main.

use std::fmt;

/// One component of a parsed path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Segment {
    Key(String),
    Index(usize),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathError {
    pub msg: String,
}

impl fmt::Display for PathError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "path parse error: {}", self.msg)
    }
}

impl std::error::Error for PathError {}

fn err(msg: impl Into<String>) -> PathError {
    PathError { msg: msg.into() }
}

/// Parse a dot-path into a vector of segments.
///
/// Empty input yields an empty vector (which addresses the root).
pub fn parse(input: &str) -> Result<Vec<Segment>, PathError> {
    let mut out = Vec::new();
    if input.is_empty() {
        return Ok(out);
    }

    let bytes = input.as_bytes();
    let mut i = 0usize;
    let mut expecting_key = true;

    while i < bytes.len() {
        let c = bytes[i];
        if expecting_key {
            // Read a key up to '.' or '[' or end.
            let start = i;
            while i < bytes.len() && bytes[i] != b'.' && bytes[i] != b'[' {
                i += 1;
            }
            if start == i {
                return Err(err(format!("empty key at position {}", start)));
            }
            let key = std::str::from_utf8(&bytes[start..i])
                .map_err(|_| err("non-utf8 in path"))?
                .to_string();
            out.push(Segment::Key(key));
            expecting_key = false;
            continue;
        }

        match c {
            b'.' => {
                i += 1;
                expecting_key = true;
            }
            b'[' => {
                // Read digits until ']'.
                i += 1;
                let start = i;
                while i < bytes.len() && bytes[i].is_ascii_digit() {
                    i += 1;
                }
                if start == i {
                    return Err(err("expected digit after '['"));
                }
                if i >= bytes.len() || bytes[i] != b']' {
                    return Err(err("missing ']'"));
                }
                let digits = std::str::from_utf8(&bytes[start..i]).unwrap();
                let n: usize = digits
                    .parse()
                    .map_err(|_| err(format!("bad index '{}'", digits)))?;
                out.push(Segment::Index(n));
                i += 1; // consume ']'
            }
            other => {
                return Err(err(format!(
                    "unexpected byte '{}' at position {}",
                    other as char, i
                )));
            }
        }
    }

    if expecting_key {
        return Err(err("trailing '.'"));
    }

    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simple_key() {
        assert_eq!(parse("package").unwrap(), vec![Segment::Key("package".into())]);
    }

    #[test]
    fn dotted_keys() {
        assert_eq!(
            parse("package.name").unwrap(),
            vec![Segment::Key("package".into()), Segment::Key("name".into())]
        );
    }

    #[test]
    fn deep_dotted_keys() {
        assert_eq!(
            parse("a.b.c.d").unwrap(),
            vec![
                Segment::Key("a".into()),
                Segment::Key("b".into()),
                Segment::Key("c".into()),
                Segment::Key("d".into()),
            ]
        );
    }

    #[test]
    fn array_index() {
        assert_eq!(
            parse("bin[0]").unwrap(),
            vec![Segment::Key("bin".into()), Segment::Index(0)]
        );
    }

    #[test]
    fn array_index_then_key() {
        assert_eq!(
            parse("bin[2].name").unwrap(),
            vec![
                Segment::Key("bin".into()),
                Segment::Index(2),
                Segment::Key("name".into()),
            ]
        );
    }

    #[test]
    fn multiple_indices() {
        assert_eq!(
            parse("matrix[1][2]").unwrap(),
            vec![
                Segment::Key("matrix".into()),
                Segment::Index(1),
                Segment::Index(2),
            ]
        );
    }

    #[test]
    fn empty_is_root() {
        assert_eq!(parse("").unwrap(), vec![]);
    }

    #[test]
    fn bad_missing_close_bracket() {
        assert!(parse("bin[0").is_err());
    }

    #[test]
    fn bad_non_digit_index() {
        assert!(parse("bin[abc]").is_err());
    }

    #[test]
    fn bad_trailing_dot() {
        assert!(parse("a.").is_err());
    }

    #[test]
    fn bad_empty_key() {
        assert!(parse(".foo").is_err());
    }

    #[test]
    fn key_with_dash_and_underscore() {
        assert_eq!(
            parse("some-key.other_key").unwrap(),
            vec![
                Segment::Key("some-key".into()),
                Segment::Key("other_key".into()),
            ]
        );
    }
}
