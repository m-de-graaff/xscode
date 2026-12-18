//! JSON with comments, as VS Code reads its own files: a comma too many or too few is fine.

use jsonc_parser::cst::{CstInputValue, CstRootNode};
use jsonc_parser::{ParseOptions, parse_to_serde_value};
use serde_json::Value;

/// What VS Code says when a settings file it must write to does not parse.
const UNWRITABLE: &str = "Unable to write into user settings. Please open the user settings to \
                          correct errors/warnings in it and try again.";

/// The value in a text, or `None` when there is only white space and comments. The error is for
/// the user and names the line.
pub(crate) fn parse(text: &str) -> Result<Option<Value>, String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    parse_to_serde_value(text, &options()).map_err(|err| err.to_string())
}

/// Settings that replaced an older one, which VS Code 1.150.0 moves to them when it starts
/// (`workbench.contribution.ts`' configuration migrations).
const REPLACED: &[(&str, &str)] = &[(
    "workbench.activityBar.location",
    "workbench.activityBar.visible",
)];

/// A settings text with one setting changed, or added at the end, as VS Code's `setProperty`
/// writes it: the rest, comments too, stays as it is. The value is a flag or a text. The older
/// setting it replaced goes, as VS Code has moved it before it writes.
pub fn set_setting(text: &str, key: &str, value: &Value) -> Result<String, String> {
    let value = match value {
        Value::Bool(flag) => CstInputValue::Bool(*flag),
        Value::String(text) => CstInputValue::String(text.clone()),
        _ => return Err(format!("'{key}' takes a flag or a text.")),
    };
    let (bom, text) = match text.strip_prefix('\u{feff}') {
        Some(text) => ("\u{feff}", text),
        None => ("", text),
    };
    let root = CstRootNode::parse(text, &options()).map_err(|_| UNWRITABLE.to_string())?;
    let object = match root.value() {
        None => root.object_value_or_set(),
        Some(value) => value.as_object().ok_or(UNWRITABLE)?,
    };
    match object.get(key) {
        Some(property) => property.set_value(value),
        None => {
            object.append(key, value);
        }
    }
    for (_, old) in REPLACED.iter().filter(|(new, _)| *new == key) {
        if let Some(property) = object.get(old) {
            property.remove();
        }
    }
    Ok(format!("{bom}{root}"))
}

fn options() -> ParseOptions {
    ParseOptions {
        allow_comments: true,
        allow_trailing_commas: true,
        allow_missing_commas: true,
        allow_loose_object_property_names: false,
        allow_single_quoted_strings: false,
        allow_hexadecimal_numbers: false,
        allow_unary_plus_numbers: false,
        allow_bare_decimal_point_numbers: false,
        allow_non_finite_numbers: false,
        allow_extended_string_escapes: false,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn comments_and_commas_are_forgiven() {
        let text = "\u{feff}// one\n{ /* two */ \"a\": [1, 2,], \"b\": true \"c\": null, }";
        let value = json!({ "a": [1, 2], "b": true, "c": null });
        assert_eq!(parse(text), Ok(Some(value)));
    }

    #[test]
    fn a_text_can_have_no_value() {
        assert_eq!(parse(""), Ok(None));
        assert_eq!(parse(" // nothing\n"), Ok(None));
    }

    #[test]
    fn a_setting_is_changed_or_added_and_the_rest_stays() {
        let key = "editor.stickyScroll.enabled";
        let text = "{\n    // mine\n    \"a\": 1\n}";
        let added = "{\n    // mine\n    \"a\": 1,\n    \"editor.stickyScroll.enabled\": false\n}";
        assert_eq!(set_setting(text, key, &json!(false)).as_deref(), Ok(added));
        let changed = added.replace("false", "true");
        assert_eq!(
            set_setting(added, key, &json!(true)).as_deref(),
            Ok(changed.as_str())
        );
        let empty = set_setting("", key, &json!(false)).unwrap();
        assert_eq!(parse(&empty), Ok(Some(json!({ key: false }))));
        assert!(set_setting("[1]", key, &json!(false)).is_err());
        assert!(set_setting("{ \"a\": ", key, &json!(false)).is_err());
    }

    #[test]
    fn writing_a_setting_drops_the_old_one_it_replaced() {
        let text = "{\n    \"workbench.activityBar.visible\": false,\n    \"a\": 1\n}";
        let written = set_setting(text, "workbench.activityBar.location", &json!("default"));
        assert_eq!(
            parse(&written.unwrap()),
            Ok(Some(
                json!({ "a": 1, "workbench.activityBar.location": "default" })
            ))
        );
    }

    #[test]
    fn a_setting_can_be_a_text() {
        let key = "workbench.sideBar.location";
        let text = set_setting("{}", key, &json!("right")).unwrap();
        assert_eq!(parse(&text), Ok(Some(json!({ key: "right" }))));
        assert!(set_setting("{}", key, &json!(1)).is_err());
    }

    #[test]
    fn an_error_names_the_line() {
        let error = parse("{\n  \"a\": \n}").unwrap_err();
        assert!(error.contains("line 3"), "{error}");
        for text in ["{ a: 1 }", "{ 'a': 1 }", "{ \"a\": 0x10 }", "{ \"a\": 1"] {
            assert!(parse(text).is_err(), "{text}");
        }
    }
}
