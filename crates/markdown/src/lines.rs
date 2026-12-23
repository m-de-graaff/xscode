//! Which part of the preview a line of the document is in, for scrolling both together. Follows
//! VS Code 1.150.0's `extensions/markdown-language-features/src/util/sourceLineMap.ts` and
//! `preview-src/scroll-sync.ts` (MIT, Copyright (c) Microsoft Corporation).

/// The first lines of the parts of a document that have one, in the order they are drawn.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Lines(Vec<usize>);

impl Lines {
    pub fn new(lines: impl IntoIterator<Item = usize>) -> Self {
        Self(lines.into_iter().collect())
    }

    /// `getElementsForSourceLine`: the part a line is in or after, `None` before the first one,
    /// and the part that comes next unless one starts on that line.
    pub fn around(&self, line: f64) -> (Option<usize>, Option<usize>) {
        let line = line.floor();
        let mut previous = None;
        for (index, start) in self.0.iter().enumerate() {
            let start = *start as f64;
            if start == line {
                return (Some(index), None);
            }
            if start > line {
                return (previous, Some(index));
            }
            previous = Some(index);
        }
        (previous, None)
    }
}

/// A part of the document as it is drawn: `CodeLineElement`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Drawn {
    pub line: usize,
    /// The last line of a code block.
    pub end_line: Option<usize>,
    pub top: f32,
    pub height: f32,
    /// The space in a code block above and below its text.
    pub padding: f32,
}

impl Drawn {
    fn lines_of_code(&self) -> Option<f64> {
        let end = self.end_line.filter(|end| *end > self.line)?;
        Some((end - self.line) as f64)
    }
}

/// `getElementBounds`: a part with others in it goes down to the first of them.
fn height(parts: &[Drawn], index: usize) -> f32 {
    let part = &parts[index];
    match parts.get(index + 1) {
        Some(next)
            if part.end_line.is_none()
                && next.top >= part.top
                && next.top < part.top + part.height =>
        {
            (next.top - part.top).max(1.0)
        }
        _ => part.height,
    }
}

/// `getEditorLineNumberForPageOffset`: the line at a height of the page. `parts` are those that
/// show, from the top.
pub fn line_at(parts: &[Drawn], offset: f32) -> Option<f64> {
    let visible: Vec<Drawn> = parts
        .iter()
        .copied()
        .filter(|part| part.height > 0.0)
        .collect();
    let bottom = |index: usize| visible[index].top + height(&visible, index);
    // `getLineElementsAtPageOffset`: the first part that ends at the offset or below it.
    let (mut before, mut index) = (None, visible.len().checked_sub(1)?);
    let mut low: isize = -1;
    while low + 1 < index as isize {
        let middle = ((low + index as isize) / 2) as usize;
        if bottom(middle) >= offset {
            index = middle;
        } else {
            low = middle as isize;
            before = Some(middle);
        }
    }
    let (at, next) = if visible[index].top > offset {
        // Above the first part is the page itself.
        let Some(before) = before else {
            return Some(0.0);
        };
        (before, Some(index))
    } else if bottom(index) > offset {
        (index, Some(index + 1).filter(|next| *next < visible.len()))
    } else {
        (index, None)
    };
    let part = &visible[at];
    let (line, within) = (part.line as f64, offset - part.top);
    let next = next.map(|next| &visible[next]);
    if let Some(count) = part.lines_of_code() {
        let content = part.height - part.padding * 2.0;
        let within = within - part.padding;
        if (0.0..=content).contains(&within) && content > 0.0 {
            return Some(line + f64::from(within / content) * count);
        }
        if let Some(next) = next.filter(|_| within > content) {
            let end = line + count;
            let gap = next.top - (part.top + part.padding + content);
            return Some(end + f64::from((within - content) / gap) * (next.line as f64 - end));
        }
    }
    Some(match next {
        Some(next) if next.top > part.top => {
            line + f64::from(within / (next.top - part.top)) * (next.line as f64 - line)
        }
        Some(_) => line,
        None => line + f64::from(within / height(&visible, at)),
    })
}

/// `scrollToRevealSourceLine`: the height of the page that a line is at.
pub fn offset_of(parts: &[Drawn], line: f64) -> Option<f32> {
    if line <= 0.0 {
        return Some(0.0);
    }
    let (previous, next) = Lines::new(parts.iter().map(|part| part.line)).around(line);
    let next = next.map(|next| parts[next]);
    let between = |from_line: f64, from: f32, next: &Drawn| {
        let progress = (line - from_line) / (next.line as f64 - from_line);
        from + progress as f32 * (next.top - from)
    };
    let Some(index) = previous else {
        // The page itself, which goes down to the first part and has the line -1.
        return next.map(|next| between(-1.0, next.top, &next));
    };
    let part = parts[index];
    let height = height(parts, index);
    let next = next.filter(|next| next.line != part.line);
    let start = part.line as f64;
    if let Some(count) = part.lines_of_code() {
        let end = start + count;
        if line < end {
            let content = part.height - part.padding * 2.0;
            return Some(part.top + part.padding + content * ((line - start) / count) as f32);
        }
        return Some(match next {
            Some(next) => between(end, part.top + height, &next),
            None => part.top + height,
        });
    }
    Some(match next {
        Some(next) => between(start, part.top + height, &next),
        None => part.top + height * (line - line.floor()) as f32,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As the TypeScript tests give them, whose element 0 is the page itself: here that is `None`.
    fn around(lines: &[usize], targets: &[f64]) -> Vec<(usize, Option<usize>)> {
        let map = Lines::new(lines.iter().copied());
        targets
            .iter()
            .map(|target| {
                let (previous, next) = map.around(*target);
                (previous.map_or(0, |at| at + 1), next.map(|at| at + 1))
            })
            .collect()
    }

    // `sourceLineMap.test.ts`

    #[test]
    fn preserves_boundaries_fractional_lines_and_the_first_exact_duplicate() {
        assert_eq!(
            around(
                &[2, 2, 4, 6],
                &[0.0, 1.0, 2.0, 2.8, 3.0, 4.0, 5.0, 6.0, 7.0]
            ),
            [
                (0, Some(1)),
                (0, Some(1)),
                (1, None),
                (1, None),
                (2, Some(3)),
                (3, None),
                (3, Some(4)),
                (4, None),
                (4, None),
            ]
        );
    }

    #[test]
    fn preserves_the_order_of_nested_and_out_of_order_parts() {
        assert_eq!(
            around(
                &[0, 0, 4, 2, 8, 8, 3, 12],
                &[0.0, 2.0, 4.0, 5.0, 8.0, 9.0, 12.0, 20.0]
            ),
            [
                (1, None),
                (2, Some(3)),
                (3, None),
                (4, Some(5)),
                (5, None),
                (7, Some(8)),
                (8, None),
                (8, None),
            ]
        );
    }

    #[test]
    fn an_empty_document_has_no_parts() {
        assert_eq!(around(&[], &[0.0, 100.0]), [(0, None), (0, None)]);
        assert_eq!(line_at(&[], 10.0), None);
        assert_eq!(offset_of(&[], 3.0), None);
    }

    // Our own, for `scroll-sync.ts`.

    fn drawn(line: usize, top: f32, height: f32) -> Drawn {
        Drawn {
            line,
            top,
            height,
            ..Drawn::default()
        }
    }

    #[test]
    fn a_height_is_a_line_between_the_parts_around_it() {
        let parts = [
            drawn(0, 20.0, 20.0),
            drawn(2, 60.0, 20.0),
            drawn(10, 100.0, 50.0),
        ];
        // Above the first part.
        assert_eq!(line_at(&parts, 0.0), Some(0.0));
        assert_eq!(line_at(&parts, 20.0), Some(0.0));
        assert_eq!(line_at(&parts, 50.0), Some(1.5));
        assert_eq!(line_at(&parts, 60.0), Some(2.0));
        assert_eq!(line_at(&parts, 80.0), Some(3.0));
        assert_eq!(line_at(&parts, 90.0), Some(8.0));
        // The last part goes on to its own end.
        assert_eq!(line_at(&parts, 125.0), Some(10.5));
    }

    #[test]
    fn a_line_is_at_a_height_between_the_parts_around_it() {
        let parts = [
            drawn(0, 20.0, 20.0),
            drawn(2, 60.0, 20.0),
            drawn(10, 100.0, 50.0),
        ];
        assert_eq!(offset_of(&parts, 0.0), Some(0.0));
        assert_eq!(offset_of(&parts, 1.0), Some(50.0));
        assert_eq!(offset_of(&parts, 2.0), Some(60.0));
        assert_eq!(offset_of(&parts, 2.5), Some(70.0));
        assert_eq!(offset_of(&parts, 6.0), Some(90.0));
        assert_eq!(offset_of(&parts, 10.5), Some(125.0));
        assert_eq!(offset_of(&parts, 40.0), Some(100.0));
    }

    #[test]
    fn the_lines_of_a_code_block_are_in_its_text() {
        let code = Drawn {
            line: 4,
            end_line: Some(8),
            top: 100.0,
            height: 112.0,
            padding: 16.0,
        };
        let parts = [drawn(0, 0.0, 20.0), code, drawn(10, 232.0, 20.0)];
        assert_eq!(offset_of(&parts, 6.0), Some(156.0));
        assert_eq!(line_at(&parts, 156.0), Some(6.0));
        // After it: from its end to the next part.
        assert_eq!(offset_of(&parts, 9.0), Some(222.0));
        assert_eq!(line_at(&parts, 196.0), Some(8.0));
    }

    #[test]
    fn a_part_with_others_in_it_goes_down_to_the_first() {
        // A list item with a paragraph in it.
        let parts = [
            drawn(1, 0.0, 100.0),
            drawn(1, 0.0, 30.0),
            drawn(3, 50.0, 50.0),
            drawn(3, 60.0, 30.0),
        ];
        assert_eq!(height(&parts, 0), 1.0);
        assert_eq!(height(&parts, 2), 10.0);
        assert_eq!(offset_of(&parts, 2.0), Some(40.0));
        let line = line_at(&parts, 40.0).unwrap();
        assert!((line - 2.6).abs() < 1e-6, "{line}");
    }
}
