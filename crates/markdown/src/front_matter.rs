//! The YAML between `---` lines at the start of a file, as VS Code 1.150.0's
//! `extensions/markdown-language-features/src/extensions/yamlPreamble/yamlPreamble.ts` reads and
//! shows it (MIT, Copyright (c) Microsoft Corporation).

use yaml_rust2::parser::{Event, Parser};
use yaml_rust2::scanner::TScalarStyle;

use crate::render::escape;

const MARKER: &str = "---";
/// The most values one file may make: an alias copies what it names, and a few lines of aliases
/// of aliases would copy it billions of times.
const MAX_VALUES: usize = 10_000;
/// How deep lists and maps may be in each other.
const MAX_DEPTH: usize = 64;

/// The YAML at the start of the text and where the Markdown after it starts, when the text begins
/// with `---` and another line is `---` too.
pub fn split(text: &str) -> Option<(&str, usize)> {
    let mut lines = text.split_inclusive('\n');
    let first = lines.next()?;
    if first.trim_end() != MARKER {
        return None;
    }
    let start = first.len();
    let mut at = start;
    for line in lines {
        if line.trim_end() == MARKER {
            return Some((
                text[start..at].trim_end_matches(['\n', '\r']),
                at + line.len(),
            ));
        }
        at += line.len();
    }
    None
}

/// `renderAsTable`: a row per key, or why the YAML cannot be read.
pub fn table(content: &str) -> String {
    let entries = match parse(content) {
        Err(error) => {
            return format!(
                "<div class=\"frontmatter-error\"><strong>Failed to parse frontmatter</strong>\
                 <pre>{}</pre></div>\n",
                escape(&error)
            );
        }
        Ok(Value::Null) => return String::new(),
        Ok(Value::Map(entries)) => entries,
        Ok(other) => vec![(String::new(), other)],
    };
    if entries.is_empty() {
        return String::new();
    }
    let rows: String = entries
        .iter()
        .map(|(key, value)| format!("<tr><th>{}</th><td>{}</td></tr>", escape(key), cell(value)))
        .collect();
    format!("<table class=\"frontmatter\"><tbody>{rows}</tbody></table>\n")
}

/// `formatValueHtml`
fn cell(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::Scalar(text) => escape(text),
        Value::List(values) if values.is_empty() => String::new(),
        Value::List(values) => {
            let items: String = values
                .iter()
                .map(|value| format!("<li>{}</li>", cell(value)))
                .collect();
            format!("<ul>{items}</ul>")
        }
        Value::Map(_) => {
            let mut text = String::new();
            write(value, 0, &mut text);
            format!("<code>{}</code>", escape(text.trim_end()))
        }
    }
}

/// `yaml.stringify` of a map in a cell.
fn write(value: &Value, indent: usize, out: &mut String) {
    let pad = "  ".repeat(indent);
    let nested = |value: &Value, out: &mut String| match value {
        Value::Null => out.push_str(" null\n"),
        Value::Scalar(text) => {
            out.push(' ');
            out.push_str(text);
            out.push('\n');
        }
        Value::List(values) if values.is_empty() => out.push_str(" []\n"),
        Value::Map(entries) if entries.is_empty() => out.push_str(" {}\n"),
        _ => {
            out.push('\n');
            write(value, indent + 1, out);
        }
    };
    match value {
        Value::Map(entries) => {
            for (key, value) in entries {
                out.push_str(&format!("{pad}{key}:"));
                nested(value, out);
            }
        }
        Value::List(values) => {
            for value in values {
                out.push_str(&format!("{pad}-"));
                nested(value, out);
            }
        }
        Value::Null | Value::Scalar(_) => {}
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Value {
    Null,
    /// As JavaScript's `String` writes it.
    Scalar(String),
    List(Vec<Value>),
    Map(Vec<(String, Value)>),
}

impl Value {
    fn count(&self) -> usize {
        1 + match self {
            Value::Null | Value::Scalar(_) => 0,
            Value::List(values) => values.iter().map(Value::count).sum(),
            Value::Map(entries) => entries.iter().map(|(_, value)| value.count()).sum(),
        }
    }

    fn key(self) -> String {
        match self {
            Value::Null => String::new(),
            Value::Scalar(text) => text,
            other => {
                let mut text = String::new();
                write(&other, 0, &mut text);
                text.trim_end().to_owned()
            }
        }
    }
}

/// A plain scalar as YAML 1.2's core schema and then JavaScript read it.
fn plain(text: String) -> Value {
    match text.as_str() {
        "" | "~" | "null" | "Null" | "NULL" => Value::Null,
        "True" | "TRUE" => Value::Scalar("true".into()),
        "False" | "FALSE" => Value::Scalar("false".into()),
        _ => {
            let number = text.bytes().all(|b| b"0123456789+-.eE".contains(&b))
                && text.bytes().any(|b| b.is_ascii_digit());
            match text.parse::<f64>() {
                Ok(value) if number && value.is_finite() && value.abs() < 1e21 => {
                    Value::Scalar(value.to_string())
                }
                _ => Value::Scalar(text),
            }
        }
    }
}

struct Reader<'a> {
    parser: Parser<std::str::Chars<'a>>,
    anchors: std::collections::HashMap<usize, Value>,
    count: usize,
}

impl Reader<'_> {
    fn next(&mut self) -> Result<Event, String> {
        match self.parser.next_token() {
            Ok((event, _)) => Ok(event),
            Err(error) => Err(error.to_string()),
        }
    }

    fn counted(&mut self, values: usize) -> Result<(), String> {
        self.count = self.count.saturating_add(values);
        if self.count > MAX_VALUES {
            return Err("There are too many values.".into());
        }
        Ok(())
    }

    fn value(&mut self, event: Event, depth: usize) -> Result<Value, String> {
        if depth > MAX_DEPTH {
            return Err("The values are nested too deeply.".into());
        }
        self.counted(1)?;
        let (value, anchor) = match event {
            Event::Alias(id) => {
                let value = self
                    .anchors
                    .get(&id)
                    .cloned()
                    .ok_or("An alias names an anchor that is not finished.")?;
                self.counted(value.count())?;
                return Ok(value);
            }
            Event::Scalar(text, style, anchor, _) => {
                let value = match style {
                    TScalarStyle::Plain => plain(text),
                    _ => Value::Scalar(text),
                };
                (value, anchor)
            }
            Event::SequenceStart(anchor, _) => {
                let mut values = Vec::new();
                loop {
                    match self.next()? {
                        Event::SequenceEnd => break,
                        event => values.push(self.value(event, depth + 1)?),
                    }
                }
                (Value::List(values), anchor)
            }
            Event::MappingStart(anchor, _) => {
                let mut entries: Vec<(String, Value)> = Vec::new();
                loop {
                    let key = match self.next()? {
                        Event::MappingEnd => break,
                        event => self.value(event, depth + 1)?.key(),
                    };
                    let event = self.next()?;
                    let value = self.value(event, depth + 1)?;
                    if entries.iter().any(|(other, _)| *other == key) {
                        return Err("Map keys must be unique.".into());
                    }
                    entries.push((key, value));
                }
                (Value::Map(entries), anchor)
            }
            _ => return Ok(Value::Null),
        };
        if anchor > 0 {
            self.anchors.insert(anchor, value.clone());
        }
        Ok(value)
    }
}

fn parse(content: &str) -> Result<Value, String> {
    let mut reader = Reader {
        parser: Parser::new_from_str(content),
        anchors: std::collections::HashMap::new(),
        count: 0,
    };
    let mut document = Value::Null;
    loop {
        match reader.next()? {
            Event::StreamEnd => return Ok(document),
            Event::StreamStart | Event::DocumentStart | Event::DocumentEnd | Event::Nothing => {}
            event => document = reader.value(event, 0)?,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn front_matter_is_between_two_marker_lines_at_the_start() {
        let text = "---\ntitle: Hello\n---\n\n# World";
        assert_eq!(split(text), Some(("title: Hello", 21)));
        assert_eq!(split("---  \r\na: 1\r\n---\r\nx"), Some(("a: 1", 18)));
        assert_eq!(split("---\n---\n"), Some(("", 8)));
        assert_eq!(split("\n---\na: 1\n---"), None);
        assert_eq!(split("---\ntitle: Hello\n\n# World"), None);
        assert_eq!(split("---\na: 1\n ---\n"), None);
    }

    #[test]
    fn every_kind_of_value_shows_as_in_vs_code() {
        let content = "text: a <b>\nnumber: 1.0\nyes: True\nnothing: ~\nquoted: \"1.0\"\n\
                       list: [a, b]\nempty: []\nmap:\n  a: 1\n  b:\n    - c\n";
        assert_eq!(
            table(content),
            "<table class=\"frontmatter\"><tbody>\
             <tr><th>text</th><td>a &lt;b&gt;</td></tr>\
             <tr><th>number</th><td>1</td></tr>\
             <tr><th>yes</th><td>true</td></tr>\
             <tr><th>nothing</th><td></td></tr>\
             <tr><th>quoted</th><td>1.0</td></tr>\
             <tr><th>list</th><td><ul><li>a</li><li>b</li></ul></td></tr>\
             <tr><th>empty</th><td></td></tr>\
             <tr><th>map</th><td><code>a: 1\nb:\n  - c</code></td></tr>\
             </tbody></table>\n"
        );
        assert_eq!(table(""), "");
        assert!(table("just text").contains("<th></th><td>just text</td>"));
    }

    #[test]
    fn yaml_that_cannot_be_read_says_why() {
        let html = table("foo: [unclosed");
        assert!(html.starts_with("<div class=\"frontmatter-error\"><strong>Failed to parse"));
        assert!(table("a: 1\na: 2").contains("Map keys must be unique"));
    }

    #[test]
    fn aliases_of_aliases_are_not_copied_without_end() {
        let mut content = "a0: &a0 [x, x, x, x, x, x, x, x, x, x]\n".to_owned();
        for level in 1..12 {
            let before = level - 1;
            let aliases = vec![format!("*a{before}"); 10].join(", ");
            content.push_str(&format!("a{level}: &a{level} [{aliases}]\n"));
        }
        assert!(table(&content).contains("too many values"));
        let deep = "[".repeat(5_000);
        assert!(table(&deep).contains("frontmatter-error"));
    }
}
