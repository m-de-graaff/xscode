//! Text storage: the rope, edit transactions, undo and redo. UI-free, so it builds and is tested
//! on Linux.
//!
//! Follows VS Code 1.150.0's `src/vs/editor/common/model` (MIT, Copyright (c) Microsoft
//! Corporation): same line breaks, edit rules and undo stops. Lines and columns start at 1, as
//! there, but a column counts chars where VS Code counts UTF-16 code units.

mod compress;
mod eol;
mod flags;
mod model;
mod position;
mod text_buffer;
mod text_change;
mod undo;

pub use eol::{Eol, normalize};
pub use model::{PushOutcome, TextModel, UndoOutcome};
pub use position::{Position, Range, Selection};
pub use text_buffer::{AppliedEdit, Edit, EditError, TextBuffer};
pub use text_change::TextChange;
