//! The outline of a text: its symbols, nested, as VS Code's language extensions report them as
//! document symbols. Sticky scroll pins the lines of their names. No language server runs here, so
//! the symbols come from the syntax tree, the way each of them finds its own:
//!
//! - TypeScript, TSX and JavaScript as TypeScript 6.0.3's `navtree` (`addChildrenRecursively` in
//!   `src/services/navigationBar.ts`, Apache-2.0, Copyright (c) Microsoft Corporation), without the
//!   entries VS Code 1.150.0's `extensions/typescript-language-features/src/languageFeatures/documentSymbol.ts`
//!   leaves out (MIT, Copyright (c) Microsoft Corporation).
//! - Rust as rust-analyzer's `file_structure` (`crates/ide/src/file_structure.rs`, MIT or
//!   Apache-2.0), without locals, as its `documentSymbol.search.excludeLocals` default has it.
//! - JSON as vscode-json-languageservice's `findDocumentSymbols2` (MIT, Copyright (c) Microsoft
//!   Corporation).
//!
//! Each symbol has the name and the kind Go to Symbol shows: TypeScript's navtree kinds as
//! `getSymbolKind` of `documentSymbol.ts` maps them, rust-analyzer's as its `to_proto` does, and
//! JSON's by the type of the value.

use std::cell::Cell;

use buffer::TextBuffer;
use tree_sitter::Node;

use crate::Language;
use crate::folds::{Snapshot, lines_of};

/// A symbol of the outline. Lines and columns are from 1.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Symbol {
    /// The first and the last line of all of it: its `range`.
    pub start: usize,
    pub end: usize,
    /// The line its name starts on: its `selectionRange`.
    pub name: usize,
    /// The column its name starts at, in characters.
    pub name_column: usize,
    /// What Go to Symbol shows.
    pub label: String,
    pub kind: SymbolKind,
    /// In the order of the text.
    pub children: Vec<Symbol>,
}

/// The LSP's `SymbolKind`, which VS Code's `languages.SymbolKind` follows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SymbolKind {
    File,
    Module,
    Namespace,
    Package,
    Class,
    Method,
    Property,
    Field,
    Constructor,
    Enum,
    Interface,
    Function,
    #[default]
    Variable,
    Constant,
    String,
    Number,
    Boolean,
    Array,
    Object,
    Key,
    Null,
    EnumMember,
    Struct,
    Event,
    Operator,
    TypeParameter,
}

/// The most symbols of a JSON text: the `json.maxItemsComputed` default.
const MAX_JSON_SYMBOLS: usize = 5000;

/// How deep the walks go into the tree. Each level is a call, so a tree as deep as a generated
/// bundle's long `a + b + ...` chain would overflow the stack of the thread the outline is found
/// on; no code written by hand nests this deep, and what is below is left out.
const MAX_DEPTH: usize = 256;

impl Snapshot {
    /// The symbols of the text the tree was parsed from.
    pub fn outline(&self, buffer: &TextBuffer) -> Vec<Symbol> {
        let root = self.tree.root_node();
        let mut symbols = Vec::new();
        match self.language {
            Language::Rust => rust_children(root, buffer, &mut symbols, 0),
            Language::TypeScript | Language::Tsx | Language::JavaScript => {
                let mut items = Vec::new();
                Navtree {
                    buffer,
                    depth: Cell::new(0),
                }
                .children(root, &mut items);
                for item in items {
                    item.into_symbols(buffer, &mut symbols);
                }
            }
            Language::Json => {
                let mut left = MAX_JSON_SYMBOLS;
                // Comments around the value are named children of the root too.
                if let Some(value) = named_children(root).find(|node| node.kind() != "comment") {
                    json_children(value, buffer, &mut symbols, &mut left, 0);
                }
            }
        }
        symbols
    }
}

fn symbol(
    node: Node,
    name: Node,
    label: String,
    kind: SymbolKind,
    buffer: &TextBuffer,
    children: Vec<Symbol>,
) -> Symbol {
    let (start, end) = lines_of(&node);
    Symbol {
        start,
        end,
        name: name.start_position().row + 1,
        name_column: column_of(name, buffer),
        label,
        kind,
        children,
    }
}

/// The column of a node's start, in characters from 1.
fn column_of(node: Node, buffer: &TextBuffer) -> usize {
    let line_start = node.start_byte() - node.start_position().column;
    let mut before = String::new();
    for chunk in buffer.byte_chunks(line_start..node.start_byte()) {
        before.push_str(chunk);
    }
    before.chars().count() + 1
}

fn text_of(node: &Node, buffer: &TextBuffer) -> String {
    let mut text = String::new();
    for chunk in buffer.byte_chunks(node.byte_range()) {
        text.push_str(chunk);
    }
    text
}

/// A string literal's text without its quotes; anything else as it is written.
fn unquoted(node: &Node, buffer: &TextBuffer) -> String {
    let text = text_of(node, buffer);
    let quoted = text.len() >= 2
        && matches!(text.as_bytes()[0], b'"' | b'\'' | b'`')
        && text.as_bytes()[text.len() - 1] == text.as_bytes()[0];
    if quoted {
        text[1..text.len() - 1].to_owned()
    } else {
        text
    }
}

fn named_children(node: Node) -> impl Iterator<Item = Node> {
    (0..node.named_child_count()).filter_map(move |index| node.named_child(index as u32))
}

// Rust: `structure_node`, met in a walk of the whole tree.

/// The node of a symbol's name: its `navigation_range`. `None` when the node is no symbol.
fn rust_name<'tree>(node: Node<'tree>, buffer: &TextBuffer) -> Option<Node<'tree>> {
    match node.kind() {
        "function_item"
        | "function_signature_item"
        | "struct_item"
        | "union_item"
        | "enum_item"
        | "enum_variant"
        | "trait_item"
        | "mod_item"
        | "macro_definition"
        | "type_item"
        | "field_declaration"
        | "static_item" => node.child_by_field_name("name"),
        // `const _` has no name in rust-analyzer's tree.
        "const_item" => node.child_by_field_name("name").filter(|name| {
            name.byte_range().len() != 1 || buffer.byte(name.start_byte()) != Some(b'_')
        }),
        "impl_item" => node.child_by_field_name("type"),
        // Only with an ABI: `extern "C" { }`.
        "foreign_mod_item" => named_children(node)
            .find(|child| child.kind() == "extern_modifier")
            .and_then(|modifier| named_children(modifier).find(|c| c.kind() == "string_literal")),
        _ => None,
    }
}

fn rust_children(node: Node, buffer: &TextBuffer, out: &mut Vec<Symbol>, depth: usize) {
    if depth == MAX_DEPTH {
        return;
    }
    for child in named_children(node) {
        match rust_name(child, buffer) {
            Some(name) => {
                let mut children = Vec::new();
                rust_children(child, buffer, &mut children, depth + 1);
                let (label, kind) = rust_label_and_kind(child, name, buffer);
                out.push(symbol(child, name, label, kind, buffer, children));
            }
            None => rust_children(child, buffer, out, depth + 1),
        }
    }
}

/// rust-analyzer's label of a node, and `to_proto::structure_node_kind` of its kind: functions
/// are functions in an `impl` too, macros functions, type aliases type parameters, statics
/// constants, an `impl` an object and an `extern` block a namespace.
fn rust_label_and_kind(node: Node, name: Node, buffer: &TextBuffer) -> (String, SymbolKind) {
    let kind = match node.kind() {
        "function_item" | "function_signature_item" | "macro_definition" => SymbolKind::Function,
        "struct_item" | "union_item" => SymbolKind::Struct,
        "enum_item" => SymbolKind::Enum,
        "enum_variant" => SymbolKind::EnumMember,
        "trait_item" => SymbolKind::Interface,
        "mod_item" => SymbolKind::Module,
        "type_item" => SymbolKind::TypeParameter,
        "field_declaration" => SymbolKind::Field,
        "static_item" | "const_item" => SymbolKind::Constant,
        "impl_item" => SymbolKind::Object,
        "foreign_mod_item" => SymbolKind::Namespace,
        _ => SymbolKind::Variable,
    };
    let label = match node.kind() {
        "impl_item" => {
            let target = text_of(&name, buffer);
            match node.child_by_field_name("trait") {
                Some(trait_) => format!("impl {} for {target}", text_of(&trait_, buffer)),
                None => format!("impl {target}"),
            }
        }
        "foreign_mod_item" => format!("extern {}", text_of(&name, buffer)),
        _ => text_of(&name, buffer),
    };
    (label, kind)
}

// JSON: `findDocumentSymbols2`.

/// `getSymbolKind` of the value's type.
fn json_kind(value: Option<Node>) -> SymbolKind {
    match value.map(|value| value.kind()) {
        Some("object") => SymbolKind::Module,
        Some("array") => SymbolKind::Array,
        Some("string") => SymbolKind::String,
        Some("number") => SymbolKind::Number,
        Some("true" | "false") => SymbolKind::Boolean,
        _ => SymbolKind::Variable,
    }
}

fn json_children(
    value: Node,
    buffer: &TextBuffer,
    out: &mut Vec<Symbol>,
    left: &mut usize,
    depth: usize,
) {
    if depth == MAX_DEPTH {
        return;
    }
    let entries: Vec<(Node, Node, Option<Node>)> = match value.kind() {
        // Each item, named by its index.
        "array" => named_children(value)
            .filter(|item| item.kind() != "comment")
            .map(|item| (item, item, Some(item)))
            .collect(),
        // Each property with a value, named by its key.
        "object" => named_children(value)
            .filter(|pair| pair.kind() == "pair")
            .filter_map(|pair| {
                let key = pair.child_by_field_name("key")?;
                Some((pair, key, pair.child_by_field_name("value")))
            })
            .filter(|(_, _, value)| value.is_some())
            .collect(),
        _ => Vec::new(),
    };
    let array = value.kind() == "array";
    for (index, (node, name, value)) in entries.into_iter().enumerate() {
        if *left == 0 {
            return;
        }
        *left -= 1;
        let mut children = Vec::new();
        if let Some(value) = value {
            json_children(value, buffer, &mut children, left, depth + 1);
        }
        let label = if array {
            index.to_string()
        } else {
            unquoted(&name, buffer)
        };
        out.push(symbol(
            node,
            name,
            label,
            json_kind(value),
            buffer,
            children,
        ));
    }
}

// TypeScript: `navtree`.

/// A node of the navigation tree. `named` is false for those VS Code leaves out: `<function>` and
/// `<class>`, which it keeps only for their children.
struct Item<'tree> {
    node: Node<'tree>,
    name: Option<Node<'tree>>,
    named: bool,
    children: Vec<Item<'tree>>,
}

impl Item<'_> {
    /// `convertNavTree`: an item without a name shows when one of its children does.
    fn into_symbols(self, buffer: &TextBuffer, out: &mut Vec<Symbol>) -> bool {
        let mut children = Vec::new();
        let mut shown = self.named;
        for child in self.children {
            shown |= child.into_symbols(buffer, &mut children);
        }
        if shown {
            // A name outside the range is not used.
            let name = self
                .name
                .filter(|name| {
                    name.start_byte() >= self.node.start_byte()
                        && name.end_byte() <= self.node.end_byte()
                })
                .unwrap_or(self.node);
            let (label, kind) = ts_label_and_kind(self.node, self.name, self.named, buffer);
            let mut symbol = symbol(self.node, name, label, kind, buffer, children);
            symbol.start = first_line(self.node);
            out.push(symbol);
        }
        shown
    }
}

/// `getItemName` and `getNodeKind` of an item, as `getSymbolKind` maps the kind.
fn ts_label_and_kind(
    node: Node,
    name: Option<Node>,
    named: bool,
    buffer: &TextBuffer,
) -> (String, SymbolKind) {
    let has_token = |token: &str| {
        (0..node.child_count())
            .filter_map(|index| node.child(index))
            .any(|child| !child.is_named() && child.kind() == token)
    };
    let kind = match node.kind() {
        "method_definition" => {
            let constructor = name.is_none()
                || node
                    .child_by_field_name("name")
                    .is_some_and(|name| text_of(&name, buffer) == "constructor");
            if constructor {
                SymbolKind::Constructor
            } else if has_token("get") || has_token("set") {
                SymbolKind::Property
            } else {
                SymbolKind::Method
            }
        }
        "method_signature" | "abstract_method_signature" => SymbolKind::Method,
        "property_signature"
        | "public_field_definition"
        | "required_parameter"
        | "optional_parameter" => SymbolKind::Property,
        "function_declaration"
        | "generator_function_declaration"
        | "function_signature"
        | "arrow_function"
        | "function_expression"
        | "generator_function" => SymbolKind::Function,
        "class_declaration" | "abstract_class_declaration" | "class" => SymbolKind::Class,
        "interface_declaration" => SymbolKind::Interface,
        "enum_declaration" => SymbolKind::Enum,
        "module" | "internal_module" | "ambient_declaration" => SymbolKind::Module,
        "construct_signature" => SymbolKind::Constructor,
        "export_statement" => match node.child_by_field_name("value").map(|v| v.kind()) {
            Some("function_expression" | "generator_function") => SymbolKind::Function,
            Some("class") => SymbolKind::Class,
            _ => SymbolKind::Variable,
        },
        _ => SymbolKind::Variable,
    };
    let label = match node.kind() {
        _ if !named => match node.kind() {
            "class" => "<class>".to_owned(),
            _ => "<function>".to_owned(),
        },
        "method_definition" if kind == SymbolKind::Constructor => "constructor".to_owned(),
        "index_signature" => "[]".to_owned(),
        "call_signature" => "()".to_owned(),
        "construct_signature" => "new()".to_owned(),
        "ambient_declaration" => "global".to_owned(),
        "export_statement" if name.is_none() => {
            if has_token("=") {
                "export=".to_owned()
            } else {
                "default".to_owned()
            }
        }
        "arrow_function" | "function_expression" | "generator_function" | "class"
            if name.is_none() =>
        {
            callback_name(node, buffer).unwrap_or_else(|| "<function>".to_owned())
        }
        "spread_element" => text_of(&node, buffer),
        _ => match name {
            Some(name) if name.kind() == "computed_property_name" => text_of(&name, buffer),
            Some(name) => unquoted(&name, buffer),
            None => "<unknown>".to_owned(),
        },
    };
    (label, kind)
}

/// `getFunctionOrClassName` of a callback: `describe('a') callback`, with the string arguments
/// of the call as they are written.
fn callback_name(node: Node, buffer: &TextBuffer) -> Option<String> {
    let arguments = node
        .parent()
        .filter(|parent| parent.kind() == "arguments")?;
    let call = arguments
        .parent()
        .filter(|call| call.kind() == "call_expression")?;
    let called = called_name(call.child_by_field_name("function")?, buffer)?;
    let strings: Vec<String> = named_children(arguments)
        .filter(|argument| matches!(argument.kind(), "string" | "template_string"))
        .map(|argument| text_of(&argument, buffer))
        .collect();
    Some(format!("{called}({}) callback", strings.join(", ")))
}

/// `getCalledExpressionName`: a name, or `a.b` of a property access.
fn called_name(node: Node, buffer: &TextBuffer) -> Option<String> {
    match node.kind() {
        "identifier" => Some(text_of(&node, buffer)),
        "member_expression" => {
            let right = text_of(&node.child_by_field_name("property")?, buffer);
            match node
                .child_by_field_name("object")
                .and_then(|object| called_name(object, buffer))
            {
                Some(left) => Some(format!("{left}.{right}")),
                None => Some(right),
            }
        }
        _ => None,
    }
}

/// The first line of a declaration in TypeScript's tree, which holds its `export` and its
/// decorators.
fn first_line(node: Node) -> usize {
    let mut first = node;
    if let Some(export) = node
        .parent()
        .filter(|parent| parent.kind() == "export_statement")
    {
        first = export;
    }
    while let Some(decorator) = first
        .prev_named_sibling()
        .filter(|s| s.kind() == "decorator")
    {
        first = decorator;
    }
    first.start_position().row + 1
}

struct Navtree<'a> {
    buffer: &'a TextBuffer,
    /// How deep `add` is: up to `MAX_DEPTH`.
    depth: Cell<usize>,
}

/// The nodes TypeScript makes a `FunctionExpression`, `ArrowFunction` or `ClassExpression` of.
fn is_function_or_class(node: &Node) -> bool {
    matches!(
        node.kind(),
        "arrow_function" | "function_expression" | "generator_function" | "class"
    )
}

/// `hasNavigationBarName`: a computed name counts when it is a name, a property access or a
/// literal.
fn has_name(node: &Node) -> bool {
    let Some(name) = node.child_by_field_name("name") else {
        return false;
    };
    if name.kind() != "computed_property_name" {
        return true;
    }
    name.named_child(0).is_some_and(|expression| {
        matches!(
            expression.kind(),
            "identifier" | "member_expression" | "number" | "string" | "template_string"
        )
    })
}

/// `skipOuterExpressions`: parentheses, `as`, `satisfies`, `!` and `<T>`.
fn skip_outer(mut node: Node) -> Node {
    while matches!(
        node.kind(),
        "parenthesized_expression"
            | "as_expression"
            | "satisfies_expression"
            | "non_null_expression"
            | "type_assertion"
    ) {
        let Some(inner) = named_children(node).find(|child| {
            !matches!(child.kind(), "comment" | "type_arguments") && !child.kind().ends_with("type")
        }) else {
            break;
        };
        node = inner;
    }
    node
}

impl<'a> Navtree<'a> {
    fn text(&self, node: &Node) -> String {
        let mut text = String::new();
        for chunk in self.buffer.byte_chunks(node.byte_range()) {
            text.push_str(chunk);
        }
        text
    }

    /// Whether `getFunctionOrClassName` names a function or class expression, so that it is not
    /// `<function>` or `<class>`.
    fn function_named(&self, node: &Node) -> bool {
        if node.child_by_field_name("name").is_some() {
            return true;
        }
        let Some(parent) = node.parent() else {
            return false;
        };
        match parent.kind() {
            "variable_declarator" | "pair" => true,
            "assignment_expression" => true,
            // `export default`.
            "export_statement" => true,
            // A callback: `name(...)`, `a.b(...)`.
            "arguments" if node.kind() != "class" => parent
                .parent()
                .filter(|call| call.kind() == "call_expression")
                .and_then(|call| call.child_by_field_name("function"))
                // `getCalledExpressionName`: a name, or a property access, whose property names
                // it when what is before has no name.
                .is_some_and(|function| {
                    matches!(function.kind(), "identifier" | "member_expression")
                }),
            _ => false,
        }
    }

    /// `addChildrenRecursively` on each child.
    fn children(&self, node: Node<'a>, out: &mut Vec<Item<'a>>) {
        for child in named_children(node) {
            self.add(child, out);
        }
    }

    fn leaf(&self, node: Node<'a>, name: Option<Node<'a>>, out: &mut Vec<Item<'a>>) {
        out.push(Item {
            node,
            name,
            named: true,
            children: Vec::new(),
        });
    }

    /// `addNodeWithRecursiveChild`.
    fn with_child(
        &self,
        node: Node<'a>,
        name: Option<Node<'a>>,
        named: bool,
        child: Option<Node<'a>>,
        out: &mut Vec<Item<'a>>,
    ) {
        let mut children = Vec::new();
        if let Some(child) = child {
            self.add(child, &mut children);
        }
        out.push(Item {
            node,
            name,
            named,
            children,
        });
    }

    /// `addNodeWithRecursiveInitializer`: a function or class as the value adds its own parts,
    /// not itself.
    fn with_initializer(&self, node: Node<'a>, name: Option<Node<'a>>, out: &mut Vec<Item<'a>>) {
        let value = node.child_by_field_name("value");
        match value.filter(is_function_or_class) {
            Some(function) => {
                let mut children = Vec::new();
                self.children(function, &mut children);
                out.push(Item {
                    node,
                    name,
                    named: true,
                    children,
                });
            }
            None => self.with_child(node, name, true, value, out),
        }
    }

    fn add(&self, node: Node<'a>, out: &mut Vec<Item<'a>>) {
        let depth = self.depth.get();
        if depth == MAX_DEPTH {
            return;
        }
        self.depth.set(depth + 1);
        self.add_node(node, out);
        self.depth.set(depth);
    }

    fn add_node(&self, node: Node<'a>, out: &mut Vec<Item<'a>>) {
        let name = node.child_by_field_name("name");
        match node.kind() {
            "comment" => {}
            "method_definition" => {
                if self.text_of_name(&node).as_deref() == Some("constructor") {
                    // Parameter properties belong to the class, next to the constructor.
                    self.with_child(node, None, true, node.child_by_field_name("body"), out);
                    let parameters = node.child_by_field_name("parameters");
                    for parameter in parameters.into_iter().flat_map(named_children) {
                        let property = named_children(parameter).any(|child| {
                            matches!(
                                child.kind(),
                                "accessibility_modifier" | "override_modifier" | "readonly"
                            )
                        }) || self.text(&parameter).starts_with("readonly ");
                        if property {
                            let name = parameter.child_by_field_name("pattern");
                            self.leaf(parameter, name, out);
                        }
                    }
                } else if has_name(&node) {
                    self.with_child(node, name, true, node.child_by_field_name("body"), out);
                }
            }
            "method_signature" | "abstract_method_signature" | "property_signature" => {
                if has_name(&node) {
                    self.leaf(node, name, out);
                }
            }
            "public_field_definition" => {
                if has_name(&node) {
                    self.with_initializer(node, name, out);
                }
            }
            "shorthand_property_identifier" | "shorthand_property_identifier_pattern" => {
                self.leaf(node, Some(node), out);
            }
            "spread_element" => self.leaf(node, None, out),
            "variable_declarator" => match name {
                Some(pattern) if matches!(pattern.kind(), "object_pattern" | "array_pattern") => {
                    self.add(pattern, out);
                }
                _ => self.with_initializer(node, name, out),
            },
            "pair" => {
                let key = node.child_by_field_name("key");
                self.with_initializer(node, key, out);
            }
            // Binding elements with a default value.
            "object_assignment_pattern" | "assignment_pattern" => {
                let left = node.child_by_field_name("left");
                match left {
                    Some(pattern)
                        if matches!(pattern.kind(), "object_pattern" | "array_pattern") =>
                    {
                        self.add(pattern, out);
                    }
                    _ => {
                        let mut children = Vec::new();
                        if let Some(value) = node.child_by_field_name("right") {
                            self.add(value, &mut children);
                        }
                        out.push(Item {
                            node,
                            name: left,
                            named: true,
                            children,
                        });
                    }
                }
            }
            "pair_pattern" => match node.child_by_field_name("value") {
                Some(value) if value.kind() == "identifier" => self.leaf(node, Some(value), out),
                Some(value) => self.add(value, out),
                None => {}
            },
            "function_declaration" | "generator_function_declaration" | "function_signature" => {
                self.with_child(node, name, true, node.child_by_field_name("body"), out);
            }
            "arrow_function" | "function_expression" | "generator_function" => {
                let named = self.function_named(&node);
                self.with_child(node, name, named, node.child_by_field_name("body"), out);
            }
            "enum_declaration" => {
                let mut children = Vec::new();
                let members = node.child_by_field_name("body");
                for member in members.into_iter().flat_map(named_children) {
                    match member.kind() {
                        "comment" => {}
                        "enum_assignment" => {
                            let name = member.child_by_field_name("name");
                            if name.is_some_and(|name| name.kind() != "computed_property_name") {
                                self.leaf(member, name, &mut children);
                            }
                        }
                        "computed_property_name" => {}
                        _ => self.leaf(member, Some(member), &mut children),
                    }
                }
                out.push(Item {
                    node,
                    name,
                    named: true,
                    children,
                });
            }
            "class_declaration"
            | "abstract_class_declaration"
            | "class"
            | "interface_declaration" => {
                let named = node.kind() != "class" || self.function_named(&node);
                let mut children = Vec::new();
                if let Some(body) = node.child_by_field_name("body") {
                    self.children(body, &mut children);
                }
                out.push(Item {
                    node,
                    name,
                    named,
                    children,
                });
            }
            "module" | "internal_module" => {
                self.with_child(node, name, true, node.child_by_field_name("body"), out);
            }
            // `declare global { }`.
            "ambient_declaration" => {
                match named_children(node).find(|child| child.kind() == "statement_block") {
                    Some(body) => self.with_child(node, None, true, Some(body), out),
                    None => self.children(node, out),
                }
            }
            "export_statement" => self.export(node, out),
            "type_alias_declaration"
            | "index_signature"
            | "call_signature"
            | "construct_signature" => self.leaf(node, name, out),
            // Aliases, which VS Code leaves out.
            "import_statement" | "import_alias" | "export_clause" => {}
            _ => self.children(node, out),
        }
    }

    /// `export default ...` and `export = ...`: an anonymous function or class is a declaration
    /// named `default`; anything else an `ExportAssignment` of its own.
    fn export(&self, node: Node<'a>, out: &mut Vec<Item<'a>>) {
        let Some(value) = node.child_by_field_name("value") else {
            return self.children(node, out);
        };
        match value.kind() {
            "function_expression" | "generator_function" => {
                self.with_child(node, None, true, value.child_by_field_name("body"), out);
            }
            "class" => {
                let mut children = Vec::new();
                if let Some(body) = value.child_by_field_name("body") {
                    self.children(body, &mut children);
                }
                out.push(Item {
                    node,
                    name: value.child_by_field_name("name"),
                    named: true,
                    children,
                });
            }
            _ => {
                let expression = skip_outer(value);
                let child = match expression.kind() {
                    "object" | "call_expression" => Some(expression),
                    "arrow_function" => expression.child_by_field_name("body"),
                    _ => None,
                };
                match child {
                    Some(child) => self.with_child(node, None, true, Some(child), out),
                    None => self.leaf(node, None, out),
                }
            }
        }
    }

    fn text_of_name(&self, node: &Node) -> Option<String> {
        node.child_by_field_name("name")
            .map(|name| self.text(&name))
    }
}
