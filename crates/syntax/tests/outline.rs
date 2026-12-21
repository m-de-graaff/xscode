//! The outline of each language with a grammar: the symbols VS Code's language extensions report,
//! whose names sticky scroll pins.

use buffer::{Eol, TextBuffer};
use syntax::{Language, Symbol, SymbolKind, Syntax};

/// The symbols of a text, one per line, indented by depth: the line of the name, its text, and
/// the lines of the whole symbol.
fn outline(language: Language, lines: &[&str]) -> Vec<String> {
    let buffer = TextBuffer::new(&lines.join("\n"), Eol::Lf);
    let mut syntax = Syntax::new(language);
    let job = syntax.parse_job(&buffer).expect("a parse to run");
    syntax.parsed(job.run());
    let snapshot = syntax.snapshot().expect("a tree that matches the text");
    let mut described = Vec::new();
    describe(&snapshot.outline(&buffer), lines, 0, &mut described);
    described
}

fn describe(symbols: &[Symbol], lines: &[&str], depth: usize, out: &mut Vec<String>) {
    for symbol in symbols {
        out.push(format!(
            "{}{}: {} ({}-{})",
            "  ".repeat(depth),
            symbol.name,
            lines[symbol.name - 1].trim(),
            symbol.start,
            symbol.end
        ));
        describe(&symbol.children, lines, depth + 1, out);
    }
}

/// rust-analyzer's items, fields and variants, nested; items in function bodies too, but no
/// locals, no `const _` and no `extern` block without an ABI.
#[test]
fn rust_items() {
    let found = outline(
        Language::Rust,
        &[
            "use std::fmt;",
            "",
            "/// A point.",
            "#[derive(Debug)]",
            "pub struct Point {",
            "    x: i32,",
            "    y: i32,",
            "}",
            "",
            "impl fmt::Display for Point {",
            "    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {",
            "        let inner = |x: i32| {",
            "            fn helper() {}",
            "            x",
            "        };",
            "        write!(f, \"{}\", inner(self.x))",
            "    }",
            "}",
            "",
            "mod tests {",
            "    enum Shape {",
            "        Circle {",
            "            radius: f64,",
            "        },",
            "        Square(f64),",
            "    }",
            "    extern \"C\" {",
            "        fn abs(x: i32) -> i32;",
            "    }",
            "    extern {",
            "    }",
            "    const _: () = ();",
            "    const LIMIT: [u8; 2] = [",
            "        1, 2,",
            "    ];",
            "    macro_rules! twice {",
            "        ($e:expr) => { $e; $e };",
            "    }",
            "    trait Area {",
            "        fn area(&self) -> f64;",
            "    }",
            "}",
        ],
    );
    assert_eq!(
        found,
        [
            "5: pub struct Point { (5-8)",
            "  6: x: i32, (6-6)",
            "  7: y: i32, (7-7)",
            "10: impl fmt::Display for Point { (10-18)",
            "  11: fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { (11-17)",
            "    13: fn helper() {} (13-13)",
            "20: mod tests { (20-42)",
            "  21: enum Shape { (21-26)",
            "    22: Circle { (22-24)",
            "      23: radius: f64, (23-23)",
            "    25: Square(f64), (25-25)",
            "  27: extern \"C\" { (27-29)",
            "    28: fn abs(x: i32) -> i32; (28-28)",
            "  33: const LIMIT: [u8; 2] = [ (33-35)",
            "  36: macro_rules! twice { (36-38)",
            "  39: trait Area { (39-41)",
            "    40: fn area(&self) -> f64; (40-40)",
        ]
    );
}

/// TypeScript's navigation tree: declarations at any depth, members, parameter properties,
/// callbacks named by their call, and `export default`; imports and anonymous functions without
/// symbols inside are left out. A declaration starts at its decorators and `export`.
#[test]
fn typescript_navtree() {
    let found = outline(
        Language::TypeScript,
        &[
            "import { a } from './a';",
            "",
            "export interface Options {",
            "  name: string;",
            "  nested: {",
            "    deep: number;",
            "  };",
            "}",
            "",
            "@decorator",
            "export class Widget {",
            "  constructor(private readonly host: Host) {}",
            "",
            "  handle = (event: Event) => {",
            "    const local = {",
            "      key: 1,",
            "    };",
            "  };",
            "",
            "  render(): void {",
            "    items.forEach((item) => {",
            "      console.log(item);",
            "    });",
            "    [1].map(function () {",
            "      return 1;",
            "    });",
            "    setTimeout(() => {",
            "      const inner = 1;",
            "    });",
            "    (() => {",
            "      run();",
            "    })();",
            "  }",
            "}",
            "",
            "namespace Shapes.Round {",
            "  export enum Kind {",
            "    Circle,",
            "    Oval = 2,",
            "  }",
            "}",
            "",
            "export default {",
            "  start() {",
            "    return 0;",
            "  },",
            "};",
        ],
    );
    assert_eq!(
        found,
        [
            "3: export interface Options { (3-8)",
            "  4: name: string; (4-4)",
            "  5: nested: { (5-7)",
            "11: export class Widget { (10-34)",
            "  12: constructor(private readonly host: Host) {} (12-12)",
            "  12: constructor(private readonly host: Host) {} (12-12)",
            "  14: handle = (event: Event) => { (14-18)",
            "    15: const local = { (15-17)",
            "      16: key: 1, (16-16)",
            "  20: render(): void { (20-33)",
            "    21: items.forEach((item) => { (21-23)",
            "    24: [1].map(function () { (24-26)",
            "    27: setTimeout(() => { (27-29)",
            "      28: const inner = 1; (28-28)",
            "36: namespace Shapes.Round { (36-41)",
            "  37: export enum Kind { (37-40)",
            "    38: Circle, (38-38)",
            "    39: Oval = 2, (39-39)",
            "43: export default { (43-47)",
            "  44: start() { (44-46)",
        ]
    );
}

/// An anonymous function shows only for the symbols in it, as VS Code keeps `<function>` only
/// then. `export default function` is named `default`; `declare global` is a module.
#[test]
fn typescript_anonymous_functions() {
    let found = outline(
        Language::TypeScript,
        &[
            "const pick = flag ? () => {",
            "  const chosen = 1;",
            "} : null;",
            "const skip = flag ? () => {",
            "  run();",
            "} : null;",
            "export default function () {",
            "  return 1;",
            "}",
            "declare global {",
            "  interface Window {",
            "    app: App;",
            "  }",
            "}",
        ],
    );
    assert_eq!(
        found,
        [
            "1: const pick = flag ? () => { (1-3)",
            "  1: const pick = flag ? () => { (1-3)",
            "    2: const chosen = 1; (2-2)",
            "4: const skip = flag ? () => { (4-6)",
            "7: export default function () { (7-9)",
            "10: declare global { (10-14)",
            "  11: interface Window { (11-13)",
            "    12: app: App; (12-12)",
        ]
    );
}

/// TSX and JavaScript use the same tree: a component and the callbacks in it.
#[test]
fn tsx_and_javascript() {
    let lines = [
        "export function App() {",
        "  const rows = items.map((item) => {",
        "    return <Row key={item.id} />;",
        "  });",
        "  return <div onClick={() => {",
        "    go();",
        "  }}>{rows}</div>;",
        "}",
    ];
    let expected = [
        "1: export function App() { (1-8)",
        "  2: const rows = items.map((item) => { (2-4)",
        "    2: const rows = items.map((item) => { (2-4)",
    ];
    assert_eq!(outline(Language::Tsx, &lines), expected);
    assert_eq!(outline(Language::JavaScript, &lines), expected);
}

/// Each property with its key, each item of an array with its index, nested.
#[test]
fn json_properties_and_items() {
    let found = outline(
        Language::Json,
        &[
            "{",
            "  \"name\": \"x\",",
            "  \"scripts\": {",
            "    \"build\": \"tsc\"",
            "  },",
            "  \"list\": [",
            "    1,",
            "    {",
            "      \"a\": true",
            "    }",
            "  ]",
            "}",
        ],
    );
    assert_eq!(
        found,
        [
            "2: \"name\": \"x\", (2-2)",
            "3: \"scripts\": { (3-5)",
            "  4: \"build\": \"tsc\" (4-4)",
            "6: \"list\": [ (6-11)",
            "  7: 1, (7-7)",
            "  8: { (8-10)",
            "    9: \"a\": true (9-9)",
        ]
    );
}

/// A comment before the value, as at the top of `keybindings.json`, is not the value.
#[test]
fn json_after_a_leading_comment() {
    let found = outline(
        Language::Json,
        &[
            "// Place your key bindings in this file",
            "[",
            "  {",
            "    \"key\": \"f1\"",
            "  }",
            "]",
        ],
    );
    assert_eq!(found, ["3: { (3-5)", "  4: \"key\": \"f1\" (4-4)"]);
}

/// A tree far deeper than any written by hand, as a generated bundle's long `a + b + ...` chain
/// or a macro's nesting, is walked without running out of stack: the symbols below a depth no
/// written code reaches are left out. The stack is std's default, which GPUI's background threads get.
#[test]
fn a_very_deep_tree_does_not_overflow_the_stack() {
    let terms = vec!["a"; 20_000].join(" + ");
    let cases = [
        (
            Language::JavaScript,
            format!("const x = {terms};\nfunction f() {{\n}}"),
        ),
        (
            Language::Rust,
            format!("fn x() {{ {terms}; }}\nfn f() {{\n}}"),
        ),
        (
            Language::Json,
            format!(
                "[{}1{},\n{{\n\"f\": 1}}]",
                "[".repeat(20_000),
                "]".repeat(20_000)
            ),
        ),
    ];
    for (language, text) in cases {
        let found = std::thread::Builder::new()
            .stack_size(2 << 20)
            .spawn(move || outline(language, &text.lines().collect::<Vec<_>>()))
            .expect("a thread")
            .join()
            .expect("no stack overflow");
        assert!(
            found
                .iter()
                .any(|s| s.starts_with("2: ") && s.ends_with("(2-3)")),
            "{language:?}: {found:?}"
        );
    }
}

/// The name, kind and place of each symbol, as Go to Symbol shows them.
fn named(language: Language, lines: &[&str]) -> Vec<(String, SymbolKind, usize, usize)> {
    let buffer = TextBuffer::new(&lines.join("\n"), Eol::Lf);
    let mut syntax = Syntax::new(language);
    let job = syntax.parse_job(&buffer).expect("a parse to run");
    syntax.parsed(job.run());
    let snapshot = syntax.snapshot().expect("a tree that matches the text");
    let mut found = Vec::new();
    fn walk(symbols: &[Symbol], out: &mut Vec<(String, SymbolKind, usize, usize)>) {
        for symbol in symbols {
            out.push((
                symbol.label.clone(),
                symbol.kind,
                symbol.name,
                symbol.name_column,
            ));
            walk(&symbol.children, out);
        }
    }
    walk(&snapshot.outline(&buffer), &mut found);
    found
}

fn kinds(found: &[(String, SymbolKind, usize, usize)]) -> Vec<(&str, SymbolKind)> {
    found
        .iter()
        .map(|(label, kind, _, _)| (label.as_str(), *kind))
        .collect()
}

#[test]
fn rust_names_and_kinds_are_rust_analyzers() {
    let found = named(
        Language::Rust,
        &[
            "struct Point { x: i32 }",
            "enum Shape { Circle }",
            "trait Draw { fn draw(&self); }",
            "impl Draw for Point { fn draw(&self) {} }",
            "impl Point {}",
            "mod geometry {}",
            "type Id = u32;",
            "const MAX: u32 = 1;",
            "static NAME: &str = \"a\";",
            "macro_rules! square { () => {} }",
            "union Bits { a: u32 }",
            "extern \"C\" { fn abs(x: i32) -> i32; }",
        ],
    );
    assert_eq!(
        kinds(&found),
        [
            ("Point", SymbolKind::Struct),
            ("x", SymbolKind::Field),
            ("Shape", SymbolKind::Enum),
            ("Circle", SymbolKind::EnumMember),
            ("Draw", SymbolKind::Interface),
            ("draw", SymbolKind::Function),
            ("impl Draw for Point", SymbolKind::Object),
            ("draw", SymbolKind::Function),
            ("impl Point", SymbolKind::Object),
            ("geometry", SymbolKind::Module),
            ("Id", SymbolKind::TypeParameter),
            ("MAX", SymbolKind::Constant),
            ("NAME", SymbolKind::Constant),
            ("square", SymbolKind::Function),
            ("Bits", SymbolKind::Struct),
            ("a", SymbolKind::Field),
            ("extern \"C\"", SymbolKind::Namespace),
            ("abs", SymbolKind::Function),
        ]
    );
    // The name's place: `Point` on line 1 at column 8.
    assert_eq!((found[0].2, found[0].3), (1, 8));
}

#[test]
fn typescript_names_and_kinds_are_documentsymbols() {
    let found = named(
        Language::TypeScript,
        &[
            "export class Shape {",
            "    constructor(private readonly id: string) {}",
            "    get area(): number { return 0; }",
            "    draw(): void {}",
            "    size = 1;",
            "}",
            "interface Named { name: string; greet(): void; new (): Named; (): void; [key: string]: unknown; }",
            "enum Color { Red }",
            "namespace Space {}",
            "function main() {}",
            "const answer = 42;",
            "describe('shapes', () => { const inner = 1; });",
            "const config = { 'a-b': 1 };",
        ],
    );
    assert_eq!(
        kinds(&found),
        [
            ("Shape", SymbolKind::Class),
            ("constructor", SymbolKind::Constructor),
            ("id", SymbolKind::Property),
            ("area", SymbolKind::Property),
            ("draw", SymbolKind::Method),
            ("size", SymbolKind::Property),
            ("Named", SymbolKind::Interface),
            ("name", SymbolKind::Property),
            ("greet", SymbolKind::Method),
            ("new()", SymbolKind::Constructor),
            ("()", SymbolKind::Variable),
            ("[]", SymbolKind::Variable),
            ("Color", SymbolKind::Enum),
            ("Red", SymbolKind::Variable),
            ("Space", SymbolKind::Module),
            ("main", SymbolKind::Function),
            ("answer", SymbolKind::Variable),
            ("describe('shapes') callback", SymbolKind::Function),
            ("inner", SymbolKind::Variable),
            ("config", SymbolKind::Variable),
            ("a-b", SymbolKind::Variable),
        ]
    );
}

#[test]
fn json_names_are_keys_and_kinds_the_types_of_values() {
    let found = named(
        Language::Json,
        &[
            "{",
            "  \"name\": \"xscode\",",
            "  \"version\": 1,",
            "  \"private\": true,",
            "  \"files\": [\"a\", { \"b\": null }],",
            "  \"scripts\": {}",
            "}",
        ],
    );
    assert_eq!(
        kinds(&found),
        [
            ("name", SymbolKind::String),
            ("version", SymbolKind::Number),
            ("private", SymbolKind::Boolean),
            ("files", SymbolKind::Array),
            ("0", SymbolKind::String),
            ("1", SymbolKind::Module),
            ("b", SymbolKind::Variable),
            ("scripts", SymbolKind::Module),
        ]
    );
    assert_eq!((found[0].2, found[0].3), (2, 3));
}
