//! JSON with comments, as VS Code reads its own files: a comma too many or too few is fine.

use jsonc_parser::{ParseOptions, parse_to_serde_value};
use serde_json::Value;

/// The value in a text, or `None` when there is only white space and comments. The error is for
/// the user and names the line.
pub(crate) fn parse(text: &str) -> Result<Option<Value>, String> {
    let options = ParseOptions {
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
    };
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    parse_to_serde_value(text, &options).map_err(|err| err.to_string())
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
    fn an_error_names_the_line() {
        let error = parse("{\n  \"a\": \n}").unwrap_err();
        assert!(error.contains("line 3"), "{error}");
        for text in ["{ a: 1 }", "{ 'a': 1 }", "{ \"a\": 0x10 }", "{ \"a\": 1"] {
            assert!(parse(text).is_err(), "{text}");
        }
    }
}
