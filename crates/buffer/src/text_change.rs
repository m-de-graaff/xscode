//! One replaced piece of text. Follows `TextChange` in VS Code's
//! `src/vs/editor/common/core/textChange.ts`.

/// `old_text` at `old_position` became `new_text` at `new_position`. Positions are char offsets:
/// the old one into the text before the whole edit, the new one into the text after it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextChange {
    pub old_position: usize,
    pub old_text: String,
    pub new_position: usize,
    pub new_text: String,
}

impl TextChange {
    pub fn old_len(&self) -> usize {
        self.old_text.chars().count()
    }

    pub fn old_end(&self) -> usize {
        self.old_position + self.old_len()
    }

    pub fn new_len(&self) -> usize {
        self.new_text.chars().count()
    }

    pub fn new_end(&self) -> usize {
        self.new_position + self.new_len()
    }

    /// How many chars longer (or shorter) this makes the text.
    pub(crate) fn delta(&self) -> isize {
        self.new_len() as isize - self.old_len() as isize
    }
}

/// Moves an offset by a number of chars added (or removed) before it.
pub(crate) fn shift(position: usize, by: isize) -> usize {
    position
        .checked_add_signed(by)
        .expect("a change never moves to before the start of the text")
}
