//! Folding: which ranges of lines fold, which are folded, and the commands. Follows VS Code
//! 1.150.0's `src/vs/editor/contrib/folding/browser/{folding,foldingModel,hiddenRangeModel}.ts`
//! (MIT, Copyright (c) Microsoft Corporation). The ranges come from the syntax tree, or from the
//! indentation ([`FoldJob`]); the editor keeps them in place while the text changes until they are
//! found again.

use buffer::{AppliedEdit, Position, Range, Selection, TextBuffer};
use syntax::{Language, Snapshot};

use crate::Editor;
use crate::cursor::Cursor;
use crate::fold_ranges::{FoldKind, FoldRange, FoldRegions, FoldSource, RawFold, sanitize_ranges};
use crate::indent_folds::{FoldMarkers, indent_ranges};
use crate::options::FoldingStrategy;

/// The folding state of an editor.
#[derive(Debug, Clone, Default)]
pub(crate) struct Folding {
    pub(crate) regions: FoldRegions,
    /// The text changed since the ranges were found.
    stale: bool,
    /// A job is running for this version of the text.
    running: Option<u64>,
    /// The imports were folded once, with `editor.foldingImportsByDefault`.
    imports_folded: bool,
    /// Goes up when the language or the folding options change: the ranges of a job started
    /// before are not taken.
    generation: u64,
}

/// Finds the foldable ranges of a snapshot of the text. Runs on any thread.
#[derive(Debug)]
pub struct FoldJob {
    buffer: TextBuffer,
    version: u64,
    syntax: Option<Snapshot>,
    tab_size: usize,
    markers: Option<FoldMarkers>,
    limit: usize,
    generation: u64,
}

/// The ranges a [`FoldJob`] found, for [`Editor::folds_found`].
#[derive(Debug)]
pub struct FoundFolds {
    version: u64,
    generation: u64,
    ranges: Vec<FoldRange>,
}

/// The markers of a language's regions. Text without a language has none.
pub(crate) fn markers_of(language: Option<Language>) -> Option<FoldMarkers> {
    language.map(|_| FoldMarkers::slash_region())
}

impl FoldJob {
    pub fn run(self) -> FoundFolds {
        let ranges = fold_ranges_of(
            &self.buffer,
            self.syntax.as_ref(),
            self.tab_size,
            self.markers.as_ref(),
            self.limit,
        );
        FoundFolds {
            version: self.version,
            generation: self.generation,
            ranges,
        }
    }
}

/// The foldable ranges of a text: from its syntax tree, or from its indentation without one. At
/// most `limit`, the deepest left out first.
pub(crate) fn fold_ranges_of(
    buffer: &TextBuffer,
    syntax: Option<&Snapshot>,
    tab_size: usize,
    markers: Option<&FoldMarkers>,
    limit: usize,
) -> Vec<FoldRange> {
    match syntax {
        Some(snapshot) => {
            let mut raw: Vec<RawFold> = snapshot
                .folds(buffer)
                .into_iter()
                .map(|fold| RawFold {
                    start: fold.start,
                    end: fold.end,
                    kind: fold.kind.map(|kind| match kind {
                        syntax::FoldKind::Comment => FoldKind::COMMENT,
                        syntax::FoldKind::Imports => FoldKind::IMPORTS,
                    }),
                })
                .collect();
            // Regions between markers, as the language servers give them.
            if let Some(markers) = markers {
                raw.extend(region_ranges(buffer, markers));
            }
            sanitize_ranges(&mut raw, limit)
        }
        None => indent_ranges(buffer, tab_size, false, markers, limit),
    }
}

/// From each start marker to its end marker, nested.
fn region_ranges(buffer: &TextBuffer, markers: &FoldMarkers) -> Vec<RawFold> {
    let mut open = Vec::new();
    let mut ranges = Vec::new();
    for (index, line) in buffer.lines_from(1).enumerate() {
        if markers.start.find(&line).is_some() {
            open.push(index + 1);
        } else if markers.end.find(&line).is_some()
            && let Some(start) = open.pop()
        {
            ranges.push(RawFold {
                start,
                end: index + 1,
                kind: Some(FoldKind::REGION),
            });
        }
    }
    ranges
}

/// Where a place goes when the text changes, as a decoration that grows when text is typed at its
/// edges. `start` is the first place of the range: an insertion there stays after it.
pub(crate) fn moved(at: Position, edits: &[AppliedEdit], start: bool) -> Position {
    // The last edit that starts at or before the place.
    let Some(edit) = edits
        .iter()
        .filter(|edit| edit.old_range.start <= at)
        .max_by_key(|edit| edit.old_range.start)
    else {
        return at;
    };
    let (old, new) = (edit.old_range, edit.new_range);
    let insertion_here = old.start == old.end && old.start == at;
    if at < old.end || (insertion_here && start) {
        return if start { new.start } else { new.end };
    }
    // After the edit: as far from its end as before.
    if at.line == old.end.line {
        Position::new(new.end.line, new.end.column + at.column - old.end.column)
    } else {
        Position::new(at.line - old.end.line + new.end.line, at.column)
    }
}

impl Editor {
    /// Whether folding is on: `editor.folding`.
    fn folding_on(&self) -> bool {
        self.options().folding
    }

    /// The foldable ranges, ordered by their first line.
    pub fn fold_ranges(&self) -> &[FoldRange] {
        self.folding.regions.ranges()
    }

    /// The range that starts at a line, for the gutter.
    pub fn fold_range_at(&self, line: usize) -> Option<FoldRange> {
        let ranges = self.fold_ranges();
        let index = ranges.partition_point(|range| range.start < line);
        ranges
            .get(index)
            .filter(|range| range.start == line)
            .copied()
    }

    /// Whether a line is in a folded range, and not its first line.
    pub fn is_hidden(&self, line: usize) -> bool {
        self.view.hidden_range(line).is_some()
    }

    /// Whether the ranges need finding again.
    pub fn folds_stale(&self) -> bool {
        self.folding_on() && self.folding.stale && self.folding.running.is_none()
    }

    /// A job that finds the ranges of the text as it is now, if they need finding and the syntax
    /// tree is up to date. Hand the result to [`Editor::folds_found`].
    pub fn fold_job(&mut self) -> Option<FoldJob> {
        if !self.folds_stale() {
            return None;
        }
        let by_syntax = self.options().folding_strategy == FoldingStrategy::Auto;
        let syntax = match (&self.syntax, by_syntax) {
            (Some(syntax), true) => Some(syntax.snapshot()?),
            _ => None,
        };
        let version = self.version();
        self.folding.running = Some(version);
        Some(FoldJob {
            buffer: self.buffer().clone(),
            version,
            syntax,
            tab_size: self.tab_size(),
            markers: markers_of(self.language()),
            limit: self.options().folding_maximum_regions,
            generation: self.folding.generation,
        })
    }

    /// Finds the ranges now, on this thread: for tests, and texts without a tree.
    pub fn refresh_folds(&mut self) {
        if let Some(job) = self.fold_job() {
            let found = job.run();
            self.folds_found(found);
        }
    }

    /// Takes the ranges of a finished [`FoldJob`]. Ranges that were folded stay folded, unless a
    /// cursor starts inside one that changed. When the text changed meanwhile, they are found
    /// again.
    pub fn folds_found(&mut self, found: FoundFolds) {
        if found.generation != self.folding.generation {
            // Found with the options or the language from before; another job may be running.
            return;
        }
        self.folding.running = None;
        if found.version != self.version() || !self.folding_on() {
            return;
        }
        self.folding.stale = false;
        let mut ranges = found.ranges;
        if self.options().folding_imports_by_default && !self.folding.imports_folded {
            for range in &mut ranges {
                if range.kind == Some(FoldKind::IMPORTS) {
                    range.collapsed = true;
                    self.folding.imports_folded = true;
                }
            }
        }
        let starts = self.selection_start_lines();
        let mut kept: Vec<FoldRange> = Vec::new();
        for range in self.fold_ranges() {
            let mut range = *range;
            if range.collapsed || range.source != FoldSource::Provider {
                // A folded range that a cursor starts in opens.
                if range.collapsed && starts.iter().any(|&l| range.hides_line(l)) {
                    range.collapsed = false;
                }
                kept.push(range);
            }
        }
        let line_count = self.buffer().line_count();
        let merged = FoldRegions::sanitize_and_merge(&ranges, &kept, line_count, &starts);
        self.set_fold_regions(FoldRegions::new(merged));
        self.adjust_hidden_selections();
    }

    /// The text changed: the ranges move with it until they are found again.
    pub(crate) fn folds_text_changed(&mut self, old: &TextBuffer, edits: &[AppliedEdit]) {
        if !self.folding_on() {
            return;
        }
        self.folding.stale = true;
        if self.folding.regions.is_empty() {
            return;
        }
        let buffer = self.model.buffer();
        let line_count = buffer.line_count();
        let ranges: Vec<FoldRange> = self
            .fold_ranges()
            .iter()
            .filter_map(|range| {
                let start = Position::new(range.start, old.line_max_column(range.start));
                let end = Position::new(range.end, old.line_max_column(range.end));
                let (start, end) = (moved(start, edits, true), moved(end, edits, false));
                (start.line < end.line && end.line <= line_count).then_some(FoldRange {
                    start: start.line,
                    end: end.line,
                    ..*range
                })
            })
            .collect();
        // The merge drops ranges that no longer nest; it marks folded ranges of the provider as
        // recovered, which these are not: they keep where they came from.
        let mut merged = FoldRegions::sanitize_and_merge(&[], &ranges, line_count, &[]);
        for range in &mut merged {
            if let Some(before) = ranges.iter().find(|before| before.start == range.start) {
                range.source = before.source;
            }
        }
        self.set_fold_regions(FoldRegions::new(merged));
    }

    /// The text changed everywhere: all ranges are found again, none is folded.
    pub(crate) fn folds_reset(&mut self) {
        self.folding.stale = self.folding_on();
        self.set_fold_regions(FoldRegions::default());
    }

    /// Folding was turned on or off, or its strategy changed.
    pub(crate) fn folding_options_changed(&mut self) {
        self.folding = Folding {
            stale: self.folding_on(),
            generation: self.folding.generation + 1,
            ..Folding::default()
        };
        self.update_hidden();
    }

    fn set_fold_regions(&mut self, regions: FoldRegions) {
        self.folding.regions = regions;
        self.update_hidden();
    }

    /// `updateHiddenRanges`: the lines below the first of each folded range, outside other folded
    /// ranges.
    fn update_hidden(&mut self) {
        let mut hidden: Vec<(usize, usize)> = Vec::new();
        for range in self.fold_ranges().iter().filter(|range| range.collapsed) {
            let (start, end) = (range.start + 1, range.end);
            if hidden.last().is_some_and(|&(s, e)| s <= start && end <= e) {
                continue;
            }
            hidden.push((start, end));
        }
        self.view.set_hidden(&hidden);
    }

    /// The first line of each selection, whichever way it was made, as `toSelectedLines`.
    fn selection_start_lines(&self) -> Vec<usize> {
        self.selections()
            .iter()
            .map(|selection| selection.range().start.line)
            .collect()
    }

    /// The first line of each selection, for the commands: `getSelectedLines`.
    fn selected_lines(&self) -> Vec<usize> {
        self.selections()
            .iter()
            .map(|selection| selection.range().start.line)
            .collect()
    }

    /// `toggleCollapseState`: folds or unfolds these ranges, by index. Cursors in lines that get
    /// hidden move to the end of the first line of their range.
    fn toggle_ranges(&mut self, mut indexes: Vec<usize>) {
        if indexes.is_empty() {
            return;
        }
        indexes.sort_unstable();
        indexes.dedup();
        for index in indexes {
            let collapsed = self.folding.regions.get(index).collapsed;
            self.folding.regions.set_collapsed(index, !collapsed);
        }
        self.update_hidden();
        self.adjust_hidden_selections();
    }

    /// `adjustSelections`: an end of a selection in a hidden line goes to the end of the line
    /// above the hidden lines.
    fn adjust_hidden_selections(&mut self) {
        let buffer = self.model.buffer();
        let adjust = |at: Position| match self.view.hidden_range(at.line) {
            Some((start, _)) => Position::new(start - 1, buffer.line_max_column(start - 1)),
            None => at,
        };
        let before = self.cursors.all().to_vec();
        let after: Vec<Cursor> = before
            .iter()
            .map(|cursor| {
                let Selection { anchor, head } = cursor.selection();
                let (new_anchor, new_head) = (adjust(anchor), adjust(head));
                if (new_anchor, new_head) == (anchor, head) {
                    *cursor
                } else {
                    Cursor::from_selection(Selection::new(new_anchor, new_head))
                }
            })
            .collect();
        if after != before {
            self.cursors.set(after);
            self.column_select = None;
        }
    }

    /// `revealCursor`: unfolds the ranges that hide the line a selection starts on. Returns
    /// whether anything unfolded.
    pub(crate) fn reveal_folded_cursors(&mut self) -> bool {
        if !self.view.has_hidden() {
            return false;
        }
        let mut toggle = Vec::new();
        // `selectionStartLineNumber`: the anchor's line.
        let anchors: Vec<usize> = self.selections().iter().map(|s| s.anchor.line).collect();
        for line in anchors {
            if self.is_hidden(line) {
                toggle
                    .extend(self.ranges_at(line, |range, _| range.collapsed && line > range.start));
            }
        }
        let unfolded = !toggle.is_empty();
        self.toggle_ranges(toggle);
        unfolded
    }

    /// `getAllRegionsAtLine`: the ranges that contain a line, the innermost first, with their
    /// level counted from it.
    fn ranges_at(&self, line: usize, filter: impl Fn(&FoldRange, usize) -> bool) -> Vec<usize> {
        let regions = &self.folding.regions;
        let mut found = Vec::new();
        let mut index = regions.find_range(line);
        let mut level = 1;
        while let Some(at) = index {
            if filter(regions.get(at), level) {
                found.push(at);
            }
            level += 1;
            index = regions.parent(at);
        }
        found
    }

    /// `getRegionsInside`: the ranges inside `outer` (all with `None`), with their level counted
    /// from it.
    fn ranges_inside(
        &self,
        outer: Option<usize>,
        filter: impl Fn(&FoldRange, usize) -> bool,
    ) -> Vec<usize> {
        let regions = &self.folding.regions;
        let first = outer.map_or(0, |index| index + 1);
        let end = outer.map_or(usize::MAX, |index| regions.get(index).end);
        let mut levels: Vec<FoldRange> = Vec::new();
        let mut found = Vec::new();
        for index in first..regions.len() {
            let range = *regions.get(index);
            if range.start >= end {
                break;
            }
            while levels
                .last()
                .is_some_and(|outer| !range.contained_by(outer))
            {
                levels.pop();
            }
            levels.push(range);
            if filter(&range, levels.len()) {
                found.push(index);
            }
        }
        found
    }

    /// `setCollapseStateLevelsDown`: the ranges at these lines and `levels - 1` levels inside
    /// them; all ranges without lines.
    pub fn set_fold_levels_down(&mut self, collapse: bool, levels: usize, lines: Option<&[usize]>) {
        let mut toggle = Vec::new();
        let inside = |r: &FoldRange, level: usize| r.collapsed != collapse && level < levels;
        match lines {
            Some(lines) if !lines.is_empty() => {
                for &line in lines {
                    let Some(index) = self.folding.regions.find_range(line) else {
                        continue;
                    };
                    if self.folding.regions.get(index).collapsed != collapse {
                        toggle.push(index);
                    }
                    if levels > 1 {
                        toggle.extend(self.ranges_inside(Some(index), inside));
                    }
                }
            }
            _ => toggle.extend(self.ranges_inside(None, inside)),
        }
        self.toggle_ranges(toggle);
    }

    /// `setCollapseStateLevelsUp`: the ranges at these lines and `levels - 1` levels around them.
    pub fn set_fold_levels_up(&mut self, collapse: bool, levels: usize, lines: &[usize]) {
        let mut toggle = Vec::new();
        for &line in lines {
            toggle.extend(
                self.ranges_at(line, |r, level| r.collapsed != collapse && level <= levels),
            );
        }
        self.toggle_ranges(toggle);
    }

    /// `setCollapseStateUp`: the innermost range at each line that is not folded (or unfolded)
    /// yet.
    pub fn set_fold_up(&mut self, collapse: bool, lines: &[usize]) {
        let mut toggle = Vec::new();
        for &line in lines {
            if let Some(&first) = self.ranges_at(line, |r, _| r.collapsed != collapse).first() {
                toggle.push(first);
            }
        }
        self.toggle_ranges(toggle);
    }

    /// `editor.unfold`: `levels` (1 by default) of the ranges at the cursors, or around them with
    /// `up`. `lines` (from 1) replaces the cursors.
    pub fn unfold(&mut self, levels: Option<usize>, up: bool, lines: Option<Vec<usize>>) {
        let lines = lines.unwrap_or_else(|| self.selected_lines());
        let levels = levels.unwrap_or(1);
        if up {
            self.set_fold_levels_up(false, levels, &lines);
        } else {
            self.set_fold_levels_down(false, levels, Some(&lines));
        }
    }

    /// `editor.fold`: without levels and direction the range at each cursor, or the first around
    /// it that is not folded.
    pub fn fold(&mut self, levels: Option<usize>, up: Option<bool>, lines: Option<Vec<usize>>) {
        let lines = lines.unwrap_or_else(|| self.selected_lines());
        match (levels, up) {
            (None, None) => self.set_fold_up(true, &lines),
            (levels, Some(true)) => self.set_fold_levels_up(true, levels.unwrap_or(1), &lines),
            (levels, _) => self.set_fold_levels_down(true, levels.unwrap_or(1), Some(&lines)),
        }
    }

    /// `editor.toggleFold`
    pub fn toggle_fold(&mut self) {
        self.toggle_levels(1);
    }

    /// `editor.toggleFoldRecursively`
    pub fn toggle_fold_recursively(&mut self) {
        self.toggle_levels(usize::MAX);
    }

    /// `toggleCollapseState`: the range at each cursor, and the ranges inside it to `levels`.
    fn toggle_levels(&mut self, levels: usize) {
        let mut toggle = Vec::new();
        for line in self.selected_lines() {
            let Some(index) = self.folding.regions.find_range(line) else {
                continue;
            };
            let collapse = !self.folding.regions.get(index).collapsed;
            toggle.push(index);
            if levels > 1 {
                toggle.extend(self.ranges_inside(Some(index), |r, level| {
                    r.collapsed != collapse && level < levels
                }));
            }
        }
        self.toggle_ranges(toggle);
    }

    /// `editor.foldRecursively`
    pub fn fold_recursively(&mut self) {
        let lines = self.selected_lines();
        self.set_fold_levels_down(true, usize::MAX, Some(&lines));
    }

    /// `editor.unfoldRecursively`
    pub fn unfold_recursively(&mut self) {
        let lines = self.selected_lines();
        self.set_fold_levels_down(false, usize::MAX, Some(&lines));
    }

    /// `editor.foldAll`
    pub fn fold_all(&mut self) {
        self.set_fold_levels_down(true, usize::MAX, None);
    }

    /// `editor.unfoldAll`
    pub fn unfold_all(&mut self) {
        self.set_fold_levels_down(false, usize::MAX, None);
    }

    /// `editor.foldLevel1` to `7`: `setCollapseStateAtLevel`, all ranges at a level except those
    /// that hold a cursor.
    pub fn fold_level(&mut self, level: usize) {
        let blocked = self.selected_lines();
        self.set_fold_at_level(level, true, &blocked);
    }

    /// `setCollapseStateAtLevel`: the ranges at a level, but not those that hold a blocked line.
    pub fn set_fold_at_level(&mut self, level: usize, collapse: bool, blocked: &[usize]) {
        let toggle = self.ranges_inside(None, |r, at| {
            at == level
                && r.collapsed != collapse
                && !blocked.iter().any(|&line| r.contains_line(line))
        });
        self.toggle_ranges(toggle);
    }

    /// `editor.foldAllExcept` and `editor.unfoldAllExcept`: `setCollapseStateForRest`, all
    /// ranges outside and around the innermost range at each cursor.
    pub fn fold_all_except(&mut self, collapse: bool) {
        let lines = self.selected_lines();
        self.set_fold_for_rest(collapse, &lines);
    }

    /// `setCollapseStateForRest`: all ranges outside and around the innermost range at each line.
    pub fn set_fold_for_rest(&mut self, collapse: bool, lines: &[usize]) {
        let mut kept: Vec<FoldRange> = Vec::new();
        for &line in lines {
            if let Some(&first) = self.ranges_at(line, |_, _| true).first() {
                kept.push(*self.folding.regions.get(first));
            }
        }
        let toggle = self.ranges_inside(None, |r, _| {
            kept.iter()
                .all(|kept| !kept.contained_by(r) && !r.contained_by(kept))
                && r.collapsed != collapse
        });
        self.toggle_ranges(toggle);
    }

    /// Folds or unfolds all ranges of a kind: `setCollapseStateForType`.
    fn set_kind(&mut self, kind: FoldKind, collapse: bool) {
        let toggle = (0..self.folding.regions.len())
            .filter(|&index| {
                let range = self.folding.regions.get(index);
                range.kind == Some(kind) && range.collapsed != collapse
            })
            .collect();
        self.toggle_ranges(toggle);
    }

    /// Folds or unfolds all ranges whose first line starts so: `setCollapseStateForMatchingLines`,
    /// for ranges without kinds.
    pub fn set_fold_for_matching_lines(&mut self, collapse: bool, matches: impl Fn(&str) -> bool) {
        let buffer = self.buffer().clone();
        let toggle = (0..self.folding.regions.len())
            .filter(|&index| {
                let range = self.folding.regions.get(index);
                range.collapsed != collapse && matches(&buffer.line(range.start))
            })
            .collect();
        self.toggle_ranges(toggle);
    }

    /// `editor.foldAllBlockComments`
    pub fn fold_all_block_comments(&mut self) {
        if self.folding.regions.has_kinds() {
            self.set_kind(FoldKind::COMMENT, true);
        } else if self.language().is_some() {
            // `^\s*` and the block comment start of the language: `/*` in all of ours.
            self.set_fold_for_matching_lines(true, |line| line.trim_start().starts_with("/*"));
        }
    }

    /// `editor.foldAllMarkerRegions` and `editor.unfoldAllMarkerRegions`
    pub fn fold_all_marker_regions(&mut self, collapse: bool) {
        if self.folding.regions.has_kinds() {
            self.set_kind(FoldKind::REGION, collapse);
        } else if let Some(markers) = markers_of(self.language()) {
            self.set_fold_for_matching_lines(collapse, |line| markers.start.find(line).is_some());
        }
    }

    /// `editor.toggleImportFold`
    pub fn toggle_import_fold(&mut self) {
        let toggle = (0..self.folding.regions.len())
            .filter(|&index| self.folding.regions.get(index).kind == Some(FoldKind::IMPORTS))
            .collect();
        self.toggle_ranges(toggle);
    }

    /// `editor.createFoldingRangeFromSelection`: a folded range of each selection of more than
    /// one line, without a selection's last line when it ends at its start.
    pub fn create_fold_from_selection(&mut self) {
        let mut ranges: Vec<FoldRange> = Vec::new();
        let mut cursors = Vec::new();
        for selection in self.selections() {
            let range = selection.range();
            let end = if range.end.column == 1 {
                range.end.line - 1
            } else {
                range.end.line
            };
            if end > range.start.line {
                ranges.push(FoldRange {
                    collapsed: true,
                    source: FoldSource::UserDefined,
                    ..FoldRange::new(range.start.line, end)
                });
                cursors.push(Cursor::at(Position::new(range.start.line, 1)));
            } else {
                cursors.push(Cursor::from_selection(selection));
            }
        }
        if ranges.is_empty() {
            return;
        }
        self.move_cursors_to(cursors);
        ranges.sort_by_key(|range| range.start);
        let line_count = self.buffer().line_count();
        let merged = FoldRegions::sanitize_and_merge(self.fold_ranges(), &ranges, line_count, &[]);
        self.set_fold_regions(FoldRegions::new(merged));
    }

    /// `editor.removeManualFoldingRanges`: the ranges made from selections that the cursors are
    /// in (the innermost of them), and those that the selections touch.
    pub fn remove_manual_folds(&mut self) {
        let selections: Vec<Range> = self.selections().iter().map(Selection::range).collect();
        self.remove_manual_folds_in(&selections);
    }

    /// `removeManualRanges`: for each empty range, the innermost range made from a selection
    /// around it, or all of them when there is none; and those that the other ranges touch.
    pub fn remove_manual_folds_in(&mut self, selections: &[Range]) {
        let regions = &self.folding.regions;
        let mut remove = Vec::new();
        let mut all = false;
        for range in selections.iter().filter(|range| range.is_empty()) {
            let mut index = regions.find_range(range.start.line);
            while let Some(at) = index {
                if regions.get(at).source != FoldSource::Provider {
                    break;
                }
                index = regions.parent(at);
            }
            match index {
                Some(index) => remove.push(index),
                None => all = true,
            }
        }
        let touched = |range: &FoldRange| {
            selections.iter().any(|selection| {
                !selection.is_empty()
                    && !(selection.start.line > range.end || range.start > selection.end.line)
            })
        };
        let kept: Vec<FoldRange> = regions
            .ranges()
            .iter()
            .enumerate()
            .filter(|(index, range)| {
                range.source == FoldSource::Provider
                    || (!all && !remove.contains(index) && !touched(range))
            })
            .map(|(_, range)| *range)
            .collect();
        self.set_fold_regions(FoldRegions::new(kept));
        self.folding.stale = self.folding_on();
    }

    /// `editor.gotoParentFold`: the start of the range around the cursor, or of the one around
    /// that when the cursor is on its first line.
    pub fn goto_parent_fold(&mut self) {
        let target = self
            .selected_lines()
            .first()
            .and_then(|&line| self.parent_fold_line(line));
        self.go_to_line(target);
    }

    /// `getParentFoldLine`
    pub fn parent_fold_line(&self, line: usize) -> Option<usize> {
        let regions = &self.folding.regions;
        regions.find_range(line).and_then(|index| {
            let start = regions.get(index).start;
            if line == start {
                regions
                    .parent(index)
                    .map(|parent| regions.get(parent).start)
            } else {
                Some(start)
            }
        })
    }

    /// `editor.gotoPreviousFold`: on the first line of a range, the one before it at the same
    /// level; elsewhere, the last range that starts above.
    pub fn goto_previous_fold(&mut self) {
        let target = self
            .selected_lines()
            .first()
            .and_then(|&line| self.previous_fold_line(line));
        self.go_to_line(target);
    }

    /// `getPreviousFoldLine`
    pub fn previous_fold_line(&self, line: usize) -> Option<usize> {
        let regions = &self.folding.regions;
        match regions.find_range(line) {
            Some(index) if regions.get(index).start == line => {
                let parent = regions.parent(index);
                let min = parent.map_or(0, |parent| regions.get(parent).start);
                (0..index)
                    .rev()
                    .map_while(|i| (regions.get(i).start > min).then_some(i))
                    .find(|&i| regions.parent(i) == parent)
                    .map(|i| regions.get(i).start)
            }
            _ => regions
                .ranges()
                .iter()
                .rev()
                .find(|range| range.start < line)
                .map(|range| range.start),
        }
    }

    /// `editor.gotoNextFold`: on the first line of a range, the next at the same level; elsewhere,
    /// the first range that starts below.
    pub fn goto_next_fold(&mut self) {
        let target = self
            .selected_lines()
            .first()
            .and_then(|&line| self.next_fold_line(line));
        self.go_to_line(target);
    }

    /// `getNextFoldLine`
    pub fn next_fold_line(&self, line: usize) -> Option<usize> {
        let regions = &self.folding.regions;
        match regions.find_range(line) {
            Some(index) if regions.get(index).start == line => {
                let parent = regions.parent(index);
                let max = parent.map_or_else(
                    || regions.ranges().last().map_or(0, |last| last.end),
                    |parent| regions.get(parent).end,
                );
                (index + 1..regions.len())
                    .map_while(|i| (regions.get(i).start < max).then_some(i))
                    .find(|&i| regions.parent(i) == parent)
                    .map(|i| regions.get(i).start)
            }
            _ => regions
                .ranges()
                .iter()
                .find(|range| range.start > line)
                .map(|range| range.start),
        }
    }

    fn go_to_line(&mut self, line: Option<usize>) {
        if let Some(line) = line {
            self.move_cursors_to(vec![Cursor::at(Position::new(line, 1))]);
        }
    }

    /// Replaces the ranges, as they are: `updatePost`.
    pub fn set_fold_ranges(&mut self, ranges: Vec<FoldRange>) {
        self.set_fold_regions(FoldRegions::new(ranges));
        self.adjust_hidden_selections();
    }

    /// `toggleCollapseState` of the innermost range at each line.
    pub fn toggle_folds_at(&mut self, lines: &[usize]) {
        let toggle = lines
            .iter()
            .filter_map(|&line| self.folding.regions.find_range(line))
            .collect();
        self.toggle_ranges(toggle);
    }

    /// `getAllRegionsAtLine`: the ranges that contain a line, the innermost first.
    pub fn fold_ranges_at_line(&self, line: usize) -> Vec<FoldRange> {
        self.ranges_at(line, |_, _| true)
            .into_iter()
            .map(|index| *self.folding.regions.get(index))
            .collect()
    }

    /// `getRegionsInside`: the ranges inside the innermost range at `line` (all ranges with
    /// `None`) that pass `filter`, which is given each range and its level counted from there.
    pub fn fold_ranges_inside(
        &self,
        line: Option<usize>,
        filter: impl Fn(&FoldRange, usize) -> bool,
    ) -> Vec<FoldRange> {
        let outer = match line {
            Some(line) => match self.folding.regions.find_range(line) {
                Some(index) => Some(index),
                None => return Vec::new(),
            },
            None => None,
        };
        self.ranges_inside(outer, filter)
            .into_iter()
            .map(|index| *self.folding.regions.get(index))
            .collect()
    }

    /// The hidden lines, as ranges from the first to the last line.
    pub fn hidden_ranges(&self) -> Vec<(usize, usize)> {
        self.view.hidden_ranges()
    }

    /// A click on the folding control of a line (`icon`), or after the end of a folded line:
    /// folds or unfolds its range. With `recursive` (Shift, or the middle button) the ranges
    /// inside it first; with `surrounding` (Alt) all ranges outside it. Returns whether the line
    /// starts a range.
    pub fn click_fold(
        &mut self,
        line: usize,
        icon: bool,
        recursive: bool,
        surrounding: bool,
    ) -> bool {
        let regions = &self.folding.regions;
        let Some(index) = regions
            .find_range(line)
            .filter(|&i| regions.get(i).start == line)
        else {
            return false;
        };
        let range = *regions.get(index);
        if !icon && !range.collapsed {
            return false;
        }
        let mut toggle = Vec::new();
        if surrounding {
            let outside = self.ranges_inside(None, |r, _| {
                !r.contained_by(&range) && !range.contained_by(r)
            });
            toggle = outside
                .iter()
                .copied()
                .filter(|&i| self.folding.regions.get(i).collapsed)
                .collect();
            // Unfolds the folded ones around it, or else folds them all.
            if toggle.is_empty() {
                toggle = outside;
            }
        } else {
            if recursive {
                toggle = self.ranges_inside(Some(index), |r, _| r.collapsed == range.collapsed);
            }
            // Recursively, first only the ranges inside; when they all are, this one too.
            if range.collapsed || !recursive || toggle.is_empty() {
                toggle.push(index);
            }
        }
        self.toggle_ranges(toggle);
        true
    }
}
