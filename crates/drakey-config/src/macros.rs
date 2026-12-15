//! The text-expansion file (F-28): `schema = 1` and one `[[macro]]` table per
//! expansion, each with a `key` and a `text`.
//!
//! It is a file of its own, not a section of the configuration. A configuration
//! file refuses unknown fields, so adding a section there would make an older
//! loader reject every file that uses it.

use drakey_core::Macros;
use drakey_methods::toml::Value;

use crate::Error;

/// The schema version of the text-expansion file.
pub const MACROS_SCHEMA_VERSION: i64 = 1;

/// Reads a text-expansion file.
///
/// # Errors
///
/// Returns an error for invalid TOML, a missing or other schema version, an
/// unknown field, an entry without a string `key` and `text`, and any entry
/// that [`Macros::new`] refuses.
pub fn parse_macros(text: &str) -> Result<Macros, Error> {
    let document = drakey_methods::toml::parse(text).map_err(|error| Error {
        message: format!("invalid TOML: {error}"),
    })?;
    let schema = document
        .get("schema")
        .and_then(Value::as_integer)
        .ok_or_else(|| Error {
            message: "the macro file must set 'schema = 1'".to_string(),
        })?;
    if schema != MACROS_SCHEMA_VERSION {
        return Err(Error {
            message: format!(
                "unsupported macro file schema {schema}; this loader reads {MACROS_SCHEMA_VERSION}"
            ),
        });
    }
    let mut entries = Vec::new();
    for (key, value) in &document {
        match key.as_str() {
            "schema" => {}
            "macro" => entries = entries_of(value)?,
            other => {
                return Err(Error {
                    message: format!("unknown field {other:?} in the macro file"),
                });
            }
        }
    }
    Macros::new(entries).map_err(|error| Error {
        message: error.to_string(),
    })
}

fn entries_of(value: &Value) -> Result<Vec<(String, String)>, Error> {
    let items = value.as_array().ok_or_else(|| Error {
        message: "'macro' must be an array of tables".to_string(),
    })?;
    let mut entries = Vec::new();
    for item in items {
        let table = item.as_table().ok_or_else(|| Error {
            message: "every 'macro' entry must be a table".to_string(),
        })?;
        for field in table.keys() {
            if !matches!(field.as_str(), "key" | "text") {
                return Err(Error {
                    message: format!("unknown field {field:?} in a 'macro' entry"),
                });
            }
        }
        let key = table
            .get("key")
            .and_then(Value::as_str)
            .ok_or_else(|| Error {
                message: "each 'macro' entry needs a string 'key'".to_string(),
            })?;
        let text = table
            .get("text")
            .and_then(Value::as_str)
            .ok_or_else(|| Error {
                message: format!("macro {key:?} needs a string 'text'"),
            })?;
        entries.push((key.to_string(), text.to_string()));
    }
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::parse_macros;

    #[test]
    fn a_macro_file_defines_its_expansions() {
        let text = "schema = 1\n[[macro]]\nkey = \"vn\"\ntext = \"Việt Nam\"\n";
        let macros = parse_macros(text).expect("valid");
        assert_eq!(macros.lookup("vn"), Some("Việt Nam"));
    }

    #[test]
    fn a_file_with_only_the_schema_defines_no_macros() {
        assert!(parse_macros("schema = 1\n").expect("valid").is_empty());
    }

    #[test]
    fn the_schema_must_be_present_and_be_this_version() {
        let missing = parse_macros("[[macro]]\nkey = \"vn\"\ntext = \"x\"\n").expect_err("missing");
        assert!(
            missing.message.contains("schema = 1"),
            "{}",
            missing.message
        );
        let newer = parse_macros("schema = 2\n").expect_err("newer");
        assert!(newer.message.contains("unsupported"), "{}", newer.message);
    }

    #[test]
    fn an_unknown_field_is_an_error_at_either_level() {
        let top = parse_macros("schema = 1\nextra = 1\n").expect_err("top");
        assert!(top.message.contains("extra"), "{}", top.message);
        let text = "schema = 1\n[[macro]]\nkey = \"vn\"\ntext = \"x\"\nnote = \"n\"\n";
        let entry = parse_macros(text).expect_err("entry");
        assert!(entry.message.contains("note"), "{}", entry.message);
    }

    #[test]
    fn an_entry_needs_a_string_key_and_text() {
        let text = "schema = 1\n[[macro]]\nkey = \"vn\"\n";
        let no_text = parse_macros(text).expect_err("text");
        assert!(no_text.message.contains("text"), "{}", no_text.message);
        let text = "schema = 1\n[[macro]]\nkey = 3\ntext = \"x\"\n";
        let number = parse_macros(text).expect_err("key");
        assert!(number.message.contains("key"), "{}", number.message);
    }

    #[test]
    fn a_refused_key_or_repeated_key_names_the_macro() {
        let text = "schema = 1\n[[macro]]\nkey = \"v1\"\ntext = \"x\"\n";
        let bad = parse_macros(text).expect_err("key");
        assert!(bad.message.contains("v1"), "{}", bad.message);
        let text = "schema = 1\n[[macro]]\nkey = \"vn\"\ntext = \"a\"\n\
                    [[macro]]\nkey = \"vn\"\ntext = \"b\"\n";
        let twice = parse_macros(text).expect_err("duplicate");
        assert!(twice.message.contains("vn"), "{}", twice.message);
    }
}
