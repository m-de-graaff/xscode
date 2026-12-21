//! Sticky scroll: the scopes the top of the view is in, whose first lines stay at the top. Follows
//! VS Code 1.150.0's `src/vs/editor/contrib/stickyScroll/browser/stickyScrollElement.ts`,
//! `stickyScrollModelProvider.ts`, `stickyScrollProvider.ts` and `findScrollWidgetState` in
//! `stickyScrollController.ts` (MIT, Copyright (c) Microsoft Corporation).
//!
//! The scopes come from the outline of the syntax tree, else from its foldable ranges, else from
//! the indentation, as `editor.stickyScroll.defaultModel` says. A [`StickyJob`] finds them away
//! from the main thread. While it runs after an edit, the lines that stick stay as they were, as
//! VS Code updates its widget only from a model of the text as it is.

use buffer::{Position, TextBuffer};
use syntax::{Snapshot, Symbol};

use crate::Editor;
use crate::fold_ranges::{FoldRange, FoldRegions};
use crate::folding::{fold_ranges_of, markers_of};
use crate::indent_folds::{FoldMarkers, indent_ranges};
use crate::options::StickyModel;
use crate::scroll::{Scroll, visible_lines};
use crate::view_lines::{Affinity, can_wrap};

/// `StickyRange`: from the line that sticks to the last line of its scope, from 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StickyRange {
    pub start: usize,
    pub end: usize,
}

/// `StickyElement`: a scope and the scopes in it, ordered by their first line. The root has no
/// range.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StickyElement {
    pub range: Option<StickyRange>,
    pub children: Vec<StickyElement>,
}

/// Sorts by the first line, and the larger range first: `_comparator`.
fn by_range(a: &StickyRange, b: &StickyRange) -> std::cmp::Ordering {
    a.start.cmp(&b.start).then(b.end.cmp(&a.end))
}

impl StickyElement {
    /// `_stickyModelFromOutlineModel`: each symbol from the line of its name to its end. A symbol
    /// of one line is left out, and one named on the line of its parent gives way to its
    /// children.
    pub fn from_outline(symbols: &[Symbol]) -> Self {
        let mut sorted: Vec<&Symbol> = symbols.iter().collect();
        sorted.sort_by(|a, b| {
            let (a, b) = (
                StickyRange {
                    start: a.start,
                    end: a.end,
                },
                StickyRange {
                    start: b.start,
                    end: b.end,
                },
            );
            by_range(&a, &b)
        });
        let children = sorted
            .into_iter()
            .map(|symbol| from_symbol(symbol, symbol.name))
            .collect();
        Self {
            range: None,
            children,
        }
    }

    /// `_fromFoldingRegions`: each range from its first line to the line after it, where its
    /// closing bracket usually is. `ranges` nest and are ordered by their first line.
    pub fn from_folds(ranges: &[FoldRange]) -> Self {
        let regions = FoldRegions::new(ranges.to_vec());
        // The path of indexes from the root to each element, to reach its parent.
        let mut root = Self::default();
        let mut paths: Vec<Vec<usize>> = Vec::with_capacity(regions.len());
        for index in 0..regions.len() {
            let range = regions.get(index);
            let mut path = regions
                .parent(index)
                .map_or_else(Vec::new, |parent| paths[parent].clone());
            let mut parent = &mut root;
            for &step in &path {
                parent = &mut parent.children[step];
            }
            path.push(parent.children.len());
            parent.children.push(Self {
                range: Some(StickyRange {
                    start: range.start,
                    end: range.end + 1,
                }),
                children: Vec::new(),
            });
            paths.push(path);
        }
        root
    }
}

/// `_stickyModelFromOutlineElement`.
fn from_symbol(symbol: &Symbol, previous_start: usize) -> StickyElement {
    let mut children = Vec::new();
    for child in &symbol.children {
        if child.name == child.end {
            continue;
        }
        if child.name != previous_start {
            children.push(from_symbol(child, child.name));
        } else {
            for grandchild in &child.children {
                children.push(from_symbol(grandchild, child.name));
            }
        }
    }
    children.sort_by(
        |a: &StickyElement, b: &StickyElement| match (a.range, b.range) {
            (Some(a), Some(b)) => by_range(&a, &b),
            _ => std::cmp::Ordering::Equal,
        },
    );
    StickyElement {
        range: Some(StickyRange {
            start: symbol.name,
            end: symbol.end,
        }),
        children,
    }
}

/// `StickyLineCandidate`: a scope that can stick, from the line that sticks to the last line
/// before the end of its scope, and where it would be in the widget.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StickyCandidate {
    pub start: usize,
    pub end: usize,
    pub top: f64,
    pub height: f64,
}

/// `StickyScrollWidgetState`: the lines that stick, the lines after their scopes, and how far
/// the last one is pushed up by the end of its scope (0 or less).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StickyLines {
    pub starts: Vec<usize>,
    pub ends: Vec<usize>,
    pub last_line_offset: f64,
}

/// VS Code's `binarySearch` in `arrays.ts`: the index of a match, or `-(insertion point) - 1`.
fn binary_search(lines: &[usize], key: usize) -> isize {
    let (mut low, mut high) = (0_isize, lines.len() as isize - 1);
    while low <= high {
        let mid = (low + high) / 2;
        match lines[mid as usize].cmp(&key) {
            std::cmp::Ordering::Less => low = mid + 1,
            std::cmp::Ordering::Greater => high = mid - 1,
            std::cmp::Ordering::Equal => return mid,
        }
    }
    -(low + 1)
}

/// `updateIndex`: the last child that starts at or before the key, or the first.
fn update_index(index: isize) -> usize {
    match index {
        -1 => 0,
        index if index < 0 => (-index - 2) as usize,
        index => index as usize,
    }
}

/// `getCandidateStickyLinesIntersectingFromStickyModel`.
fn candidates_in(
    element: &StickyElement,
    range: StickyRange,
    line_count: usize,
    line_height: f64,
    top: f64,
    last_start: Option<usize>,
    result: &mut Vec<StickyCandidate>,
) {
    if element.children.is_empty() {
        return;
    }
    let starts: Vec<usize> = element
        .children
        .iter()
        .filter_map(|child| child.range.map(|range| range.start))
        .collect();
    let lower = update_index(binary_search(&starts, range.start));
    let upper = update_index(binary_search(&starts, range.end));
    let mut last = last_start;
    for child in element.children.iter().take(upper + 1).skip(lower) {
        let Some(StickyRange { start, end }) = child.range else {
            continue;
        };
        let valid = start >= 1 && end <= line_count;
        if end > start + 1
            && range.start <= end + 1
            && start <= range.end + 1
            && Some(start) != last
            && valid
        {
            last = Some(start);
            result.push(StickyCandidate {
                start,
                end: end - 1,
                top,
                height: line_height,
            });
            candidates_in(
                child,
                range,
                line_count,
                line_height,
                top + line_height,
                Some(start),
                result,
            );
        }
    }
}

/// The sticky scroll state of an editor.
#[derive(Debug, Clone, Default)]
pub(crate) struct Sticky {
    /// The scopes, and the version of the text they were found in.
    scopes: Option<(StickyElement, u64)>,
    /// The text changed since the scopes were found.
    stale: bool,
    /// A job is running for this version of the text.
    running: Option<u64>,
    /// Goes up when the language, the settings or the tab size change: the scopes of a job
    /// started before are not taken.
    generation: u64,
}

/// Finds the scopes of a snapshot of the text. Runs on any thread.
#[derive(Debug)]
pub struct StickyJob {
    buffer: TextBuffer,
    version: u64,
    syntax: Option<Snapshot>,
    model: StickyModel,
    tab_size: usize,
    markers: Option<FoldMarkers>,
    limit: usize,
    generation: u64,
}

/// The text and its tree, for [`Editor::outline_job`].
pub struct OutlineJob {
    buffer: TextBuffer,
    syntax: Snapshot,
}

impl OutlineJob {
    pub fn run(self) -> Vec<Symbol> {
        self.syntax.outline(&self.buffer)
    }
}

/// The scopes a [`StickyJob`] found, for [`Editor::sticky_found`].
#[derive(Debug)]
pub struct FoundSticky {
    version: u64,
    generation: u64,
    scopes: StickyElement,
}

impl StickyJob {
    /// `StickyModelProvider.update`: the outline when it has symbols, else the ranges of the
    /// syntax tree, else those of the indentation, starting at the model the setting names.
    pub fn run(self) -> FoundSticky {
        let outline = match (&self.syntax, self.model) {
            (Some(snapshot), StickyModel::Outline) => Some(snapshot.outline(&self.buffer)),
            _ => None,
        };
        let scopes = match outline.filter(|symbols| !symbols.is_empty()) {
            Some(symbols) => StickyElement::from_outline(&symbols),
            None => {
                let syntax = self
                    .syntax
                    .as_ref()
                    .filter(|_| self.model <= StickyModel::FoldingProvider);
                let ranges = match syntax {
                    Some(snapshot) => fold_ranges_of(
                        &self.buffer,
                        Some(snapshot),
                        self.tab_size,
                        self.markers.as_ref(),
                        self.limit,
                    ),
                    None => indent_ranges(
                        &self.buffer,
                        self.tab_size,
                        false,
                        self.markers.as_ref(),
                        self.limit,
                    ),
                };
                StickyElement::from_folds(&ranges)
            }
        };
        FoundSticky {
            version: self.version,
            generation: self.generation,
            scopes,
        }
    }
}

impl Editor {
    /// Whether sticky scroll is on, and the text is small enough to color: VS Code has no sticky
    /// lines where it is `isTooLargeForTokenization`.
    fn sticky_on(&self) -> bool {
        self.options().sticky_scroll.enabled && can_wrap(self.buffer())
    }

    /// Whether the scopes need finding again and no job is running.
    pub fn sticky_stale(&self) -> bool {
        self.sticky_on() && self.sticky.stale && self.sticky.running.is_none()
    }

    /// A job that finds the scopes of the text as it is now, if they need finding and the syntax
    /// tree is up to date. Hand the result to [`Editor::sticky_found`].
    pub fn sticky_job(&mut self) -> Option<StickyJob> {
        if !self.sticky_stale() {
            return None;
        }
        let syntax = match &self.syntax {
            Some(syntax) => Some(syntax.snapshot()?),
            None => None,
        };
        let version = self.version();
        self.sticky.running = Some(version);
        Some(StickyJob {
            buffer: self.buffer().clone(),
            version,
            syntax,
            model: self.options().sticky_scroll.default_model,
            tab_size: self.tab_size(),
            markers: markers_of(self.language()),
            limit: self.options().folding_maximum_regions,
            generation: self.sticky.generation,
        })
    }

    /// The outline of the text, to find on another thread for Go to Symbol. `None` without a
    /// grammar, or before the text is parsed.
    pub fn outline_job(&self) -> Option<OutlineJob> {
        let syntax = self.syntax.as_ref()?.snapshot()?;
        Some(OutlineJob {
            buffer: self.buffer().clone(),
            syntax,
        })
    }

    /// Whether the language has a grammar, and so symbols.
    pub fn has_outline(&self) -> bool {
        self.syntax.is_some()
    }

    /// Finds the scopes now, on this thread: for tests.
    pub fn refresh_sticky(&mut self) {
        if let Some(job) = self.sticky_job() {
            let found = job.run();
            self.sticky_found(found);
        }
    }

    /// Takes the scopes of a finished [`StickyJob`]. When the text changed meanwhile, they are
    /// still taken, and found again.
    pub fn sticky_found(&mut self, found: FoundSticky) {
        if found.generation != self.sticky.generation {
            return;
        }
        self.sticky.running = None;
        if found.version == self.version() {
            self.sticky.stale = false;
        }
        self.sticky.scopes = Some((found.scopes, found.version));
    }

    /// Uses these scopes for the text as it is now, as a job would have found them.
    pub fn set_sticky_scopes(&mut self, scopes: StickyElement) {
        self.sticky.scopes = Some((scopes, self.version()));
        self.sticky.stale = false;
        self.sticky.running = None;
    }

    /// The text changed: the scopes are found again.
    pub(crate) fn sticky_text_changed(&mut self) {
        self.sticky.stale = true;
    }

    /// The tab size changed, which the indentation's scopes are measured in: they are found again,
    /// and those of a job that started before are not taken. What sticks stays until then.
    pub(crate) fn sticky_tab_size_changed(&mut self) {
        self.sticky.stale = true;
        self.sticky.running = None;
        self.sticky.generation += 1;
    }

    /// The language or the settings changed: there are no scopes until they are found again.
    pub(crate) fn sticky_reset(&mut self) {
        self.sticky = Sticky {
            stale: true,
            generation: self.sticky.generation + 1,
            ..Sticky::default()
        };
    }

    /// `getCandidateStickyLinesIntersecting`: the scopes that can stick while lines `start` to
    /// `end` are in view, outer ones first, without those folding hides.
    pub fn sticky_candidates(
        &self,
        start: usize,
        end: usize,
        line_height: f64,
    ) -> Vec<StickyCandidate> {
        let Some((scopes, _)) = self.sticky.scopes.as_ref().filter(|_| self.sticky_on()) else {
            return Vec::new();
        };
        let mut result = Vec::new();
        let range = StickyRange { start, end };
        let line_count = self.buffer().line_count();
        candidates_in(
            scopes,
            range,
            line_count,
            line_height,
            0.0,
            None,
            &mut result,
        );
        // `filterHiddenRanges`.
        let hidden = self.view.hidden_ranges();
        result.retain(|candidate| {
            !hidden
                .iter()
                .any(|&(first, last)| candidate.start >= first && candidate.end <= last + 1)
        });
        result
    }

    /// The top of a line's first row in the content, and the bottom of its last: a hidden line
    /// counts as the end of the line above it, as in `getTopForLineNumber` and
    /// `getBottomForLineNumber`.
    fn line_top(&self, line: usize, line_height: f64) -> f64 {
        let row = self.to_view(Position::new(line, 1), Affinity::Right).row;
        (row - 1) as f64 * line_height
    }

    fn line_bottom(&self, line: usize, line_height: f64) -> f64 {
        let end = Position::new(line, self.buffer().line_max_column(line));
        let row = self.to_view(end, Affinity::Left).row;
        row as f64 * line_height
    }

    /// `findScrollWidgetState`: the lines that stick at this scroll position. `None` while the
    /// scopes are being found again after an edit: what sticks stays as it is until then.
    pub fn sticky_lines(&self, scroll: &Scroll, line_height: f64) -> Option<StickyLines> {
        let mut lines = StickyLines::default();
        let current = match &self.sticky.scopes {
            Some((_, version)) => *version == self.version(),
            None => true,
        };
        if !self.sticky_on() || self.sticky.scopes.is_none() {
            return Some(lines);
        }
        if !current {
            return None;
        }
        let view_height = scroll.size().view_height;
        // At most a quarter of the view: `_onDidResize`.
        let quarter = (view_height / line_height * 0.25).round() as usize;
        let max = quarter.min(self.options().sticky_scroll.max_line_count);
        let rows = visible_lines(scroll, line_height, self.view_row_count());
        if rows.is_empty() {
            return Some(lines);
        }
        // `getCompletelyVisibleViewRange`.
        let (mut first, mut last) = (rows.start, rows.end - 1);
        if first < last && ((first - 1) as f64 * line_height) < scroll.top() {
            first += 1;
        }
        if first < last && last as f64 * line_height > scroll.top() + view_height {
            last -= 1;
        }
        let (first, last) = (self.view_row(first).line, self.view_row(last).line);
        let top = scroll.top();
        for candidate in self.sticky_candidates(first, last, line_height) {
            let element_bottom = candidate.top + candidate.height;
            let start_top = self.line_top(candidate.start, line_height) - top;
            let end_bottom = self.line_bottom(candidate.end, line_height) - top;
            if candidate.top > start_top && candidate.top <= end_bottom {
                lines.starts.push(candidate.start);
                lines.ends.push(candidate.end + 1);
                if element_bottom > end_bottom {
                    lines.last_line_offset = end_bottom - element_bottom;
                }
            }
            if lines.starts.len() == max {
                break;
            }
        }
        Some(lines)
    }
}
