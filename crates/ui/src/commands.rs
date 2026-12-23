//! The commands, with VS Code 1.150.0's ids. Everything that runs one goes through here: keys now,
//! later also menus, the command palette and extensions.

use editor::{Clip, Editor, Motion, WordStop};
use gpui::{App, ClipboardItem, Context, Window};
use settings::Value;

use crate::editor_view::{EditorView, Reveal};
use crate::editors::grid::Direction;
use crate::editors::groups::Target;
use crate::shell::Shell;

/// What a command does.
pub enum Command {
    /// Moves the cursors, and selects with `true`.
    Move(Motion, bool),
    ColumnSelect(Motion),
    /// Changes the text or the cursors, and then scrolls.
    Edit(fn(&mut Editor), Reveal),
    /// Does something else in an editor, with the arguments of the keybinding.
    View(fn(&mut EditorView, &Value, &mut Context<EditorView>)),
    /// Works without an editor too.
    Window(fn(&mut Shell, &mut Window, &mut Context<Shell>)),
}

use Command::{ColumnSelect, Edit, Move, View};

const COMMANDS: &[(&str, Command)] = &[
    ("cursorLeft", Move(Motion::Left, false)),
    ("cursorLeftSelect", Move(Motion::Left, true)),
    ("cursorRight", Move(Motion::Right, false)),
    ("cursorRightSelect", Move(Motion::Right, true)),
    ("cursorUp", Move(Motion::Up, false)),
    ("cursorUpSelect", Move(Motion::Up, true)),
    ("cursorDown", Move(Motion::Down, false)),
    ("cursorDownSelect", Move(Motion::Down, true)),
    ("cursorPageUp", Move(Motion::PageUp, false)),
    ("cursorPageUpSelect", Move(Motion::PageUp, true)),
    ("cursorPageDown", Move(Motion::PageDown, false)),
    ("cursorPageDownSelect", Move(Motion::PageDown, true)),
    ("cursorHome", Move(Motion::LineStart, false)),
    ("cursorHomeSelect", Move(Motion::LineStart, true)),
    ("cursorEnd", Move(Motion::LineEnd, false)),
    ("cursorEndSelect", Move(Motion::LineEnd, true)),
    ("cursorTop", Move(Motion::Top, false)),
    ("cursorTopSelect", Move(Motion::Top, true)),
    ("cursorBottom", Move(Motion::Bottom, false)),
    ("cursorBottomSelect", Move(Motion::Bottom, true)),
    ("cursorWordLeft", Move(Motion::WordLeft, false)),
    ("cursorWordLeftSelect", Move(Motion::WordLeft, true)),
    ("cursorWordEndRight", Move(Motion::WordRight, false)),
    ("cursorWordEndRightSelect", Move(Motion::WordRight, true)),
    ("cursorColumnSelectLeft", ColumnSelect(Motion::Left)),
    ("cursorColumnSelectRight", ColumnSelect(Motion::Right)),
    ("cursorColumnSelectUp", ColumnSelect(Motion::Up)),
    ("cursorColumnSelectDown", ColumnSelect(Motion::Down)),
    ("cursorColumnSelectPageUp", ColumnSelect(Motion::PageUp)),
    ("cursorColumnSelectPageDown", ColumnSelect(Motion::PageDown)),
    (
        "scrollLineUp",
        View(|view, _, cx| view.scroll_lines(-1, cx)),
    ),
    (
        "scrollLineDown",
        View(|view, _, cx| view.scroll_lines(1, cx)),
    ),
    (
        "scrollPageUp",
        View(|view, _, cx| view.scroll_lines(-(view.editor.page_lines() as isize), cx)),
    ),
    (
        "scrollPageDown",
        View(|view, _, cx| view.scroll_lines(view.editor.page_lines() as isize, cx)),
    ),
    (
        "cancelSelection",
        Edit(Editor::cancel_selection, Reveal::All),
    ),
    (
        "removeSecondaryCursors",
        Edit(Editor::remove_secondary_cursors, Reveal::All),
    ),
    // As in VS Code, the text does not scroll.
    (
        "editor.action.selectAll",
        Edit(Editor::select_all, Reveal::Nothing),
    ),
    (
        "expandLineSelection",
        Edit(Editor::expand_line_selection, Reveal::All),
    ),
    ("cursorUndo", Edit(Editor::cursor_undo, Reveal::All)),
    ("type", View(type_text)),
    ("tab", Edit(Editor::tab, Reveal::All)),
    ("outdent", Edit(Editor::outdent, Reveal::All)),
    (
        "editor.action.indentLines",
        Edit(Editor::indent_lines, Reveal::All),
    ),
    (
        "editor.action.outdentLines",
        Edit(Editor::outdent, Reveal::All),
    ),
    ("deleteLeft", Edit(Editor::delete_left, Reveal::All)),
    ("deleteRight", Edit(Editor::delete_right, Reveal::All)),
    (
        "deleteWordLeft",
        Edit(
            |editor| editor.delete_word_left(WordStop::Whitespace),
            Reveal::All,
        ),
    ),
    (
        "deleteWordRight",
        Edit(
            |editor| editor.delete_word_right(WordStop::Whitespace),
            Reveal::All,
        ),
    ),
    ("undo", Edit(Editor::undo, Reveal::All)),
    ("redo", Edit(Editor::redo, Reveal::All)),
    ("editor.action.clipboardCopyAction", View(copy)),
    ("editor.action.clipboardCutAction", View(cut)),
    ("editor.action.clipboardPasteAction", View(paste)),
    (
        "editor.action.insertCursorAbove",
        Edit(|editor| editor.add_cursors(false), Reveal::Top),
    ),
    (
        "editor.action.insertCursorBelow",
        Edit(|editor| editor.add_cursors(true), Reveal::Bottom),
    ),
    (
        "editor.action.insertCursorAtEndOfEachLineSelected",
        Edit(Editor::cursors_at_line_ends, Reveal::All),
    ),
    (
        "editor.action.addSelectionToNextFindMatch",
        Edit(
            |editor| editor.select_next_occurrence(false),
            Reveal::LastInCenter,
        ),
    ),
    (
        "editor.action.moveSelectionToNextFindMatch",
        Edit(
            |editor| editor.select_next_occurrence(true),
            Reveal::LastInCenter,
        ),
    ),
    ("editor.action.selectHighlights", View(select_highlights)),
    (
        "editor.action.toggleWordWrap",
        Edit(Editor::toggle_word_wrap, Reveal::Nothing),
    ),
    ("editor.action.changeAll", View(select_highlights)),
    // Brackets, as `bracketMatching.ts` registers them: VS Code reveals the first selection.
    (
        "editor.action.jumpToBracket",
        Edit(Editor::jump_to_bracket, Reveal::Primary),
    ),
    ("editor.action.selectToBracket", View(select_to_bracket)),
    (
        "editor.action.removeBrackets",
        Edit(Editor::remove_brackets, Reveal::Nothing),
    ),
    // Folding, as `folding.ts` registers it. VS Code scrolls the primary selection into the
    // middle of the view after each, if it is outside.
    ("editor.unfold", View(unfold)),
    (
        "editor.unfoldRecursively",
        Edit(Editor::unfold_recursively, Reveal::LastInCenter),
    ),
    ("editor.fold", View(fold)),
    (
        "editor.foldRecursively",
        Edit(Editor::fold_recursively, Reveal::LastInCenter),
    ),
    (
        "editor.toggleFoldRecursively",
        Edit(Editor::toggle_fold_recursively, Reveal::LastInCenter),
    ),
    (
        "editor.foldAll",
        Edit(Editor::fold_all, Reveal::LastInCenter),
    ),
    (
        "editor.unfoldAll",
        Edit(Editor::unfold_all, Reveal::LastInCenter),
    ),
    (
        "editor.foldAllBlockComments",
        Edit(Editor::fold_all_block_comments, Reveal::LastInCenter),
    ),
    (
        "editor.foldAllMarkerRegions",
        Edit(
            |editor| editor.fold_all_marker_regions(true),
            Reveal::LastInCenter,
        ),
    ),
    (
        "editor.unfoldAllMarkerRegions",
        Edit(
            |editor| editor.fold_all_marker_regions(false),
            Reveal::LastInCenter,
        ),
    ),
    (
        "editor.foldAllExcept",
        Edit(|editor| editor.fold_all_except(true), Reveal::LastInCenter),
    ),
    (
        "editor.unfoldAllExcept",
        Edit(|editor| editor.fold_all_except(false), Reveal::LastInCenter),
    ),
    (
        "editor.toggleFold",
        Edit(Editor::toggle_fold, Reveal::LastInCenter),
    ),
    (
        "editor.gotoParentFold",
        Edit(Editor::goto_parent_fold, Reveal::LastInCenter),
    ),
    (
        "editor.gotoPreviousFold",
        Edit(Editor::goto_previous_fold, Reveal::LastInCenter),
    ),
    (
        "editor.gotoNextFold",
        Edit(Editor::goto_next_fold, Reveal::LastInCenter),
    ),
    (
        "editor.createFoldingRangeFromSelection",
        Edit(Editor::create_fold_from_selection, Reveal::LastInCenter),
    ),
    (
        "editor.removeManualFoldingRanges",
        Edit(Editor::remove_manual_folds, Reveal::LastInCenter),
    ),
    (
        "editor.toggleImportFold",
        Edit(Editor::toggle_import_fold, Reveal::LastInCenter),
    ),
    (
        "editor.foldLevel1",
        Edit(|e| e.fold_level(1), Reveal::LastInCenter),
    ),
    (
        "editor.foldLevel2",
        Edit(|e| e.fold_level(2), Reveal::LastInCenter),
    ),
    (
        "editor.foldLevel3",
        Edit(|e| e.fold_level(3), Reveal::LastInCenter),
    ),
    (
        "editor.foldLevel4",
        Edit(|e| e.fold_level(4), Reveal::LastInCenter),
    ),
    (
        "editor.foldLevel5",
        Edit(|e| e.fold_level(5), Reveal::LastInCenter),
    ),
    (
        "editor.foldLevel6",
        Edit(|e| e.fold_level(6), Reveal::LastInCenter),
    ),
    (
        "editor.foldLevel7",
        Edit(|e| e.fold_level(7), Reveal::LastInCenter),
    ),
    (
        "editor.action.toggleStickyScroll",
        Command::Window(Shell::toggle_sticky_scroll),
    ),
    (
        "workbench.action.files.newUntitledFile",
        Command::Window(Shell::new_file),
    ),
    (
        "workbench.action.files.openFile",
        Command::Window(Shell::choose_file),
    ),
    (
        "workbench.action.files.openFolder",
        Command::Window(Shell::choose_folder),
    ),
    (
        "workbench.action.closeFolder",
        Command::Window(Shell::close_folder),
    ),
    ("revealFileInOS", Command::Window(Shell::reveal_open_file)),
    (
        "workbench.action.files.revealActiveFileInWindows",
        Command::Window(Shell::reveal_open_file),
    ),
    ("copyFilePath", Command::Window(Shell::copy_open_file_path)),
    (
        "workbench.action.files.copyPathOfActiveFile",
        Command::Window(Shell::copy_open_file_path),
    ),
    (
        "copyRelativeFilePath",
        Command::Window(Shell::copy_open_file_relative_path),
    ),
    (
        "workbench.action.files.save",
        Command::Window(Shell::save_file),
    ),
    (
        "workbench.action.files.saveAs",
        Command::Window(Shell::save_file_as),
    ),
    (
        "workbench.action.closeActiveEditor",
        Command::Window(Shell::close_active_editor),
    ),
    (
        "workbench.action.closeAllEditors",
        Command::Window(Shell::close_all_editors),
    ),
    (
        "workbench.action.closeEditorsInGroup",
        Command::Window(Shell::close_editors_in_group),
    ),
    (
        "workbench.action.closeUnmodifiedEditors",
        Command::Window(Shell::close_saved_editors),
    ),
    (
        "workbench.action.keepEditor",
        Command::Window(Shell::keep_editor),
    ),
    (
        "workbench.action.pinEditor",
        Command::Window(Shell::pin_editor),
    ),
    (
        "workbench.action.unpinEditor",
        Command::Window(Shell::unpin_editor),
    ),
    (
        "workbench.action.closeOtherEditors",
        Command::Window(Shell::close_other_editors),
    ),
    (
        "workbench.action.closeEditorsToTheRight",
        Command::Window(Shell::close_editors_to_the_right),
    ),
    (
        "revealInExplorer",
        Command::Window(Shell::reveal_in_explorer),
    ),
    (
        "workbench.action.toggleKeepEditors",
        Command::Window(Shell::toggle_keep_editors),
    ),
    (
        "workbench.action.quickOpenPreviousRecentlyUsedEditorInGroup",
        Command::Window(Shell::quick_open_previous_editor),
    ),
    (
        "workbench.action.quickOpenLeastRecentlyUsedEditorInGroup",
        Command::Window(Shell::quick_open_least_recent_editor),
    ),
    (
        "workbench.action.showAllEditors",
        Command::Window(Shell::show_all_editors),
    ),
    (
        "workbench.action.showEditorsInActiveGroup",
        Command::Window(Shell::show_editors_in_active_group),
    ),
    (
        "workbench.action.showAllEditorsByMostRecentlyUsed",
        Command::Window(Shell::show_all_editors_by_use),
    ),
    (
        "workbench.action.quickOpenPreviousRecentlyUsedEditor",
        Command::Window(Shell::quick_open_previous_editor_anywhere),
    ),
    (
        "workbench.action.openView",
        Command::Window(Shell::open_view),
    ),
    (
        "workbench.action.nextEditor",
        Command::Window(Shell::next_editor),
    ),
    (
        "workbench.action.previousEditor",
        Command::Window(Shell::previous_editor),
    ),
    (
        "workbench.action.nextEditorInGroup",
        Command::Window(Shell::next_editor_in_group),
    ),
    (
        "workbench.action.previousEditorInGroup",
        Command::Window(Shell::previous_editor_in_group),
    ),
    (
        "workbench.action.lastEditorInGroup",
        Command::Window(Shell::last_editor_in_group),
    ),
    (
        "workbench.action.moveEditorLeftInGroup",
        Command::Window(|shell, window, cx| shell.move_editor_in_group(false, window, cx)),
    ),
    (
        "workbench.action.moveEditorRightInGroup",
        Command::Window(|shell, window, cx| shell.move_editor_in_group(true, window, cx)),
    ),
    (
        "workbench.action.navigateBack",
        Command::Window(Shell::navigate_back),
    ),
    (
        "workbench.action.navigateForward",
        Command::Window(Shell::navigate_forward),
    ),
    (
        "workbench.action.reopenClosedEditor",
        Command::Window(Shell::reopen_closed_editor),
    ),
    (
        "workbench.action.openEditorAtIndex1",
        Command::Window(|shell, window, cx| shell.open_editor_at(0, window, cx)),
    ),
    (
        "workbench.action.openEditorAtIndex2",
        Command::Window(|shell, window, cx| shell.open_editor_at(1, window, cx)),
    ),
    (
        "workbench.action.openEditorAtIndex3",
        Command::Window(|shell, window, cx| shell.open_editor_at(2, window, cx)),
    ),
    (
        "workbench.action.openEditorAtIndex4",
        Command::Window(|shell, window, cx| shell.open_editor_at(3, window, cx)),
    ),
    (
        "workbench.action.openEditorAtIndex5",
        Command::Window(|shell, window, cx| shell.open_editor_at(4, window, cx)),
    ),
    (
        "workbench.action.openEditorAtIndex6",
        Command::Window(|shell, window, cx| shell.open_editor_at(5, window, cx)),
    ),
    (
        "workbench.action.openEditorAtIndex7",
        Command::Window(|shell, window, cx| shell.open_editor_at(6, window, cx)),
    ),
    (
        "workbench.action.openEditorAtIndex8",
        Command::Window(|shell, window, cx| shell.open_editor_at(7, window, cx)),
    ),
    (
        "workbench.action.openEditorAtIndex9",
        Command::Window(|shell, window, cx| shell.open_editor_at(8, window, cx)),
    ),
    (
        "workbench.action.closeGroup",
        Command::Window(Shell::close_group),
    ),
    (
        "workbench.action.closeAllGroups",
        Command::Window(Shell::close_all_groups),
    ),
    (
        "workbench.action.splitEditor",
        Command::Window(Shell::split_editor),
    ),
    (
        "workbench.action.splitEditorOrthogonal",
        Command::Window(Shell::split_editor_orthogonal),
    ),
    (
        "workbench.action.splitEditorLeft",
        Command::Window(|shell, window, cx| shell.split(Direction::Left, window, cx)),
    ),
    (
        "workbench.action.splitEditorRight",
        Command::Window(|shell, window, cx| shell.split(Direction::Right, window, cx)),
    ),
    (
        "workbench.action.splitEditorUp",
        Command::Window(|shell, window, cx| shell.split(Direction::Up, window, cx)),
    ),
    (
        "workbench.action.splitEditorDown",
        Command::Window(|shell, window, cx| shell.split(Direction::Down, window, cx)),
    ),
    (
        "workbench.action.focusFirstEditorGroup",
        Command::Window(|shell, window, cx| shell.focus_group_at(0, window, cx)),
    ),
    (
        "workbench.action.focusSecondEditorGroup",
        Command::Window(|shell, window, cx| shell.focus_group_at(1, window, cx)),
    ),
    (
        "workbench.action.focusThirdEditorGroup",
        Command::Window(|shell, window, cx| shell.focus_group_at(2, window, cx)),
    ),
    (
        "workbench.action.focusFourthEditorGroup",
        Command::Window(|shell, window, cx| shell.focus_group_at(3, window, cx)),
    ),
    (
        "workbench.action.focusFifthEditorGroup",
        Command::Window(|shell, window, cx| shell.focus_group_at(4, window, cx)),
    ),
    (
        "workbench.action.focusSixthEditorGroup",
        Command::Window(|shell, window, cx| shell.focus_group_at(5, window, cx)),
    ),
    (
        "workbench.action.focusSeventhEditorGroup",
        Command::Window(|shell, window, cx| shell.focus_group_at(6, window, cx)),
    ),
    (
        "workbench.action.focusEighthEditorGroup",
        Command::Window(|shell, window, cx| shell.focus_group_at(7, window, cx)),
    ),
    (
        "workbench.action.focusLeftGroup",
        Command::Window(|shell, window, cx| shell.focus_group_beside(Direction::Left, window, cx)),
    ),
    (
        "workbench.action.focusRightGroup",
        Command::Window(|shell, window, cx| shell.focus_group_beside(Direction::Right, window, cx)),
    ),
    (
        "workbench.action.focusAboveGroup",
        Command::Window(|shell, window, cx| shell.focus_group_beside(Direction::Up, window, cx)),
    ),
    (
        "workbench.action.focusBelowGroup",
        Command::Window(|shell, window, cx| shell.focus_group_beside(Direction::Down, window, cx)),
    ),
    (
        "workbench.action.moveEditorToNextGroup",
        Command::Window(|shell, window, cx| shell.move_editor_to(Target::Next, window, cx)),
    ),
    (
        "workbench.action.moveEditorToPreviousGroup",
        Command::Window(|shell, window, cx| shell.move_editor_to(Target::Previous, window, cx)),
    ),
    (
        "workbench.action.moveEditorToFirstGroup",
        Command::Window(|shell, window, cx| shell.move_editor_to(Target::First, window, cx)),
    ),
    (
        "workbench.action.moveEditorToLastGroup",
        Command::Window(|shell, window, cx| shell.move_editor_to(Target::Last, window, cx)),
    ),
    (
        "workbench.action.moveEditorToLeftGroup",
        Command::Window(|shell, window, cx| {
            shell.move_editor_to(Target::Side(Direction::Left), window, cx)
        }),
    ),
    (
        "workbench.action.moveEditorToRightGroup",
        Command::Window(|shell, window, cx| {
            shell.move_editor_to(Target::Side(Direction::Right), window, cx)
        }),
    ),
    (
        "workbench.action.moveEditorToAboveGroup",
        Command::Window(|shell, window, cx| {
            shell.move_editor_to(Target::Side(Direction::Up), window, cx)
        }),
    ),
    (
        "workbench.action.moveEditorToBelowGroup",
        Command::Window(|shell, window, cx| {
            shell.move_editor_to(Target::Side(Direction::Down), window, cx)
        }),
    ),
    (
        "workbench.action.moveActiveEditorGroupLeft",
        Command::Window(|shell, window, cx| shell.move_active_group(Direction::Left, window, cx)),
    ),
    (
        "workbench.action.moveActiveEditorGroupRight",
        Command::Window(|shell, window, cx| shell.move_active_group(Direction::Right, window, cx)),
    ),
    (
        "workbench.action.moveActiveEditorGroupUp",
        Command::Window(|shell, window, cx| shell.move_active_group(Direction::Up, window, cx)),
    ),
    (
        "workbench.action.moveActiveEditorGroupDown",
        Command::Window(|shell, window, cx| shell.move_active_group(Direction::Down, window, cx)),
    ),
    (
        "workbench.action.joinTwoGroups",
        Command::Window(Shell::join_two_groups),
    ),
    (
        "workbench.action.joinAllGroups",
        Command::Window(Shell::join_all_groups),
    ),
    (
        "workbench.action.evenEditorWidths",
        Command::Window(Shell::even_editor_widths),
    ),
    (
        "workbench.action.toggleEditorGroupLayout",
        Command::Window(Shell::toggle_editor_group_layout),
    ),
    (
        "workbench.action.toggleMaximizeEditorGroup",
        Command::Window(Shell::toggle_maximize_editor_group),
    ),
    (
        "workbench.action.closeWindow",
        Command::Window(Shell::close_window),
    ),
    // VS Code opens its own pages with these two. Here they open the files as well.
    (
        "workbench.action.openSettings",
        Command::Window(Shell::open_settings),
    ),
    (
        "workbench.action.openGlobalKeybindings",
        Command::Window(Shell::open_keybindings),
    ),
    (
        "workbench.action.openSettingsJson",
        Command::Window(Shell::open_settings),
    ),
    (
        "workbench.action.openGlobalKeybindingsFile",
        Command::Window(Shell::open_keybindings),
    ),
    // `workbench_layout.rs`.
    (
        "workbench.action.toggleSidebarVisibility",
        Command::Window(Shell::toggle_side_bar),
    ),
    (
        "workbench.files.action.focusOpenEditorsView",
        Command::Window(Shell::focus_open_editors_view),
    ),
    (
        "workbench.view.explorer",
        Command::Window(Shell::show_explorer),
    ),
    (
        "workbench.action.focusSideBar",
        Command::Window(Shell::focus_side_bar),
    ),
    // `search_view.rs`.
    ("workbench.view.search", Command::Window(Shell::show_search)),
    (
        "workbench.action.findInFiles",
        Command::Window(Shell::find_in_files),
    ),
    (
        "workbench.action.replaceInFiles",
        Command::Window(Shell::replace_in_files),
    ),
    (
        "toggleSearchCaseSensitive",
        Command::Window(Shell::toggle_search_case_sensitive),
    ),
    (
        "toggleSearchWholeWord",
        Command::Window(Shell::toggle_search_whole_word),
    ),
    (
        "toggleSearchRegex",
        Command::Window(Shell::toggle_search_regex),
    ),
    (
        "toggleSearchPreserveCase",
        Command::Window(Shell::toggle_search_preserve_case),
    ),
    (
        "workbench.action.search.toggleQueryDetails",
        Command::Window(Shell::toggle_query_details),
    ),
    (
        "closeReplaceInFilesWidget",
        Command::Window(Shell::close_replace_in_files),
    ),
    (
        "search.focus.nextInputBox",
        Command::Window(Shell::focus_next_search_input),
    ),
    (
        "search.focus.previousInputBox",
        Command::Window(Shell::focus_previous_search_input),
    ),
    (
        "history.showPrevious",
        Command::Window(Shell::show_previous_in_history),
    ),
    (
        "history.showNext",
        Command::Window(Shell::show_next_in_history),
    ),
    (
        "search.action.focusNextSearchResult",
        Command::Window(Shell::focus_next_search_result_command),
    ),
    (
        "search.action.focusPreviousSearchResult",
        Command::Window(Shell::focus_previous_search_result),
    ),
    (
        "search.action.collapseSearchResults",
        Command::Window(Shell::collapse_search_results),
    ),
    (
        "search.action.expandSearchResults",
        Command::Window(Shell::expand_search_results),
    ),
    (
        "search.action.viewAsTree",
        Command::Window(Shell::view_search_as_tree),
    ),
    (
        "search.action.viewAsList",
        Command::Window(Shell::view_search_as_list),
    ),
    (
        "search.action.refreshSearchResults",
        Command::Window(Shell::refresh_search_results),
    ),
    (
        "search.action.clearSearchResults",
        Command::Window(Shell::clear_search_results),
    ),
    (
        "search.action.focusSearchList",
        Command::Window(Shell::focus_search_list),
    ),
    (
        "search.action.openResult",
        Command::Window(Shell::open_search_result),
    ),
    (
        "search.action.openResultToSide",
        Command::Window(Shell::open_search_result_to_side),
    ),
    (
        "search.action.focusSearchFromResults",
        Command::Window(Shell::focus_search_from_results),
    ),
    (
        "search.action.remove",
        Command::Window(Shell::dismiss_search_result),
    ),
    (
        "search.action.replace",
        Command::Window(Shell::replace_search_result),
    ),
    (
        "search.action.replaceAllInFile",
        Command::Window(Shell::replace_search_result),
    ),
    (
        "search.action.replaceAllInFolder",
        Command::Window(Shell::replace_search_result),
    ),
    (
        "search.action.replaceAll",
        Command::Window(Shell::replace_all_search_results),
    ),
    (
        "search.action.openNewEditor",
        Command::Window(Shell::new_search_editor),
    ),
    (
        "search.action.openInEditor",
        Command::Window(Shell::open_search_in_editor),
    ),
    (
        "rerunSearchEditorSearch",
        Command::Window(Shell::rerun_search_editor_search),
    ),
    (
        "search.action.focusQueryEditorWidget",
        Command::Window(Shell::focus_query_editor_widget),
    ),
    (
        "toggleSearchEditorCaseSensitive",
        Command::Window(Shell::toggle_search_editor_case_sensitive),
    ),
    (
        "toggleSearchEditorWholeWord",
        Command::Window(Shell::toggle_search_editor_whole_word),
    ),
    (
        "toggleSearchEditorRegex",
        Command::Window(Shell::toggle_search_editor_regex),
    ),
    (
        "editor.action.revealDefinition",
        Command::Window(Shell::go_to_search_result),
    ),
    (
        "toggleSearchEditorContextLines",
        Command::Window(Shell::toggle_search_editor_context_lines),
    ),
    (
        "increaseSearchEditorContextLines",
        Command::Window(Shell::increase_search_editor_context_lines),
    ),
    (
        "decreaseSearchEditorContextLines",
        Command::Window(Shell::decrease_search_editor_context_lines),
    ),
    (
        "workbench.action.togglePanel",
        Command::Window(Shell::toggle_panel),
    ),
    (
        "workbench.action.closePanel",
        Command::Window(Shell::close_panel),
    ),
    (
        "workbench.action.toggleMaximizedPanel",
        Command::Window(Shell::toggle_maximized_panel),
    ),
    (
        "workbench.action.toggleCenteredLayout",
        Command::Window(Shell::toggle_centered_layout),
    ),
    (
        "workbench.action.toggleFullScreen",
        Command::Window(Shell::toggle_full_screen),
    ),
    (
        "workbench.action.toggleZenMode",
        Command::Window(Shell::toggle_zen_mode),
    ),
    (
        "workbench.action.exitZenMode",
        Command::Window(Shell::exit_zen_mode),
    ),
    (
        "workbench.action.positionPanelLeft",
        Command::Window(Shell::position_panel_left),
    ),
    (
        "workbench.action.positionPanelRight",
        Command::Window(Shell::position_panel_right),
    ),
    (
        "workbench.action.positionPanelBottom",
        Command::Window(Shell::position_panel_bottom),
    ),
    (
        "workbench.action.positionPanelTop",
        Command::Window(Shell::position_panel_top),
    ),
    (
        "workbench.action.toggleSidebarPosition",
        Command::Window(Shell::toggle_side_bar_position),
    ),
    (
        "workbench.action.toggleStatusbarVisibility",
        Command::Window(Shell::toggle_status_bar),
    ),
    // `notificationsCommands.ts`.
    (
        "notifications.showList",
        Command::Window(Shell::show_notifications),
    ),
    (
        "notifications.hideList",
        Command::Window(Shell::hide_notifications),
    ),
    (
        "notifications.toggleList",
        Command::Window(Shell::toggle_notifications),
    ),
    (
        "notifications.clearAll",
        Command::Window(Shell::clear_all_notifications),
    ),
    (
        "notifications.toggleDoNotDisturbMode",
        Command::Window(Shell::toggle_do_not_disturb),
    ),
    (
        "notifications.focusToasts",
        Command::Window(Shell::focus_toasts),
    ),
    (
        "notifications.hideToasts",
        Command::Window(Shell::hide_toasts),
    ),
    (
        "notifications.focusNextToast",
        Command::Window(Shell::focus_next_toast),
    ),
    (
        "notifications.focusPreviousToast",
        Command::Window(Shell::focus_previous_toast),
    ),
    (
        "notifications.focusFirstToast",
        Command::Window(Shell::focus_first_toast),
    ),
    (
        "notifications.focusLastToast",
        Command::Window(Shell::focus_last_toast),
    ),
    (
        "notification.expand",
        Command::Window(Shell::expand_notification),
    ),
    (
        "notification.collapse",
        Command::Window(Shell::collapse_notification),
    ),
    (
        "notification.toggle",
        Command::Window(Shell::toggle_notification),
    ),
    (
        "notification.clear",
        Command::Window(Shell::clear_notification),
    ),
    (
        "notification.acceptPrimaryAction",
        Command::Window(Shell::accept_notification_primary_action),
    ),
    (
        "workbench.action.setNotificationsPosition.bottomRight",
        Command::Window(Shell::notifications_bottom_right),
    ),
    (
        "workbench.action.setNotificationsPosition.bottomLeft",
        Command::Window(Shell::notifications_bottom_left),
    ),
    (
        "workbench.action.setNotificationsPosition.topRight",
        Command::Window(Shell::notifications_top_right),
    ),
    (
        "workbench.action.toggleActivityBarVisibility",
        Command::Window(Shell::toggle_activity_bar),
    ),
    // `previews.rs`.
    ("markdown.showPreview", Command::Window(Shell::show_preview)),
    (
        "markdown.showPreviewToSide",
        Command::Window(Shell::show_preview_to_side),
    ),
    (
        "markdown.showLockedPreviewToSide",
        Command::Window(Shell::show_locked_preview_to_side),
    ),
    (
        "markdown.reopenAsPreview",
        Command::Window(Shell::reopen_as_preview),
    ),
    (
        "markdown.reopenAsSource",
        Command::Window(Shell::reopen_as_source),
    ),
    (
        "markdown.togglePreview",
        Command::Window(Shell::toggle_preview),
    ),
    (
        "markdown.preview.refresh",
        Command::Window(Shell::refresh_previews),
    ),
    (
        "markdown.preview.toggleLock",
        Command::Window(Shell::toggle_preview_lock),
    ),
    ("markdown.showSource", Command::Window(Shell::show_source)),
    (
        "_markdown.copyImage",
        Command::Window(Shell::copy_preview_image),
    ),
    (
        "_markdown.openImage",
        Command::Window(Shell::open_preview_image),
    ),
    // `image_previews.rs`.
    ("imagePreview.zoomIn", Command::Window(Shell::zoom_in_image)),
    (
        "imagePreview.zoomOut",
        Command::Window(Shell::zoom_out_image),
    ),
    (
        "imagePreview.selectZoomLevel",
        Command::Window(Shell::select_image_zoom),
    ),
    ("imagePreview.copyImage", Command::Window(Shell::copy_image)),
    (
        "imagePreview.reopenAsText",
        Command::Window(Shell::reopen_image_as_text),
    ),
    (
        "imagePreview.reopenAsPreview",
        Command::Window(Shell::reopen_as_image),
    ),
    // `status_pickers.rs`.
    (
        "workbench.action.editor.changeEOL",
        Command::Window(Shell::change_eol),
    ),
    (
        "workbench.action.editor.changeEncoding",
        Command::Window(Shell::change_encoding),
    ),
    (
        "workbench.action.editor.changeLanguageMode",
        Command::Window(Shell::change_language),
    ),
    (
        "changeEditorIndentation",
        Command::Window(Shell::change_indentation),
    ),
    // `go_to_file.rs`.
    (
        "workbench.action.quickOpen",
        Command::Window(Shell::quick_open),
    ),
    // `quick_text_search.rs`.
    (
        "workbench.action.quickTextSearch",
        Command::Window(Shell::quick_text_search),
    ),
    // `goto_line.rs`.
    (
        "workbench.action.gotoLine",
        Command::Window(Shell::go_to_line),
    ),
    // `command_palette.rs`.
    (
        "workbench.action.showCommands",
        Command::Window(Shell::show_commands),
    ),
    (
        "workbench.action.clearCommandHistory",
        Command::Window(Shell::clear_command_history),
    ),
    // `open_recent.rs`.
    (
        "workbench.action.openRecent",
        Command::Window(Shell::open_recent),
    ),
    // `go_to_symbol.rs`.
    (
        "workbench.action.gotoSymbol",
        Command::Window(Shell::go_to_symbol),
    ),
];

/// The command with this id. The find commands are in `find_widget.rs`.
pub fn find(id: &str) -> Option<&'static Command> {
    COMMANDS
        .iter()
        .find(|(known, _)| *known == id)
        .map(|(_, command)| command)
}

impl EditorView {
    /// Runs a command. Returns false when it is not one for an editor.
    pub fn run(
        &mut self,
        id: &str,
        args: &Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.composing.is_some() {
            // Alt+F4 has to work always, as in every window.
            return id != "workbench.action.closeWindow";
        }
        if self.run_sticky(id, window, cx) || self.run_find(id, args, window, cx) {
            return true;
        }
        match find(id) {
            Some(Move(motion, select)) => {
                self.editor.move_cursors(*motion, *select);
                self.changed(Reveal::All, cx);
            }
            Some(ColumnSelect(motion)) => {
                self.editor.column_select(*motion);
                self.changed(Reveal::Last, cx);
            }
            Some(Edit(edit, reveal)) => {
                edit(&mut self.editor);
                self.changed(*reveal, cx);
            }
            Some(View(run)) => run(self, args, cx),
            Some(Command::Window(_)) | None => return false,
        }
        true
    }
}

impl Shell {
    /// Runs a command that needs no editor. Returns false when there is none with this id.
    pub fn run(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(Command::Window(run)) = find(id) else {
            return false;
        };
        run(self, window, cx);
        true
    }
}

/// `type`: types the `text` of its arguments. Enter is a line break.
fn type_text(view: &mut EditorView, args: &Value, cx: &mut Context<EditorView>) {
    if let Some(text) = args.get("text").and_then(Value::as_str) {
        view.editor.type_text(text);
        view.changed(Reveal::All, cx);
    }
}

/// `editor.action.selectHighlights`: with the keyboard in the find widget, its regular
/// expression decides.
fn select_highlights(view: &mut EditorView, _: &Value, cx: &mut Context<EditorView>) {
    let text_focused = view.focused();
    view.editor.select_highlights(text_focused);
    view.changed(Reveal::Nothing, cx);
}

/// `selectBrackets`, `true` unless it is `false`: whether the brackets are selected too.
fn select_to_bracket(view: &mut EditorView, args: &Value, cx: &mut Context<EditorView>) {
    let select_brackets = args.get("selectBrackets").and_then(Value::as_bool) != Some(false);
    view.editor.select_to_bracket(select_brackets);
    view.changed(Reveal::Primary, cx);
}

/// The arguments of `editor.fold` and `editor.unfold`: how many `levels`, the `direction` `up` or
/// `down`, and `selectionLines` from 0 in place of the cursors.
fn fold_args(args: &Value) -> (Option<usize>, Option<bool>, Option<Vec<usize>>) {
    let levels = args
        .get("levels")
        .and_then(Value::as_f64)
        .map(|levels| levels.max(1.0) as usize);
    let up = match args.get("direction").and_then(Value::as_str) {
        Some("up") => Some(true),
        Some("down") => Some(false),
        _ => None,
    };
    let lines = args
        .get("selectionLines")
        .and_then(Value::as_array)
        .map(|lines| {
            lines
                .iter()
                .filter_map(Value::as_f64)
                .map(|line| line.max(0.0) as usize + 1)
                .collect()
        });
    (levels, up, lines)
}

fn fold(view: &mut EditorView, args: &Value, cx: &mut Context<EditorView>) {
    let (levels, up, lines) = fold_args(args);
    view.editor.fold(levels, up, lines);
    view.changed(Reveal::LastInCenter, cx);
}

fn unfold(view: &mut EditorView, args: &Value, cx: &mut Context<EditorView>) {
    let (levels, up, lines) = fold_args(args);
    view.editor.unfold(levels, up == Some(true), lines);
    view.changed(Reveal::LastInCenter, cx);
}

fn copy(view: &mut EditorView, _: &Value, cx: &mut Context<EditorView>) {
    if let Some(clip) = view.editor.copy() {
        write_clip(clip, cx);
    }
}

fn cut(view: &mut EditorView, _: &Value, cx: &mut Context<EditorView>) {
    if let Some(clip) = view.editor.cut() {
        write_clip(clip, cx);
    }
    view.changed(Reveal::All, cx);
}

fn paste(view: &mut EditorView, _: &Value, cx: &mut Context<EditorView>) {
    let Some(item) = cx.read_from_clipboard() else {
        return;
    };
    let Some(text) = item.text() else { return };
    let metadata = item.metadata().map(String::as_str);
    view.editor.paste(&Clip::from_clipboard(text, metadata));
    view.changed(Reveal::All, cx);
}

fn write_clip(clip: Clip, cx: &mut App) {
    let metadata = clip.metadata();
    cx.write_to_clipboard(ClipboardItem::new_string_with_metadata(clip.text, metadata));
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::editor_view::tests::open;

    #[test]
    fn every_default_key_has_a_command() {
        for rule in settings::default_rules() {
            let id = rule.command.as_str();
            let find_command = crate::find_widget::FIND_COMMANDS
                .iter()
                .any(|(known, _)| *known == id);
            let sticky_command = crate::editor_sticky::STICKY_COMMANDS.contains(&id);
            let quick_command = crate::quick_pick::QUICK_INPUT_COMMANDS.contains(&id);
            let explorer_command = crate::explorer::EXPLORER_COMMANDS.contains(&id);
            assert!(
                find(id).is_some()
                    || find_command
                    || sticky_command
                    || quick_command
                    || explorer_command,
                "{id}"
            );
        }
        assert!(find("cursorNowhere").is_none());
    }

    #[test]
    fn every_id_is_there_once() {
        let find_ids = crate::find_widget::FIND_COMMANDS.iter().map(|(id, _)| *id);
        let sticky_ids = crate::editor_sticky::STICKY_COMMANDS;
        let mut ids: Vec<&str> = COMMANDS
            .iter()
            .map(|(id, _)| *id)
            .chain(find_ids)
            .chain(sticky_ids)
            .collect();
        let count = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), count);
    }

    fn text(view: &gpui::Entity<EditorView>, cx: &mut gpui::VisualTestContext) -> String {
        cx.update(|_, cx| view.read(cx).editor.buffer().text())
    }

    #[gpui::test]
    fn keys_change_the_text(cx: &mut TestAppContext) {
        let (view, cx) = open("if x {é🐶}", cx);
        cx.simulate_keystrokes("end left enter left left left enter tab");
        assert_eq!(text(&view, cx), "if x {\n    é🐶\n}");
        cx.simulate_keystrokes("ctrl-a backspace");
        assert_eq!(text(&view, cx), "");
        cx.simulate_keystrokes("ctrl-z");
        assert_eq!(text(&view, cx), "if x {\n    é🐶\n}");
        cx.simulate_keystrokes("ctrl-home ctrl-] ctrl-] ctrl-[");
        assert_eq!(text(&view, cx), "    if x {\n    é🐶\n}");
    }

    #[gpui::test]
    fn the_clipboard_remembers_whole_lines_and_pieces(cx: &mut TestAppContext) {
        let (view, cx) = open("one\ntwo\n", cx);
        cx.simulate_keystrokes("ctrl-c down ctrl-v");
        assert_eq!(text(&view, cx), "one\none\ntwo\n");
        cx.simulate_keystrokes("ctrl-home ctrl-alt-down shift-end ctrl-x");
        assert_eq!(text(&view, cx), "\n\ntwo\n");
        cx.simulate_keystrokes("ctrl-v");
        assert_eq!(text(&view, cx), "one\none\ntwo\n");
        // Text from another program has no metadata.
        cx.write_to_clipboard(ClipboardItem::new_string("x\r\n".into()));
        cx.simulate_keystrokes("escape ctrl-home ctrl-v");
        assert_eq!(text(&view, cx), "x\none\none\ntwo\n");
    }

    #[gpui::test]
    fn escape_first_removes_the_other_cursors(cx: &mut TestAppContext) {
        let (view, cx) = open("ab ab", cx);
        cx.simulate_keystrokes("ctrl-d ctrl-d escape");
        let selections =
            |cx: &mut gpui::VisualTestContext| cx.update(|_, cx| view.read(cx).editor.selections());
        assert_eq!(selections(cx).len(), 1);
        assert!(!selections(cx)[0].range().is_empty());
        cx.simulate_keystrokes("escape");
        assert!(selections(cx)[0].range().is_empty());
    }

    #[gpui::test]
    fn scrolling_leaves_the_cursor(cx: &mut TestAppContext) {
        let (view, cx) = open(&"x\n".repeat(1000), cx);
        let mut top = |keys: &str| {
            cx.simulate_keystrokes(keys);
            cx.update(|_, cx| {
                let view = view.read(cx);
                assert_eq!(view.editor.primary().head.line, 1);
                view.scroll.top()
            })
        };
        assert_eq!(top("ctrl-down ctrl-down"), 2.0 * 19.0);
        // 25 whole lines fit, and two of them stay.
        assert_eq!(top("alt-pagedown"), 25.0 * 19.0);
        assert_eq!(top("ctrl-up alt-pageup"), 19.0);
        assert_eq!(top("ctrl-up ctrl-up"), 0.0);
    }
}
