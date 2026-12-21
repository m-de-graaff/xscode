//! Go to Symbol in Editor: `@` in quick access (Ctrl+Shift+O), and `@:` by kind. Follows VS Code
//! 1.150.0's `src/vs/editor/contrib/quickAccess/browser/gotoSymbolQuickAccess.ts` (MIT, Copyright
//! (c) Microsoft Corporation): the symbols of the outline, flat, each with the name of the symbol
//! it is in; best match first, or before anything is typed in the order of the text with the
//! keyboard on the one the cursor is in. The symbol with the keyboard comes into the middle of
//! the view and its line is highlighted; Escape gives the view back. Typing words after the name
//! matches the symbol it is in: `draw shape`.

use std::cmp::Ordering;
use std::ops::Range;
use std::time::Duration;

use buffer::{Position, Selection};
use fuzzy::{PreparedQuery, Scorer, prepare_query};
use gpui::{AppContext, Context, Window};
use settings::SideBySide;
use syntax::{Symbol, SymbolKind};

use crate::editor_view::Reveal;
use crate::icons;
use crate::quick_access::Purpose;
use crate::quick_access::providers::Provider;
use crate::quick_pick::{Accept, QuickButton, QuickItem, RowIcon};
use crate::shell::Shell;

/// `PREFIX`.
pub const SYMBOL_PREFIX: &str = "@";

/// `SCOPE_PREFIX`: after `@`, symbols by kind.
const SCOPE_PREFIX: char = ':';

/// How long to wait for the text to be parsed before the symbols are found.
const PARSE_WAIT: Duration = Duration::from_millis(50);
const PARSE_WAITS: usize = 40;

/// A symbol of the outline, flat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlatSymbol {
    pub label: String,
    pub kind: SymbolKind,
    /// The name of the symbol it is in: `containerName`.
    pub container: Option<String>,
    /// The lines of all of it.
    pub start: usize,
    pub end: usize,
    /// Where its name starts.
    pub name: Position,
}

/// `asListOfDocumentSymbols`: the symbols in the order of the text, each after the one it is in.
pub fn flatten(symbols: &[Symbol]) -> Vec<FlatSymbol> {
    fn walk(symbols: &[Symbol], container: Option<&str>, out: &mut Vec<FlatSymbol>) {
        for symbol in symbols {
            out.push(FlatSymbol {
                label: symbol.label.clone(),
                kind: symbol.kind,
                container: container.map(str::to_owned),
                start: symbol.start,
                end: symbol.end,
                name: Position::new(symbol.name, symbol.name_column.max(1)),
            });
            walk(&symbol.children, Some(&symbol.label), out);
        }
    }
    let mut out = Vec::new();
    walk(symbols, None, &mut out);
    out
}

/// `SymbolKinds.toIcon`, as Lucide's.
pub fn symbol_icon(kind: SymbolKind) -> &'static str {
    match kind {
        SymbolKind::File => icons::FILE,
        SymbolKind::Module | SymbolKind::Package => icons::PACKAGE,
        SymbolKind::Namespace | SymbolKind::Object => icons::BRACES,
        SymbolKind::Class => icons::BOX,
        SymbolKind::Method | SymbolKind::Function | SymbolKind::Constructor => {
            icons::SQUARE_FUNCTION
        }
        SymbolKind::Property => icons::WRENCH,
        SymbolKind::Field => icons::SQUARE_DASHED,
        SymbolKind::Enum => icons::LIST,
        SymbolKind::EnumMember => icons::LIST_ORDERED,
        SymbolKind::Interface => icons::COMPONENT,
        SymbolKind::Variable => icons::VARIABLE,
        SymbolKind::Constant => icons::PI,
        SymbolKind::String => icons::TYPE,
        SymbolKind::Number => icons::BINARY,
        SymbolKind::Boolean => icons::TOGGLE_LEFT,
        SymbolKind::Array => icons::BRACKETS,
        SymbolKind::Key => icons::KEY,
        SymbolKind::Null => icons::CIRCLE_SLASH,
        SymbolKind::Struct => icons::LAYERS,
        SymbolKind::Event => icons::ZAP,
        SymbolKind::Operator => icons::PLUS,
        SymbolKind::TypeParameter => icons::CASE_SENSITIVE,
    }
}

/// `NLS_SYMBOL_KIND_CACHE`: the group of a kind, with `{0}` for the count.
fn kind_group(kind: SymbolKind) -> &'static str {
    match kind {
        SymbolKind::Method => "methods ({0})",
        SymbolKind::Function => "functions ({0})",
        SymbolKind::Constructor => "constructors ({0})",
        SymbolKind::Variable => "variables ({0})",
        SymbolKind::Class => "classes ({0})",
        SymbolKind::Struct => "structs ({0})",
        SymbolKind::Event => "events ({0})",
        SymbolKind::Operator => "operators ({0})",
        SymbolKind::Interface => "interfaces ({0})",
        SymbolKind::Namespace => "namespaces ({0})",
        SymbolKind::Package => "packages ({0})",
        SymbolKind::TypeParameter => "type parameters ({0})",
        SymbolKind::Module => "modules ({0})",
        SymbolKind::Property => "properties ({0})",
        SymbolKind::Enum => "enumerations ({0})",
        SymbolKind::EnumMember => "enumeration members ({0})",
        SymbolKind::String => "strings ({0})",
        SymbolKind::File => "files ({0})",
        SymbolKind::Array => "arrays ({0})",
        SymbolKind::Number => "numbers ({0})",
        SymbolKind::Boolean => "booleans ({0})",
        SymbolKind::Object => "objects ({0})",
        SymbolKind::Key => "keys ({0})",
        SymbolKind::Field => "fields ({0})",
        SymbolKind::Constant => "constants ({0})",
        // `FALLBACK_NLS_SYMBOL_KIND`.
        SymbolKind::Null => "properties ({0})",
    }
}

/// A symbol that matched: which, its score, and where its name and container match.
#[derive(Debug, Clone, PartialEq)]
pub struct SymbolMatch {
    pub index: usize,
    pub score: Option<u32>,
    pub label: Vec<Range<usize>>,
    pub container: Vec<Range<usize>>,
}

/// Matched characters as ranges.
fn ranges(positions: &[usize]) -> Vec<Range<usize>> {
    let mut out: Vec<Range<usize>> = Vec::new();
    for &at in positions {
        match out.last_mut() {
            Some(last) if last.end == at => last.end = at + 1,
            _ => out.push(at..at + 1),
        }
    }
    out
}

/// `doGetSymbolPicks` without the picks: the symbols that match the text after `@`, in order,
/// and whether they are grouped by kind.
pub fn match_symbols(symbols: &[FlatSymbol], text: &str) -> (Vec<SymbolMatch>, bool) {
    let text = text.trim();
    let by_kind = text.starts_with(SCOPE_PREFIX);
    let query = prepare_query(if by_kind { &text[1..] } else { text });
    let mut scorer = Scorer::new();
    let mut found: Vec<SymbolMatch> = symbols
        .iter()
        .enumerate()
        .filter_map(|(index, symbol)| score_symbol(&mut scorer, index, symbol, &query))
        .collect();
    found.sort_by(|a, b| {
        if by_kind {
            let kind = |m: &SymbolMatch| kind_group(symbols[m.index].kind);
            kind(a).cmp(kind(b)).then_with(|| by_score(a, b))
        } else {
            by_score(a, b)
        }
    });
    (found, by_kind)
}

/// The whole text on the name first; else its first word on the name and the rest on the
/// container, whose score adds to the name's.
fn score_symbol(
    scorer: &mut Scorer,
    index: usize,
    symbol: &FlatSymbol,
    query: &PreparedQuery,
) -> Option<SymbolMatch> {
    if query.normalized.is_empty() {
        return Some(SymbolMatch {
            index,
            score: None,
            label: Vec::new(),
            container: Vec::new(),
        });
    }
    let pieces = query.values.as_deref().filter(|pieces| pieces.len() > 1);
    if let Some((score, positions)) = scorer.score_fuzzy(&symbol.label, &query.normalized, false)
        && (pieces.is_none() || score > 0)
    {
        return Some(SymbolMatch {
            index,
            score: Some(score),
            label: ranges(&positions),
            container: Vec::new(),
        });
    }
    let pieces = pieces?;
    let (score, positions) = scorer.score_fuzzy(&symbol.label, &pieces[0].normalized, false)?;
    let container_query: String = pieces[1..]
        .iter()
        .map(|piece| piece.normalized.as_str())
        .collect();
    let container = symbol.container.as_deref()?;
    let (container_score, container_positions) =
        scorer.score_fuzzy(container, &container_query, false)?;
    Some(SymbolMatch {
        index,
        score: Some(score + container_score),
        label: ranges(&positions),
        container: ranges(&container_positions),
    })
}

/// `compareByScore`: higher first, then in the order of the text.
fn by_score(a: &SymbolMatch, b: &SymbolMatch) -> Ordering {
    b.score.cmp(&a.score).then(a.index.cmp(&b.index))
}

impl Shell {
    /// `workbench.action.gotoSymbol`: quick access with `@`.
    pub fn go_to_symbol(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.quick_access(SYMBOL_PREFIX, window, cx);
    }

    /// `@` came into the box: the symbols of the active editor are found, once.
    pub(crate) fn go_to_symbol_opened(&mut self, cx: &mut Context<Self>) {
        let Some(view) = self.active_view() else {
            self.symbol_label(
                "To go to a symbol, first open a text editor with symbol information.",
                cx,
            );
            return;
        };
        if !view.read(cx).editor.has_outline() {
            self.symbol_label(
                "The active text editor does not provide symbol information.",
                cx,
            );
            return;
        }
        let task = cx.spawn(async move |shell, cx| {
            // The text may still be parsed.
            let mut job = None;
            for _ in 0..PARSE_WAITS {
                job = view.read_with(cx, |view, _| view.editor.outline_job());
                if job.is_some() {
                    break;
                }
                cx.background_executor().timer(PARSE_WAIT).await;
            }
            let symbols = match job {
                Some(job) => {
                    cx.background_spawn(async move { flatten(&job.run()) })
                        .await
                }
                None => Vec::new(),
            };
            let _ = shell.update(cx, |shell, cx| {
                let Some(input) = &mut shell.quick_input else {
                    return;
                };
                let text = input.pick.read(cx).text(cx);
                if let Purpose::QuickAccess(access) = &mut input.purpose
                    && access.provider == Some(Provider::Symbols)
                {
                    access.symbols = Some(symbols);
                    let rest = text.strip_prefix(SYMBOL_PREFIX).unwrap_or(&text).to_owned();
                    shell.go_to_symbol_changed(&rest, true, cx);
                }
            });
        });
        if let Some(input) = &mut self.quick_input
            && let Purpose::QuickAccess(access) = &mut input.purpose
        {
            access.symbols_task = Some(task);
            input.pick.update(cx, |pick, cx| pick.set_busy(true, cx));
        }
    }

    /// A row that says why there is nothing.
    fn symbol_label(&mut self, label: &str, cx: &mut Context<Self>) {
        if let Some(input) = &mut self.quick_input {
            if let Purpose::QuickAccess(access) = &mut input.purpose {
                access.symbol_rows.clear();
            }
            let items = vec![QuickItem::new(label)];
            input.pick.update(cx, |pick, cx| {
                pick.set_busy(false, cx);
                pick.set_items(items, cx);
            });
        }
    }

    /// The text after `@` changed. `opened`: the symbols just came, and the keyboard goes to the
    /// symbol the cursor is in.
    pub(crate) fn go_to_symbol_changed(
        &mut self,
        text: &str,
        opened: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(input) = &self.quick_input else {
            return;
        };
        let Purpose::QuickAccess(access) = &input.purpose else {
            return;
        };
        let Some(symbols) = &access.symbols else {
            return;
        };
        let cursor = access
            .restore
            .as_ref()
            .and_then(|state| state.selections.first())
            .map(|selection| selection.head);
        let (found, by_kind) = match_symbols(symbols, text);
        if found.is_empty() {
            let label = if text.trim().is_empty() {
                "No editor symbols"
            } else {
                "No matching editor symbols"
            };
            self.symbol_label(label, cx);
            return;
        }
        let side = match self.settings.editors.open_side_by_side_direction {
            SideBySide::Right => (icons::COLUMNS_2, "Open to the Side"),
            SideBySide::Down => (icons::ROWS_2, "Open to the Bottom"),
        };
        let mut items = Vec::new();
        for found in &found {
            let symbol = &symbols[found.index];
            let mut item = QuickItem::new(symbol.label.clone())
                .with_icon(RowIcon::Lucide(symbol_icon(symbol.kind)))
                .with_button(QuickButton {
                    icon: side.0,
                    tooltip: side.1,
                    always_visible: false,
                });
            item.highlights = found.label.clone();
            if let Some(container) = &symbol.container {
                item = item.with_description(container.clone());
                item.description_highlights = found.container.clone();
            }
            items.push(item);
        }
        // The groups: "symbols (N)", or each kind with its count.
        if by_kind {
            let mut row = 0;
            while row < found.len() {
                let kind = symbols[found[row].index].kind;
                let count = found[row..]
                    .iter()
                    .take_while(|m| symbols[m.index].kind == kind)
                    .count();
                let label = kind_group(kind).replace("{0}", &count.to_string());
                items[row].separator = Some(label);
                row += count;
            }
        } else {
            items[0].separator = Some(format!("symbols ({})", found.len()));
        }
        // Before anything is typed, the keyboard is on the last symbol the cursor is in.
        let active = (opened && text.trim().is_empty())
            .then(|| {
                let cursor = cursor?;
                found.iter().rposition(|m| {
                    let symbol = &symbols[m.index];
                    (symbol.start..=symbol.end).contains(&cursor.line)
                })
            })
            .flatten();
        let rows: Vec<usize> = found.iter().map(|m| m.index).collect();
        let Some(input) = &mut self.quick_input else {
            return;
        };
        let pick = input.pick.clone();
        if let Purpose::QuickAccess(access) = &mut input.purpose {
            access.symbol_rows = rows;
        }
        pick.update(cx, |pick, cx| {
            pick.set_busy(false, cx);
            pick.set_items(items, cx);
            if let Some(active) = active {
                pick.set_active_item(active);
            }
        });
        let active = pick.read(cx).active_item();
        self.preview_symbol(active, cx);
    }

    /// The symbol with the keyboard comes into the middle of the view, its line highlighted.
    pub(crate) fn preview_symbol(&mut self, item: Option<usize>, cx: &mut Context<Self>) {
        let Some(symbol) = self.symbol_of_row(item) else {
            return;
        };
        if let Some(view) = self.active_view() {
            view.update(cx, |view, cx| view.preview_line(Some(symbol.name.line), cx));
        }
    }

    fn symbol_of_row(&self, item: Option<usize>) -> Option<FlatSymbol> {
        let input = self.quick_input.as_ref()?;
        let Purpose::QuickAccess(access) = &input.purpose else {
            return None;
        };
        let index = *access.symbol_rows.get(item?)?;
        access.symbols.as_ref()?.get(index).cloned()
    }

    /// Enter: the cursor goes to the symbol's name. With Alt, or the row's button, in an editor
    /// to the side.
    pub(crate) fn go_to_symbol_accepted(
        &mut self,
        item: usize,
        accept: Accept,
        side: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(symbol) = self.symbol_of_row(Some(item)) else {
            return;
        };
        let side = side || accept.alt;
        if !accept.background {
            // Not cancelled: the view stays where the symbol is.
            if let Some(view) = self.active_view() {
                view.update(cx, |view, cx| view.preview_line(None, cx));
            }
            self.close_quick_pick(false, window, cx);
        }
        if side && let Some(doc) = self.active_doc().map(|doc| doc.id) {
            let group = self.side_group();
            self.open_in_group(group, doc, true, window, cx);
            self.editors.activate_group(group);
            self.editor_changed(window, cx);
        }
        if let Some(view) = self.active_view() {
            view.update(cx, |view, cx| {
                view.preview_line = None;
                view.center_line = None;
                view.editor
                    .set_selections(&[Selection::cursor(symbol.name)]);
                view.changed(Reveal::LastInCenter, cx);
            });
        }
        if !accept.background {
            self.focus_active_editor(window, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use gpui::{Entity, TestAppContext, VisualTestContext, px, size};

    use super::*;
    use crate::keymap;

    fn symbol(label: &str, kind: SymbolKind, container: Option<&str>, line: usize) -> FlatSymbol {
        FlatSymbol {
            label: label.to_owned(),
            kind,
            container: container.map(str::to_owned),
            start: line,
            end: line,
            name: Position::new(line, 1),
        }
    }

    fn labels(symbols: &[FlatSymbol], text: &str) -> Vec<String> {
        match_symbols(symbols, text)
            .0
            .iter()
            .map(|m| symbols[m.index].label.clone())
            .collect()
    }

    fn sample() -> Vec<FlatSymbol> {
        vec![
            symbol("Shape", SymbolKind::Class, None, 1),
            symbol("draw", SymbolKind::Method, Some("Shape"), 2),
            symbol("area", SymbolKind::Property, Some("Shape"), 3),
            symbol("Circle", SymbolKind::Class, None, 5),
            symbol("draw", SymbolKind::Method, Some("Circle"), 6),
            symbol("main", SymbolKind::Function, None, 8),
        ]
    }

    #[test]
    fn before_anything_is_typed_symbols_are_in_the_order_of_the_text() {
        let symbols = sample();
        assert_eq!(
            labels(&symbols, ""),
            ["Shape", "draw", "area", "Circle", "draw", "main"]
        );
    }

    #[test]
    fn the_best_match_comes_first_and_a_second_word_matches_the_container() {
        let symbols = sample();
        assert_eq!(labels(&symbols, "ma"), ["main"]);
        let (found, _) = match_symbols(&symbols, "draw circ");
        assert_eq!(found.len(), 1);
        assert_eq!(symbols[found[0].index].container.as_deref(), Some("Circle"));
        assert_eq!(found[0].container, vec![0..4]);
    }

    #[test]
    fn a_colon_groups_by_kind_in_the_order_of_their_names() {
        let symbols = sample();
        let (found, by_kind) = match_symbols(&symbols, ":");
        assert!(by_kind);
        let kinds: Vec<SymbolKind> = found.iter().map(|m| symbols[m.index].kind).collect();
        // "classes", "functions", "methods", "properties".
        assert_eq!(
            kinds,
            [
                SymbolKind::Class,
                SymbolKind::Class,
                SymbolKind::Function,
                SymbolKind::Method,
                SymbolKind::Method,
                SymbolKind::Property
            ]
        );
        assert_eq!(labels(&symbols, ":dr"), ["draw", "draw"]);
    }

    #[test]
    fn nested_symbols_are_flat_with_their_container() {
        let tree = vec![Symbol {
            start: 1,
            end: 3,
            name: 1,
            name_column: 7,
            label: "Shape".into(),
            kind: SymbolKind::Class,
            children: vec![Symbol {
                start: 2,
                end: 2,
                name: 2,
                name_column: 5,
                label: "draw".into(),
                kind: SymbolKind::Method,
                children: Vec::new(),
            }],
        }];
        let flat = flatten(&tree);
        assert_eq!(flat[1].container.as_deref(), Some("Shape"));
        assert_eq!(flat[1].name, Position::new(2, 5));
    }

    const SOURCE: &str = "struct Shape {\n    sides: u32,\n}\n\nimpl Shape {\n    fn draw(&self) {\n        let _ = self.sides;\n    }\n\n    fn area(&self) -> u32 {\n        0\n    }\n}\n\nfn main() {}\n";

    fn start<'a>(
        text: &str,
        rust: bool,
        cx: &'a mut TestAppContext,
    ) -> (Entity<Shell>, &'a mut VisualTestContext) {
        cx.update(keymap::install);
        let text = text.to_owned();
        let (shell, cx) = cx.add_window_view(move |window, cx| {
            let mut shell = Shell::new(Arc::new(backend::LocalBackend), None, window, cx);
            shell.show_text(&text, window, cx);
            shell
        });
        cx.simulate_resize(size(px(1200.0), px(800.0)));
        if rust {
            shell.update(cx, |shell, cx| {
                let view = shell.active_view().unwrap();
                view.update(cx, |view, cx| {
                    view.set_language(Some(syntax::Language::Rust), cx)
                });
            });
        }
        cx.run_until_parked();
        (shell, cx)
    }

    fn shown(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<String> {
        shell.read_with(cx, |shell, cx| {
            let pick = shell.quick_input.as_ref().unwrap().pick.read(cx);
            pick.shown_labels().iter().map(|s| s.to_string()).collect()
        })
    }

    fn separators(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<(usize, String)> {
        shell.read_with(cx, |shell, cx| {
            let pick = shell.quick_input.as_ref().unwrap().pick.read(cx);
            pick.shown_separators()
                .into_iter()
                .map(|(row, label)| (row, label.to_owned()))
                .collect()
        })
    }

    fn active(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Option<usize> {
        shell.read_with(cx, |shell, cx| {
            shell
                .quick_input
                .as_ref()
                .unwrap()
                .pick
                .read(cx)
                .active_item()
        })
    }

    fn cursor(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Position {
        shell.read_with(cx, |shell, cx| {
            shell.active_view().unwrap().read(cx).editor.primary().head
        })
    }

    fn previewed(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Option<usize> {
        shell.read_with(cx, |shell, cx| {
            shell.active_view().unwrap().read(cx).preview_line
        })
    }

    #[gpui::test]
    fn ctrl_shift_o_lists_the_symbols_in_the_order_of_the_text(cx: &mut TestAppContext) {
        let (shell, cx) = start(SOURCE, true, cx);
        cx.simulate_keystrokes("ctrl-shift-o");
        cx.run_until_parked();
        assert_eq!(
            shown(&shell, cx),
            ["Shape", "sides", "impl Shape", "draw", "area", "main"]
        );
        assert_eq!(separators(&shell, cx), [(0, "symbols (6)".to_owned())]);
        // The cursor is on line 1: the keyboard is on `Shape`.
        assert_eq!(active(&shell, cx), Some(0));
    }

    #[gpui::test]
    fn typing_previews_the_best_match_and_enter_goes_to_its_name(cx: &mut TestAppContext) {
        let (shell, cx) = start(SOURCE, true, cx);
        cx.simulate_keystrokes("ctrl-shift-o");
        cx.simulate_input("area");
        cx.run_until_parked();
        assert_eq!(shown(&shell, cx), ["area"]);
        assert_eq!(previewed(&shell, cx), Some(10));
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert!(shell.read_with(cx, |shell, _| shell.quick_input.is_none()));
        assert_eq!(cursor(&shell, cx), Position::new(10, 8));
        assert_eq!(previewed(&shell, cx), None);
    }

    #[gpui::test]
    fn colon_groups_by_kind_and_escape_gives_the_view_back(cx: &mut TestAppContext) {
        let (shell, cx) = start(SOURCE, true, cx);
        cx.simulate_keystrokes("ctrl-shift-o");
        cx.simulate_input(":");
        cx.run_until_parked();
        assert_eq!(
            separators(&shell, cx),
            [
                (0, "fields (1)".to_owned()),
                (1, "functions (3)".to_owned()),
                (4, "objects (1)".to_owned()),
                (5, "structs (1)".to_owned()),
            ]
        );
        cx.simulate_keystrokes("down");
        cx.run_until_parked();
        assert_eq!(previewed(&shell, cx), Some(6));
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        assert_eq!(previewed(&shell, cx), None);
        assert_eq!(cursor(&shell, cx), Position::new(1, 1));
    }

    #[gpui::test]
    fn a_text_without_a_grammar_has_no_symbols(cx: &mut TestAppContext) {
        let (shell, cx) = start("plain text", false, cx);
        cx.simulate_keystrokes("ctrl-shift-o");
        cx.run_until_parked();
        assert_eq!(
            shown(&shell, cx),
            ["The active text editor does not provide symbol information."]
        );
        cx.simulate_input("x");
        cx.run_until_parked();
        assert_eq!(
            shown(&shell, cx),
            ["The active text editor does not provide symbol information."]
        );
    }

    /// `offers and opens to the side when the editor part supports splitting`.
    #[gpui::test]
    fn the_rows_button_opens_the_symbol_to_the_side(cx: &mut TestAppContext) {
        let (shell, cx) = start(SOURCE, true, cx);
        cx.simulate_keystrokes("ctrl-shift-o");
        cx.simulate_input("draw");
        cx.run_until_parked();
        let tooltip = shell.read_with(cx, |shell, cx| {
            let pick = shell.quick_input.as_ref().unwrap().pick.read(cx);
            pick.items()[0].buttons[0].tooltip
        });
        assert_eq!(tooltip, "Open to the Side");
        cx.update(|window, cx| {
            shell.update(cx, |shell, cx| {
                shell.go_to_symbol_accepted(0, Accept::default(), true, window, cx)
            })
        });
        cx.run_until_parked();
        shell.read_with(cx, |shell, _| assert_eq!(shell.editors.groups.len(), 2));
        assert_eq!(cursor(&shell, cx), Position::new(6, 8));
    }
}
