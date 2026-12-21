//! Open View: `view ` in quick access. Follows VS Code 1.150.0's
//! `src/vs/workbench/contrib/quickaccess/browser/viewQuickAccess.ts` (MIT, Copyright (c)
//! Microsoft Corporation): the view containers of the side bar and the panel, then the views of
//! each, under their container's name. The panel has no views yet, so the side bar's Explorer
//! and its views are all there is.

use fuzzy::Scorer;
use gpui::{Context, Window};

use crate::quick_access::Purpose;
use crate::quick_pick::QuickItem;
use crate::shell::Shell;

/// What a row opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewTarget {
    /// The Explorer, and its folder view.
    Explorer,
    OpenEditors,
}

/// A row: the view's name, and the name of what it is in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViewEntry {
    pub label: &'static str,
    pub container: &'static str,
    pub target: ViewTarget,
}

/// `fuzzyContains`: the query's characters in the text in order, case ignored.
fn fuzzy_contains(text: &str, query: &str) -> bool {
    let mut text = text.chars().flat_map(char::to_lowercase);
    query
        .chars()
        .flat_map(char::to_lowercase)
        .all(|wanted| text.by_ref().any(|found| found == wanted))
}

/// `_getPicks`: the entries whose name matches, or whose container contains the query, each
/// group after a separator: the container, or `Parent / Container` when the container is itself
/// an entry.
pub fn view_rows(entries: &[ViewEntry], text: &str) -> Vec<QuickItem> {
    let query = text.trim();
    let mut scorer = Scorer::new();
    let mut found: Vec<(&ViewEntry, Vec<std::ops::Range<usize>>)> = Vec::new();
    for entry in entries {
        if query.is_empty() {
            found.push((entry, Vec::new()));
            continue;
        }
        let matched = scorer.score_fuzzy(entry.label, &query.to_lowercase(), false);
        if let Some((_, positions)) = matched {
            found.push((entry, ranges(&positions)));
        } else if fuzzy_contains(entry.container, query) {
            found.push((entry, Vec::new()));
        }
    }
    let parent = |container: &str| {
        found
            .iter()
            .find(|(entry, _)| entry.label == container)
            .map(|(entry, _)| entry.container)
    };
    let mut last = None;
    let mut items = Vec::new();
    for (entry, highlights) in &found {
        let mut item = QuickItem::new(entry.label);
        item.highlights = highlights.clone();
        if last != Some(entry.container) {
            last = Some(entry.container);
            item.separator = Some(match parent(entry.container) {
                Some(parent) => format!("{parent} / {}", entry.container),
                None => entry.container.to_owned(),
            });
        }
        items.push(item);
    }
    items
}

fn ranges(positions: &[usize]) -> Vec<std::ops::Range<usize>> {
    let mut out: Vec<std::ops::Range<usize>> = Vec::new();
    for &at in positions {
        match out.last_mut() {
            Some(last) if last.end == at => last.end = at + 1,
            _ => out.push(at..at + 1),
        }
    }
    out
}

impl Shell {
    /// `workbench.action.openView`: quick access with `view `.
    pub fn open_view(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.quick_access("view ", window, cx);
    }

    /// The containers, then their views that show: Open Editors while
    /// `explorer.openEditors.visible` is not 0, and "Folders", or "No Folder Opened" without a
    /// folder.
    fn view_entries(&self) -> Vec<ViewEntry> {
        let mut entries = vec![ViewEntry {
            label: "Explorer",
            container: "Side Bar",
            target: ViewTarget::Explorer,
        }];
        if self.settings.explorer.open_editors_visible > 0 {
            entries.push(ViewEntry {
                label: "Open Editors",
                container: "Explorer",
                target: ViewTarget::OpenEditors,
            });
        }
        entries.push(ViewEntry {
            label: if self.workspace.is_some() {
                "Folders"
            } else {
                "No Folder Opened"
            },
            container: "Explorer",
            target: ViewTarget::Explorer,
        });
        entries
    }

    /// The text after `view ` changed.
    pub(crate) fn views_changed(&mut self, text: &str, cx: &mut Context<Self>) {
        let entries = self.view_entries();
        let mut items = view_rows(&entries, text);
        if items.is_empty() {
            items.push(QuickItem::new("No matching views"));
        }
        if let Some(input) = &self.quick_input {
            input.pick.update(cx, |pick, cx| pick.set_items(items, cx));
        }
    }

    /// Enter: the view shows, with the keyboard.
    pub(crate) fn view_accepted(
        &mut self,
        row: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(input) = &self.quick_input else {
            return;
        };
        let text = input.pick.read(cx).text(cx);
        let rest = text.strip_prefix("view ").unwrap_or(&text).to_owned();
        let entries = self.view_entries();
        let labels: Vec<String> = view_rows(&entries, &rest)
            .into_iter()
            .map(|item| item.label)
            .collect();
        let Some(label) = labels.get(row) else {
            return;
        };
        let Some(entry) = entries.iter().find(|entry| entry.label == label) else {
            return;
        };
        let target = entry.target;
        if matches!(&input.purpose, Purpose::QuickAccess(_)) {
            self.close_quick_pick(false, window, cx);
        }
        match target {
            ViewTarget::Explorer => self.show_explorer(window, cx),
            ViewTarget::OpenEditors => self.focus_open_editors_view(window, cx),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entries() -> Vec<ViewEntry> {
        vec![
            ViewEntry {
                label: "Explorer",
                container: "Side Bar",
                target: ViewTarget::Explorer,
            },
            ViewEntry {
                label: "Open Editors",
                container: "Explorer",
                target: ViewTarget::OpenEditors,
            },
            ViewEntry {
                label: "Folders",
                container: "Explorer",
                target: ViewTarget::Explorer,
            },
        ]
    }

    fn shown(text: &str) -> Vec<(String, Option<String>)> {
        view_rows(&entries(), text)
            .into_iter()
            .map(|item| (item.label, item.separator))
            .collect()
    }

    #[test]
    fn views_are_under_their_container_and_its_parent() {
        assert_eq!(
            shown(""),
            [
                ("Explorer".into(), Some("Side Bar".into())),
                ("Open Editors".into(), Some("Side Bar / Explorer".into())),
                ("Folders".into(), None),
            ]
        );
    }

    #[test]
    fn the_name_of_the_container_matches_its_views() {
        // "expl" is in no view's name but its container's.
        assert_eq!(
            shown("expl"),
            [
                ("Explorer".into(), Some("Side Bar".into())),
                ("Open Editors".into(), Some("Side Bar / Explorer".into())),
                ("Folders".into(), None),
            ]
        );
        assert_eq!(
            shown("open"),
            [("Open Editors".into(), Some("Explorer".into()))]
        );
    }
}
