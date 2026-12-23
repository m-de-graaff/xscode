//! The editors of one group: their tab order, the order they were used in, which one is active,
//! which one is the preview and how many are pinned (sticky) at the start. Follows VS Code
//! 1.150.0's `EditorGroupModel` (`src/vs/workbench/common/editor/editorGroupModel.ts`) (MIT,
//! Copyright (c) Microsoft Corporation).
//!
//! VS Code's "pinned" is the opposite of preview; its "sticky" is what the tab's context menu
//! calls Pin. The model holds no events, no locking, no selection of several editors, no
//! transient editors and no side-by-side editors. An editor is the same as another when `==`
//! says so.
//!
//! The tests follow `src/vs/workbench/test/browser/parts/editor/editorGroupModel.test.ts`. What
//! they asserted of events is asserted of what the calls return or of the state after them.
//! Not ported: 'Clone Group', 'isActive - untyped', 'openEditor - prefers existing side by side
//! editor if same', 'indexOf() - prefers direct matching editor over side by side matching one',
//! 'contains() - untyped', 'group serialization (locked group)', 'locked group', 'index',
//! 'label', 'active' (these three only count events), 'Multiple Editors - Editor Dispose',
//! 'Multiple Editors - Editor Emits Dirty and Label Changed', the 'editor selection' tests and
//! 'editor transient: basics'. 'contains()' is ported without its diff and side-by-side editors.

use settings::OpenPositioning;
use state::{EditorState, GroupState};

/// The settings the model follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModelOptions {
    /// `workbench.editor.openPositioning`: where a new editor goes.
    pub open_positioning: OpenPositioning,
    /// `workbench.editor.focusRecentEditorAfterClose`: closing the active editor activates the
    /// one used before it, or else the one to its right.
    pub focus_recent_editor_after_close: bool,
}

impl Default for ModelOptions {
    fn default() -> Self {
        Self {
            open_positioning: OpenPositioning::Right,
            focus_recent_editor_after_close: true,
        }
    }
}

/// How to open an editor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct OpenOptions {
    /// Not as the preview.
    pub pinned: bool,
    /// Pinned at the start of the tabs. Implies `pinned`.
    pub sticky: bool,
    /// Make it the active editor. The first editor, and one that replaces the active preview,
    /// becomes active anyway.
    pub active: bool,
    /// Where to put it, rather than where `open_positioning` says.
    pub index: Option<usize>,
}

/// What `open` did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Opened<E> {
    /// Where the editor is now.
    pub index: usize,
    /// It was not in the group yet.
    pub is_new: bool,
    /// The preview editor it replaced, which is closed.
    pub replaced: Option<E>,
}

/// What `close` closed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Closed<E> {
    pub editor: E,
    /// Where it was.
    pub index: usize,
    /// It was sticky.
    pub sticky: bool,
}

/// The editors of one group.
#[derive(Debug, Clone)]
pub struct GroupModel<E> {
    options: ModelOptions,
    /// In tab order.
    editors: Vec<E>,
    /// The same editors, the one used last first.
    mru: Vec<E>,
    active: Option<E>,
    preview: Option<E>,
    /// How many editors at the start are sticky. VS Code keeps the index of the last one.
    sticky: usize,
}

impl<E: Clone + PartialEq> GroupModel<E> {
    pub fn new(options: ModelOptions) -> Self {
        Self {
            options,
            editors: Vec::new(),
            mru: Vec::new(),
            active: None,
            preview: None,
            sticky: 0,
        }
    }

    pub fn set_options(&mut self, options: ModelOptions) {
        self.options = options;
    }

    pub fn options(&self) -> ModelOptions {
        self.options
    }

    /// The editors in tab order.
    pub fn editors(&self) -> &[E] {
        &self.editors
    }

    /// The editors, the one active last first.
    pub fn editors_by_mru(&self) -> Vec<&E> {
        self.mru.iter().collect()
    }

    pub fn count(&self) -> usize {
        self.editors.len()
    }

    pub fn is_empty(&self) -> bool {
        self.editors.is_empty()
    }

    pub fn active(&self) -> Option<&E> {
        self.active.as_ref()
    }

    pub fn active_index(&self) -> Option<usize> {
        self.active
            .as_ref()
            .and_then(|active| self.index_of(active))
    }

    pub fn preview(&self) -> Option<&E> {
        self.preview.as_ref()
    }

    pub fn is_active(&self, editor: &E) -> bool {
        self.active.as_ref() == Some(editor)
    }

    /// Whether it is not the preview. As in VS Code, also true of an editor not in the group.
    pub fn is_pinned(&self, editor: &E) -> bool {
        self.preview.as_ref() != Some(editor)
    }

    pub fn is_sticky(&self, editor: &E) -> bool {
        self.index_of(editor)
            .is_some_and(|index| self.is_sticky_index(index))
    }

    pub fn sticky_count(&self) -> usize {
        self.sticky
    }

    pub fn index_of(&self, editor: &E) -> Option<usize> {
        self.editors.iter().position(|e| e == editor)
    }

    pub fn contains(&self, editor: &E) -> bool {
        self.index_of(editor).is_some()
    }

    fn is_sticky_index(&self, index: usize) -> bool {
        index < self.sticky
    }

    /// Opens the editor, or, when it is open already, pins, activates, moves and sticks it as
    /// the options say. A new editor that is not pinned replaces the preview, in place unless
    /// the new one goes elsewhere.
    pub fn open(&mut self, editor: E, options: OpenOptions) -> Opened<E> {
        let make_sticky = options.sticky
            || options
                .index
                .is_some_and(|index| self.is_sticky_index(index));
        let make_pinned = options.pinned || options.sticky;
        let make_active = options.active
            || self.active.is_none()
            || (!make_pinned && self.preview == self.active);

        let Some(existing_index) = self.index_of(&editor) else {
            return self.open_new(editor, options.index, make_sticky, make_pinned, make_active);
        };

        let existing = self.editors[existing_index].clone();
        if make_pinned {
            self.do_pin(&existing);
        }
        if make_active {
            self.do_set_active(existing.clone());
        }
        if let Some(index) = options.index {
            self.move_editor(&existing, index);
        }
        // After the move, which may have made it sticky already.
        if make_sticky {
            self.stick(&existing);
        }
        Opened {
            index: self.index_of(&existing).unwrap_or(existing_index),
            is_new: false,
            replaced: None,
        }
    }

    fn open_new(
        &mut self,
        editor: E,
        index: Option<usize>,
        make_sticky: bool,
        make_pinned: bool,
        make_active: bool,
    ) -> Opened<E> {
        let mut target = match index {
            Some(index) => index.min(self.editors.len()),
            None => self.target_index(make_sticky),
        };

        // A new sticky editor goes at the end of the sticky ones, unless it is among them.
        if make_sticky {
            self.sticky += 1;
            if !self.is_sticky_index(target) {
                target = self.sticky - 1;
            }
        }

        // An editor that is not pinned replaces the preview.
        let to_replace = match &self.preview {
            Some(preview) if !make_pinned => {
                self.index_of(preview).map(|index| (preview.clone(), index))
            }
            _ => None,
        };
        let mut replaced = None;
        match to_replace {
            None => self.insert(target, editor.clone()),
            Some((preview, preview_index)) => {
                // The preview closes, which shifts what is to its right.
                if target > preview_index {
                    target -= 1;
                }
                // When the new editor becomes active, closing need not choose the next one.
                self.do_close(&preview, !make_active);
                self.insert(target, editor.clone());
                replaced = Some(preview);
            }
        }
        if !make_pinned {
            self.preview = Some(editor.clone());
        }

        if make_active {
            self.do_set_active(editor);
        }
        Opened {
            index: target,
            is_new: true,
            replaced,
        }
    }

    /// Where `open_positioning` puts a new editor: never among the sticky ones, unless it is to
    /// be sticky.
    fn target_index(&self, make_sticky: bool) -> usize {
        let target = match self.options.open_positioning {
            OpenPositioning::First => 0,
            OpenPositioning::Last => return self.editors.len(),
            OpenPositioning::Left => self.active_index().unwrap_or(0),
            OpenPositioning::Right => self.active_index().map_or(0, |index| index + 1),
        };
        if !make_sticky && self.is_sticky_index(target) {
            self.sticky
        } else {
            target
        }
    }

    /// Closes the editor. When it was active, the editor used before it becomes active, or the
    /// one to its right (to its left for the last) when `focus_recent_editor_after_close` is off.
    pub fn close(&mut self, editor: &E) -> Option<Closed<E>> {
        self.do_close(editor, true)
    }

    fn do_close(&mut self, candidate: &E, open_next: bool) -> Option<Closed<E>> {
        let index = self.index_of(candidate)?;
        let editor = self.editors[index].clone();
        let sticky = self.is_sticky_index(index);

        if open_next && self.active.as_ref() == Some(&editor) {
            if self.mru.len() > 1 {
                let next = if self.options.focus_recent_editor_after_close {
                    // The active editor is always first in the MRU list.
                    self.mru[1].clone()
                } else if index == self.editors.len() - 1 {
                    self.editors[index - 1].clone()
                } else {
                    self.editors[index + 1].clone()
                };
                self.do_set_active(next);
            } else {
                self.active = None;
            }
        }

        if self.preview.as_ref() == Some(&editor) {
            self.preview = None;
        }

        self.remove(index);
        Some(Closed {
            editor,
            index,
            sticky,
        })
    }

    /// Moves the editor to `to_index`, or to the end when that is past it. Moving into or out of
    /// the sticky editors makes it sticky or not.
    pub fn move_editor(&mut self, editor: &E, to_index: usize) {
        let Some(last) = self.editors.len().checked_sub(1) else {
            return;
        };
        let to_index = to_index.min(last);
        let Some(index) = self.index_of(editor) else {
            return;
        };
        if index == to_index {
            return;
        }

        if self.is_sticky_index(index) && to_index >= self.sticky {
            self.sticky -= 1;
        } else if !self.is_sticky_index(index) && to_index < self.sticky {
            self.sticky += 1;
        }

        let editor = self.editors.remove(index);
        self.editors.insert(to_index, editor);
    }

    pub fn set_active(&mut self, editor: &E) {
        if let Some(index) = self.index_of(editor) {
            self.do_set_active(self.editors[index].clone());
        }
    }

    fn do_set_active(&mut self, editor: E) {
        if self.active.as_ref() != Some(&editor) {
            if let Some(index) = self.mru.iter().position(|e| *e == editor) {
                self.mru.remove(index);
            }
            self.mru.insert(0, editor.clone());
        }
        self.active = Some(editor);
    }

    /// Makes the preview editor an ordinary one.
    pub fn pin(&mut self, editor: &E) {
        if let Some(index) = self.index_of(editor) {
            let editor = self.editors[index].clone();
            self.do_pin(&editor);
        }
    }

    fn do_pin(&mut self, editor: &E) {
        if !self.is_pinned(editor) {
            self.preview = None;
        }
    }

    /// Makes the editor the preview. The old preview, if any, closes.
    pub fn unpin(&mut self, editor: &E) {
        let Some(index) = self.index_of(editor) else {
            return;
        };
        let editor = self.editors[index].clone();
        if !self.is_pinned(&editor) {
            return;
        }
        if let Some(old) = self.preview.replace(editor) {
            self.close(&old);
        }
    }

    /// Pins the editor and moves it after the sticky ones, which it joins.
    pub fn stick(&mut self, editor: &E) {
        let Some(index) = self.index_of(editor) else {
            return;
        };
        if self.is_sticky_index(index) {
            return;
        }
        let editor = self.editors[index].clone();
        self.do_pin(&editor);
        self.move_editor(&editor, self.sticky);
        self.sticky += 1;
    }

    /// Moves the sticky editor to be the first of the others.
    pub fn unstick(&mut self, editor: &E) {
        let Some(index) = self.index_of(editor) else {
            return;
        };
        if !self.is_sticky_index(index) {
            return;
        }
        let editor = self.editors[index].clone();
        self.move_editor(&editor, self.sticky - 1);
        self.sticky -= 1;
    }

    /// Adds the editor at `index`, in the MRU list right after the active one: it is not the
    /// most recent until it becomes active, but more recent than any other.
    fn insert(&mut self, index: usize, editor: E) {
        self.editors.insert(index, editor.clone());
        if self.mru.is_empty() {
            self.mru.push(editor);
        } else {
            self.mru.insert(1, editor);
        }
    }

    fn remove(&mut self, index: usize) {
        if self.is_sticky_index(index) {
            self.sticky -= 1;
        }
        let editor = self.editors.remove(index);
        if let Some(index) = self.mru.iter().position(|e| *e == editor) {
            self.mru.remove(index);
        }
    }

    /// The group as it is kept between runs. Editors `persist` returns `None` for are left out,
    /// and the MRU list, the preview and the sticky count follow.
    pub fn to_state(&self, id: u32, persist: impl Fn(&E) -> Option<EditorState>) -> GroupState {
        let mut kept: Vec<&E> = Vec::new();
        let mut editors = Vec::new();
        let mut preview = None;
        let mut sticky = self.sticky;
        for (index, editor) in self.editors.iter().enumerate() {
            match persist(editor) {
                Some(state) => {
                    editors.push(state);
                    kept.push(editor);
                    if self.preview.as_ref() == Some(editor) {
                        preview = Some(kept.len() - 1);
                    }
                }
                None => {
                    if self.is_sticky_index(index) {
                        sticky -= 1;
                    }
                }
            }
        }
        let mru = self
            .mru
            .iter()
            .filter_map(|editor| kept.iter().position(|k| *k == editor))
            .collect();
        GroupState {
            id,
            editors,
            mru,
            preview,
            sticky,
        }
    }

    /// The group as `to_state` kept it. Editors `restore` returns `None` for are left out, and
    /// the indexes follow. The most recent editor becomes active.
    pub fn from_state(
        group: &GroupState,
        options: ModelOptions,
        restore: impl Fn(&EditorState) -> Option<E>,
    ) -> Self {
        let mut model = Self::new(options);
        // Where each kept editor went.
        let mut new_index = Vec::with_capacity(group.editors.len());
        for state in &group.editors {
            match restore(state) {
                Some(editor) if !model.editors.contains(&editor) => {
                    new_index.push(Some(model.editors.len()));
                    model.editors.push(editor);
                }
                _ => new_index.push(None),
            }
        }
        let restored = |old: usize| new_index.get(old).copied().flatten();

        model.sticky = (0..group.sticky).filter_map(restored).count();
        for index in group.mru.iter().filter_map(|&old| restored(old)) {
            let editor = &model.editors[index];
            if !model.mru.contains(editor) {
                model.mru.push(editor.clone());
            }
        }
        // An editor the list missed is used least recently.
        for editor in &model.editors {
            if !model.mru.contains(editor) {
                model.mru.push(editor.clone());
            }
        }
        model.active = model.mru.first().cloned();
        model.preview = group
            .preview
            .and_then(restored)
            .map(|index| model.editors[index].clone());
        model
    }
}

#[cfg(test)]
mod tests {
    use settings::OpenPositioning;
    use state::{EditorState, Resource};

    use super::*;

    /// An editor of the tests. VS Code's tests match editors by id and by class; the class here
    /// is whether it can be kept between runs.
    #[derive(Debug, Clone, PartialEq, Eq)]
    struct Input {
        id: String,
        serializable: bool,
    }

    fn input(id: &str) -> Input {
        Input {
            id: id.to_string(),
            serializable: true,
        }
    }

    fn non_serializable(id: &str) -> Input {
        Input {
            id: id.to_string(),
            serializable: false,
        }
    }

    fn persist(editor: &Input) -> Option<EditorState> {
        editor.serializable.then(|| EditorState {
            resource: Resource::Untitled(editor.id.clone()),
            view: None,
            pane: None,
        })
    }

    fn restore(state: &EditorState) -> Option<Input> {
        match &state.resource {
            Resource::Untitled(id) => Some(input(id)),
            Resource::File(_) => None,
        }
    }

    fn create_group() -> GroupModel<Input> {
        GroupModel::new(ModelOptions::default())
    }

    /// Kept and read back, as VS Code's `createEditorGroupModel(group.serialize())`.
    fn round_trip(group: &GroupModel<Input>) -> GroupModel<Input> {
        GroupModel::from_state(
            &group.to_state(1, persist),
            ModelOptions::default(),
            restore,
        )
    }

    fn opts(pinned: bool, active: bool) -> OpenOptions {
        OpenOptions {
            pinned,
            active,
            ..OpenOptions::default()
        }
    }

    fn pinned_active() -> OpenOptions {
        opts(true, true)
    }

    fn mru(group: &GroupModel<Input>) -> Vec<Input> {
        group.editors_by_mru().into_iter().cloned().collect()
    }

    fn seq(group: &GroupModel<Input>) -> Vec<Input> {
        group.editors().to_vec()
    }

    fn seq_excluding_sticky(group: &GroupModel<Input>) -> Vec<Input> {
        group.editors()[group.sticky_count()..].to_vec()
    }

    fn mru_excluding_sticky(group: &GroupModel<Input>) -> Vec<Input> {
        group
            .editors_by_mru()
            .into_iter()
            .filter(|editor| !group.is_sticky(editor))
            .cloned()
            .collect()
    }

    fn close_all_editors(group: &mut GroupModel<Input>) {
        for editor in seq(group) {
            group.close(&editor);
        }
    }

    enum CloseDirection {
        Left,
        Right,
    }

    fn close_editors(
        group: &mut GroupModel<Input>,
        except: &Input,
        direction: Option<CloseDirection>,
    ) {
        let Some(index) = group.index_of(except) else {
            return;
        };
        match direction {
            Some(CloseDirection::Left) => {
                for i in (0..index).rev() {
                    let editor = group.editors()[i].clone();
                    group.close(&editor);
                }
            }
            Some(CloseDirection::Right) => {
                for i in (index + 1..group.count()).rev() {
                    let editor = group.editors()[i].clone();
                    group.close(&editor);
                }
            }
            None => {
                let others: Vec<Input> = mru(group)
                    .into_iter()
                    .filter(|editor| editor != except)
                    .collect();
                for editor in others {
                    group.close(&editor);
                }
            }
        }
    }

    #[test]
    fn contains() {
        let mut group = create_group();
        let input1 = input("1");
        let input2 = input("2");

        group.open(input1.clone(), pinned_active());
        assert!(group.contains(&input1));
        assert!(!group.contains(&input2));

        group.open(input2.clone(), pinned_active());
        assert!(group.contains(&input1));
        assert!(group.contains(&input2));

        group.close(&input1);
        assert!(!group.contains(&input1));
        assert!(group.contains(&input2));

        group.close(&input2);
        assert!(!group.contains(&input1));
        assert!(!group.contains(&input2));

        let input3 = non_serializable("foo://bar");
        let input4 = non_serializable("foo://barsomething");
        group.open(input3.clone(), pinned_active());
        assert!(!group.contains(&input4));
        assert!(group.contains(&input3));
        group.close(&input3);
        assert!(!group.contains(&input3));
        assert_eq!(group.count(), 0);
    }

    #[test]
    fn group_serialization() {
        let mut group = create_group();
        let input1 = input("1");
        let input2 = input("2");
        let input3 = input("3");

        // Case 1: inputs can be serialized and deserialized.
        group.open(input1.clone(), pinned_active());
        group.open(input2.clone(), pinned_active());
        group.open(input3.clone(), opts(false, true));

        let state = group.to_state(7, persist);
        assert_eq!(state.id, 7);
        let deserialized = GroupModel::from_state(&state, ModelOptions::default(), restore);
        assert_eq!(deserialized.count(), 3);
        assert_eq!(deserialized.editors().len(), 3);
        assert_eq!(deserialized.editors_by_mru().len(), 3);
        assert!(deserialized.is_pinned(&input1));
        assert!(deserialized.is_pinned(&input2));
        assert!(!deserialized.is_pinned(&input3));
        assert!(deserialized.is_active(&input3));

        // Case 2: inputs cannot be serialized.
        let state = group.to_state(7, |_| None);
        assert_eq!(state.id, 7);
        let deserialized = GroupModel::from_state(&state, ModelOptions::default(), restore);
        assert_eq!(deserialized.count(), 0);
        assert_eq!(deserialized.editors().len(), 0);
        assert_eq!(deserialized.editors_by_mru().len(), 0);

        // Case 3: inputs cannot be deserialized.
        let state = group.to_state(7, persist);
        let deserialized =
            GroupModel::<Input>::from_state(&state, ModelOptions::default(), |_| None);
        assert_eq!(deserialized.count(), 0);
        assert_eq!(deserialized.editors().len(), 0);
        assert_eq!(deserialized.editors_by_mru().len(), 0);
    }

    #[test]
    fn group_serialization_sticky_editor() {
        let mut group = create_group();
        let input1 = input("1");
        let input2 = input("2");
        let input3 = input("3");

        // Case 1: inputs can be serialized and deserialized.
        group.open(input1.clone(), pinned_active());
        group.open(input2.clone(), pinned_active());
        group.open(input3.clone(), opts(false, true));

        group.stick(&input2);
        assert!(group.is_sticky(&input2));

        let deserialized = round_trip(&group);
        assert_eq!(deserialized.count(), 3);

        assert!(deserialized.is_pinned(&input1));
        assert!(!deserialized.is_active(&input1));
        assert!(!deserialized.is_sticky(&input1));

        assert!(deserialized.is_pinned(&input2));
        assert!(!deserialized.is_active(&input2));
        assert!(deserialized.is_sticky(&input2));

        assert!(!deserialized.is_pinned(&input3));
        assert!(deserialized.is_active(&input3));
        assert!(!deserialized.is_sticky(&input3));

        // Case 2: inputs cannot be serialized.
        let state = group.to_state(1, |_| None);
        let deserialized = GroupModel::from_state(&state, ModelOptions::default(), restore);
        assert_eq!(deserialized.count(), 0);
        assert_eq!(deserialized.sticky_count(), 0);
        assert_eq!(deserialized.editors().len(), 0);
        assert_eq!(deserialized.editors_by_mru().len(), 0);

        // Case 3: inputs cannot be deserialized.
        let state = group.to_state(1, persist);
        let deserialized =
            GroupModel::<Input>::from_state(&state, ModelOptions::default(), |_| None);
        assert_eq!(deserialized.count(), 0);
        assert_eq!(deserialized.sticky_count(), 0);
        assert_eq!(deserialized.editors().len(), 0);
        assert_eq!(deserialized.editors_by_mru().len(), 0);
    }

    #[test]
    fn one_editor() {
        let mut group = create_group();

        assert_eq!(group.count(), 0);
        assert_eq!(group.editors_by_mru().len(), 0);

        // Active && Pinned
        let input1 = input("1");
        let opened = group.open(
            input1.clone(),
            OpenOptions {
                active: true,
                pinned: true,
                ..OpenOptions::default()
            },
        );
        assert_eq!(
            opened,
            Opened {
                index: 0,
                is_new: true,
                replaced: None
            }
        );

        assert_eq!(group.count(), 1);
        assert_eq!(group.editors_by_mru().len(), 1);
        assert_eq!(group.index_of(&input1), Some(0));
        assert_eq!(group.active(), Some(&input1));
        assert!(group.is_active(&input1));
        assert!(group.is_pinned(&input1));
        assert!(group.is_pinned(&group.editors()[0]));
        assert_eq!(group.editors().first(), Some(&input1));
        assert_eq!(group.editors().last(), Some(&input1));
        assert_eq!(group.active_index(), Some(0));

        let closed = group.close(&input1);
        assert_eq!(
            closed,
            Some(Closed {
                editor: input1.clone(),
                index: 0,
                sticky: false
            })
        );
        assert_eq!(group.count(), 0);
        assert_eq!(group.editors_by_mru().len(), 0);
        assert_eq!(group.active(), None);
        assert_eq!(group.editors().first(), None);
        assert_eq!(group.editors().last(), None);

        // Active && Preview
        let input2 = input("2");
        let opened = group.open(input2.clone(), opts(false, true));
        assert_eq!(opened.index, 0);

        assert_eq!(group.count(), 1);
        assert_eq!(group.editors_by_mru().len(), 1);
        assert_eq!(group.active(), Some(&input2));
        assert!(group.is_active(&input2));
        assert!(!group.is_pinned(&input2));
        assert!(!group.is_pinned(&group.editors()[0]));

        let closed = group.close(&input2);
        assert_eq!(group.count(), 0);
        assert_eq!(group.editors_by_mru().len(), 0);
        assert_eq!(group.active(), None);
        assert_eq!(closed.as_ref().map(|c| &c.editor), Some(&input2));
        assert_eq!(closed.map(|c| c.index), Some(0));

        assert_eq!(group.close(&input2), None);
        assert_eq!(group.count(), 0);
        assert_eq!(group.editors_by_mru().len(), 0);
        assert_eq!(group.active(), None);

        // Nonactive && Pinned => gets active because its first editor
        let input3 = input("3");
        group.open(input3.clone(), opts(true, false));

        assert_eq!(group.count(), 1);
        assert_eq!(group.editors_by_mru().len(), 1);
        assert_eq!(group.active(), Some(&input3));
        assert!(group.is_active(&input3));
        assert!(group.is_pinned(&input3));
        assert!(group.is_pinned(&group.editors()[0]));

        assert!(group.close(&input3).is_some());
        assert_eq!(group.count(), 0);
        assert_eq!(group.editors_by_mru().len(), 0);
        assert_eq!(group.active(), None);

        assert!(group.close(&input3).is_none());
        assert_eq!(group.count(), 0);
        assert_eq!(group.editors_by_mru().len(), 0);
        assert_eq!(group.active(), None);

        // Nonactive && Preview => gets active because its first editor
        let input4 = input("4");
        group.open(input4.clone(), OpenOptions::default());

        assert_eq!(group.count(), 1);
        assert_eq!(group.editors_by_mru().len(), 1);
        assert_eq!(group.active(), Some(&input4));
        assert!(group.is_active(&input4));
        assert!(!group.is_pinned(&input4));
        assert!(!group.is_pinned(&group.editors()[0]));

        assert!(group.close(&input4).is_some());
        assert_eq!(group.count(), 0);
        assert_eq!(group.editors_by_mru().len(), 0);
        assert_eq!(group.active(), None);
    }

    #[test]
    fn multiple_editors_pinned_and_active() {
        let mut group = create_group();

        let input1 = input("1");
        let input1_copy = input("1");
        let input2 = input("2");
        let input3 = input("3");

        // Pinned and Active
        let opened = group.open(input1.clone(), pinned_active());
        assert_eq!(opened.index, 0);
        assert!(opened.is_new);

        // Opening a copy of the editor still returns the existing one.
        let opened = group.open(input1_copy, pinned_active());
        assert_eq!(group.editors()[opened.index], input1);
        assert!(!opened.is_new);

        assert_eq!(group.open(input2.clone(), pinned_active()).index, 1);
        assert_eq!(group.open(input3.clone(), pinned_active()).index, 2);

        assert_eq!(group.count(), 3);
        assert_eq!(group.editors_by_mru().len(), 3);
        assert_eq!(group.active(), Some(&input3));
        assert!(!group.is_active(&input1));
        assert!(group.is_pinned(&input1));
        assert!(!group.is_active(&input2));
        assert!(group.is_pinned(&input2));
        assert!(group.is_active(&input3));
        assert!(group.is_pinned(&input3));
        assert_eq!(group.editors().first(), Some(&input1));
        assert_eq!(group.editors().last(), Some(&input3));

        assert_eq!(
            mru(&group),
            [input3.clone(), input2.clone(), input1.clone()]
        );

        // A matching input acts on the original one.
        let same_input1 = input("1");
        let opened = group.open(same_input1.clone(), pinned_active());
        assert_eq!(opened.index, 0);
        assert_eq!(group.active(), Some(&input1));

        group.unpin(&same_input1);
        assert!(!group.is_pinned(&input1));
        assert_eq!(group.index_of(&input1), Some(0));

        group.pin(&same_input1);
        assert!(group.is_pinned(&input1));
        assert_eq!(group.index_of(&input1), Some(0));

        group.stick(&same_input1);
        assert!(group.is_sticky(&input1));
        assert_eq!(group.index_of(&input1), Some(0));

        group.unstick(&same_input1);
        assert!(!group.is_sticky(&input1));
        assert_eq!(group.index_of(&input1), Some(0));

        group.move_editor(&same_input1, 1);
        assert_eq!(group.index_of(&input1), Some(1));

        let closed = group.close(&same_input1);
        assert_eq!(
            closed,
            Some(Closed {
                editor: input1,
                index: 1,
                sticky: false
            })
        );

        close_all_editors(&mut group);

        assert_eq!(group.count(), 0);
    }

    #[test]
    fn multiple_editors_preview_editor_moves_to_the_side_of_the_active_one() {
        let mut group = create_group();

        let input1 = input("1");
        let input2 = input("2");
        let input3 = input("3");

        group.open(input1, opts(false, true));
        group.open(input2, pinned_active());
        group.open(input3.clone(), pinned_active());

        assert_eq!(group.editors()[2], input3);

        // The preview editor moves after input3.
        let input4 = input("4");
        group.open(input4.clone(), opts(false, true));

        assert_eq!(group.editors()[2], input4);
    }

    #[test]
    fn multiple_editors_pinned_and_active_open_positioning_left() {
        let mut group = GroupModel::new(ModelOptions {
            open_positioning: OpenPositioning::Left,
            ..ModelOptions::default()
        });

        let input1 = input("1");
        let input2 = input("2");
        let input3 = input("3");

        // Pinned and Active
        group.open(input1.clone(), pinned_active());
        group.open(input2.clone(), pinned_active());
        group.open(input3.clone(), pinned_active());

        assert_eq!(seq(&group), [input3, input2, input1]);

        close_all_editors(&mut group);

        assert_eq!(group.count(), 0);
    }

    #[test]
    fn multiple_editors_pinned_and_not_active() {
        let mut group = create_group();

        let input1 = input("1");
        let input2 = input("2");
        let input3 = input("3");

        group.open(input1.clone(), opts(true, false));
        group.open(input2.clone(), opts(true, false));
        group.open(input3.clone(), opts(true, false));

        assert_eq!(group.count(), 3);
        assert_eq!(group.editors_by_mru().len(), 3);
        assert_eq!(group.active(), Some(&input1));
        assert!(group.is_active(&input1));
        assert!(group.is_pinned(&input1));
        assert!(!group.is_active(&input2));
        assert!(group.is_pinned(&input2));
        assert!(!group.is_active(&input3));
        assert!(group.is_pinned(&input3));
        assert!(group.editors().iter().all(|editor| group.is_pinned(editor)));

        assert_eq!(mru(&group), [input1, input3, input2]);
    }

    #[test]
    fn multiple_editors_preview_gets_overwritten() {
        let mut group = create_group();

        let input1 = input("1");
        let input2 = input("2");
        let input3 = input("3");

        // Non active, preview
        let opened1 = group.open(input1.clone(), OpenOptions::default()); // becomes active, preview
        let opened2 = group.open(input2.clone(), OpenOptions::default()); // overwrites preview
        let opened3 = group.open(input3.clone(), OpenOptions::default()); // overwrites preview

        assert_eq!(group.count(), 1);
        assert_eq!(group.editors_by_mru().len(), 1);
        assert_eq!(group.active(), Some(&input3));
        assert!(group.is_active(&input3));
        assert!(!group.is_pinned(&input3));

        assert!(opened1.is_new && opened2.is_new && opened3.is_new);
        assert_eq!(opened1.replaced, None);
        assert_eq!(opened2.replaced, Some(input1));
        assert_eq!(opened3.replaced, Some(input2));

        assert_eq!(mru(&group), [input3]);
    }

    #[test]
    fn multiple_editors_set_active() {
        let mut group = create_group();

        let input1 = input("1");
        let input2 = input("2");
        let input3 = input("3");

        group.open(input1.clone(), pinned_active());
        group.open(input2.clone(), pinned_active());
        group.open(input3.clone(), opts(false, true));

        assert_eq!(group.active(), Some(&input3));

        assert_eq!(
            mru(&group),
            [input3.clone(), input2.clone(), input1.clone()]
        );

        group.set_active(&input3);
        assert_eq!(
            mru(&group),
            [input3.clone(), input2.clone(), input1.clone()]
        );

        group.set_active(&input1);
        assert_eq!(group.active(), Some(&input1));
        assert!(group.is_active(&input1));
        assert!(!group.is_active(&input2));
        assert!(!group.is_active(&input3));

        assert_eq!(mru(&group), [input1, input3, input2]);
    }

    #[test]
    fn multiple_editors_pin_and_unpin() {
        let mut group = create_group();

        let input1 = input("1");
        let input2 = input("2");
        let input3 = input("3");

        group.open(input1.clone(), pinned_active());
        group.open(input2.clone(), pinned_active());
        group.open(input3.clone(), opts(false, true));

        assert_eq!(group.active(), Some(&input3));
        assert_eq!(group.count(), 3);

        group.pin(&input3);

        assert_eq!(group.active(), Some(&input3));
        assert!(group.is_pinned(&input3));
        assert!(group.is_active(&input3));
        assert_eq!(group.count(), 3);

        group.unpin(&input1);

        assert_eq!(group.active(), Some(&input3));
        assert!(!group.is_pinned(&input1));
        assert!(!group.is_active(&input1));
        assert_eq!(group.preview(), Some(&input1));
        assert_eq!(group.count(), 3);

        group.unpin(&input2);

        assert_eq!(group.active(), Some(&input3));
        assert_eq!(group.count(), 2); // 2 previews got merged into one
        assert_eq!(seq(&group), [input2.clone(), input3.clone()]);
        assert!(!group.contains(&input1));

        group.unpin(&input3);

        assert_eq!(group.active(), Some(&input3));
        assert_eq!(group.count(), 1); // unpinning replaced the preview
        assert_eq!(seq(&group), [input3]);
        assert!(!group.contains(&input2));
    }

    #[test]
    fn multiple_editors_closing_picks_next_from_mru_list() {
        let mut group = create_group();

        let input1 = input("1");
        let input2 = input("2");
        let input3 = input("3");
        let input4 = input("4");
        let input5 = input("5");

        group.open(input1.clone(), pinned_active());
        group.open(input2.clone(), pinned_active());
        group.open(input3.clone(), pinned_active());
        group.open(input4.clone(), pinned_active());
        group.open(input5.clone(), pinned_active());

        assert_eq!(group.active(), Some(&input5));
        assert_eq!(group.editors_by_mru()[0], &input5);
        assert_eq!(group.count(), 5);

        group.close(&input5);
        assert_eq!(group.active(), Some(&input4));
        assert_eq!(group.count(), 4);

        group.set_active(&input1);
        group.set_active(&input4);
        group.close(&input4);

        assert_eq!(group.active(), Some(&input1));
        assert_eq!(group.count(), 3);

        group.close(&input1);

        assert_eq!(group.active(), Some(&input3));
        assert_eq!(group.count(), 2);

        group.set_active(&input2);
        group.close(&input2);

        assert_eq!(group.active(), Some(&input3));
        assert_eq!(group.count(), 1);

        group.close(&input3);

        assert_eq!(group.active(), None);
        assert_eq!(group.count(), 0);
    }

    #[test]
    fn multiple_editors_closing_picks_next_to_the_right() {
        let mut group = GroupModel::new(ModelOptions {
            focus_recent_editor_after_close: false,
            ..ModelOptions::default()
        });

        let input1 = input("1");
        let input2 = input("2");
        let input3 = input("3");
        let input4 = input("4");
        let input5 = input("5");

        group.open(input1.clone(), pinned_active());
        group.open(input2.clone(), pinned_active());
        group.open(input3.clone(), pinned_active());
        group.open(input4.clone(), pinned_active());
        group.open(input5.clone(), pinned_active());

        assert_eq!(group.active(), Some(&input5));
        assert_eq!(group.editors_by_mru()[0], &input5);
        assert_eq!(group.count(), 5);

        group.close(&input5);
        assert_eq!(group.active(), Some(&input4));
        assert_eq!(group.count(), 4);

        group.set_active(&input1);
        group.close(&input1);

        assert_eq!(group.active(), Some(&input2));
        assert_eq!(group.count(), 3);

        group.set_active(&input3);
        group.close(&input3);

        assert_eq!(group.active(), Some(&input4));
        assert_eq!(group.count(), 2);

        group.close(&input4);

        assert_eq!(group.active(), Some(&input2));
        assert_eq!(group.count(), 1);

        group.close(&input2);

        assert_eq!(group.active(), None);
        assert_eq!(group.count(), 0);
    }

    #[test]
    fn multiple_editors_move_editor() {
        let mut group = create_group();

        let input1 = input("1");
        let input2 = input("2");
        let input3 = input("3");
        let input4 = input("4");
        let input5 = input("5");

        group.open(input1.clone(), pinned_active());
        group.open(input2.clone(), pinned_active());

        group.move_editor(&input1, 1);

        assert_eq!(seq(&group), [input2.clone(), input1.clone()]);

        group.set_active(&input1);
        group.open(input3.clone(), pinned_active());
        group.open(input4.clone(), pinned_active());
        group.open(input5.clone(), pinned_active());

        assert_eq!(group.index_of(&input4), Some(3));
        group.move_editor(&input4, 0);

        let in_order = [
            input4.clone(),
            input2.clone(),
            input1.clone(),
            input3.clone(),
            input5.clone(),
        ];
        assert_eq!(seq(&group), in_order);

        group.move_editor(&input4, 3);
        group.move_editor(&input2, 1);

        let in_order = [
            input1.clone(),
            input2.clone(),
            input3.clone(),
            input4.clone(),
            input5.clone(),
        ];
        assert_eq!(seq(&group), in_order);

        // Moves to where the editor is change nothing. VS Code also moves to -1, which is 0.
        group.move_editor(&input1, 0);
        assert_eq!(seq(&group), in_order);
        group.move_editor(&input5, 4);
        assert_eq!(seq(&group), in_order);
        group.move_editor(&input5, 100);
        assert_eq!(seq(&group), in_order);

        group.move_editor(&input5, 0);
        assert_eq!(group.editors()[0], input5);

        group.move_editor(&input1, 100);
        assert_eq!(group.editors()[4], input1);
    }

    #[test]
    fn multiple_editors_move_editor_across_groups() {
        let mut group1 = create_group();
        let mut group2 = create_group();

        let g1_input1 = input("1");
        let g1_input2 = input("2");
        let g2_input1 = input("3");

        group1.open(g1_input1.clone(), pinned_active());
        group1.open(g1_input2.clone(), pinned_active());
        group2.open(g2_input1.clone(), pinned_active());

        // A move across groups is a close in the one group and an open in the other group at a
        // specific index.
        group2.close(&g2_input1);
        group1.open(
            g2_input1.clone(),
            OpenOptions {
                index: Some(1),
                ..pinned_active()
            },
        );

        assert_eq!(group1.count(), 3);
        assert_eq!(seq(&group1), [g1_input1, g2_input1, g1_input2]);
    }

    #[test]
    fn multiple_editors_move_editor_across_groups_input_already_exists_in_group_1() {
        let mut group1 = create_group();
        let mut group2 = create_group();

        let g1_input1 = input("1");
        let g1_input2 = input("2");
        let g1_input3 = input("3");
        let g2_input1 = g1_input2.clone();

        group1.open(g1_input1.clone(), pinned_active());
        group1.open(g1_input2.clone(), pinned_active());
        group1.open(g1_input3.clone(), pinned_active());
        group2.open(g2_input1.clone(), pinned_active());

        // A move across groups is a close in the one group and an open in the other group at a
        // specific index.
        group2.close(&g2_input1);
        let opened = group1.open(
            g2_input1,
            OpenOptions {
                index: Some(0),
                ..pinned_active()
            },
        );
        assert!(!opened.is_new);
        assert_eq!(opened.index, 0);

        assert_eq!(group1.count(), 3);
        assert_eq!(seq(&group1), [g1_input2, g1_input1, g1_input3]);
    }

    #[test]
    fn multiple_editors_pinned_and_non_active() {
        let mut group = create_group();

        let input1 = input("1");
        group.open(input1.clone(), OpenOptions::default());
        assert_eq!(group.active(), Some(&input1));
        assert_eq!(group.preview(), Some(&input1));
        assert_eq!(seq(&group), std::slice::from_ref(&input1));
        assert_eq!(group.count(), 1);

        let input2 = input("2");
        group.open(input2.clone(), opts(true, false));
        assert_eq!(group.active(), Some(&input1));
        assert_eq!(group.preview(), Some(&input1));
        assert_eq!(seq(&group), [input1.clone(), input2.clone()]);
        assert_eq!(group.count(), 2);

        let input3 = input("3");
        group.open(input3.clone(), opts(true, false));
        assert_eq!(group.active(), Some(&input1));
        assert_eq!(group.preview(), Some(&input1));
        assert_eq!(
            seq(&group),
            [input1.clone(), input3.clone(), input2.clone()]
        );
        assert!(!group.is_pinned(&input1));
        assert!(group.is_pinned(&input2));
        assert!(group.is_pinned(&input3));
        assert_eq!(group.count(), 3);
    }

    #[test]
    fn multiple_editors_close_others_close_left_close_right() {
        let mut group = create_group();

        let inputs: Vec<Input> = ["1", "2", "3", "4", "5"].into_iter().map(input).collect();
        let open_all = |group: &mut GroupModel<Input>| {
            for editor in &inputs {
                group.open(editor.clone(), pinned_active());
            }
        };

        open_all(&mut group);

        // Close Others
        let active = group.active().cloned().unwrap();
        close_editors(&mut group, &active, None);
        assert_eq!(group.active(), Some(&inputs[4]));
        assert_eq!(group.count(), 1);

        close_all_editors(&mut group);
        open_all(&mut group);
        group.set_active(&inputs[2]);

        // Close Left
        assert_eq!(group.active(), Some(&inputs[2]));
        let active = group.active().cloned().unwrap();
        close_editors(&mut group, &active, Some(CloseDirection::Left));
        assert_eq!(group.active(), Some(&inputs[2]));
        assert_eq!(group.count(), 3);
        assert_eq!(seq(&group), inputs[2..]);

        close_all_editors(&mut group);
        open_all(&mut group);
        group.set_active(&inputs[2]);

        // Close Right
        assert_eq!(group.active(), Some(&inputs[2]));
        let active = group.active().cloned().unwrap();
        close_editors(&mut group, &active, Some(CloseDirection::Right));
        assert_eq!(group.active(), Some(&inputs[2]));
        assert_eq!(group.count(), 3);
        assert_eq!(seq(&group), inputs[..3]);
    }

    #[test]
    fn multiple_editors_real_user_example() {
        let mut group = create_group();

        // [] -> /index.html/
        let index_html = input("index.html");
        let opened = group.open(index_html.clone(), OpenOptions::default());
        assert_eq!(group.editors()[opened.index], index_html);
        assert_eq!(group.active(), Some(&index_html));
        assert_eq!(group.preview(), Some(&index_html));
        assert_eq!(seq(&group), std::slice::from_ref(&index_html));
        assert_eq!(group.count(), 1);

        // /index.html/ -> /index.html/
        let same_index_html = input("index.html");
        let opened = group.open(same_index_html, OpenOptions::default());
        assert!(!opened.is_new);
        assert_eq!(group.editors()[opened.index], index_html);
        assert_eq!(group.active(), Some(&index_html));
        assert_eq!(group.preview(), Some(&index_html));
        assert_eq!(seq(&group), std::slice::from_ref(&index_html));
        assert_eq!(group.count(), 1);

        // /index.html/ -> /style.css/
        let style_css = input("style.css");
        let opened = group.open(style_css.clone(), OpenOptions::default());
        assert_eq!(group.editors()[opened.index], style_css);
        assert_eq!(opened.replaced, Some(index_html.clone()));
        assert_eq!(group.active(), Some(&style_css));
        assert_eq!(group.preview(), Some(&style_css));
        assert_eq!(seq(&group), std::slice::from_ref(&style_css));
        assert_eq!(group.count(), 1);

        // /style.css/ -> [/style.css/, test.js]
        let test_js = input("test.js");
        let opened = group.open(test_js.clone(), pinned_active());
        assert_eq!(group.editors()[opened.index], test_js);
        assert_eq!(group.preview(), Some(&style_css));
        assert_eq!(group.active(), Some(&test_js));
        assert!(!group.is_pinned(&style_css));
        assert!(group.is_pinned(&test_js));
        assert_eq!(seq(&group), [style_css.clone(), test_js.clone()]);
        assert_eq!(group.count(), 2);

        // [/style.css/, test.js] -> [test.js, /index.html/]
        let index_html2 = input("index.html");
        group.open(index_html2.clone(), opts(false, true));
        assert_eq!(group.active(), Some(&index_html2));
        assert_eq!(group.preview(), Some(&index_html2));
        assert!(!group.is_pinned(&index_html2));
        assert!(group.is_pinned(&test_js));
        assert_eq!(seq(&group), [test_js.clone(), index_html2.clone()]);
        assert_eq!(group.count(), 2);

        // make test.js active
        let test_js2 = input("test.js");
        group.set_active(&test_js2);
        assert_eq!(group.active(), Some(&test_js));
        assert!(group.is_active(&test_js2));
        assert_eq!(group.count(), 2);

        // [test.js, /index.html/] -> [test.js, index.html]
        let index_html3 = input("index.html");
        group.pin(&index_html3);
        assert!(group.is_pinned(&index_html3));
        assert_eq!(group.active(), Some(&test_js));

        // [test.js, index.html] -> [test.js, file.ts, index.html]
        let file_ts = input("file.ts");
        group.open(file_ts.clone(), pinned_active());
        assert!(group.is_pinned(&file_ts));
        assert_eq!(group.count(), 3);
        assert_eq!(group.active(), Some(&file_ts));

        // [test.js, file.ts, index.html] -> [test.js, /file.ts/, index.html]
        group.unpin(&file_ts);
        assert_eq!(group.count(), 3);
        assert!(!group.is_pinned(&file_ts));
        assert_eq!(group.active(), Some(&file_ts));

        // [test.js, /file.ts/, index.html] -> [test.js, /other.ts/, index.html]
        let other_ts = input("other.ts");
        group.open(other_ts.clone(), opts(false, true));
        assert_eq!(group.count(), 3);
        assert_eq!(group.active(), Some(&other_ts));
        assert_eq!(
            seq(&group),
            [test_js.clone(), other_ts.clone(), index_html.clone()]
        );

        // make index.html active
        let index_html4 = input("index.html");
        group.set_active(&index_html4);
        assert_eq!(group.active(), Some(&index_html2));

        // [test.js, /other.ts/, index.html] -> [test.js, /other.ts/]
        group.close(&index_html);
        assert_eq!(group.count(), 2);
        assert_eq!(group.active(), Some(&other_ts));
        assert_eq!(seq(&group), [test_js.clone(), other_ts.clone()]);

        // [test.js, /other.ts/] -> [test.js]
        group.close(&other_ts);
        assert_eq!(group.count(), 1);
        assert_eq!(group.active(), Some(&test_js));
        assert_eq!(seq(&group), std::slice::from_ref(&test_js));

        // [test.js] -> /test.js/
        group.unpin(&test_js);
        assert_eq!(group.count(), 1);
        assert_eq!(group.active(), Some(&test_js));
        assert_eq!(seq(&group), std::slice::from_ref(&test_js));
        assert!(!group.is_pinned(&test_js));

        // /test.js/ -> []
        group.close(&test_js);
        assert_eq!(group.count(), 0);
        assert_eq!(group.active(), None);
        assert_eq!(group.preview(), None);
    }

    #[test]
    fn single_group_single_editor_persist() {
        let mut group = create_group();

        let input1 = input("1");
        group.open(input1.clone(), OpenOptions::default());

        assert_eq!(group.count(), 1);
        assert_eq!(group.active(), Some(&input1));
        assert_eq!(group.preview(), Some(&input1));
        assert!(group.is_active(&input1));

        // Create model again - should load from storage
        let group = round_trip(&group);

        assert_eq!(group.count(), 1);
        assert_eq!(group.active(), Some(&input1));
        assert_eq!(group.preview(), Some(&input1));
        assert!(group.is_active(&input1));
    }

    #[test]
    fn multiple_groups_multiple_editors_persist() {
        let mut group1 = create_group();

        let g1_input1 = input("1");
        let g1_input2 = input("2");
        let g1_input3 = input("3");

        group1.open(g1_input1.clone(), opts(true, true));
        group1.open(g1_input2.clone(), opts(false, true));
        group1.open(g1_input3.clone(), opts(true, false));

        let mut group2 = create_group();

        let g2_input1 = input("4");
        let g2_input2 = input("5");
        let g2_input3 = input("6");

        group2.open(g2_input1.clone(), opts(true, true));
        group2.open(g2_input2.clone(), opts(false, false));
        group2.open(g2_input3.clone(), opts(true, false));

        let check = |group1: &GroupModel<Input>, group2: &GroupModel<Input>| {
            assert_eq!(group1.count(), 3);
            assert_eq!(group2.count(), 3);
            assert_eq!(group1.active(), Some(&g1_input2));
            assert_eq!(group2.active(), Some(&g2_input1));
            assert_eq!(group1.preview(), Some(&g1_input2));
            assert_eq!(group2.preview(), Some(&g2_input2));

            assert_eq!(
                mru(group1),
                [g1_input2.clone(), g1_input3.clone(), g1_input1.clone()]
            );
            assert_eq!(
                mru(group2),
                [g2_input1.clone(), g2_input3.clone(), g2_input2.clone()]
            );
        };
        check(&group1, &group2);

        // Create model again - should load from storage
        check(&round_trip(&group1), &round_trip(&group2));
    }

    #[test]
    fn single_group_multiple_editors_persist_some_not_persistable() {
        let mut group = create_group();

        let serializable_input1 = input("1");
        let non_serializable_input2 = non_serializable("3");
        let serializable_input2 = input("2");

        group.open(serializable_input1.clone(), opts(true, true));
        group.open(non_serializable_input2.clone(), opts(false, true));
        group.open(serializable_input2.clone(), opts(true, false));

        assert_eq!(group.count(), 3);
        assert_eq!(group.active(), Some(&non_serializable_input2));
        assert_eq!(group.preview(), Some(&non_serializable_input2));

        assert_eq!(
            mru(&group),
            [
                non_serializable_input2,
                serializable_input2.clone(),
                serializable_input1.clone()
            ]
        );

        // Create model again - should load from storage
        let group = round_trip(&group);

        assert_eq!(group.count(), 2);
        assert_eq!(group.active(), Some(&serializable_input2));
        assert_eq!(group.preview(), None);

        assert_eq!(mru(&group), [serializable_input2, serializable_input1]);
    }

    #[test]
    fn single_group_multiple_editors_persist_some_not_persistable_sticky_editors() {
        let mut group = create_group();

        let serializable_input1 = input("1");
        let non_serializable_input2 = non_serializable("3");
        let serializable_input2 = input("2");

        group.open(serializable_input1, opts(true, true));
        group.open(
            non_serializable_input2,
            OpenOptions {
                sticky: true,
                ..opts(true, true)
            },
        );
        group.open(serializable_input2, opts(true, false));

        assert_eq!(group.count(), 3);
        assert_eq!(group.sticky_count(), 1);

        // Create model again - should load from storage
        let group = round_trip(&group);

        assert_eq!(group.count(), 2);
        assert_eq!(group.sticky_count(), 0);
    }

    #[test]
    fn multiple_groups_multiple_editors_persist_some_not_persistable_causes_empty_group() {
        let mut group1 = create_group();
        let mut group2 = create_group();

        let serializable_input1 = input("1");
        let serializable_input2 = input("2");
        let non_serializable_input = non_serializable("2");

        group1.open(serializable_input1.clone(), opts(true, false));
        group1.open(serializable_input2.clone(), OpenOptions::default());

        group2.open(non_serializable_input, OpenOptions::default());

        // Create model again - should load from storage
        let group1 = round_trip(&group1);
        let group2 = round_trip(&group2);

        assert_eq!(group1.count(), 2);
        assert_eq!(seq(&group1), [serializable_input1, serializable_input2]);
        assert!(group2.is_empty());
    }

    #[test]
    fn preview_tab_does_not_have_a_stable_position() {
        // https://github.com/microsoft/vscode/issues/8245
        let mut group1 = create_group();

        let input1 = input("1");
        let input2 = input("2");
        let input3 = input("3");

        group1.open(input1.clone(), pinned_active());
        group1.open(input2, opts(false, true));
        group1.set_active(&input1);

        group1.open(input3.clone(), opts(false, true));
        assert_eq!(group1.index_of(&input3), Some(1));
    }

    #[test]
    fn sticky_editors() {
        let mut group = create_group();

        let input1 = input("1");
        let input2 = input("2");
        let input3 = input("3");
        let input4 = input("4");

        group.open(input1.clone(), pinned_active());
        group.open(input2.clone(), pinned_active());
        group.open(input3.clone(), opts(false, true));

        assert_eq!(group.sticky_count(), 0);

        assert_eq!(seq(&group).len(), 3);
        assert_eq!(seq_excluding_sticky(&group).len(), 3);
        assert_eq!(mru(&group).len(), 3);
        assert_eq!(mru_excluding_sticky(&group).len(), 3);

        // Stick last editor should move it first and pin
        group.stick(&input3);
        assert_eq!(group.sticky_count(), 1);
        assert_eq!(mru_excluding_sticky(&group).len(), 2);
        assert_eq!(mru(&group).len(), 3);
        assert!(!group.is_sticky(&input1));
        assert!(!group.is_sticky(&input2));
        assert!(group.is_sticky(&input3));
        assert!(group.is_pinned(&input3));
        assert_eq!(group.index_of(&input1), Some(1));
        assert_eq!(group.index_of(&input2), Some(2));
        assert_eq!(group.index_of(&input3), Some(0));

        assert_eq!(seq(&group).len(), 3);
        let sequential_excluding_sticky = seq_excluding_sticky(&group);
        assert_eq!(sequential_excluding_sticky.len(), 2);
        assert!(sequential_excluding_sticky.contains(&input1));
        assert!(sequential_excluding_sticky.contains(&input2));
        assert_eq!(mru(&group).len(), 3);
        let mru_excluding = mru_excluding_sticky(&group);
        assert_eq!(mru_excluding.len(), 2);
        assert!(mru_excluding.contains(&input1));
        assert!(mru_excluding.contains(&input2));

        // Sticking same editor again is a no-op
        group.stick(&input3);
        assert!(group.is_sticky(&input3));

        // Sticking last editor now should move it after sticky one
        group.stick(&input2);
        assert_eq!(group.sticky_count(), 2);
        assert!(!group.is_sticky(&input1));
        assert!(group.is_sticky(&input2));
        assert!(group.is_sticky(&input3));
        assert_eq!(group.index_of(&input1), Some(2));
        assert_eq!(group.index_of(&input2), Some(1));
        assert_eq!(group.index_of(&input3), Some(0));

        assert_eq!(seq(&group).len(), 3);
        assert_eq!(seq_excluding_sticky(&group), std::slice::from_ref(&input1));
        assert_eq!(mru(&group).len(), 3);
        assert_eq!(mru_excluding_sticky(&group), std::slice::from_ref(&input1));

        // Sticking remaining editor also works
        group.stick(&input1);
        assert_eq!(group.sticky_count(), 3);
        assert!(group.is_sticky(&input1));
        assert!(group.is_sticky(&input2));
        assert!(group.is_sticky(&input3));
        assert_eq!(group.index_of(&input1), Some(2));
        assert_eq!(group.index_of(&input2), Some(1));
        assert_eq!(group.index_of(&input3), Some(0));

        assert_eq!(seq(&group).len(), 3);
        assert_eq!(seq_excluding_sticky(&group).len(), 0);
        assert_eq!(mru(&group).len(), 3);
        assert_eq!(mru_excluding_sticky(&group).len(), 0);

        // Unsticking moves editor after sticky ones
        group.unstick(&input3);
        assert_eq!(group.sticky_count(), 2);
        assert!(group.is_sticky(&input1));
        assert!(group.is_sticky(&input2));
        assert!(!group.is_sticky(&input3));
        assert_eq!(group.index_of(&input1), Some(1));
        assert_eq!(group.index_of(&input2), Some(0));
        assert_eq!(group.index_of(&input3), Some(2));

        // Unsticking all works
        group.unstick(&input1);
        group.unstick(&input2);
        assert_eq!(group.sticky_count(), 0);
        assert!(!group.is_sticky(&input1));
        assert!(!group.is_sticky(&input2));
        assert!(!group.is_sticky(&input3));

        group.move_editor(&input1, 0);
        group.move_editor(&input2, 1);
        group.move_editor(&input3, 2);

        // Opening a new editor always opens after sticky editors
        group.stick(&input1);
        group.stick(&input2);
        group.set_active(&input1);

        let opened = group.open(input4.clone(), pinned_active());
        assert_eq!(opened.index, 2);
        assert_eq!(group.index_of(&input4), Some(2));
        let closed = group.close(&input4);
        assert_eq!(closed.map(|closed| closed.sticky), Some(false));

        group.set_active(&input2);

        group.open(input4.clone(), pinned_active());
        assert_eq!(group.index_of(&input4), Some(2));
        let closed = group.close(&input4);
        assert_eq!(closed.map(|closed| closed.sticky), Some(false));

        // Reset
        assert_eq!(group.sticky_count(), 2);
        assert!(group.is_sticky(&input1));
        assert!(group.is_sticky(&input2));
        assert!(!group.is_sticky(&input3));
        assert_eq!(group.index_of(&input1), Some(0));
        assert_eq!(group.index_of(&input2), Some(1));
        assert_eq!(group.index_of(&input3), Some(2));

        // Moving a sticky editor works
        group.move_editor(&input1, 1); // still moved within sticky range
        assert!(group.is_sticky(&input1));
        assert!(group.is_sticky(&input2));
        assert!(!group.is_sticky(&input3));
        assert_eq!(group.index_of(&input1), Some(1));
        assert_eq!(group.index_of(&input2), Some(0));
        assert_eq!(group.index_of(&input3), Some(2));

        group.move_editor(&input1, 0); // still moved within sticky range
        assert!(group.is_sticky(&input1));
        assert!(group.is_sticky(&input2));
        assert!(!group.is_sticky(&input3));
        assert_eq!(group.index_of(&input1), Some(0));
        assert_eq!(group.index_of(&input2), Some(1));
        assert_eq!(group.index_of(&input3), Some(2));

        group.move_editor(&input1, 2); // moved out of sticky range
        assert!(!group.is_sticky(&input1));
        assert!(group.is_sticky(&input2));
        assert!(!group.is_sticky(&input3));
        assert_eq!(group.index_of(&input1), Some(2));
        assert_eq!(group.index_of(&input2), Some(0));
        assert_eq!(group.index_of(&input3), Some(1));

        group.move_editor(&input2, 2); // moved out of sticky range
        assert!(!group.is_sticky(&input1));
        assert!(!group.is_sticky(&input2));
        assert!(!group.is_sticky(&input3));
        assert_eq!(group.index_of(&input1), Some(1));
        assert_eq!(group.index_of(&input2), Some(2));
        assert_eq!(group.index_of(&input3), Some(0));

        // Reset
        group.move_editor(&input1, 0);
        group.move_editor(&input2, 1);
        group.move_editor(&input3, 2);
        group.stick(&input1);
        group.unstick(&input2);
        assert_eq!(group.sticky_count(), 1);
        assert!(group.is_sticky(&input1));
        assert!(!group.is_sticky(&input2));
        assert!(!group.is_sticky(&input3));
        assert_eq!(group.index_of(&input1), Some(0));
        assert_eq!(group.index_of(&input2), Some(1));
        assert_eq!(group.index_of(&input3), Some(2));

        // Moving a unsticky editor in works
        group.move_editor(&input3, 1); // still moved within unsticked range
        assert!(group.is_sticky(&input1));
        assert!(!group.is_sticky(&input2));
        assert!(!group.is_sticky(&input3));
        assert_eq!(group.index_of(&input1), Some(0));
        assert_eq!(group.index_of(&input2), Some(2));
        assert_eq!(group.index_of(&input3), Some(1));

        group.move_editor(&input3, 2); // still moved within unsticked range
        assert!(group.is_sticky(&input1));
        assert!(!group.is_sticky(&input2));
        assert!(!group.is_sticky(&input3));
        assert_eq!(group.index_of(&input1), Some(0));
        assert_eq!(group.index_of(&input2), Some(1));
        assert_eq!(group.index_of(&input3), Some(2));

        group.move_editor(&input3, 0); // moved into sticky range
        assert!(group.is_sticky(&input1));
        assert!(!group.is_sticky(&input2));
        assert!(group.is_sticky(&input3));
        assert_eq!(group.index_of(&input1), Some(1));
        assert_eq!(group.index_of(&input2), Some(2));
        assert_eq!(group.index_of(&input3), Some(0));

        group.move_editor(&input2, 0); // moved into sticky range
        assert!(group.is_sticky(&input1));
        assert!(group.is_sticky(&input2));
        assert!(group.is_sticky(&input3));
        assert_eq!(group.index_of(&input1), Some(2));
        assert_eq!(group.index_of(&input2), Some(0));
        assert_eq!(group.index_of(&input3), Some(1));

        // Closing a sticky editor updates state properly
        group.stick(&input1);
        group.stick(&input2);
        group.unstick(&input3);
        assert_eq!(group.sticky_count(), 2);
        let closed = group.close(&input1);
        assert_eq!(closed.map(|closed| closed.sticky), Some(true));
        assert_eq!(group.sticky_count(), 1);
        let closed = group.close(&input2);
        assert_eq!(closed.map(|closed| closed.sticky), Some(true));
        assert_eq!(group.sticky_count(), 0);

        close_all_editors(&mut group);
        assert_eq!(group.sticky_count(), 0);

        // Open sticky
        let sticky = OpenOptions {
            sticky: true,
            ..OpenOptions::default()
        };
        group.open(input1.clone(), sticky);
        assert_eq!(group.sticky_count(), 1);
        assert!(group.is_sticky(&input1));

        group.open(input2.clone(), pinned_active());
        assert_eq!(group.sticky_count(), 1);
        assert!(group.is_sticky(&input1));
        assert!(!group.is_sticky(&input2));

        group.open(input2.clone(), sticky);
        assert_eq!(group.sticky_count(), 2);
        assert!(group.is_sticky(&input1));
        assert!(group.is_sticky(&input2));

        group.open(input3.clone(), pinned_active());
        group.open(
            input4.clone(),
            OpenOptions {
                sticky: true,
                ..opts(false, true)
            },
        );
        assert_eq!(group.sticky_count(), 3);
        assert!(group.is_sticky(&input1));
        assert!(group.is_sticky(&input2));
        assert!(!group.is_sticky(&input3));
        assert!(group.is_sticky(&input4));
        assert!(group.is_pinned(&input4));

        assert_eq!(group.index_of(&input1), Some(0));
        assert_eq!(group.index_of(&input2), Some(1));
        assert_eq!(group.index_of(&input3), Some(3));
        assert_eq!(group.index_of(&input4), Some(2));
    }

    #[test]
    fn sticky_unsticky_editors_sends_correct_editor_index() {
        let mut group = create_group();

        let input1 = input("1");
        let input2 = input("2");
        let input3 = input("3");

        group.open(input1, pinned_active());
        group.open(input2.clone(), pinned_active());
        group.open(input3.clone(), opts(false, true));

        assert_eq!(group.sticky_count(), 0);

        group.stick(&input3);

        assert_eq!(group.index_of(&input3), Some(0));
        assert!(group.is_sticky(&input3));
        assert_eq!(group.sticky_count(), 1);

        group.stick(&input2);

        assert_eq!(group.index_of(&input2), Some(1));
        assert!(group.is_sticky(&input2));
        assert_eq!(group.sticky_count(), 2);

        group.unstick(&input3);
        assert_eq!(group.index_of(&input3), Some(1));
        assert!(!group.is_sticky(&input3));
        assert!(group.is_sticky(&input2));
        assert_eq!(group.sticky_count(), 1);
    }

    #[test]
    fn on_did_move_editor_event() {
        let mut group1 = create_group();
        let mut group2 = create_group();

        let input1group1 = input("1");
        let input2group1 = input("2");
        let input1group2 = input("3");
        let input2group2 = input("4");

        // Open all the editors
        let at = |index, active| OpenOptions {
            index: Some(index),
            ..opts(true, active)
        };
        group1.open(input1group1.clone(), at(0, true));
        group1.open(input2group1, at(1, false));
        group2.open(input1group2.clone(), at(0, true));
        group2.open(input2group2, at(1, false));

        group1.move_editor(&input1group1, 1);
        assert_eq!(group1.index_of(&input1group1), Some(1));

        group2.move_editor(&input1group2, 1);
        assert_eq!(group2.index_of(&input1group2), Some(1));
    }

    #[test]
    fn on_did_open_editor_event() {
        let mut group1 = create_group();
        let mut group2 = create_group();

        let at = |index, active| OpenOptions {
            index: Some(index),
            ..opts(true, active)
        };

        // Open all the editors
        let opened = [
            group1.open(input("1"), at(0, true)),
            group1.open(input("2"), at(1, false)),
            group2.open(input("3"), at(0, true)),
            group2.open(input("4"), at(1, false)),
        ];

        let indexes: Vec<usize> = opened.iter().map(|opened| opened.index).collect();
        assert_eq!(indexes, [0, 1, 0, 1]);
        assert!(opened.iter().all(|opened| opened.is_new));
        assert_eq!(seq(&group1), [input("1"), input("2")]);
        assert_eq!(seq(&group2), [input("3"), input("4")]);
    }

    #[test]
    fn moving_editor_sends_sticky_event_when_sticky_changes() {
        let mut group1 = create_group();

        let input1group1 = input("1");
        let input2group1 = input("2");
        let input3group1 = input("3");

        let at = |index, active, sticky| OpenOptions {
            index: Some(index),
            sticky,
            ..opts(true, active)
        };

        // Open all the editors
        group1.open(input1group1, at(0, true, true));
        group1.open(input2group1.clone(), at(1, false, false));
        group1.open(input3group1, at(2, false, false));

        group1.move_editor(&input2group1, 0);
        assert!(group1.is_sticky(&input2group1));
        assert_eq!(group1.index_of(&input2group1), Some(0));

        let mut group2 = create_group();

        let input1group2 = input("4");
        let input2group2 = input("5");
        let input3group2 = input("6");

        // Open all the editors
        group2.open(input1group2.clone(), at(0, true, true));
        group2.open(input2group2, at(1, false, false));
        group2.open(input3group2, at(2, false, false));

        group2.move_editor(&input1group2, 1);
        assert!(!group2.is_sticky(&input1group2));
        assert_eq!(group2.index_of(&input1group2), Some(1));
    }
}
