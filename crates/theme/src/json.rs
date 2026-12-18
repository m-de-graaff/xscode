//! JSON with comments and extra commas, as VS Code reads theme files.

use jsonc_parser::{JsonValue, ParseOptions, parse_to_serde_value, parse_to_value};
use serde_json::Value;

const OPTIONS: ParseOptions = ParseOptions {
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

/// The value in a text, or `None` when it has only white space and comments.
pub(crate) fn parse(text: &str) -> Result<Option<Value>, String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    parse_to_serde_value(text, &OPTIONS).map_err(|err| err.to_string())
}

/// The same, with the keys of each object in the order of the text, as JavaScript keeps them.
pub(crate) fn parse_ordered(text: &str) -> Result<Option<JsonValue<'_>>, String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    parse_to_value(text, &OPTIONS).map_err(|err| err.to_string())
}
