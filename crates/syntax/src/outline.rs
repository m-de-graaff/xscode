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

use std::cell::Cell;

use buffer::TextBuffer;
use tree_sitter::Node;

use crate::Language;
use crate::folds::{Snapshot, lines_of};

/// A symbol of the outline. Lines are from 1.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Symbol {
    /// The first and the last line of all of it: its `range`.
    pub start: usize,
    pub end: usize,
    /// The line its name starts on: its `selectionRange`.
    pub name: usize,
    /// In the order of the text.
    pub children: Vec<Symbol>,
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
                    item.into_symbols(&mut symbols);
                }
            }
            Language::Json => {
                let mut left = MAX_JSON_SYMBOLS;
                // Comments around the value are named children of the root too.
                if let Some(value) = named_children(root).find(|node| node.kind() != "comment") {
                    json_children(value, &mut symbols, &mut left, 0);
                }
            }
        }
        symbols
    }
}

fn symbol(node: Node, name: Node, children: Vec<Symbol>) -> Symbol {
    let (start, end) = lines_of(&node);
    Symbol {
        start,
        end,
        name: name.start_position().row + 1,
        children,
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
                out.push(symbol(child, name, children));
            }
            None => rust_children(child, buffer, out, depth + 1),
        }
    }
}

// JSON: `findDocumentSymbols2`.

fn json_children(value: Node, out: &mut Vec<Symbol>, left: &mut usize, depth: usize) {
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
    for (node, name, value) in entries {
        if *left == 0 {
            return;
        }
        *left -= 1;
        let mut children = Vec::new();
        if let Some(value) = value {
            json_children(value, &mut children, left, depth + 1);
        }
        out.push(symbol(node, name, children));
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
    fn into_symbols(self, out: &mut Vec<Symbol>) -> bool {
        let mut children = Vec::new();
        let mut shown = self.named;
        for child in self.children {
            shown |= child.into_symbols(&mut children);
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
            let mut symbol = symbol(self.node, name, children);
            symbol.start = first_line(self.node);
            out.push(symbol);
        }
        shown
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
