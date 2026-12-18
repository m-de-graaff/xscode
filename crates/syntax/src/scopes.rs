//! The TextMate scope of a capture, which color themes know. The scopes are those VS Code
//! 1.150.0's grammars give the same text: `extensions/rust/syntaxes/rust.tmLanguage.json`,
//! `extensions/typescript-basics/syntaxes/TypeScript.tmLanguage.json` and
//! `extensions/json/syntaxes/JSON.tmLanguage.json`. They leave out the language's own last part,
//! as in `keyword.control` for `keyword.control.rust`: see [`Language::scopes`].
//!
//! The grammars' queries name what a node is. Some colors also depend on where it is: VS Code
//! colors punctuation in a block, keys of an object and the names of components in their own
//! way. Our own patterns, before and after the grammar's, capture those. A capture
//! `@tm.<scope>` is that scope, and `@context.<scope>` is a scope around what is in it, such as
//! `meta.block`.

use crate::Language;

/// The longest node whose text can change its scope, in bytes: keywords, operators and
/// punctuation.
pub(crate) const MAX_WORD: usize = 16;

/// What a part of the text is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Scope {
    /// The scope around it, such as `meta.block`.
    pub context: Option<&'static str>,
    /// Its own scope, such as `keyword.control`.
    pub name: Option<&'static str>,
}

/// A capture's part in the scope of the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Captured {
    Name(&'static str),
    Context(&'static str),
}

/// Patterns that go before the grammar's: what they capture, the grammar's patterns name
/// better.
pub(crate) fn before(language: Language) -> &'static str {
    match language {
        Language::Rust => RUST_BEFORE,
        Language::TypeScript | Language::Tsx | Language::JavaScript => "",
        Language::Json => "",
    }
}

/// Patterns that go after the grammar's, and win over them for the same node.
pub(crate) fn after(language: Language) -> String {
    match language {
        Language::Rust => RUST_AFTER.to_owned(),
        Language::TypeScript => [SCRIPT_AFTER, TS_AFTER].join("\n"),
        Language::Tsx => [SCRIPT_AFTER, TS_AFTER, JSX_AFTER].join("\n"),
        Language::JavaScript => [SCRIPT_AFTER, JS_AFTER, JSX_AFTER].join("\n"),
        // Keys look different from strings.
        Language::Json => "(pair key: (_) @string.special.key)".to_owned(),
    }
}

const RUST_BEFORE: &str = r#"
(identifier) @tm.variable.other
(binary_expression operator: ["+" "-" "*" "/" "%"] @tm.keyword.operator.math)
(binary_expression operator: ["==" "!=" "<" ">" "<=" ">="] @tm.keyword.operator.comparison)
(binary_expression operator: ["&&" "||"] @tm.keyword.operator.logical)
(binary_expression operator: ["&" "|" "^" "<<" ">>"] @tm.keyword.operator.bitwise)
(compound_assignment_expr operator: _ @tm.keyword.operator.assignment)
(assignment_expression "=" @tm.keyword.operator.assignment.equal)
(let_declaration "=" @tm.keyword.operator.assignment.equal)
(const_item "=" @tm.keyword.operator.assignment.equal)
(static_item "=" @tm.keyword.operator.assignment.equal)
(unary_expression "!" @tm.keyword.operator.logical)
(unary_expression "-" @tm.keyword.operator.math)
(unary_expression "*" @tm.keyword.operator.dereference)
(range_expression [".." "..="] @tm.keyword.operator.range)
(try_expression "?" @tm.keyword.operator.question)
"->" @tm.keyword.operator.arrow.skinny
"=>" @tm.keyword.operator.arrow.fat
"#;

const RUST_AFTER: &str = r#"
((identifier) @tm.constant.other.caps
 (#match? @tm.constant.other.caps "^[A-Z]{2}[A-Z0-9_]*$"))
(const_item "const" @tm.storage.type name: (identifier) @tm.constant.other.caps)
(function_signature_item name: (identifier) @tm.entity.name.function)
(scoped_identifier path: (identifier) @tm.entity.name.namespace)
(scoped_type_identifier path: (identifier) @tm.entity.name.namespace)
(scoped_use_list path: (identifier) @tm.entity.name.namespace)
(use_declaration argument: (scoped_identifier name: (identifier) @tm.meta.use))
(reference_expression "&" @tm.keyword.operator.borrow.and)
(reference_type "&" @tm.keyword.operator.borrow.and)
"#;

/// TypeScript, TypeScript JSX and JavaScript.
const SCRIPT_AFTER: &str = r#"
(statement_block) @context.meta.block
(object) @context.meta.object.member
(template_substitution) @context.meta.embedded.expression
(pair key: (property_identifier) @tm.meta.object-literal.key)
(pair ":" @tm.meta.object-literal.key)
(pair
  key: (property_identifier) @tm.entity.name.function
  value: [(function_expression) (arrow_function)])
(member_expression object: (identifier) @tm.variable.other.object)
(variable_declaration (variable_declarator name: (identifier) @tm.variable.other.readwrite))
(lexical_declaration "let" (variable_declarator name: (identifier) @tm.variable.other.readwrite))
(lexical_declaration "const" (variable_declarator name: (identifier) @tm.variable.other.constant))
(arrow_function parameter: (identifier) @tm.variable.parameter)
(call_expression function: (identifier) @tm.entity.name.function)
(import_clause (identifier) @tm.variable.other.readwrite.alias)
(import_specifier name: (identifier) @tm.variable.other.readwrite.alias)
"#;

const TS_AFTER: &str = r#"
(public_field_definition name: (property_identifier) @tm.variable.object.property)
(property_signature name: (property_identifier) @tm.variable.object.property)
(type_annotation ":" @tm.keyword.operator.type.annotation)
(required_parameter pattern: (identifier) @tm.variable.parameter)
(optional_parameter pattern: (identifier) @tm.variable.parameter)
"#;

const JS_AFTER: &str = r#"
(field_definition property: (property_identifier) @tm.variable.object.property)
(formal_parameters (identifier) @tm.variable.parameter)
"#;

const JSX_AFTER: &str = r#"
(jsx_text) @context.meta.jsx.children
(jsx_opening_element ["<" ">"] @tm.punctuation.definition.tag)
(jsx_closing_element ["</" ">"] @tm.punctuation.definition.tag)
(jsx_self_closing_element ["<" "/>"] @tm.punctuation.definition.tag)
((jsx_opening_element name: (identifier) @tm.support.class.component)
  (#match? @tm.support.class.component "^[A-Z]"))
((jsx_closing_element name: (identifier) @tm.support.class.component)
  (#match? @tm.support.class.component "^[A-Z]"))
((jsx_self_closing_element name: (identifier) @tm.support.class.component)
  (#match? @tm.support.class.component "^[A-Z]"))
"#;

/// What a capture of a node with this text is. The text is the start of a longer node.
pub(crate) fn captured(language: Language, capture: &'static str, text: &str) -> Option<Captured> {
    if let Some(scope) = capture.strip_prefix("tm.") {
        return Some(Captured::Name(scope));
    }
    if let Some(scope) = capture.strip_prefix("context.") {
        return Some(Captured::Context(scope));
    }
    let name = match language {
        Language::Rust => rust(capture, text),
        Language::TypeScript | Language::Tsx | Language::JavaScript => script(capture, text),
        Language::Json => json(capture),
    };
    name.map(Captured::Name)
}

/// Whether the scope of a capture depends on the text of its node.
pub(crate) fn needs_text(capture: &str) -> bool {
    matches!(
        capture,
        "keyword"
            | "operator"
            | "punctuation.delimiter"
            | "punctuation.bracket"
            | "constant.builtin"
            | "variable.builtin"
            | "function.method"
            | "type.builtin"
            | "string"
            | "comment"
    )
}

fn rust(capture: &str, text: &str) -> Option<&'static str> {
    Some(match capture {
        "keyword" => match text {
            "await" | "break" | "continue" | "do" | "else" | "for" | "if" | "loop" | "match"
            | "return" | "try" | "while" | "yield" => "keyword.control",
            "extern" | "let" | "macro" | "mod" | "type" | "enum" | "trait" | "struct" => {
                "storage.type"
            }
            "const" | "static" | "abstract" => "storage.modifier",
            "pub" => "storage.modifier.visibility",
            "fn" => "keyword.other.fn",
            "crate" => "keyword.other.crate",
            "mut" => "storage.modifier.mut",
            "self" => "variable.language.self",
            "super" => "variable.language.super",
            "bool" | "char" | "str" => "storage.type.primitive",
            _ => "keyword.other",
        },
        "comment.documentation" => "comment.line.documentation",
        "comment" if text.starts_with("/*") => "comment.block",
        "comment" => "comment.line.double-slash",
        "string" if text.starts_with('\'') => "string.quoted.single.char",
        "string" => "string.quoted.double",
        "escape" => "constant.character.escape",
        "constant.builtin" => match text {
            "true" | "false" => "constant.language.bool",
            _ => "constant.numeric.decimal",
        },
        "constant" => "constant.other.caps",
        "type.builtin" => match text {
            "bool" | "char" | "str" => "storage.type.primitive",
            _ => "storage.type.numeric",
        },
        "type" | "constructor" => "entity.name.type",
        "function" | "function.method" => "entity.name.function",
        "function.macro" => "entity.name.function.macro",
        "variable.builtin" => "variable.language.self",
        "variable.parameter" | "property" => "variable.other",
        "attribute" => "meta.attribute",
        "label" => "entity.name.type.lifetime",
        "operator" => match text {
            "&" => "keyword.operator.borrow.and",
            "*" => "keyword.operator.dereference",
            "=" => "keyword.operator.assignment.equal",
            "->" => "keyword.operator.arrow.skinny",
            "=>" => "keyword.operator.arrow.fat",
            "?" => "keyword.operator.question",
            ".." | "..=" => "keyword.operator.range",
            _ => "keyword.operator",
        },
        "punctuation.delimiter" => match text {
            "::" => "keyword.operator.namespace",
            "." => "keyword.operator.access.dot",
            ":" => "keyword.operator.key-value",
            "," => "punctuation.comma",
            ";" => "punctuation.semi",
            _ => return None,
        },
        "punctuation.bracket" => match text {
            "(" | ")" => "punctuation.brackets.round",
            "[" | "]" => "punctuation.brackets.square",
            "{" | "}" => "punctuation.brackets.curly",
            "<" | ">" => "punctuation.brackets.angle",
            _ => return None,
        },
        _ => return None,
    })
}

/// TypeScript, TypeScript JSX and JavaScript, which VS Code's TypeScript grammar colors alike.
fn script(capture: &str, text: &str) -> Option<&'static str> {
    Some(match capture {
        "keyword" => match text {
            "return" | "await" | "yield" => "keyword.control.flow",
            "for" | "while" | "do" | "break" | "continue" | "goto" => "keyword.control.loop",
            "if" | "else" => "keyword.control.conditional",
            "switch" | "case" | "default" => "keyword.control.switch",
            "try" | "catch" | "finally" | "throw" => "keyword.control.trycatch",
            "import" => "keyword.control.import",
            "export" => "keyword.control.export",
            "from" => "keyword.control.from",
            "as" => "keyword.control.as",
            "satisfies" => "keyword.control.satisfies",
            "with" => "keyword.control.with",
            "var" | "let" | "const" => "storage.type",
            "class" => "storage.type.class",
            "interface" => "storage.type.interface",
            "type" => "storage.type.type",
            "enum" => "storage.type.enum",
            "namespace" | "module" => "storage.type.namespace",
            "function" => "storage.type.function",
            "get" | "set" | "accessor" => "storage.type.property",
            "async" => "storage.modifier.async",
            "public" | "private" | "protected" | "static" | "readonly" | "abstract" | "declare"
            | "extends" | "implements" | "override" | "out" => "storage.modifier",
            "new" => "keyword.operator.new",
            "typeof" => "keyword.operator.expression.typeof",
            "instanceof" => "keyword.operator.expression.instanceof",
            "in" => "keyword.operator.expression.in",
            "of" => "keyword.operator.expression.of",
            "keyof" => "keyword.operator.expression.keyof",
            "delete" => "keyword.operator.expression.delete",
            "void" => "keyword.operator.expression.void",
            "infer" => "keyword.operator.expression.infer",
            "is" => "keyword.operator.expression.is",
            "debugger" => "keyword.other.debugger",
            _ => "keyword.control",
        },
        "comment" if text.starts_with("//") => "comment.line.double-slash",
        "comment" => "comment.block",
        "string" if text.starts_with('`') => "string.template",
        "string" if text.starts_with('"') => "string.quoted.double",
        "string" => "string.quoted.single",
        "string.special" => "string.regexp",
        "escape" | "string.escape" => "constant.character.escape",
        "number" => "constant.numeric.decimal",
        "constant.builtin" => match text {
            "true" => "constant.language.boolean.true",
            "false" => "constant.language.boolean.false",
            "null" => "constant.language.null",
            "undefined" => "constant.language.undefined",
            _ => "constant.language",
        },
        "constant" => "variable.other.constant",
        "type.builtin" => "support.type.primitive",
        "type" => "entity.name.type",
        "constructor" => "entity.name.type",
        "function.method" if text == "constructor" => "storage.type",
        "function" | "function.method" | "function.builtin" => "entity.name.function",
        "variable.builtin" => match text {
            "super" => "variable.language.super",
            _ => "variable.language.this",
        },
        "variable.parameter" => "variable.parameter",
        "variable" => "variable.other.readwrite",
        "property" => "variable.other.property",
        "attribute" => "entity.other.attribute-name",
        "tag" => "entity.name.tag",
        "embedded" => "meta.embedded.line",
        "operator" => match text {
            "=>" => "storage.type.function.arrow",
            "=" | "+=" | "-=" | "*=" | "/=" | "%=" | "**=" | "&&=" | "||=" | "??=" | "<<="
            | ">>=" | ">>>=" | "&=" | "|=" | "^=" => "keyword.operator.assignment",
            "==" | "!=" | "===" | "!==" | "<" | ">" | "<=" | ">=" => "keyword.operator.relational",
            "&&" | "||" | "!" | "??" => "keyword.operator.logical",
            "++" | "--" => "keyword.operator.increment",
            "..." => "keyword.operator.spread",
            "?" | ":" => "keyword.operator.ternary",
            _ => "keyword.operator.arithmetic",
        },
        "punctuation.delimiter" => match text {
            "." | "?." => "punctuation.accessor",
            ";" => "punctuation.terminator.statement",
            "," => "punctuation.separator.comma",
            ":" => "keyword.operator.type.annotation",
            _ => return None,
        },
        "punctuation.bracket" => match text {
            "(" | ")" => "meta.brace.round",
            "[" | "]" => "meta.brace.square",
            "{" | "}" => "punctuation.definition.block",
            "<" | ">" => "punctuation.definition.typeparameters",
            _ => return None,
        },
        "punctuation.special" => "punctuation.definition.template-expression",
        _ => return None,
    })
}

fn json(capture: &str) -> Option<&'static str> {
    Some(match capture {
        "string.special.key" => "support.type.property-name",
        "string" => "string.quoted.double",
        "escape" => "constant.character.escape",
        "number" => "constant.numeric",
        "constant.builtin" => "constant.language",
        "comment" => "comment.line.double-slash",
        _ => return None,
    })
}
