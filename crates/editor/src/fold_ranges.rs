//! Foldable ranges of lines, with whether each is folded. Follows VS Code 1.150.0's
//! `src/vs/editor/contrib/folding/browser/foldingRanges.ts` and `sanitizeRanges` of
//! `syntaxRangeProvider.ts` (MIT, Copyright (c) Microsoft Corporation).

/// What a range holds, as VS Code's `FoldingRangeKind`: commands fold all ranges of a kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FoldKind(pub &'static str);

impl FoldKind {
    pub const COMMENT: FoldKind = FoldKind("comment");
    pub const IMPORTS: FoldKind = FoldKind("imports");
    /// Between `// #region` and `// #endregion`.
    pub const REGION: FoldKind = FoldKind("region");
}

/// Where a range came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FoldSource {
    /// The language or the indentation.
    #[default]
    Provider,
    /// The user made it from a selection.
    UserDefined,
    /// It was folded, and the language no longer has it.
    Recovered,
}

/// `FoldRange`: lines `start` to `end`, from 1. The first line stays visible when it is folded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FoldRange {
    pub start: usize,
    pub end: usize,
    pub kind: Option<FoldKind>,
    pub collapsed: bool,
    pub source: FoldSource,
}

impl FoldRange {
    pub fn new(start: usize, end: usize) -> Self {
        Self {
            start,
            end,
            kind: None,
            collapsed: false,
            source: FoldSource::Provider,
        }
    }

    pub fn contains_line(&self, line: usize) -> bool {
        self.start <= line && line <= self.end
    }

    /// The lines that folding it hides.
    pub fn hides_line(&self, line: usize) -> bool {
        self.start < line && line <= self.end
    }

    /// Whether it lies inside `other`, or is the same.
    pub fn contained_by(&self, other: &FoldRange) -> bool {
        other.start <= self.start && self.end <= other.end
    }
}

/// A range as a language gives it, before the ranges are made to nest: `IFoldingRangeData`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RawFold {
    pub start: usize,
    pub end: usize,
    pub kind: Option<FoldKind>,
}

/// `FoldingRegions`: ranges ordered by their first line, each inside the one before it or after
/// its end, with the index of the range around each.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FoldRegions {
    ranges: Vec<FoldRange>,
    parents: Vec<Option<usize>>,
}

impl FoldRegions {
    /// The ranges must already nest, as `sanitize_and_merge` and the providers make them.
    pub fn new(ranges: Vec<FoldRange>) -> Self {
        let mut parents = Vec::with_capacity(ranges.len());
        let mut open: Vec<usize> = Vec::new();
        for (index, range) in ranges.iter().enumerate() {
            while let Some(&last) = open.last() {
                if ranges[last].start <= range.start && ranges[last].end >= range.end {
                    break;
                }
                open.pop();
            }
            parents.push(open.last().copied());
            open.push(index);
        }
        Self { ranges, parents }
    }

    pub fn len(&self) -> usize {
        self.ranges.len()
    }

    pub fn is_empty(&self) -> bool {
        self.ranges.is_empty()
    }

    pub fn ranges(&self) -> &[FoldRange] {
        &self.ranges
    }

    pub fn get(&self, index: usize) -> &FoldRange {
        &self.ranges[index]
    }

    pub fn parent(&self, index: usize) -> Option<usize> {
        self.parents[index]
    }

    pub fn set_collapsed(&mut self, index: usize, collapsed: bool) {
        self.ranges[index].collapsed = collapsed;
    }

    /// Whether any range has a kind.
    pub fn has_kinds(&self) -> bool {
        self.ranges.iter().any(|range| range.kind.is_some())
    }

    /// `findRange`: the innermost range that contains `line`.
    pub fn find_range(&self, line: usize) -> Option<usize> {
        let index = self
            .ranges
            .partition_point(|range| range.start <= line)
            .checked_sub(1)?;
        let mut index = Some(index);
        while let Some(at) = index {
            if self.ranges[at].contains_line(line) {
                return Some(at);
            }
            index = self.parents[at];
        }
        None
    }

    /// `sanitizeAndMerge`: the ranges of a provider (`a`, all of them) with the folded and
    /// user-defined ones from before (`b`), both ordered by their first line. On the same first
    /// line, a user-defined range wins, and a folded one stays folded if it has as many lines or
    /// no selection starts inside it. Where they overlap, `b` wins. Ranges that do not nest, are
    /// out of order, are a single line or end after `max_line` are dropped.
    pub fn sanitize_and_merge(
        a: &[FoldRange],
        b: &[FoldRange],
        max_line: usize,
        selection_starts: &[usize],
    ) -> Vec<FoldRange> {
        let starts_inside =
            |start: usize, end: usize| selection_starts.iter().any(|l| (start..=end).contains(l));
        let (mut index_a, mut index_b) = (0, 0);
        let mut stack: Vec<FoldRange> = Vec::new();
        let mut top: Option<FoldRange> = None;
        let mut previous_start = 0;
        let mut result = Vec::new();
        while index_a < a.len() || index_b < b.len() {
            let next_a = a.get(index_a).copied();
            let next_b = b.get(index_b).copied();
            let mut use_range = None;
            match (next_a, next_b) {
                (next_a, Some(next_b)) if next_a.is_none_or(|a| a.start >= next_b.start) => {
                    match next_a {
                        Some(mut next_a) if next_a.start == next_b.start => {
                            if next_b.source == FoldSource::UserDefined {
                                use_range = Some(next_b);
                            } else {
                                // Stays folded with the same lines, or when no selection starts
                                // inside it now.
                                next_a.collapsed = next_b.collapsed
                                    && (next_a.end == next_b.end
                                        || !starts_inside(next_a.start + 1, next_a.end + 1));
                                next_a.source = FoldSource::Provider;
                                use_range = Some(next_a);
                            }
                            index_a += 1;
                        }
                        _ => {
                            let mut range = next_b;
                            if range.collapsed && range.source == FoldSource::Provider {
                                range.source = FoldSource::Recovered;
                            }
                            use_range = Some(range);
                        }
                    }
                    index_b += 1;
                }
                (Some(next_a), _) => {
                    // A user-defined range of `b` that this one would overlap wins.
                    let mut scan = index_b;
                    loop {
                        match b.get(scan) {
                            Some(scanned) if scanned.start <= next_a.end => {
                                if scanned.source == FoldSource::UserDefined
                                    && scanned.end > next_a.end
                                {
                                    break;
                                }
                                scan += 1;
                            }
                            _ => {
                                use_range = Some(next_a);
                                break;
                            }
                        }
                    }
                    index_a += 1;
                }
                (None, _) => break,
            }
            let Some(range) = use_range else { continue };
            while top.is_some_and(|top| top.end < range.start) {
                top = stack.pop();
            }
            if range.end > range.start
                && range.start > previous_start
                && range.end <= max_line
                && top.is_none_or(|top| top.end >= range.end)
            {
                result.push(range);
                previous_start = range.start;
                if let Some(top) = top {
                    stack.push(top);
                }
                top = Some(range);
            }
        }
        result
    }
}

/// `sanitizeRanges` of the syntax provider: the ranges of a language, ordered and nested, at most
/// `limit` of them. Ranges that start on the same line as another keep the first; a range that
/// starts inside another and ends after it is kept, as in VS Code. Over the limit, the most
/// deeply nested go first.
pub fn sanitize_ranges(raw: &mut [RawFold], limit: usize) -> Vec<FoldRange> {
    // A stable sort keeps the order of ranges with the same start, as `rank` does in VS Code.
    raw.sort_by_key(|range| range.start);
    let mut kept: Vec<(RawFold, usize)> = Vec::new();
    let mut top: Option<RawFold> = None;
    let mut previous: Vec<RawFold> = Vec::new();
    for &entry in raw.iter() {
        match top {
            None => {
                top = Some(entry);
                kept.push((entry, previous.len()));
            }
            Some(current) if entry.start > current.start => {
                if entry.end <= current.end {
                    previous.push(current);
                    top = Some(entry);
                    kept.push((entry, previous.len()));
                } else {
                    if entry.start > current.end {
                        let mut popped = previous.pop();
                        while popped.is_some_and(|p| entry.start > p.end) {
                            popped = previous.pop();
                        }
                        if let Some(popped) = popped {
                            previous.push(popped);
                        }
                        top = Some(entry);
                    }
                    kept.push((entry, previous.len()));
                }
            }
            Some(_) => {}
        }
    }
    let ranges = limit_by_level(kept, limit);
    ranges
        .into_iter()
        .map(|range| FoldRange {
            kind: range.kind,
            ..FoldRange::new(range.start, range.end)
        })
        .collect()
}

/// At most `limit` ranges: all of the outer levels that fit, then of the next level the first
/// that fit. Each range comes with its level: how many ranges it is inside, or its indentation.
pub(crate) fn limit_by_level(ranges: Vec<(RawFold, usize)>, limit: usize) -> Vec<RawFold> {
    if ranges.len() <= limit {
        return ranges.into_iter().map(|(range, _)| range).collect();
    }
    let mut counts: Vec<usize> = Vec::new();
    for &(_, level) in &ranges {
        if counts.len() <= level {
            counts.resize(level + 1, 0);
        }
        counts[level] += 1;
    }
    let mut entries = 0;
    let mut max_level = counts.len();
    for (level, &count) in counts.iter().enumerate() {
        if count > 0 {
            if count + entries > limit {
                max_level = level;
                break;
            }
            entries += count;
        }
    }
    let mut kept = Vec::with_capacity(limit);
    for (range, level) in ranges {
        if level < max_level || (level == max_level && entries < limit) {
            if level == max_level {
                entries += 1;
            }
            kept.push(range);
        }
    }
    kept
}
