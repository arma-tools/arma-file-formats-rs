//! Text for people: file contents and summaries.

use std::{borrow::Cow, fmt::Write};

use anyhow::{Result, ensure};
use arma_file_formats::real_virtuality::rap::Cfg;
use serde_json::{Map, Value};

const RAP_MAGIC: &[u8] = b"\0raP";

/// Whether `head`, the start of a file, is a rapified (binary) config. Some are LZSS compressed,
/// the magic comes after the first flag byte then.
pub fn is_rapified(head: &[u8]) -> bool {
    head.starts_with(RAP_MAGIC) || head.get(1..5) == Some(RAP_MAGIC)
}

/// The contents as text, rapified configs as their source. Fails for other binary files.
pub fn to_text(data: &[u8]) -> Result<Cow<'_, str>> {
    if is_rapified(data) {
        return Ok(Cfg::read_data(data)?.to_string().into());
    }
    as_text(data)
}

/// The contents of a text file, invalid UTF-8 is replaced.
pub fn as_text(data: &[u8]) -> Result<Cow<'_, str>> {
    ensure!(!data.contains(&0), "not a text file");
    Ok(String::from_utf8_lossy(data))
}

/// Names in files can be anything, also line breaks and terminal sequences: escapes them.
pub fn clean(text: &str) -> Cow<'_, str> {
    if !text.contains(char::is_control) {
        return text.into();
    }
    let mut cleaned = String::with_capacity(text.len());
    for c in text.chars() {
        if c.is_control() {
            cleaned.extend(c.escape_default());
        } else {
            cleaned.push(c);
        }
    }
    cleaned.into()
}

/// Indented `key: value` lines, without empty lists.
pub fn summary(info: &Map<String, Value>) -> String {
    let mut out = String::new();
    write_map(&mut out, info, 0);
    out
}

fn write_map(out: &mut String, map: &Map<String, Value>, indent: usize) {
    for (key, value) in map {
        let key = clean(key);
        // Writing to a string can't fail
        let _ = match value {
            Value::Object(map) if map.is_empty() => Ok(()),
            Value::Array(list) if list.is_empty() => Ok(()),
            Value::Object(map) => {
                let result = writeln!(out, "{:indent$}{key}:", "");
                write_map(out, map, indent + 2);
                result
            }
            Value::Array(list) if !fits_line(list) => {
                let result = writeln!(out, "{:indent$}{key}:", "");
                for item in list {
                    let _ = writeln!(out, "{:indent$}  - {}", "", inline(item));
                }
                result
            }
            value => writeln!(out, "{:indent$}{key}: {}", "", inline(value)),
        };
    }
}

fn fits_line(list: &[Value]) -> bool {
    list.iter().all(|item| !item.is_object())
        && list
            .iter()
            .map(|item| inline(item).len() + 2)
            .sum::<usize>()
            <= 80
}

fn inline(value: &Value) -> String {
    match value {
        Value::String(text) => clean(text).into_owned(),
        Value::Array(list) => list.iter().map(inline).collect::<Vec<_>>().join(", "),
        Value::Object(map) => map
            .iter()
            .map(|(key, value)| format!("{}: {}", clean(key), inline(value)))
            .collect::<Vec<_>>()
            .join(", "),
        value => value.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn summaries() {
        let info = json!({
            "format": "X",
            "size": [1.5, 2],
            "empty": {},
            "lods": [{"a": 1, "b": "x\ny"}],
            "materials": {"m\u{1b}[31m": "path"},
        });
        assert_eq!(
            summary(info.as_object().unwrap()),
            "format: X\nsize: 1.5, 2\nlods:\n  - a: 1, b: x\\ny\n\
             materials:\n  m\\u{1b}[31m: path\n"
        );
    }

    #[test]
    fn binary_is_no_text() {
        assert!(to_text(b"a\0b").is_err());
        assert_eq!(to_text(b"caf\xe9").unwrap(), "caf\u{fffd}");
    }
}
