//! Text storage: the rope and its edits. UI-free, so it builds and is tested on Linux.
//!
//! Follows VS Code 1.150.0's `src/vs/editor/common/model` (MIT, Copyright (c) Microsoft
//! Corporation): same line breaks, edit rules and undo stops. Lines and columns start at 1, as
//! there, but a column counts chars where VS Code counts UTF-16 code units.

#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the undo stack in Task 5 uses it")
)]
mod compress;
mod eol;
mod flags;
mod position;
mod text_buffer;
mod text_change;

pub use eol::Eol;
pub use position::{Position, Range, Selection};
pub use text_buffer::{AppliedEdit, Edit, EditError, TextBuffer};
pub use text_change::TextChange;
