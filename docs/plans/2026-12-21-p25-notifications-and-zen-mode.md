# P25 Notifications and Zen Mode Implementation Plan

> **To execute:** use the `executing-plans` skill. Steps use `- [ ]` for tracking.

**Goal:** VS Code's notifications and zen mode: toasts that hide, stack and move as VS Code's do; the notification center with the status bar's bell; Do Not Disturb; progress in a notification; every message VS Code shows as a notification shown as one, with VS Code's buttons; and zen mode with every `zenMode.*` setting, with Toggle Centered Layout and Toggle Full Screen on their own.

**Architecture:** `ui/src/notifications/model.rs` is VS Code's `NotificationsModel` without its events: the shell takes what changed as `Change`s. `notifications.rs` is the `Notifications` entity each window has (`Shell.notifications`), which draws the toasts (`toasts.rs`) and the center (`center.rs`) from the same rows (`row.rs`), takes the keyboard (`keyboard.rs`) and keeps Do Not Disturb (`do_not_disturb.rs`). A button's action is a closure on the `Shell`, run through `NotificationsEvent::Run`. `Shell::notify` shows one from the shell; `notifications::show` and `show_in` from an async task or from another entity. The centered layout (`editors/centered.rs`) lays the editor grid out between two margins with sashes; `full_screen.rs` and `zen_mode.rs` are the shell's commands. What is kept: Do Not Disturb for every window (`StateStore`, as VS Code's application storage), the centered layout and zen mode in `LayoutState`.

**Tech stack:** Rust 1.100.1, edition 2024, GPUI 0.3.0. No new crates. VS Code's source 1.150.0 is in `.opensrc/vscode` (gitignored).

**Design source:** `docs/design/XSCode design document.md`: the P25 row ("Notification toasts and center, zen mode" / "Both behave as in VS Code").

**This plan is a hypothesis.** It was built and tested headless, not tried in the app (see the decisions). Task 13 compares it with VS Code, and where the app and VS Code differ, VS Code is right and the plan is wrong: fix the code, and note the change under "Changes made while building".

## Decisions made while planning

| Question | Answer |
| --- | --- |
| **How this plan was made** | The user chose P22's to P24's way: built and tested on `wip/p25-plan`, a test commit and an implementation commit per task, the blocks generated from those commits. Nothing was launched while it was written: GPUI's headless test windows only. The last task compares it with VS Code in the app. |
| **Which messages become notifications** | The user chose all of VS Code's: every message VS Code shows as a notification is one here, with VS Code's buttons (save errors, the settings file that cannot be written, the explorer's failed create, rename, paste, move and undo, the search view's undo that cannot be done). What VS Code asks modally stays a dialog: every confirmation, "Could not open", Save as UTF-8 and Save Anyway. |
| **Problems VS Code shows elsewhere** | A problem in `settings.json` or `keybindings.json`, or a theme that cannot be read, VS Code shows in the Problems view or the log, which this app does not have yet. Here it is an error notification, "There is a problem in '{name}': {problem}", the nearest thing that does not stop the user. |
| **The center** | The user chose it with Do Not Disturb: toasts, the center, the bell in the status bar, Do Not Disturb and progress in a notification. No per-source filters: there are no extensions. |
| **Zen mode** | The user chose all of it: every `zenMode.*` setting, `fullScreen` included, with `workbench.action.toggleCenteredLayout` and `toggleFullScreen` as commands of their own. |
| **Keys** | Each task adds the keys of the commands it adds, as VS Code 1.150.0 binds them on Windows. `notifications.hideToasts` (Escape) goes before `quickInput.hide`, and `workbench.action.exitZenMode` (Escape Escape) first of all, for their weights. |
| **Timing** | GPUI's test windows have no frame loop, so a test that waits for an animation draws a frame (`window.simulate_next_frame(cx)`), and a toast's timers start only when the window is active, as VS Code's do; test windows start inactive and are activated. |

## VS Code tests ported

From VS Code 1.150.0: `notifications.test.ts` (the model: `NotificationViewItem` and `NotificationsModel`, in `ui/src/notifications/model.rs`). Not ported: `notificationsList` and `notificationsToasts` have no unit tests in VS Code; the layout's zen mode and centered layout are tested through the DOM there (`layout.test.ts` covers neither). Their behaviour is tested through the shell here.

## Global Constraints

- Rust `1.100.1`, edition 2024, GPUI `0.3.0`. Do not change the pins.
- Only `ui` depends on GPUI. `settings`, `state` and the other crates stay UI-free and build on Linux (`scripts/check-gpui-boundary.ps1`).
- Workspace lints apply: no `unsafe`, `dbg!`, `todo!` or `unimplemented!`. Clippy runs with `-D warnings`.
- Licences: `cargo deny check bans licenses sources` must pass. Ported code keeps its source and licence in its module docs: VS Code "(MIT, Copyright (c) Microsoft Corporation)", naming the file it follows.
- Every color the UI draws comes from `crates/ui/src/colors.rs`. A missing color is added there, with VS Code's default added to `crates/theme/src/defaults.rs` as `[dark, light, hcDark, hcLight]`.
- Every icon is a Lucide icon (`crates/ui/src/icons.rs`, ISC, from `lucide-static` 1.94.0). No codicons. Where VS Code's codicon has no Lucide twin (`bell-slash-dot`), take the nearest (`bell-off`).
- No test or check drives the user's mouse or keyboard (`SetCursorPos`, `mouse_event`, `keybd_event`, `SendInput`, `SetForegroundWindow`). Use GPUI's test window.
- In a GPUI test: a mouse move outside the window is not delivered; two `StateStore::open` of one folder fail with `DatabaseAlreadyOpen`, so a test that opens a second window closes the first (`close_window`) or shares its store.
- After changing `default_keybindings.json`, `touch` it before running tests if the target directory is shared: a stale build of the `settings` crate can keep the old keys.
- Source files are LF. Use the Write tool, not `Set-Content`.
- Blocks marked `diff` are Git patches against the state after the previous step. Save one outside the repo and run `git apply <file>`, or make the same change by hand. A new file's Step 1 gives only its tests; Step 3 gives the rest.
- Run `cargo fmt --all` before every commit.
- Commits follow Conventional Commits, with no attribution or co-author trailers of any kind, as in the existing history.
- `origin` is public. Screenshots and anything measured stay in `D:\bench`. P25 is not the last phase of M3, so there is no benchmark run.
- Every window a check opens goes on the laptop screen (the leftmost), with no visible console window.
- Commands are PowerShell 7 from `D:\dev\xscode`, in the Visual Studio dev shell (`docs/reference/dev-environment.md`).
- Ask the user before merging the PR. After it merges, delete its branch locally and on `origin`, with `wip/p25-plan`, and prune.

## Starting state (checked 2026-12-22)

| Need | State |
| --- | --- |
| `main` | At `989e2ad` (P24). Work on `feat/p25-notifications-and-zen-mode`. |
| `crates/settings` | No `workbench.notifications.*`, `zenMode.*` or `workbench.editor.centeredLayout*` settings. |
| `crates/state` | `LayoutState` keeps neither the centered layout nor zen mode; nothing keeps Do Not Disturb. |
| `crates/ui` | No notifications: messages are dialogs (`window.prompt`), and a failed save is an item in the status bar. No centered layout, full screen or zen mode commands. |
| This plan | Its code was built and tested on a scratch branch (`wip/p25-plan`), a test commit and an implementation commit per task, and the blocks below were generated from those commits. Each Step 2 gives what the run of that task's test commit said. At the last commit 730 `ui` tests and the rest of the workspace's passed except `backend --test watch excluded_paths_are_not_reported`, which fails on `main` too; clippy, `cargo fmt --check`, `cargo deny` and the GPUI boundary check were clean. Not tried in the app: see Task 13. |

## File Map

| File | Responsibility |
| --- | --- |
| `crates/settings/src/workbench.rs`, `editors.rs`, `zen_mode.rs` (new), `values.rs`, `lib.rs` | `workbench.notifications.position` and `showInTitleBar`; `workbench.editor.centeredLayoutAutoResize` and `centeredLayoutFixedWidth`; `zenMode.*` |
| `crates/state/src/layout.rs`, `store.rs`, `lib.rs` | The centered layout's state and zen mode's exit info in `LayoutState`; Do Not Disturb for every window |
| `crates/ui/src/notifications/model.rs` (new) | VS Code's `NotificationsModel`: items, actions, progress, filters, what changed |
| `crates/ui/src/notifications.rs` (new) | The `Notifications` entity, its events, `show`, `show_in` and `error` |
| `crates/ui/src/notifications/row.rs`, `toasts.rs`, `center.rs` (new) | A notification's row; the toasts with their timers, limits and positions; the center and the bell |
| `crates/ui/src/notifications/keyboard.rs`, `do_not_disturb.rs`, `testing.rs` (new) | The keyboard in toasts and the center; Do Not Disturb; test helpers (`listed`, `press`) |
| `crates/ui/src/files.rs`, `files/outside.rs`, `files/auto_save.rs`, `files/encoding_picker.rs`, `status_bar.rs` | Save errors as notifications, with Overwrite, Retry, Save As... and Revert |
| `crates/ui/src/user_files.rs`, `explorer/edit.rs`, `explorer/dnd.rs`, `explorer/operations.rs`, `explorer/undo.rs`, `search_view/replace.rs` | The other messages as notifications |
| `crates/ui/src/editors/centered.rs` (new), `editors/area.rs`, `editors/grid.rs`, `editors/part.rs` | The centered layout: the split, its sashes, the grid laid out between the margins |
| `crates/ui/src/full_screen.rs` (new), `title_bar.rs` | Toggle Full Screen; the title bar in full screen |
| `crates/ui/src/zen_mode.rs` (new), `workbench_layout.rs`, `workspace.rs`, `editors/menu.rs` | Zen mode: entering, leaving, its settings, restoring it at start |
| `crates/ui/src/shell.rs`, `commands.rs`, `command_palette.rs`, `context_menu.rs`, `crates/settings/src/default_keybindings.json` | The shell's fields and key context, the commands, their titles and keys |
| `crates/theme/src/defaults.rs`, `crates/ui/src/colors.rs`, `icons.rs` | `notifications*`, `notificationToast.border`, `notificationsErrorIcon.foreground` and the others, `button.*`, `editorPane.background`, `editorGroup.border`; Lucide's `info`, `triangle-alert`, `circle-x`, `chevron-up`, `bell`, `bell-dot`, `bell-off`, `arrow-left-right` |

---

### Task 1: Notifications are kept as VS Code's model keeps them

Commits on `wip/p25-plan`: `0e1fb08` (test(ui): notifications are kept as VS Code's model keeps them) and `b6f5723` (feat(ui): notifications are kept as VS Code's model keeps them).

**Files:**
- Create: `crates/ui/src/notifications.rs`, `crates/ui/src/notifications/model.rs`
- Modify: `crates/ui/src/lib.rs`
- Test: `crates/ui/src/lib.rs`, `crates/ui/src/notifications.rs`, `crates/ui/src/notifications/model.rs`

**Interfaces:**
- Consumes: nothing from earlier tasks; `gpui::SharedString` and `std::rc::Rc`.
- Produces: in `crates/ui/src/notifications.rs`: `mod model`; in `crates/ui/src/notifications/model.rs`: `enum Severity`, `enum Priority`, `struct Text`, `struct Link`, `struct Message`, `struct Action` (`Action::new(id, label, run)`, `label()`), `struct Actions` (`primary`, `secondary`), `enum Source`, `struct Notification` (`new()`, `with_id()`, `with_actions()`, `with_priority()`, `with_source()`, `with_progress()`, `sticky()`), `enum ProgressStart`, `struct ProgressState`, `struct ItemId`, `struct Item` (`expand()`, `collapse()`, `collapse_quietly()`, `toggle()`, `expanded()`, `can_collapse()`, `has_progress()`, `has_active_progress()`, `update_message()`, `update_severity()`, `update_actions()`, `update_visibility()`, `progress_infinite()`, `progress_total()`, `progress_worked()`, `progress_done()`, `equals()`, `source_label()`), `enum Filter`, `struct Filters`, `struct Model` (`add()`, `get()`, `close()`, `notifications()`, `set_filters()`, `filters()`, `take_changes()`, `start_progress()`), `struct Change`, `enum ChangeKind`, `enum ContentChange`, `type Run`.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/ui/src/lib.rs b/crates/ui/src/lib.rs
index 2f6d6d6..4beef63 100644
--- a/crates/ui/src/lib.rs
+++ b/crates/ui/src/lib.rs
@@ -26,6 +26,7 @@ mod goto_line;
 mod icons;
 mod keymap;
 mod layout;
+mod notifications;
 mod open_recent;
 mod panel;
 mod parts;
diff --git a/crates/ui/src/notifications.rs b/crates/ui/src/notifications.rs
new file mode 100644
index 0000000..30ab573
--- /dev/null
+++ b/crates/ui/src/notifications.rs
@@ -0,0 +1,5 @@
+//! Notifications: VS Code 1.150.0's `workbench/browser/parts/notifications/` (MIT, Copyright (c)
+//! Microsoft Corporation). [`model::Model`] keeps them, newest first, as `NotificationsModel`
+//! does.
+
+pub mod model;
diff --git a/crates/ui/src/notifications/model.rs b/crates/ui/src/notifications/model.rs
new file mode 100644
index 0000000..8079073
--- /dev/null
+++ b/crates/ui/src/notifications/model.rs
@@ -0,0 +1,459 @@
+//! The notifications of a window and what can happen to them, as VS Code 1.150.0's
+//! `workbench/common/notifications.ts` keeps them (`NotificationsModel`, `NotificationViewItem`,
+//! `NotificationViewItemProgress`; MIT, Copyright (c) Microsoft Corporation). The newest is
+//! first. A notification equal to one that is shown takes its place. What changed is kept as
+//! [`Change`]s, which the toasts, the center and the status bar take, in place of VS Code's
+//! events. A message is plain text with links only where the caller made them: VS Code no longer
+//! reads Markdown links in a message, except from extensions, which this app does not have yet.
+
+#[cfg(test)]
+mod tests {
+    use super::*;
+
+    fn noop() -> Action {
+        Action::new("id", "label", |_, _| {})
+    }
+
+    fn info(message: impl Into<Text>) -> Notification {
+        Notification::new(Severity::Info, message)
+    }
+
+    fn error(message: impl Into<Text>) -> Notification {
+        Notification::new(Severity::Error, message)
+    }
+
+    fn warning(message: impl Into<Text>) -> Notification {
+        Notification::new(Severity::Warning, message)
+    }
+
+    fn add(model: &mut Model, notification: Notification) -> ItemId {
+        model
+            .add(notification)
+            .expect("a notification with a message")
+    }
+
+    fn text(value: &str) -> Node {
+        Node::Text(value.to_owned())
+    }
+
+    fn link(label: &str, href: &str) -> Node {
+        Node::Link(Link {
+            label: label.to_owned(),
+            href: href.to_owned(),
+            title: None,
+        })
+    }
+
+    fn kinds(model: &mut Model) -> Vec<ChangeKind> {
+        model
+            .take_changes()
+            .into_iter()
+            .map(|change| change.kind)
+            .collect()
+    }
+
+    #[test]
+    fn strings_are_shown_as_they_are() {
+        let message = "README.md [Open](command:workbench.action.files.newUntitledFile \"Open README\") [Help](https://example.com) <b>text</b>";
+        for severity in [Severity::Info, Severity::Error, Severity::Warning] {
+            let item =
+                Item::create(Notification::new(severity, message), &Filters::default()).unwrap();
+            assert_eq!(item.message.raw, message);
+            assert_eq!(item.message.nodes, [text(message)]);
+        }
+    }
+
+    #[test]
+    fn links_made_by_the_caller_are_kept_and_text_like_a_link_is_not_read() {
+        let filename = "[Open](command:unexpected)";
+        let details = Link {
+            label: filename.to_owned(),
+            href: "command:showLogs?%5B%22file%22%5D".to_owned(),
+            title: Some("Show Logs".to_owned()),
+        };
+        let message = Text::concat([
+            Text::from("Cannot open "),
+            Text::from(filename),
+            Text::from(". "),
+            Text(vec![Node::Link(details.clone())]),
+        ]);
+        let mut model = Model::default();
+        let id = add(&mut model, error(message));
+        let item = model.get(id).unwrap();
+        assert_eq!(
+            item.message.raw,
+            format!("Cannot open {filename}. {filename}")
+        );
+        assert_eq!(
+            item.message.nodes,
+            [
+                text(&format!("Cannot open {filename}. ")),
+                Node::Link(details)
+            ]
+        );
+    }
+
+    #[test]
+    fn plain_text_in_place_of_a_link_with_the_same_label_changes_the_message() {
+        let mut model = Model::default();
+        let id = add(
+            &mut model,
+            info(Text::link("Details", "command:showDetails")),
+        );
+        model.take_changes();
+        model.update_message(id, "Details");
+        model.update_message(id, "Details");
+        assert_eq!(model.get(id).unwrap().message.nodes, [text("Details")]);
+        assert_eq!(
+            kinds(&mut model),
+            [ChangeKind::Content(ContentChange::Message)]
+        );
+    }
+
+    #[test]
+    fn a_link_to_somewhere_else_changes_the_message() {
+        let mut model = Model::default();
+        let id = add(&mut model, info(Text::link("Details", "command:first")));
+        model.take_changes();
+        model.update_message(id, Text::link("Details", "command:second"));
+        model.update_message(id, Text::link("Details", "command:second"));
+        assert_eq!(
+            model.get(id).unwrap().message.nodes,
+            [link("Details", "command:second")]
+        );
+        assert_eq!(
+            kinds(&mut model),
+            [ChangeKind::Content(ContentChange::Message)]
+        );
+    }
+
+    #[test]
+    fn text_and_links_with_the_same_label_are_not_the_same() {
+        let literal = Item::create(info("Details"), &Filters::default()).unwrap();
+        let first = Item::create(
+            info(Text::link("Details", "command:first")),
+            &Filters::default(),
+        )
+        .unwrap();
+        let duplicate = Item::create(
+            info(Text::link("Details", "command:first")),
+            &Filters::default(),
+        )
+        .unwrap();
+        let second = Item::create(
+            info(Text::link("Details", "command:second")),
+            &Filters::default(),
+        )
+        .unwrap();
+        assert!(!literal.equals(&first));
+        assert!(!first.equals(&second));
+        assert!(first.equals(&duplicate));
+    }
+
+    #[test]
+    fn a_message_is_one_line_of_at_most_1000_characters_and_keeps_its_text() {
+        let message = format!("  line one\r\nline two\rline three\n{}", "x".repeat(1000));
+        let item = Item::create(info(message.as_str()), &Filters::default()).unwrap();
+        let shown: String = message.chars().take(1000).collect();
+        let shown = shown.replace("\r\n", " ").replace(['\r', '\n'], " ");
+        assert_eq!(item.message.raw, message);
+        assert_eq!(
+            item.message.to_string(),
+            format!("{}...", shown.trim_start())
+        );
+    }
+
+    #[test]
+    fn a_long_message_cuts_a_links_label_and_keeps_where_it_goes() {
+        let href = format!("command:showLogs?{}", "x".repeat(1100));
+        let message = Text::concat([Text::from("x".repeat(999)), Text::link("Details", &href)]);
+        let item = Item::create(info(message), &Filters::default()).unwrap();
+        assert_eq!(
+            item.message.nodes,
+            [text(&"x".repeat(999)), link("D", &href), text("...")]
+        );
+    }
+
+    #[test]
+    fn items() {
+        let filters = Filters::default();
+        let create = |notification| Item::create(notification, &filters).unwrap();
+        // Without a message there is nothing to show.
+        assert!(Item::create(error(""), &filters).is_none());
+
+        // The same.
+        let item1 = create(error("Error Message"));
+        let item2 = create(error("Error Message"));
+        let item3 = create(info("Info Message"));
+        let item4 = create(error("Error Message").with_source(Source::label("Source")));
+        let item5 = create(error("Error Message").with_actions(Actions::primary(vec![noop()])));
+        let item6 = create(
+            error("Error Message")
+                .with_actions(Actions::primary(vec![noop()]))
+                .with_progress(ProgressStart::Infinite),
+        );
+        for item in [&item1, &item2, &item3, &item4, &item5] {
+            assert!(item.equals(item));
+        }
+        assert!(item1.equals(&item2));
+        assert!(!item1.equals(&item3));
+        assert!(!item1.equals(&item4));
+        assert!(!item1.equals(&item5));
+        let same1 = create(info("Info Message").with_id("same"));
+        let same2 = create(error("Error Message").with_id("same"));
+        assert!(same1.equals(&same2));
+        assert!(!same1.equals(&item3));
+
+        // Progress.
+        assert!(!item1.has_progress());
+        assert!(!item1.has_active_progress());
+        assert!(item6.has_progress());
+        assert!(item6.has_active_progress());
+
+        // With buttons it shows them, and does not collapse.
+        assert!(!item5.can_collapse());
+        assert!(item5.expanded());
+    }
+
+    #[test]
+    fn what_changes_in_an_item() {
+        let mut model = Model::default();
+        let id = add(&mut model, error("Error Message"));
+        model.take_changes();
+
+        // Expanded and collapsed once each.
+        model.expand(id);
+        model.expand(id);
+        model.collapse(id);
+        model.collapse(id);
+        assert_eq!(
+            kinds(&mut model),
+            [ChangeKind::ExpandCollapse, ChangeKind::ExpandCollapse]
+        );
+
+        model.start_progress(id, ProgressStart::Infinite);
+        model.progress_done(id);
+        assert_eq!(
+            kinds(&mut model),
+            [
+                ChangeKind::Content(ContentChange::Progress {
+                    active_changed: true
+                }),
+                ChangeKind::Content(ContentChange::Progress {
+                    active_changed: true
+                })
+            ]
+        );
+
+        model.update_message(id, "message update");
+        model.update_severity(id, Severity::Warning);
+        model.update_actions(
+            id,
+            Actions::primary(vec![Action::new("id2", "label", |_, _| {})]),
+        );
+        assert_eq!(
+            kinds(&mut model),
+            [
+                ChangeKind::Content(ContentChange::Message),
+                ChangeKind::Content(ContentChange::Severity),
+                ChangeKind::Content(ContentChange::Actions)
+            ]
+        );
+
+        // Visibility is not a change of the list: it says whether it changed.
+        assert!(model.update_visibility(id, true));
+        assert!(model.update_visibility(id, false));
+        assert!(!model.update_visibility(id, false));
+
+        model.close(id);
+        assert_eq!(kinds(&mut model), [ChangeKind::Remove]);
+        assert!(model.get(id).is_none());
+    }
+
+    #[test]
+    fn do_not_disturb_silences_what_is_not_an_error() {
+        let off = Filters::default();
+        let global = Filters {
+            global: Filter::Error,
+            sources: Default::default(),
+        };
+        let priority =
+            |notification, filters: &Filters| Item::create(notification, filters).unwrap().priority;
+        assert_eq!(priority(error("Error Message"), &off), Priority::Default);
+        assert_eq!(priority(error("Error Message"), &global), Priority::Default);
+        assert_eq!(
+            priority(warning("Error Message"), &global),
+            Priority::Silent
+        );
+
+        let mut by_source = Filters::default();
+        by_source
+            .sources
+            .insert("test.source".to_owned(), Filter::Error);
+        // A source by its label alone has no id to be filtered by.
+        let labeled = warning("Error Message").with_source(Source::label("test.source"));
+        assert_eq!(priority(labeled, &by_source), Priority::Default);
+        let named = warning("Error Message").with_source(Source::named("test.source", "foo"));
+        assert_eq!(priority(named, &by_source), Priority::Silent);
+        let other = warning("Error Message").with_source(Source::named("test.source2", "foo"));
+        assert_eq!(priority(other, &by_source), Priority::Default);
+    }
+
+    #[test]
+    fn progress_is_active_from_its_start_until_it_is_done() {
+        let mut model = Model::default();
+        let id = add(&mut model, info("Progress"));
+        model.take_changes();
+        let state = |model: &mut Model| {
+            let active_changed =
+                model
+                    .take_changes()
+                    .into_iter()
+                    .find_map(|change| match change.kind {
+                        ChangeKind::Content(ContentChange::Progress { active_changed }) => {
+                            Some(active_changed)
+                        }
+                        _ => None,
+                    });
+            let item = model.get(id).unwrap();
+            (
+                item.has_progress(),
+                item.has_active_progress(),
+                item.sticky(),
+                active_changed,
+            )
+        };
+        assert_eq!(state(&mut model), (false, false, false, None));
+        model.start_progress(id, ProgressStart::None);
+        assert_eq!(state(&mut model), (true, false, false, None));
+        model.progress_infinite(id);
+        assert_eq!(state(&mut model), (true, true, true, Some(true)));
+        model.progress_total(id, 100);
+        assert_eq!(state(&mut model), (true, true, true, Some(false)));
+        model.progress_worked(id, 10);
+        assert_eq!(state(&mut model), (true, true, true, Some(false)));
+        model.progress_done(id);
+        assert_eq!(state(&mut model), (true, false, false, Some(true)));
+        model.progress_infinite(id);
+        assert_eq!(state(&mut model), (true, true, true, Some(true)));
+    }
+
+    #[test]
+    fn a_notification_with_progress_is_never_replaced() {
+        let mut model = Model::default();
+        let first = add(&mut model, info("Same message"));
+        model.start_progress(first, ProgressStart::Infinite);
+        model.progress_done(first);
+        let second = add(&mut model, info("Same message"));
+        assert_eq!(model.notifications().len(), 2);
+        assert!(model.get(first).is_some());
+        assert!(model.get(second).is_some());
+    }
+
+    #[test]
+    fn the_same_message_or_severity_again_is_no_change() {
+        let mut model = Model::default();
+        let id = add(&mut model, error("Error Message"));
+        model.take_changes();
+        model.update_message(id, "Error Message");
+        model.update_severity(id, Severity::Error);
+        assert!(model.take_changes().is_empty());
+    }
+
+    #[test]
+    fn the_model_adds_replaces_and_removes() {
+        let mut model = Model::default();
+        let last = |model: &mut Model| model.take_changes().pop().unwrap();
+
+        let item1 = add(
+            &mut model,
+            error("Error Message").with_actions(Actions::primary(vec![noop()])),
+        );
+        let change = last(&mut model);
+        assert_eq!((change.index, change.kind), (0, ChangeKind::Add));
+        assert_eq!(model.get(change.item).unwrap().severity, Severity::Error);
+        assert_eq!(
+            model.get(change.item).unwrap().message.to_string(),
+            "Error Message"
+        );
+
+        model.update_message(item1, "Different Error Message");
+        assert_eq!(
+            last(&mut model).kind,
+            ChangeKind::Content(ContentChange::Message)
+        );
+        model.update_severity(item1, Severity::Warning);
+        assert_eq!(
+            last(&mut model).kind,
+            ChangeKind::Content(ContentChange::Severity)
+        );
+        model.update_actions(item1, Actions::default());
+        assert_eq!(
+            last(&mut model).kind,
+            ChangeKind::Content(ContentChange::Actions)
+        );
+        model.start_progress(item1, ProgressStart::Infinite);
+        assert_eq!(
+            last(&mut model).kind,
+            ChangeKind::Content(ContentChange::Progress {
+                active_changed: true
+            })
+        );
+
+        let source = Source::label("Some Source");
+        let item2 = add(
+            &mut model,
+            warning("Warning Message").with_source(source.clone()),
+        );
+        let change = last(&mut model);
+        assert_eq!((change.index, change.kind), (0, ChangeKind::Add));
+        assert_eq!(change.item, item2);
+        let item3 = add(&mut model, info("Info Message"));
+        let change = last(&mut model);
+        assert_eq!(
+            (change.index, change.kind, change.item),
+            (0, ChangeKind::Add, item3)
+        );
+        assert_eq!(model.notifications().len(), 3);
+
+        // The oldest is last.
+        model.close(item1);
+        let change = last(&mut model);
+        assert_eq!(
+            (change.index, change.kind, change.item),
+            (2, ChangeKind::Remove, item1)
+        );
+        assert_eq!(model.notifications().len(), 2);
+
+        // The same again takes the place of the first: the first goes, the new one comes first.
+        let duplicate = add(&mut model, warning("Warning Message").with_source(source));
+        let changes = model.take_changes();
+        assert_eq!(model.notifications().len(), 2);
+        assert_eq!(
+            changes
+                .iter()
+                .map(|change| (change.index, change.kind, change.item))
+                .collect::<Vec<_>>(),
+            [
+                (1, ChangeKind::Remove, item2),
+                (0, ChangeKind::Add, duplicate)
+            ]
+        );
+
+        // Closing the one it replaced closes it.
+        model.close(item2);
+        let change = last(&mut model);
+        assert_eq!(
+            (change.index, change.kind, change.item),
+            (0, ChangeKind::Remove, duplicate)
+        );
+        assert_eq!(model.notifications().len(), 1);
+
+        model.expand(model.notifications()[0].id);
+        let change = last(&mut model);
+        assert_eq!(
+            (change.index, change.kind, change.item),
+            (0, ChangeKind::ExpandCollapse, item3)
+        );
+    }
+}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p ui --lib notifications::model`.
Expect: does not compile: "cannot find type `Action` in this scope", and the same for `Text`, `Notification` and `Severity`.

Commit the tests alone:

```text
test(ui): notifications are kept as VS Code's model keeps them
```

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/ui/src/lib.rs b/crates/ui/src/lib.rs
index 4beef63..cf3c3ca 100644
--- a/crates/ui/src/lib.rs
+++ b/crates/ui/src/lib.rs
@@ -26,6 +26,8 @@ mod goto_line;
 mod icons;
 mod keymap;
 mod layout;
+// The toasts and the center use the model from Task 4 of P25 on; until then it is only tested.
+#[allow(dead_code)]
 mod notifications;
 mod open_recent;
 mod panel;
diff --git a/crates/ui/src/notifications/model.rs b/crates/ui/src/notifications/model.rs
index 8079073..b0423fc 100644
--- a/crates/ui/src/notifications/model.rs
+++ b/crates/ui/src/notifications/model.rs
@@ -6,6 +6,809 @@
 //! events. A message is plain text with links only where the caller made them: VS Code no longer
 //! reads Markdown links in a message, except from extensions, which this app does not have yet.
 
+use std::collections::HashMap;
+use std::fmt;
+use std::rc::Rc;
+
+use gpui::{App, Window};
+
+/// `NotificationViewItem.MAX_MESSAGE_LENGTH`, counted in characters (VS Code counts UTF-16 units).
+const MAX_MESSAGE_LENGTH: usize = 1000;
+
+/// How bad it is: VS Code's `Severity` without `Ignore`.
+#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
+pub enum Severity {
+    Info,
+    Warning,
+    Error,
+}
+
+/// `NotificationPriority`: whether a toast shows.
+#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
+pub enum Priority {
+    /// A toast shows.
+    #[default]
+    Default,
+    /// A toast shows unless it would cover the text being typed in.
+    Optional,
+    /// In the center only.
+    Silent,
+    /// A toast shows even in Do Not Disturb mode.
+    Urgent,
+}
+
+/// `NotificationsFilter`: `Error` lets only errors through, as Do Not Disturb mode.
+#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
+pub enum Filter {
+    #[default]
+    Off,
+    Error,
+}
+
+/// `INotificationsFilter`: for all notifications, and by the id of their source.
+#[derive(Debug, Clone, Default, PartialEq)]
+pub struct Filters {
+    pub global: Filter,
+    pub sources: HashMap<String, Filter>,
+}
+
+/// A part of a message: `LinkedTextNode`.
+#[derive(Debug, Clone, PartialEq, Eq)]
+pub enum Node {
+    Text(String),
+    Link(Link),
+}
+
+#[derive(Debug, Clone, PartialEq, Eq)]
+pub struct Link {
+    pub label: String,
+    /// `command:<id>` runs a command; anything else opens in the browser.
+    pub href: String,
+    pub title: Option<String>,
+}
+
+impl Node {
+    fn label(&self) -> &str {
+        match self {
+            Node::Text(text) => text,
+            Node::Link(link) => &link.label,
+        }
+    }
+}
+
+/// What a notification says, as given: `NotificationText`.
+#[derive(Debug, Clone, PartialEq, Eq, Default)]
+pub struct Text(pub Vec<Node>);
+
+impl Text {
+    pub fn link(label: &str, href: &str) -> Self {
+        Self(vec![Node::Link(Link {
+            label: label.to_owned(),
+            href: href.to_owned(),
+            title: None,
+        })])
+    }
+
+    pub fn concat(parts: impl IntoIterator<Item = Text>) -> Self {
+        Self(parts.into_iter().flat_map(|part| part.0).collect())
+    }
+}
+
+impl From<&str> for Text {
+    fn from(text: &str) -> Self {
+        Self(vec![Node::Text(text.to_owned())])
+    }
+}
+
+impl From<String> for Text {
+    fn from(text: String) -> Self {
+        Self(vec![Node::Text(text)])
+    }
+}
+
+/// What a notification says, as shown: `INotificationMessage`.
+#[derive(Debug, Clone, PartialEq, Eq)]
+pub struct Message {
+    /// All of it, as given.
+    pub raw: String,
+    /// On one line and at most 1000 characters, with "..." when cut.
+    pub nodes: Vec<Node>,
+}
+
+impl Message {
+    /// `parseNotificationMessage`. `None` for an empty message.
+    fn parse(text: Text) -> Option<Self> {
+        let raw: String = text.0.iter().map(Node::label).collect();
+        if raw.is_empty() {
+            return None;
+        }
+        Some(Self {
+            raw,
+            nodes: normalize(&text.0),
+        })
+    }
+}
+
+impl fmt::Display for Message {
+    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
+        for node in &self.nodes {
+            f.write_str(node.label())?;
+        }
+        Ok(())
+    }
+}
+
+/// `normalizeLinkedText`: line breaks become spaces, the text is cut after 1000 characters, and
+/// the ends are trimmed. Text next to text becomes one node.
+fn normalize(input: &[Node]) -> Vec<Node> {
+    let mut nodes: Vec<Node> = Vec::new();
+    let mut length = 0;
+    for node in input {
+        let label = node.label();
+        let value: String = label
+            .chars()
+            .take(MAX_MESSAGE_LENGTH.saturating_sub(length))
+            .collect();
+        let value = value.replace("\r\n", " ").replace(['\r', '\n'], " ");
+        if !value.is_empty() {
+            match (node, nodes.last_mut()) {
+                (Node::Text(_), Some(Node::Text(last))) => last.push_str(&value),
+                (Node::Text(_), _) => nodes.push(Node::Text(value)),
+                (Node::Link(link), _) => nodes.push(Node::Link(Link {
+                    label: value,
+                    ..link.clone()
+                })),
+            }
+        }
+        length += label.chars().count();
+        if length > MAX_MESSAGE_LENGTH {
+            nodes.push(Node::Text("...".to_owned()));
+            break;
+        }
+    }
+    if let Some(Node::Text(first)) = nodes.first_mut() {
+        *first = first.trim_start().to_owned();
+    }
+    if let Some(Node::Text(last)) = nodes.last_mut() {
+        *last = last.trim_end().to_owned();
+    }
+    nodes.retain(|node| node != &Node::Text(String::new()));
+    nodes
+}
+
+/// Where a notification comes from: a label, or `INotificationSource`, which can be filtered.
+#[derive(Debug, Clone, PartialEq, Eq)]
+pub enum Source {
+    Label(String),
+    Named { id: String, label: String },
+}
+
+impl Source {
+    pub fn label(label: &str) -> Self {
+        Source::Label(label.to_owned())
+    }
+
+    pub fn named(id: &str, label: &str) -> Self {
+        Source::Named {
+            id: id.to_owned(),
+            label: label.to_owned(),
+        }
+    }
+}
+
+/// What a button or a menu item of a notification does.
+pub type Run = Rc<dyn Fn(&mut Window, &mut App)>;
+
+/// A button, or an item of the notification's gear menu: VS Code's `IAction`, and
+/// `ChoiceAction`'s `keepOpen`.
+#[derive(Clone)]
+pub struct Action {
+    pub id: String,
+    pub label: String,
+    pub enabled: bool,
+    /// The notification stays after it runs.
+    pub keep_open: bool,
+    pub run: Run,
+}
+
+impl Action {
+    pub fn new(id: &str, label: &str, run: impl Fn(&mut Window, &mut App) + 'static) -> Self {
+        Self {
+            id: id.to_owned(),
+            label: label.to_owned(),
+            enabled: true,
+            keep_open: false,
+            run: Rc::new(run),
+        }
+    }
+
+    pub fn keep_open(mut self) -> Self {
+        self.keep_open = true;
+        self
+    }
+}
+
+impl fmt::Debug for Action {
+    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
+        f.debug_struct("Action")
+            .field("id", &self.id)
+            .field("label", &self.label)
+            .field("enabled", &self.enabled)
+            .field("keep_open", &self.keep_open)
+            .finish()
+    }
+}
+
+/// `INotificationActions`: buttons, and the items of the gear menu.
+#[derive(Debug, Clone, Default)]
+pub struct Actions {
+    pub primary: Vec<Action>,
+    pub secondary: Vec<Action>,
+}
+
+impl Actions {
+    pub fn primary(primary: Vec<Action>) -> Self {
+        Self {
+            primary,
+            secondary: Vec::new(),
+        }
+    }
+}
+
+/// The progress a notification starts with: `INotificationProgressProperties`.
+#[derive(Debug, Clone, Copy, PartialEq, Eq)]
+pub enum ProgressStart {
+    /// Progress that says nothing yet.
+    None,
+    Infinite,
+    Total {
+        total: u64,
+        worked: u64,
+    },
+}
+
+/// `INotificationViewItemProgressState`.
+#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
+pub struct ProgressState {
+    pub infinite: bool,
+    pub total: Option<u64>,
+    pub worked: Option<u64>,
+    pub done: bool,
+}
+
+/// What to show: VS Code's `INotification`.
+#[derive(Debug, Clone)]
+pub struct Notification {
+    /// Notifications with the same id are the same.
+    pub id: Option<String>,
+    pub severity: Severity,
+    pub message: Text,
+    pub source: Option<Source>,
+    pub actions: Option<Actions>,
+    pub progress: Option<ProgressStart>,
+    /// Stays until closed.
+    pub sticky: bool,
+    pub priority: Priority,
+}
+
+impl Notification {
+    pub fn new(severity: Severity, message: impl Into<Text>) -> Self {
+        Self {
+            id: None,
+            severity,
+            message: message.into(),
+            source: None,
+            actions: None,
+            progress: None,
+            sticky: false,
+            priority: Priority::Default,
+        }
+    }
+
+    pub fn with_id(mut self, id: &str) -> Self {
+        self.id = Some(id.to_owned());
+        self
+    }
+
+    pub fn with_source(mut self, source: Source) -> Self {
+        self.source = Some(source);
+        self
+    }
+
+    pub fn with_actions(mut self, actions: Actions) -> Self {
+        self.actions = Some(actions);
+        self
+    }
+
+    pub fn with_progress(mut self, progress: ProgressStart) -> Self {
+        self.progress = Some(progress);
+        self
+    }
+
+    pub fn sticky(mut self) -> Self {
+        self.sticky = true;
+        self
+    }
+
+    pub fn with_priority(mut self, priority: Priority) -> Self {
+        self.priority = priority;
+        self
+    }
+}
+
+/// Which notification: stays the same while it is shown.
+#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
+pub struct ItemId(pub u64);
+
+/// A notification as it is shown: `NotificationViewItem`.
+#[derive(Debug, Clone)]
+pub struct Item {
+    pub id: ItemId,
+    /// The caller's id, which makes notifications the same.
+    pub key: Option<String>,
+    pub severity: Severity,
+    sticky: bool,
+    pub priority: Priority,
+    pub message: Message,
+    pub source: Option<Source>,
+    pub actions: Actions,
+    progress: Option<ProgressState>,
+    /// Whether the progress was active at the last change, for `activeProgressChanged`.
+    was_active: bool,
+    expanded: bool,
+    /// Shown in a toast or in the center.
+    pub visible: bool,
+}
+
+impl Item {
+    /// `NotificationViewItem.create`: `None` without a message. The filters make what is not an
+    /// error silent.
+    pub fn create(notification: Notification, filters: &Filters) -> Option<Self> {
+        let message = Message::parse(notification.message)?;
+        let severity = notification.severity;
+        let mut priority = notification.priority;
+        if matches!(priority, Priority::Default | Priority::Optional) && severity != Severity::Error
+        {
+            let source_filter = match &notification.source {
+                Some(Source::Named { id, .. }) => filters.sources.get(id).copied(),
+                _ => None,
+            };
+            if filters.global == Filter::Error || source_filter == Some(Filter::Error) {
+                priority = Priority::Silent;
+            }
+        }
+        let mut item = Self {
+            id: ItemId(0),
+            key: notification.id,
+            severity,
+            sticky: notification.sticky,
+            priority,
+            message,
+            source: notification.source,
+            actions: Actions::default(),
+            progress: None,
+            was_active: false,
+            expanded: false,
+            visible: false,
+        };
+        if let Some(progress) = notification.progress {
+            item.start(progress);
+        }
+        item.set_actions(notification.actions.unwrap_or_default());
+        Some(item)
+    }
+
+    fn set_actions(&mut self, actions: Actions) {
+        self.expanded = !actions.primary.is_empty();
+        self.actions = actions;
+    }
+
+    fn start(&mut self, progress: ProgressStart) {
+        self.progress.get_or_insert_with(ProgressState::default);
+        match progress {
+            ProgressStart::None => {}
+            ProgressStart::Infinite => {
+                self.change_progress(|state| {
+                    if state.infinite {
+                        return false;
+                    }
+                    *state = ProgressState {
+                        infinite: true,
+                        ..ProgressState::default()
+                    };
+                    true
+                });
+            }
+            ProgressStart::Total { total, worked } => {
+                self.change_progress(|state| set_total(state, total));
+                if worked > 0 {
+                    self.change_progress(|state| add_worked(state, worked));
+                }
+            }
+        }
+    }
+
+    /// Changes the progress; `Some(whether it became active or stopped)` when it changed.
+    fn change_progress(&mut self, change: impl FnOnce(&mut ProgressState) -> bool) -> Option<bool> {
+        let state = self.progress.get_or_insert_with(ProgressState::default);
+        if !change(state) {
+            return None;
+        }
+        let active = self.has_active_progress();
+        let changed = active != self.was_active;
+        self.was_active = active;
+        Some(changed)
+    }
+
+    fn has_actions(&self) -> bool {
+        !self.actions.primary.is_empty()
+    }
+
+    /// Without buttons the message can be expanded to show its source, or all of it.
+    pub fn can_collapse(&self) -> bool {
+        !self.has_actions()
+    }
+
+    pub fn expanded(&self) -> bool {
+        self.expanded
+    }
+
+    /// Stays until closed: when asked to, an error with buttons, an expanded notification
+    /// without them, and while its progress runs.
+    pub fn sticky(&self) -> bool {
+        self.sticky
+            || (self.has_actions() && self.severity == Severity::Error)
+            || (!self.has_actions() && self.expanded)
+            || self.has_active_progress()
+    }
+
+    pub fn has_progress(&self) -> bool {
+        self.progress.is_some()
+    }
+
+    pub fn has_active_progress(&self) -> bool {
+        self.progress.is_some_and(|state| {
+            !state.done && (state.infinite || state.total.is_some() || state.worked.is_some())
+        })
+    }
+
+    pub fn progress(&self) -> Option<ProgressState> {
+        self.progress
+    }
+
+    pub fn source_label(&self) -> Option<&str> {
+        match &self.source {
+            Some(Source::Label(label)) | Some(Source::Named { label, .. }) => Some(label),
+            None => None,
+        }
+    }
+
+    pub fn source_id(&self) -> Option<&str> {
+        match &self.source {
+            Some(Source::Named { id, .. }) => Some(id),
+            _ => None,
+        }
+    }
+
+    /// `NotificationViewItem.equals`: never with progress; by the caller's id when there is one;
+    /// otherwise by source, message and buttons.
+    pub fn equals(&self, other: &Item) -> bool {
+        if self.has_progress() || other.has_progress() {
+            return false;
+        }
+        if self.key.is_some() || other.key.is_some() {
+            return self.key == other.key;
+        }
+        match &self.source {
+            Some(Source::Named { id, label }) => {
+                if other.source_label() != Some(label) || other.source_id() != Some(id) {
+                    return false;
+                }
+            }
+            _ => {
+                if self.source_label() != other.source_label() {
+                    return false;
+                }
+            }
+        }
+        if self.message != other.message {
+            return false;
+        }
+        let key = |action: &Action| format!("{}{}", action.id, action.label);
+        self.actions
+            .primary
+            .iter()
+            .map(key)
+            .eq(other.actions.primary.iter().map(key))
+    }
+}
+
+fn set_total(state: &mut ProgressState, total: u64) -> bool {
+    if state.total == Some(total) {
+        return false;
+    }
+    state.total = Some(total);
+    state.infinite = false;
+    state.done = false;
+    true
+}
+
+fn add_worked(state: &mut ProgressState, worked: u64) -> bool {
+    state.worked = Some(state.worked.unwrap_or(0) + worked);
+    state.infinite = false;
+    state.done = false;
+    true
+}
+
+/// What changed in a notification's content: `NotificationViewItemContentChangeKind`.
+#[derive(Debug, Clone, Copy, PartialEq, Eq)]
+pub enum ContentChange {
+    Severity,
+    Message,
+    Actions,
+    /// With whether the progress started or stopped.
+    Progress {
+        active_changed: bool,
+    },
+}
+
+/// `NotificationChangeType`.
+#[derive(Debug, Clone, Copy, PartialEq, Eq)]
+pub enum ChangeKind {
+    Add,
+    Content(ContentChange),
+    ExpandCollapse,
+    Remove,
+}
+
+/// `INotificationChangeEvent`: the notification at `index` of the list as it was then.
+#[derive(Debug, Clone, Copy, PartialEq, Eq)]
+pub struct Change {
+    pub index: usize,
+    pub item: ItemId,
+    pub kind: ChangeKind,
+}
+
+/// `NotificationsModel`.
+#[derive(Default)]
+pub struct Model {
+    notifications: Vec<Item>,
+    next: u64,
+    filters: Filters,
+    changes: Vec<Change>,
+    /// The notifications that were replaced by one equal to them, and by which.
+    replaced: HashMap<ItemId, ItemId>,
+}
+
+impl Model {
+    /// Newest first.
+    pub fn notifications(&self) -> &[Item] {
+        &self.notifications
+    }
+
+    pub fn get(&self, id: ItemId) -> Option<&Item> {
+        self.notifications.iter().find(|item| item.id == id)
+    }
+
+    fn index(&self, id: ItemId) -> Option<usize> {
+        self.notifications.iter().position(|item| item.id == id)
+    }
+
+    /// What changed since the last call.
+    pub fn take_changes(&mut self) -> Vec<Change> {
+        std::mem::take(&mut self.changes)
+    }
+
+    pub fn filters(&self) -> &Filters {
+        &self.filters
+    }
+
+    /// `setFilter`: applies to the notifications added from now on.
+    pub fn set_filters(&mut self, filters: Filters) {
+        self.filters = filters;
+    }
+
+    /// `addNotification`: first in the list, in the place of one equal to it. `None` when there is
+    /// nothing to show.
+    pub fn add(&mut self, notification: Notification) -> Option<ItemId> {
+        let mut item = Item::create(notification, &self.filters)?;
+        self.next += 1;
+        item.id = ItemId(self.next);
+        let id = item.id;
+        if let Some(duplicate) = self
+            .notifications
+            .iter()
+            .find(|other| other.equals(&item))
+            .map(|other| other.id)
+        {
+            self.remove(duplicate);
+            self.replaced.insert(duplicate, id);
+        }
+        self.notifications.insert(0, item);
+        self.changes.push(Change {
+            index: 0,
+            item: id,
+            kind: ChangeKind::Add,
+        });
+        Some(id)
+    }
+
+    /// The notification shown in the place of `id`, which may be `id` itself.
+    fn live(&self, mut id: ItemId) -> ItemId {
+        while let Some(next) = self.replaced.get(&id) {
+            id = *next;
+        }
+        id
+    }
+
+    /// Closes the notification, or the one that took its place.
+    pub fn close(&mut self, id: ItemId) {
+        let id = self.live(id);
+        self.remove(id);
+    }
+
+    fn remove(&mut self, id: ItemId) {
+        if let Some(index) = self.index(id) {
+            self.notifications.remove(index);
+            self.changes.push(Change {
+                index,
+                item: id,
+                kind: ChangeKind::Remove,
+            });
+        }
+    }
+
+    fn change(&mut self, id: ItemId, change: impl FnOnce(&mut Item) -> Option<ChangeKind>) {
+        let id = self.live(id);
+        let Some(index) = self.index(id) else {
+            return;
+        };
+        if let Some(kind) = change(&mut self.notifications[index]) {
+            self.changes.push(Change {
+                index,
+                item: id,
+                kind,
+            });
+        }
+    }
+
+    pub fn update_severity(&mut self, id: ItemId, severity: Severity) {
+        self.change(id, |item| {
+            if item.severity == severity {
+                return None;
+            }
+            item.severity = severity;
+            Some(ChangeKind::Content(ContentChange::Severity))
+        });
+    }
+
+    pub fn update_message(&mut self, id: ItemId, text: impl Into<Text>) {
+        let message = Message::parse(text.into());
+        self.change(id, |item| {
+            let message = message.filter(|message| message != &item.message)?;
+            item.message = message;
+            Some(ChangeKind::Content(ContentChange::Message))
+        });
+    }
+
+    pub fn update_actions(&mut self, id: ItemId, actions: Actions) {
+        self.change(id, |item| {
+            item.set_actions(actions);
+            Some(ChangeKind::Content(ContentChange::Actions))
+        });
+    }
+
+    /// Whether it is shown now; says whether that changed.
+    pub fn update_visibility(&mut self, id: ItemId, visible: bool) -> bool {
+        let id = self.live(id);
+        match self.notifications.iter_mut().find(|item| item.id == id) {
+            Some(item) if item.visible != visible => {
+                item.visible = visible;
+                true
+            }
+            _ => false,
+        }
+    }
+
+    pub fn expand(&mut self, id: ItemId) {
+        self.change(id, |item| {
+            if item.expanded || !item.can_collapse() {
+                return None;
+            }
+            item.expanded = true;
+            Some(ChangeKind::ExpandCollapse)
+        });
+    }
+
+    pub fn collapse(&mut self, id: ItemId) {
+        self.change(id, |item| {
+            if !item.expanded || !item.can_collapse() {
+                return None;
+            }
+            item.expanded = false;
+            Some(ChangeKind::ExpandCollapse)
+        });
+    }
+
+    /// `collapse(true)`: when expanding shows nothing more, without a change.
+    pub fn collapse_quietly(&mut self, id: ItemId) {
+        let id = self.live(id);
+        if let Some(item) = self.notifications.iter_mut().find(|item| item.id == id)
+            && item.can_collapse()
+        {
+            item.expanded = false;
+        }
+    }
+
+    pub fn toggle(&mut self, id: ItemId) {
+        match self.get(self.live(id)) {
+            Some(item) if item.expanded => self.collapse(id),
+            Some(_) => self.expand(id),
+            None => {}
+        }
+    }
+
+    fn progress(&mut self, id: ItemId, change: impl FnOnce(&mut ProgressState) -> bool) {
+        self.change(id, |item| {
+            let active_changed = item.change_progress(change)?;
+            Some(ChangeKind::Content(ContentChange::Progress {
+                active_changed,
+            }))
+        });
+    }
+
+    /// Gives the notification progress, as VS Code's `progress` does when first asked for.
+    pub fn start_progress(&mut self, id: ItemId, start: ProgressStart) {
+        match start {
+            ProgressStart::None => self.change(id, |item| {
+                item.progress.get_or_insert_with(ProgressState::default);
+                None
+            }),
+            ProgressStart::Infinite => self.progress_infinite(id),
+            ProgressStart::Total { total, worked } => {
+                self.progress_total(id, total);
+                if worked > 0 {
+                    self.progress_worked(id, worked);
+                }
+            }
+        }
+    }
+
+    pub fn progress_infinite(&mut self, id: ItemId) {
+        self.progress(id, |state| {
+            if state.infinite {
+                return false;
+            }
+            *state = ProgressState {
+                infinite: true,
+                ..ProgressState::default()
+            };
+            true
+        });
+    }
+
+    pub fn progress_total(&mut self, id: ItemId, total: u64) {
+        self.progress(id, |state| set_total(state, total));
+    }
+
+    pub fn progress_worked(&mut self, id: ItemId, worked: u64) {
+        self.progress(id, |state| add_worked(state, worked));
+    }
+
+    pub fn progress_done(&mut self, id: ItemId) {
+        self.progress(id, |state| {
+            if state.done {
+                return false;
+            }
+            *state = ProgressState {
+                done: true,
+                ..ProgressState::default()
+            };
+            true
+        });
+    }
+}
+
 #[cfg(test)]
 mod tests {
     use super::*;
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p ui --lib notifications::model`, then `cargo test --workspace --no-fail-fast`.
Expect: PASS, 14 tests. The workspace passes but for `excluded_paths_are_not_reported` of `backend`, which fails on `main` too.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the code with:

```text
feat(ui): notifications are kept as VS Code's model keeps them
```

---

### Task 2: The settings and kept state of notifications, zen mode and the centered layout

Commits on `wip/p25-plan`: `617e907` (test(settings): the settings and kept state of notifications, zen mode and the centered layout) and `d5978f1` (feat(settings): the settings and kept state of notifications, zen mode and the centered layout).

**Files:**
- Create: `crates/settings/src/zen_mode.rs`
- Modify: `crates/settings/src/editors.rs`, `crates/settings/src/lib.rs`, `crates/settings/src/workbench.rs`, `crates/state/src/layout.rs`, `crates/state/src/store.rs`, `crates/settings/src/values.rs`, `crates/state/src/lib.rs`
- Test: `crates/settings/src/editors.rs`, `crates/settings/src/lib.rs`, `crates/settings/src/workbench.rs`, `crates/settings/src/zen_mode.rs`, `crates/state/src/layout.rs`, `crates/state/src/store.rs`

**Interfaces:**
- Consumes: P22's `settings::EditorPartOptions` and `settings::ShowTabs`; P20's `state::LayoutState`.
- Produces: in `crates/settings/src/workbench.rs`: `enum NotificationsPosition` (`BottomRight`, `BottomLeft`, `TopRight`; `as_str()`), `WorkbenchOptions.notifications_position`, `notifications_show_in_title_bar`; in `crates/settings/src/editors.rs`: `EditorPartOptions.centered_layout_auto_resize`, `centered_layout_fixed_width`; in `crates/settings/src/zen_mode.rs`: `struct ZenModeOptions` (`full_screen`, `center_layout`, `show_tabs`, `hide_status_bar`, `hide_activity_bar`, `hide_line_numbers`, `restore`, `silent_notifications`), `Settings.zen_mode`; in `crates/state/src/layout.rs`: `struct CenteredViewState`, `struct ZenModeExitInfo`, `struct ZenModeWasVisible`, `LayoutState.editor_centered`, `centered_view`, `zen_mode_active`, `zen_mode_exit_info`; in `crates/state/src/store.rs`: `StateStore::load_do_not_disturb()`, `save_do_not_disturb()`.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/settings/src/editors.rs b/crates/settings/src/editors.rs
index a0b05ce..2c5693e 100644
--- a/crates/settings/src/editors.rs
+++ b/crates/settings/src/editors.rs
@@ -286,6 +286,27 @@ mod tests {
         assert_eq!(Settings::default().editors, editors);
     }
 
+    #[test]
+    fn the_centered_layout_resizes_with_groups_and_not_to_a_fixed_width_by_default() {
+        let editors = EditorPartOptions::default();
+        assert!(editors.centered_layout_auto_resize);
+        assert!(!editors.centered_layout_fixed_width);
+        let text = r#"{
+            "workbench.editor.centeredLayoutAutoResize": false,
+            "workbench.editor.centeredLayoutFixedWidth": true
+        }"#;
+        let editors = Settings::parse(text).unwrap().editors;
+        assert!(!editors.centered_layout_auto_resize);
+        assert!(editors.centered_layout_fixed_width);
+        let wrong = r#"{ "workbench.editor.centeredLayoutAutoResize": "no" }"#;
+        assert!(
+            Settings::parse(wrong)
+                .unwrap()
+                .editors
+                .centered_layout_auto_resize
+        );
+    }
+
     #[test]
     fn every_editor_part_setting_is_read() {
         let text = r#"{
diff --git a/crates/settings/src/lib.rs b/crates/settings/src/lib.rs
index 64630c2..11dc0ca 100644
--- a/crates/settings/src/lib.rs
+++ b/crates/settings/src/lib.rs
@@ -11,6 +11,7 @@ mod search;
 mod values;
 mod when;
 mod workbench;
+mod zen_mode;
 
 pub use chord::{Chord, parse_chords};
 pub use editors::{
diff --git a/crates/settings/src/workbench.rs b/crates/settings/src/workbench.rs
index f5c80aa..06b7404 100644
--- a/crates/settings/src/workbench.rs
+++ b/crates/settings/src/workbench.rs
@@ -157,3 +157,45 @@ impl WorkbenchOptions {
         true
     }
 }
+
+#[cfg(test)]
+mod tests {
+    use super::*;
+    use crate::Settings;
+
+    #[test]
+    fn notifications_are_at_the_bottom_right_with_a_button_in_the_title_bar() {
+        let workbench = WorkbenchOptions::default();
+        assert_eq!(
+            workbench.notifications_position,
+            NotificationsPosition::BottomRight
+        );
+        assert!(workbench.notifications_show_in_title_bar);
+        assert_eq!(Settings::default().workbench, workbench);
+    }
+
+    #[test]
+    fn the_notifications_settings_are_read() {
+        for (text, position) in [
+            ("bottom-right", NotificationsPosition::BottomRight),
+            ("bottom-left", NotificationsPosition::BottomLeft),
+            ("top-right", NotificationsPosition::TopRight),
+        ] {
+            let json = format!(r#"{{ "workbench.notifications.position": "{text}" }}"#);
+            let workbench = Settings::parse(&json).unwrap().workbench;
+            assert_eq!(workbench.notifications_position, position);
+            assert_eq!(position.as_str(), text);
+        }
+        let text = r#"{
+            "workbench.notifications.position": "top-left",
+            "workbench.notifications.showInTitleBar": false
+        }"#;
+        let workbench = Settings::parse(text).unwrap().workbench;
+        // `getNotificationsPosition` takes any other value as the bottom right.
+        assert_eq!(
+            workbench.notifications_position,
+            NotificationsPosition::BottomRight
+        );
+        assert!(!workbench.notifications_show_in_title_bar);
+    }
+}
diff --git a/crates/settings/src/zen_mode.rs b/crates/settings/src/zen_mode.rs
new file mode 100644
index 0000000..b3dfda7
--- /dev/null
+++ b/crates/settings/src/zen_mode.rs
@@ -0,0 +1,75 @@
+//! The settings of Zen Mode: VS Code 1.150.0's `zenMode.*`, as
+//! `src/vs/workbench/browser/workbench.zenMode.contribution.ts` registers them, and the migration
+//! of `zenMode.hideTabs` in `workbench.contribution.ts`.
+
+#[cfg(test)]
+mod tests {
+    use super::*;
+    use crate::{Settings, ShowTabs};
+
+    #[test]
+    fn zen_mode_hides_and_centers_everything_by_default() {
+        let zen = ZenModeOptions::default();
+        assert!(zen.full_screen && zen.center_layout);
+        assert_eq!(zen.show_tabs, ShowTabs::Multiple);
+        assert!(zen.hide_status_bar && zen.hide_activity_bar && zen.hide_line_numbers);
+        assert!(zen.restore && zen.silent_notifications);
+        assert_eq!(Settings::default().zen_mode, zen);
+    }
+
+    #[test]
+    fn every_zen_mode_setting_is_read() {
+        let text = r#"{
+            "zenMode.fullScreen": false,
+            "zenMode.centerLayout": false,
+            "zenMode.showTabs": "none",
+            "zenMode.hideStatusBar": false,
+            "zenMode.hideActivityBar": false,
+            "zenMode.hideLineNumbers": false,
+            "zenMode.restore": false,
+            "zenMode.silentNotifications": false
+        }"#;
+        let zen = Settings::parse(text).unwrap().zen_mode;
+        assert_eq!(
+            zen,
+            ZenModeOptions {
+                full_screen: false,
+                center_layout: false,
+                show_tabs: ShowTabs::None,
+                hide_status_bar: false,
+                hide_activity_bar: false,
+                hide_line_numbers: false,
+                restore: false,
+                silent_notifications: false,
+            }
+        );
+    }
+
+    #[test]
+    fn values_of_the_wrong_kind_keep_the_defaults() {
+        let text = r#"{
+            "zenMode.fullScreen": "yes",
+            "zenMode.showTabs": true,
+            "zenMode.restore": 0
+        }"#;
+        assert_eq!(
+            Settings::parse(text).unwrap().zen_mode,
+            ZenModeOptions::default()
+        );
+    }
+
+    #[test]
+    fn hide_tabs_is_read_as_a_single_tab() {
+        // VS Code moves `zenMode.hideTabs: true` to `zenMode.showTabs: "single"`.
+        let text = r#"{ "zenMode.hideTabs": true }"#;
+        let zen = Settings::parse(text).unwrap().zen_mode;
+        assert_eq!(zen.show_tabs, ShowTabs::Single);
+        let text = r#"{ "zenMode.hideTabs": false }"#;
+        let zen = Settings::parse(text).unwrap().zen_mode;
+        assert_eq!(zen.show_tabs, ShowTabs::Multiple);
+        // The new setting wins.
+        let text = r#"{ "zenMode.showTabs": "none", "zenMode.hideTabs": true }"#;
+        let zen = Settings::parse(text).unwrap().zen_mode;
+        assert_eq!(zen.show_tabs, ShowTabs::None);
+    }
+}
diff --git a/crates/state/src/layout.rs b/crates/state/src/layout.rs
index 8def352..de11249 100644
--- a/crates/state/src/layout.rs
+++ b/crates/state/src/layout.rs
@@ -75,6 +75,22 @@ mod tests {
             panel_height: Some(200.0),
             panel_width: Some(400.0),
             panel_was_last_maximized: true,
+            zen_mode_active: true,
+            zen_mode_exit_info: ZenModeExitInfo {
+                transitioned_to_full_screen: true,
+                transitioned_to_centered_editor_layout: true,
+                handle_notifications_do_not_disturb_mode: true,
+                was_visible: ZenModeWasVisible {
+                    side_bar: true,
+                    panel: false,
+                },
+            },
+            editor_centered: true,
+            centered_view: Some(CenteredViewState {
+                target_width: 1000.0,
+                left_margin_ratio: 0.25,
+                right_margin_ratio: 0.2,
+            }),
         };
         let json = serde_json::to_string(&state).unwrap();
         assert!(json.contains(r#""panel_position":"right""#), "{json}");
@@ -93,4 +109,21 @@ mod tests {
             }
         );
     }
+
+    #[test]
+    fn a_new_window_is_not_in_zen_mode_nor_centered() {
+        let state = LayoutState::default();
+        assert!(!state.zen_mode_active && !state.editor_centered);
+        assert_eq!(state.zen_mode_exit_info, ZenModeExitInfo::default());
+        assert_eq!(state.centered_view, None);
+    }
+
+    #[test]
+    fn the_centered_view_starts_as_vs_codes() {
+        // `centeredViewLayout.ts` `defaultState`.
+        let state = CenteredViewState::default();
+        assert_eq!(state.target_width, 900.0);
+        assert_eq!(state.left_margin_ratio, 0.1909);
+        assert_eq!(state.right_margin_ratio, 0.1909);
+    }
 }
diff --git a/crates/state/src/store.rs b/crates/state/src/store.rs
index 64e690b..3a72a58 100644
--- a/crates/state/src/store.rs
+++ b/crates/state/src/store.rs
@@ -280,6 +280,18 @@ mod tests {
         assert_eq!(store.load_window().unwrap(), Some(sample()));
     }
 
+    #[test]
+    fn do_not_disturb_is_off_until_turned_on_and_survives_reopening() {
+        let tmp = tempfile::tempdir().unwrap();
+        let store = StateStore::open(tmp.path()).unwrap();
+        assert!(!store.load_do_not_disturb().unwrap());
+        store.save_do_not_disturb(true).unwrap();
+        let store = StateStore::open(tmp.path()).unwrap();
+        assert!(store.load_do_not_disturb().unwrap());
+        // VS Code's key, `notifications.doNotDisturbMode`, with its value.
+        assert_eq!(store.get(DO_NOT_DISTURB).unwrap().unwrap(), b"true");
+    }
+
     #[test]
     fn an_unreadable_value_reads_as_nothing() {
         let tmp = tempfile::tempdir().unwrap();
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p settings -p state`.
Expect: does not compile: in `settings`, "cannot find type `NotificationsPosition`", "cannot find type `ZenModeOptions`", "no field `centered_layout_auto_resize` on type `editors::EditorPartOptions`", "no field `notifications_position` on type `workbench::WorkbenchOptions`"; in `state`, "cannot find type `CenteredViewState`", "`ZenModeExitInfo`", "`ZenModeWasVisible`", "cannot find value `DO_NOT_DISTURB`".

Commit the tests alone:

```text
test(settings): the settings and kept state of notifications, zen mode and the centered layout
```

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/settings/src/editors.rs b/crates/settings/src/editors.rs
index 2c5693e..e5643a1 100644
--- a/crates/settings/src/editors.rs
+++ b/crates/settings/src/editors.rs
@@ -137,6 +137,12 @@ pub struct EditorPartOptions {
     /// `workbench.editor.doubleClickTabToToggleEditorGroupSizes`.
     pub double_click_tab: DoubleClickTab,
     pub title_scrollbar_sizing: ScrollbarSizing,
+    /// `workbench.editor.centeredLayoutAutoResize`: the centered layout takes the whole width
+    /// while there is more than one group.
+    pub centered_layout_auto_resize: bool,
+    /// `workbench.editor.centeredLayoutFixedWidth`: the centered editor keeps its width when the
+    /// window is resized, in place of its share.
+    pub centered_layout_fixed_width: bool,
 }
 
 impl Default for EditorPartOptions {
@@ -173,6 +179,8 @@ impl Default for EditorPartOptions {
             restore_view_state: true,
             double_click_tab: DoubleClickTab::Expand,
             title_scrollbar_sizing: ScrollbarSizing::Default,
+            centered_layout_auto_resize: true,
+            centered_layout_fixed_width: false,
         }
     }
 }
@@ -238,6 +246,8 @@ impl EditorPartOptions {
                 take!(self.double_click_tab, DoubleClickTab, value)
             }
             "titleScrollbarSizing" => take!(self.title_scrollbar_sizing, ScrollbarSizing, value),
+            "centeredLayoutAutoResize" => flag(&mut self.centered_layout_auto_resize),
+            "centeredLayoutFixedWidth" => flag(&mut self.centered_layout_fixed_width),
             _ => return false,
         }
         true
diff --git a/crates/settings/src/lib.rs b/crates/settings/src/lib.rs
index 11dc0ca..91f82b2 100644
--- a/crates/settings/src/lib.rs
+++ b/crates/settings/src/lib.rs
@@ -34,5 +34,7 @@ pub use serde_json::Value;
 pub use values::{AutoSave, FileOptions, HotExit, Settings};
 pub use when::{Context, When};
 pub use workbench::{
-    ActivityBarLocation, OpensMaximized, PanelLocation, SideBarLocation, WorkbenchOptions,
+    ActivityBarLocation, NotificationsPosition, OpensMaximized, PanelLocation, SideBarLocation,
+    WorkbenchOptions,
 };
+pub use zen_mode::ZenModeOptions;
diff --git a/crates/settings/src/values.rs b/crates/settings/src/values.rs
index 69a88ee..0042ed7 100644
--- a/crates/settings/src/values.rs
+++ b/crates/settings/src/values.rs
@@ -15,6 +15,7 @@ use crate::explorer::{self, ExplorerOptions, GlobMap};
 use crate::json;
 use crate::search::{QuickOpenOptions, SearchOptions};
 use crate::workbench::WorkbenchOptions;
+use crate::zen_mode::ZenModeOptions;
 
 /// Settings that only the user's file sets: VS Code's `ConfigurationScope.APPLICATION`.
 const APPLICATION_SETTINGS: &[&str] = &["files.hotExit"];
@@ -45,6 +46,8 @@ pub struct Settings {
     pub search: SearchOptions,
     /// `workbench.quickOpen.*` and `workbench.commandPalette.*`.
     pub quick_open: QuickOpenOptions,
+    /// `zenMode.*`.
+    pub zen_mode: ZenModeOptions,
 }
 
 impl Default for Settings {
@@ -62,6 +65,7 @@ impl Default for Settings {
             watcher_exclude: explorer::default_watcher_exclude(),
             search: SearchOptions::default(),
             quick_open: QuickOpenOptions::default(),
+            zen_mode: ZenModeOptions::default(),
         }
     }
 }
@@ -127,9 +131,11 @@ impl Settings {
     /// default. The error is for the user.
     pub fn parse(text: &str) -> Result<Self, String> {
         let mut settings = Self::default();
-        for (name, value) in &object(text)? {
+        let file = object(text)?;
+        for (name, value) in &file {
             settings.set(name, value);
         }
+        settings.zen_mode.migrate(&file);
         Ok(settings)
     }
 
@@ -144,6 +150,7 @@ impl Settings {
                 settings.set(name, value);
             }
         }
+        settings.zen_mode.migrate(&folder);
         Ok(settings)
     }
 
@@ -159,6 +166,7 @@ impl Settings {
             || self.explorer.set(name, value)
             || self.search.set(name, value)
             || self.quick_open.set(name, value)
+            || self.zen_mode.set(name, value)
         {
             return;
         }
@@ -631,6 +639,7 @@ mod tests {
                 panel_opens_maximized: OpensMaximized::Always,
                 activity_bar_location: ActivityBarLocation::Top,
                 status_bar_visible: false,
+                ..WorkbenchOptions::default()
             },
             ..Settings::default()
         };
diff --git a/crates/settings/src/workbench.rs b/crates/settings/src/workbench.rs
index 06b7404..3a84ae7 100644
--- a/crates/settings/src/workbench.rs
+++ b/crates/settings/src/workbench.rs
@@ -90,6 +90,25 @@ impl ActivityBarLocation {
     }
 }
 
+/// `workbench.notifications.position`: the corner of the toasts and the notification center.
+#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
+pub enum NotificationsPosition {
+    #[default]
+    BottomRight,
+    BottomLeft,
+    TopRight,
+}
+
+impl NotificationsPosition {
+    pub fn as_str(self) -> &'static str {
+        match self {
+            NotificationsPosition::BottomRight => "bottom-right",
+            NotificationsPosition::BottomLeft => "bottom-left",
+            NotificationsPosition::TopRight => "top-right",
+        }
+    }
+}
+
 #[derive(Debug, Clone, Copy, PartialEq, Eq)]
 pub struct WorkbenchOptions {
     pub side_bar_location: SideBarLocation,
@@ -98,6 +117,9 @@ pub struct WorkbenchOptions {
     pub activity_bar_location: ActivityBarLocation,
     /// `workbench.statusBar.visible`.
     pub status_bar_visible: bool,
+    pub notifications_position: NotificationsPosition,
+    /// `workbench.notifications.showInTitleBar`: the bell in the title bar, at the top right only.
+    pub notifications_show_in_title_bar: bool,
 }
 
 impl Default for WorkbenchOptions {
@@ -108,6 +130,8 @@ impl Default for WorkbenchOptions {
             panel_opens_maximized: OpensMaximized::Preserve,
             activity_bar_location: ActivityBarLocation::Default,
             status_bar_visible: true,
+            notifications_position: NotificationsPosition::BottomRight,
+            notifications_show_in_title_bar: true,
         }
     }
 }
@@ -152,6 +176,19 @@ impl WorkbenchOptions {
                     self.status_bar_visible = *visible;
                 }
             }
+            // `getNotificationsPosition`: anything else is the bottom right.
+            "workbench.notifications.position" => {
+                self.notifications_position = match text {
+                    Some("bottom-left") => NotificationsPosition::BottomLeft,
+                    Some("top-right") => NotificationsPosition::TopRight,
+                    _ => NotificationsPosition::BottomRight,
+                }
+            }
+            "workbench.notifications.showInTitleBar" => {
+                if let Value::Bool(show) = value {
+                    self.notifications_show_in_title_bar = *show;
+                }
+            }
             _ => return false,
         }
         true
diff --git a/crates/settings/src/zen_mode.rs b/crates/settings/src/zen_mode.rs
index b3dfda7..e7e143e 100644
--- a/crates/settings/src/zen_mode.rs
+++ b/crates/settings/src/zen_mode.rs
@@ -2,6 +2,84 @@
 //! `src/vs/workbench/browser/workbench.zenMode.contribution.ts` registers them, and the migration
 //! of `zenMode.hideTabs` in `workbench.contribution.ts`.
 
+use serde_json::Value;
+
+use crate::ShowTabs;
+
+#[derive(Debug, Clone, Copy, PartialEq, Eq)]
+pub struct ZenModeOptions {
+    /// `zenMode.fullScreen`: Zen Mode also goes full screen.
+    pub full_screen: bool,
+    /// `zenMode.centerLayout`: and centers the editor.
+    pub center_layout: bool,
+    /// `zenMode.showTabs`: the tabs in Zen Mode, in place of `workbench.editor.showTabs`.
+    pub show_tabs: ShowTabs,
+    pub hide_status_bar: bool,
+    pub hide_activity_bar: bool,
+    pub hide_line_numbers: bool,
+    /// `zenMode.restore`: a window closed in Zen Mode opens in it.
+    pub restore: bool,
+    /// `zenMode.silentNotifications`: Do Not Disturb mode while in Zen Mode.
+    pub silent_notifications: bool,
+}
+
+impl Default for ZenModeOptions {
+    fn default() -> Self {
+        Self {
+            full_screen: true,
+            center_layout: true,
+            show_tabs: ShowTabs::Multiple,
+            hide_status_bar: true,
+            hide_activity_bar: true,
+            hide_line_numbers: true,
+            restore: true,
+            silent_notifications: true,
+        }
+    }
+}
+
+impl ZenModeOptions {
+    /// Takes one setting. Returns false when it is not one of these.
+    pub(crate) fn set(&mut self, name: &str, value: &Value) -> bool {
+        let Some(key) = name.strip_prefix("zenMode.") else {
+            return false;
+        };
+        let flag = |setting: &mut bool| {
+            if let Value::Bool(on) = value {
+                *setting = *on;
+            }
+        };
+        match key {
+            "fullScreen" => flag(&mut self.full_screen),
+            "centerLayout" => flag(&mut self.center_layout),
+            "showTabs" => {
+                if let Some(show) = value.as_str().and_then(ShowTabs::parse) {
+                    self.show_tabs = show;
+                }
+            }
+            // Read after the others, by `migrate`.
+            "hideTabs" => {}
+            "hideStatusBar" => flag(&mut self.hide_status_bar),
+            "hideActivityBar" => flag(&mut self.hide_activity_bar),
+            "hideLineNumbers" => flag(&mut self.hide_line_numbers),
+            "restore" => flag(&mut self.restore),
+            "silentNotifications" => flag(&mut self.silent_notifications),
+            _ => return false,
+        }
+        true
+    }
+
+    /// The setting before `zenMode.showTabs`: `zenMode.hideTabs: true`, which VS Code moves to
+    /// `"single"` when the file does not set the new one.
+    pub(crate) fn migrate(&mut self, file: &serde_json::Map<String, Value>) {
+        if file.get("zenMode.hideTabs") == Some(&Value::Bool(true))
+            && !file.contains_key("zenMode.showTabs")
+        {
+            self.show_tabs = ShowTabs::Single;
+        }
+    }
+}
+
 #[cfg(test)]
 mod tests {
     use super::*;
diff --git a/crates/state/src/layout.rs b/crates/state/src/layout.rs
index de11249..018e673 100644
--- a/crates/state/src/layout.rs
+++ b/crates/state/src/layout.rs
@@ -2,8 +2,9 @@
 //! is, and which view the side bar shows. Follows the layout state keys of VS Code 1.150.0's
 //! `src/vs/workbench/browser/layout.ts` (`LayoutStateKeys`): `sideBar.hidden`, `sideBar.size`,
 //! `panel.hidden`, `panel.position`, `panel.size`, `panel.lastNonMaximizedHeight` and `Width`,
-//! `panel.wasLastMaximized`. VS Code keeps most of them per workspace; there are no workspaces
-//! before P21, so this app keeps one set.
+//! `panel.wasLastMaximized`, and from P25 `zenMode.active`, `zenMode.exitInfo` and
+//! `editor.centered`, with the editor part's `editorpart.centeredview`. VS Code keeps most of
+//! them per workspace; there are no workspaces before P21, so this app keeps one set.
 
 use serde::{Deserialize, Serialize};
 
@@ -42,6 +43,54 @@ pub struct LayoutState {
     pub panel_width: Option<f32>,
     /// The panel filled the editor's place when it was last hidden.
     pub panel_was_last_maximized: bool,
+    /// The window was in Zen Mode.
+    pub zen_mode_active: bool,
+    /// What Zen Mode changed, to undo when it ends.
+    pub zen_mode_exit_info: ZenModeExitInfo,
+    /// The editor area is centered: `workbench.action.toggleCenteredLayout`.
+    pub editor_centered: bool,
+    /// The centered layout's sizes, `None` while they are the defaults.
+    pub centered_view: Option<CenteredViewState>,
+}
+
+/// VS Code's `zenMode.exitInfo`: what Zen Mode turned on, and which parts were shown before it.
+#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
+#[serde(default)]
+pub struct ZenModeExitInfo {
+    pub transitioned_to_full_screen: bool,
+    pub transitioned_to_centered_editor_layout: bool,
+    /// Zen Mode turned Do Not Disturb mode on, so it turns it off again.
+    pub handle_notifications_do_not_disturb_mode: bool,
+    pub was_visible: ZenModeWasVisible,
+}
+
+#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
+#[serde(default)]
+pub struct ZenModeWasVisible {
+    pub side_bar: bool,
+    pub panel: bool,
+}
+
+/// `CenteredViewState` of `base/browser/ui/centered/centeredViewLayout.ts`: the width the
+/// editor keeps with `workbench.editor.centeredLayoutFixedWidth`, and the share of the width at
+/// each side of it otherwise.
+#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
+#[serde(default)]
+pub struct CenteredViewState {
+    pub target_width: f32,
+    pub left_margin_ratio: f32,
+    pub right_margin_ratio: f32,
+}
+
+impl Default for CenteredViewState {
+    /// `defaultState`.
+    fn default() -> Self {
+        Self {
+            target_width: 900.0,
+            left_margin_ratio: 0.1909,
+            right_margin_ratio: 0.1909,
+        }
+    }
 }
 
 impl Default for LayoutState {
@@ -56,6 +105,10 @@ impl Default for LayoutState {
             panel_height: None,
             panel_width: None,
             panel_was_last_maximized: false,
+            zen_mode_active: false,
+            zen_mode_exit_info: ZenModeExitInfo::default(),
+            editor_centered: false,
+            centered_view: None,
         }
     }
 }
diff --git a/crates/state/src/lib.rs b/crates/state/src/lib.rs
index 53c41e3..5f3427c 100644
--- a/crates/state/src/lib.rs
+++ b/crates/state/src/lib.rs
@@ -15,7 +15,9 @@ pub use backup::{BACKUPS_DIR, Backup, Backups, Meta, Resource};
 pub use editors::{
     EditorState, EditorsState, GroupState, Orientation, SerializedGrid, SerializedNode, ViewState,
 };
-pub use layout::{LayoutState, PanelPosition, SideBarView};
+pub use layout::{
+    CenteredViewState, LayoutState, PanelPosition, SideBarView, ZenModeExitInfo, ZenModeWasVisible,
+};
 pub use recent::{
     CommandHistory, EditorHistory, MAX_EDITOR_HISTORY, MAX_RECENT_ENTRIES, RecentlyOpened,
     same_path,
diff --git a/crates/state/src/store.rs b/crates/state/src/store.rs
index 3a72a58..a44a799 100644
--- a/crates/state/src/store.rs
+++ b/crates/state/src/store.rs
@@ -31,6 +31,8 @@ const RECENTLY_OPENED: &str = "history.recentlyOpenedPathsList";
 const EMPTY_WINDOW_HISTORY: &str = "history.entries.emptyWindow";
 /// VS Code's `commandPalette.mru.cache` and `commandPalette.mru.counter`.
 const COMMAND_HISTORY: &str = "commandPalette.mru";
+/// Do Not Disturb mode, for every window: VS Code's application key.
+const DO_NOT_DISTURB: &str = "notifications.doNotDisturbMode";
 
 #[derive(Debug, thiserror::Error)]
 pub enum StateError {
@@ -168,6 +170,15 @@ impl StateStore {
         self.save(COMMAND_HISTORY, commands)
     }
 
+    /// Whether Do Not Disturb mode is on.
+    pub fn load_do_not_disturb(&self) -> Result<bool, StateError> {
+        self.load_or_default(DO_NOT_DISTURB)
+    }
+
+    pub fn save_do_not_disturb(&self, on: bool) -> Result<(), StateError> {
+        self.save(DO_NOT_DISTURB, &on)
+    }
+
     fn load_or_default<T: serde::de::DeserializeOwned + Default>(
         &self,
         key: &str,
@@ -286,6 +297,7 @@ mod tests {
         let store = StateStore::open(tmp.path()).unwrap();
         assert!(!store.load_do_not_disturb().unwrap());
         store.save_do_not_disturb(true).unwrap();
+        drop(store);
         let store = StateStore::open(tmp.path()).unwrap();
         assert!(store.load_do_not_disturb().unwrap());
         // VS Code's key, `notifications.doNotDisturbMode`, with its value.
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p settings -p state`, then `cargo test --workspace --no-fail-fast`.
Expect: PASS. The workspace passes but for `excluded_paths_are_not_reported` of `backend`, which fails on `main` too.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the code with:

```text
feat(settings): the settings and kept state of notifications, zen mode and the centered layout
```

---

### Task 3: A notification shows as a toast, drawn as VS Code draws it

Commits on `wip/p25-plan`: `a977e15` (test(ui): a notification shows as a toast, drawn as VS Code draws it) and `f20c0b6` (feat(ui): a notification shows as a toast, drawn as VS Code draws it).

**Files:**
- Create: `crates/ui/src/notifications/toasts.rs`, `crates/ui/src/notifications/row.rs`
- Modify: `crates/ui/src/notifications.rs`, `crates/theme/src/defaults.rs`, `crates/ui/src/colors.rs`, `crates/ui/src/icons.rs`, `crates/ui/src/lib.rs`, `crates/ui/src/notifications/model.rs`, `crates/ui/src/shell.rs`
- Test: `crates/ui/src/notifications.rs`, `crates/ui/src/notifications/toasts.rs`

**Interfaces:**
- Consumes: Task 1's `Model`, `Notification`, `Action`, `ItemId`; Task 2's `WorkbenchOptions.notifications_position`.
- Produces: in `crates/ui/src/notifications.rs`: `struct Notifications` (the entity: `new()`, `add()`, `close()`, `expand()`, `collapse()`, `run_button()`, `open_link()`, `update_progress()`), `enum NotificationsEvent` (`Run`, `Command`, `OpenUrl`), `type Run = Rc<dyn Fn(&mut Shell, &mut Window, &mut Context<Shell>)>`; `Shell.notifications`, `Shell::notify(Notification, cx) -> Option<ItemId>`; in `crates/ui/src/notifications/row.rs`: `ROW_HEIGHT`, `LINE_HEIGHT`, `struct RowLayout`, `measure()`, `message_lines()`, `overflows()`, `height()`, `row()`, `source_text()`; in `crates/ui/src/notifications/toasts.rs`: `render()`; `Action::new` now takes `Fn(&mut Shell, &mut Window, &mut Context<Shell>)`; colors `notifications_*`, `notification_toast_border`, `notifications_*_icon`, `button_*`, `editor_info/warning/error`; icons `INFO`, `WARNING`, `ERROR`, `CHEVRON_UP`.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/ui/src/notifications.rs b/crates/ui/src/notifications.rs
index 30ab573..1d6e0d5 100644
--- a/crates/ui/src/notifications.rs
+++ b/crates/ui/src/notifications.rs
@@ -3,3 +3,4 @@
 //! does.
 
 pub mod model;
+pub mod toasts;
diff --git a/crates/ui/src/notifications/toasts.rs b/crates/ui/src/notifications/toasts.rs
new file mode 100644
index 0000000..c6076aa
--- /dev/null
+++ b/crates/ui/src/notifications/toasts.rs
@@ -0,0 +1,288 @@
+//! The toasts: VS Code 1.150.0's `notificationsToasts.ts` and `media/notificationsToasts.css`
+//! (MIT, Copyright (c) Microsoft Corporation). New notifications show at the bottom right, 3 px
+//! from the window's side and above the status bar, newest at the bottom, each 4 px apart and
+//! at most 450 px wide, 4 px corners with VS Code's large shadow.
+
+#[cfg(test)]
+mod tests {
+    use std::cell::Cell;
+    use std::rc::Rc;
+    use std::sync::Arc;
+
+    use gpui::{
+        Bounds, Entity, Modifiers, Pixels, TestAppContext, VisualTestContext, point, px, size,
+    };
+
+    use crate::keymap;
+    use crate::notifications::model::{
+        Action, Actions, ItemId, Notification, ProgressStart, Severity, Source, Text,
+    };
+    use crate::shell::Shell;
+
+    fn start(cx: &mut TestAppContext) -> (Entity<Shell>, &mut VisualTestContext) {
+        cx.update(keymap::install);
+        let (shell, cx) = cx.add_window_view(|window, cx| {
+            Shell::new(Arc::new(backend::LocalBackend), None, window, cx)
+        });
+        cx.simulate_resize(size(px(1200.0), px(800.0)));
+        cx.run_until_parked();
+        (shell, cx)
+    }
+
+    fn notify(
+        shell: &Entity<Shell>,
+        notification: Notification,
+        cx: &mut VisualTestContext,
+    ) -> ItemId {
+        let id = shell.update(cx, |shell, cx| shell.notify(notification, cx).unwrap());
+        cx.run_until_parked();
+        id
+    }
+
+    fn bounds(cx: &mut VisualTestContext, name: String) -> Bounds<Pixels> {
+        cx.debug_bounds(Box::leak(name.clone().into_boxed_str()))
+            .unwrap_or_else(|| panic!("no element {name}"))
+    }
+
+    fn shown(cx: &mut VisualTestContext, name: String) -> bool {
+        cx.debug_bounds(Box::leak(name.into_boxed_str())).is_some()
+    }
+
+    fn part(part: &str, id: ItemId) -> String {
+        format!("notification-{part}-{}", id.0)
+    }
+
+    fn count(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> usize {
+        shell.read_with(cx, |shell, cx| {
+            shell.notifications.read(cx).model.notifications().len()
+        })
+    }
+
+    #[gpui::test]
+    fn a_toast_shows_at_the_bottom_right_above_the_status_bar(cx: &mut TestAppContext) {
+        let (shell, cx) = start(cx);
+        let id = notify(&shell, Notification::new(Severity::Info, "Hello"), cx);
+
+        // 3 px from the right, 25 px from the bottom (the 22 px status bar and 3), the toast 4 px
+        // inside that; 450 wide and one 42 px row: 10 px above and below a 22 px line.
+        let toast = bounds(cx, part("toast", id));
+        assert_eq!(
+            toast,
+            Bounds::new(point(px(743.0), px(729.0)), size(px(450.0), px(42.0)))
+        );
+        // The icon 5 px and 4 px in, 16 px wide and as high as the line; the message 4 px after
+        // it.
+        let icon = bounds(cx, part("icon", id));
+        assert_eq!(
+            icon,
+            Bounds::new(point(px(752.0), px(739.0)), size(px(16.0), px(22.0)))
+        );
+        let message = bounds(cx, part("message", id));
+        assert_eq!(message.origin, point(px(772.0), px(739.0)));
+        assert_eq!(message.size.height, px(22.0));
+    }
+
+    #[gpui::test]
+    fn a_narrow_window_makes_the_toast_narrower(cx: &mut TestAppContext) {
+        let (shell, cx) = start(cx);
+        cx.simulate_resize(size(px(400.0), px(600.0)));
+        let id = notify(&shell, Notification::new(Severity::Warning, "Hello"), cx);
+        // The window less 8 px on each side.
+        assert_eq!(bounds(cx, part("toast", id)).size.width, px(384.0));
+    }
+
+    #[gpui::test]
+    fn the_close_button_shows_under_the_mouse_and_closes_the_notification(cx: &mut TestAppContext) {
+        let (shell, cx) = start(cx);
+        let id = notify(&shell, Notification::new(Severity::Info, "Hello"), cx);
+        assert!(!shown(cx, part("close", id)));
+
+        let toast = bounds(cx, part("toast", id));
+        cx.simulate_mouse_move(toast.center(), None, Modifiers::none());
+        cx.run_until_parked();
+        // 22 px, 4 px from the toolbar's end, which is 5 px inside the toast.
+        let close = bounds(cx, part("close", id));
+        assert_eq!(close.size, size(px(22.0), px(22.0)));
+        assert_eq!(
+            close.origin.x + close.size.width,
+            toast.origin.x + toast.size.width - px(9.0)
+        );
+        assert_eq!(close.origin.y, toast.origin.y + px(10.0));
+
+        cx.simulate_click(close.center(), Modifiers::none());
+        cx.run_until_parked();
+        assert!(!shown(cx, part("toast", id)));
+        assert_eq!(count(&shell, cx), 0);
+    }
+
+    #[gpui::test]
+    fn buttons_show_below_the_message_and_close_the_notification(cx: &mut TestAppContext) {
+        let (shell, cx) = start(cx);
+        let ran = Rc::new(Cell::new(0));
+        let retry = {
+            let ran = ran.clone();
+            Action::new("retry", "Retry", move |_, _, _| ran.set(ran.get() + 1))
+        };
+        let details = {
+            let ran = ran.clone();
+            Action::new("details", "Details", move |_, _, _| ran.set(ran.get() + 10)).keep_open()
+        };
+        let notification = Notification::new(Severity::Error, "Failed")
+            .with_actions(Actions::primary(vec![retry, details]));
+        let id = notify(&shell, notification, cx);
+
+        // Expanded: a second row of 42 px. The buttons are 26 px high with 4 px above and below
+        // and 5 px beside them, at the end of the row.
+        let toast = bounds(cx, part("toast", id));
+        assert_eq!(toast.size.height, px(84.0));
+        let first = bounds(cx, format!("notification-button-{}-0", id.0));
+        let second = bounds(cx, format!("notification-button-{}-1", id.0));
+        assert_eq!(first.size.height, px(26.0));
+        assert_eq!(
+            second.origin.x + second.size.width,
+            toast.origin.x + toast.size.width - px(10.0)
+        );
+        assert_eq!(
+            second.origin.x - (first.origin.x + first.size.width),
+            px(10.0)
+        );
+        assert_eq!(
+            first.origin.y + first.size.height,
+            toast.origin.y + toast.size.height - px(14.0)
+        );
+        // Shown expanded, the toolbar shows without the mouse.
+        assert!(shown(cx, part("close", id)));
+
+        // A button that keeps the notification open runs and leaves it.
+        cx.simulate_click(second.center(), Modifiers::none());
+        cx.run_until_parked();
+        assert_eq!(ran.get(), 10);
+        assert_eq!(count(&shell, cx), 1);
+        // Any other closes it.
+        cx.simulate_click(first.center(), Modifiers::none());
+        cx.run_until_parked();
+        assert_eq!(ran.get(), 11);
+        assert_eq!(count(&shell, cx), 0);
+    }
+
+    #[gpui::test]
+    fn a_long_message_is_cut_and_expands_to_all_its_lines(cx: &mut TestAppContext) {
+        let (shell, cx) = start(cx);
+        let message = "word ".repeat(60);
+        let id = notify(
+            &shell,
+            Notification::new(Severity::Info, message.as_str()),
+            cx,
+        );
+        let toast = bounds(cx, part("toast", id));
+        assert_eq!(toast.size.height, px(42.0));
+        cx.simulate_mouse_move(toast.center(), None, Modifiers::none());
+        cx.run_until_parked();
+        // The expand button is before the close button, 4 px apart.
+        let expand = bounds(cx, part("expand", id));
+        let close = bounds(cx, part("close", id));
+        assert_eq!(
+            close.origin.x - (expand.origin.x + expand.size.width),
+            px(4.0)
+        );
+
+        cx.simulate_click(expand.center(), Modifiers::none());
+        cx.run_until_parked();
+        let lines = shell.read_with(cx, |shell, cx| {
+            shell.notifications.read(cx).message_lines(id).unwrap()
+        });
+        assert!(lines > 1, "{lines}");
+        // Each line more is 22 px more; there is no source and no button to show.
+        let expanded = bounds(cx, part("toast", id));
+        assert_eq!(expanded.size.height, px(42.0 + 22.0 * (lines - 1) as f32));
+        assert_eq!(
+            expanded.origin.y + expanded.size.height,
+            toast.origin.y + toast.size.height
+        );
+        assert!(!shown(cx, part("expand", id)));
+        let collapse = bounds(cx, part("collapse", id));
+        cx.simulate_click(collapse.center(), Modifiers::none());
+        cx.run_until_parked();
+        assert_eq!(bounds(cx, part("toast", id)).size.height, px(42.0));
+    }
+
+    #[gpui::test]
+    fn a_short_message_without_a_source_has_nothing_to_expand(cx: &mut TestAppContext) {
+        let (shell, cx) = start(cx);
+        let id = notify(&shell, Notification::new(Severity::Info, "Short"), cx);
+        let toast = bounds(cx, part("toast", id));
+        cx.simulate_mouse_move(toast.center(), None, Modifiers::none());
+        cx.run_until_parked();
+        assert!(shown(cx, part("close", id)));
+        assert!(!shown(cx, part("expand", id)));
+    }
+
+    #[gpui::test]
+    fn the_source_shows_in_the_second_row_when_expanded(cx: &mut TestAppContext) {
+        let (shell, cx) = start(cx);
+        let notification =
+            Notification::new(Severity::Info, "Short").with_source(Source::label("Git"));
+        let id = notify(&shell, notification, cx);
+        let toast = bounds(cx, part("toast", id));
+        cx.simulate_mouse_move(toast.center(), None, Modifiers::none());
+        cx.run_until_parked();
+        assert!(!shown(cx, part("source", id)));
+        let expand = bounds(cx, part("expand", id));
+        cx.simulate_click(expand.center(), Modifiers::none());
+        cx.run_until_parked();
+        assert_eq!(bounds(cx, part("toast", id)).size.height, px(84.0));
+        let source = bounds(cx, part("source", id));
+        // 5 px further in than the message's row.
+        assert_eq!(source.origin.x, toast.origin.x + px(10.0));
+        let text = shell.read_with(cx, |shell, cx| shell.notifications.read(cx).source_text(id));
+        assert_eq!(text.as_deref(), Some("Source: Git"));
+    }
+
+    #[gpui::test]
+    fn progress_shows_a_bar_along_the_bottom_and_no_close_button(cx: &mut TestAppContext) {
+        let (shell, cx) = start(cx);
+        let notification =
+            Notification::new(Severity::Info, "Working").with_progress(ProgressStart::Total {
+                total: 100,
+                worked: 25,
+            });
+        let id = notify(&shell, notification, cx);
+        let toast = bounds(cx, part("toast", id));
+        cx.simulate_mouse_move(toast.center(), None, Modifiers::none());
+        cx.run_until_parked();
+        assert!(!shown(cx, part("close", id)));
+        // 2 px high, a quarter of the width.
+        let bar = bounds(cx, part("progress", id));
+        assert_eq!(bar.size.height, px(2.0));
+        assert_eq!(
+            bar.origin.y + bar.size.height,
+            toast.origin.y + toast.size.height
+        );
+        assert_eq!(bar.size.width, px(450.0 * 0.25));
+
+        shell.update(cx, |shell, cx| {
+            shell.notifications.update(cx, |notifications, cx| {
+                notifications.update_progress(id, |model| model.progress_done(id), cx)
+            })
+        });
+        cx.run_until_parked();
+        assert!(!shown(cx, part("progress", id)));
+        assert!(shown(cx, part("close", id)));
+    }
+
+    #[gpui::test]
+    fn a_link_runs_its_command(cx: &mut TestAppContext) {
+        let (shell, cx) = start(cx);
+        let message = Text::concat([
+            Text::link("Toggle", "command:workbench.action.toggleSidebarVisibility"),
+            Text::from(" the side bar"),
+        ]);
+        let id = notify(&shell, Notification::new(Severity::Info, message), cx);
+        assert!(cx.debug_bounds("side-bar").is_some());
+        // The link is the start of the message.
+        let message = bounds(cx, part("message", id));
+        cx.simulate_click(message.origin + point(px(2.0), px(11.0)), Modifiers::none());
+        cx.run_until_parked();
+        assert!(cx.debug_bounds("side-bar").is_none());
+    }
+}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p ui --lib notifications`.
Expect: does not compile: "no method named `notify` found for struct `Shell`", "no field `notifications` on type `Shell`", and an `Action` closure that takes two arguments where three are given.

Commit the tests alone:

```text
test(ui): a notification shows as a toast, drawn as VS Code draws it
```

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/theme/src/defaults.rs b/crates/theme/src/defaults.rs
index a80cd42..eaaade2 100644
--- a/crates/theme/src/defaults.rs
+++ b/crates/theme/src/defaults.rs
@@ -1115,6 +1115,118 @@ const DEFAULTS: &[(&str, [Fallback; 4])] = &[
         "menu.border",
         [Unset, Unset, Ref("contrastBorder"), Ref("contrastBorder")],
     ),
+    // Buttons that are not the first (`inputColors.ts`), and the notifications' (`theme.ts`).
+    ("button.border", [Ref("contrastBorder"); 4]),
+    (
+        "button.secondaryForeground",
+        [
+            Ref("foreground"),
+            Ref("foreground"),
+            Hex(0xffffffff),
+            Ref("foreground"),
+        ],
+    ),
+    (
+        "button.secondaryBackground",
+        [
+            Ref("list.hoverBackground"),
+            Ref("list.hoverBackground"),
+            Unset,
+            Hex(0xffffffff),
+        ],
+    ),
+    (
+        "button.secondaryBorder",
+        [
+            Transparent("foreground", 0.15),
+            Transparent("foreground", 0.15),
+            Ref("contrastBorder"),
+            Ref("contrastBorder"),
+        ],
+    ),
+    (
+        "button.secondaryHoverBackground",
+        [
+            Lighten("list.hoverBackground", 0.2),
+            Lighten("list.hoverBackground", 0.2),
+            Unset,
+            Unset,
+        ],
+    ),
+    (
+        "editorError.foreground",
+        [
+            Hex(0xf14c4cff),
+            Hex(0xe51400ff),
+            Hex(0xf48771ff),
+            Hex(0xb5200dff),
+        ],
+    ),
+    (
+        "editorInfo.foreground",
+        [
+            Hex(0x59a4f9ff),
+            Hex(0x0063d3ff),
+            Hex(0x59a4f9ff),
+            Hex(0x0063d3ff),
+        ],
+    ),
+    (
+        "notificationCenter.border",
+        [
+            Ref("widget.border"),
+            Ref("widget.border"),
+            Ref("contrastBorder"),
+            Ref("contrastBorder"),
+        ],
+    ),
+    (
+        "notificationToast.border",
+        [
+            Ref("widget.border"),
+            Ref("widget.border"),
+            Ref("contrastBorder"),
+            Ref("contrastBorder"),
+        ],
+    ),
+    (
+        "notifications.foreground",
+        [Ref("editorWidget.foreground"); 4],
+    ),
+    (
+        "notifications.background",
+        [Ref("editorWidget.background"); 4],
+    ),
+    (
+        "notificationLink.foreground",
+        [Ref("textLink.foreground"); 4],
+    ),
+    ("notificationCenterHeader.foreground", [Unset; 4]),
+    (
+        "notificationCenterHeader.background",
+        [
+            Lighten("notifications.background", 0.3),
+            Darken("notifications.background", 0.05),
+            Ref("notifications.background"),
+            Ref("notifications.background"),
+        ],
+    ),
+    (
+        "notifications.border",
+        [Ref("notificationCenterHeader.background"); 4],
+    ),
+    (
+        "notificationsErrorIcon.foreground",
+        [Ref("editorError.foreground"); 4],
+    ),
+    (
+        "notificationsWarningIcon.foreground",
+        [Ref("editorWarning.foreground"); 4],
+    ),
+    (
+        "notificationsInfoIcon.foreground",
+        [Ref("editorInfo.foreground"); 4],
+    ),
 ];
 
 /// The default of a color, `None` when it has none or is not known.
diff --git a/crates/ui/src/colors.rs b/crates/ui/src/colors.rs
index 85733ee..910e306 100644
--- a/crates/ui/src/colors.rs
+++ b/crates/ui/src/colors.rs
@@ -533,6 +533,26 @@ pub struct Colors {
     pub search_results_info_fg: u32,
     /// `textLink.foreground`.
     pub text_link_fg: u32,
+    /// Buttons after the first, as in a notification; the border of every button (0 for none).
+    pub button_border: u32,
+    pub button_secondary_bg: u32,
+    pub button_secondary_fg: u32,
+    pub button_secondary_hover_bg: u32,
+    pub button_secondary_border: u32,
+    /// Notifications: their box and text, the line between them in the center, the border of a
+    /// toast and of the center (0 for none), the center's header (a foreground of 0 keeps the
+    /// box's), links, and the icons of each severity.
+    pub notifications_bg: u32,
+    pub notifications_fg: u32,
+    pub notifications_border: u32,
+    pub notification_toast_border: u32,
+    pub notification_center_border: u32,
+    pub notification_center_header_bg: u32,
+    pub notification_center_header_fg: u32,
+    pub notification_link_fg: u32,
+    pub notifications_error_icon: u32,
+    pub notifications_warning_icon: u32,
+    pub notifications_info_icon: u32,
     /// `diffEditor.removedTextBackground` and `insertedTextBackground`: a match struck through
     /// and its replacement, in the Search view.
     pub diff_removed_text_bg: u32,
@@ -701,6 +721,22 @@ impl Colors {
             progress_bar_bg: opaque(BORDER_ACTIVE),
             search_results_info_fg: opaque(TEXT_MUTED),
             text_link_fg: opaque(TEXT_LINK),
+            button_border: 0,
+            button_secondary_bg: opaque(BUTTON_SECONDARY_BG),
+            button_secondary_fg: opaque(BUTTON_SECONDARY_FG),
+            button_secondary_hover_bg: opaque(BUTTON_SECONDARY_HOVER),
+            button_secondary_border: opaque(BUTTON_SECONDARY_BORDER),
+            notifications_bg: opaque(POPOVER_BG),
+            notifications_fg: opaque(TEXT_PRIMARY),
+            notifications_border: opaque(BORDER_DEFAULT),
+            notification_toast_border: opaque(BORDER_DEFAULT),
+            notification_center_border: opaque(BORDER_DEFAULT),
+            notification_center_header_bg: opaque(SURFACE_HOVER),
+            notification_center_header_fg: 0,
+            notification_link_fg: opaque(TEXT_LINK),
+            notifications_error_icon: opaque(ERROR),
+            notifications_warning_icon: opaque(WARNING),
+            notifications_info_icon: opaque(INFO),
             diff_removed_text_bg: DIFF_DELETED_INLINE,
             diff_inserted_text_bg: DIFF_ADDED_INLINE,
             widget_shadow: MODAL_OVERLAY,
@@ -890,6 +926,22 @@ impl Colors {
             progress_bar_bg: color("progressBar.background"),
             search_results_info_fg: color("search.resultsInfoForeground"),
             text_link_fg: color("textLink.foreground"),
+            button_border: color("button.border"),
+            button_secondary_bg: color("button.secondaryBackground"),
+            button_secondary_fg: color("button.secondaryForeground"),
+            button_secondary_hover_bg: color("button.secondaryHoverBackground"),
+            button_secondary_border: color("button.secondaryBorder"),
+            notifications_bg: color("notifications.background"),
+            notifications_fg: color("notifications.foreground"),
+            notifications_border: color("notifications.border"),
+            notification_toast_border: color("notificationToast.border"),
+            notification_center_border: color("notificationCenter.border"),
+            notification_center_header_bg: color("notificationCenterHeader.background"),
+            notification_center_header_fg: color("notificationCenterHeader.foreground"),
+            notification_link_fg: color("notificationLink.foreground"),
+            notifications_error_icon: color("notificationsErrorIcon.foreground"),
+            notifications_warning_icon: color("notificationsWarningIcon.foreground"),
+            notifications_info_icon: color("notificationsInfoIcon.foreground"),
             diff_removed_text_bg: color("diffEditor.removedTextBackground"),
             diff_inserted_text_bg: color("diffEditor.insertedTextBackground"),
             widget_shadow: color("widget.shadow"),
diff --git a/crates/ui/src/icons.rs b/crates/ui/src/icons.rs
index 13acc4d..cfda31c 100644
--- a/crates/ui/src/icons.rs
+++ b/crates/ui/src/icons.rs
@@ -158,3 +158,15 @@ pub const LIST_X: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0
 
 /// Lucide's `chevrons-up-down`, for VS Code's `expand-all`.
 pub const EXPAND_ALL: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m7 15 5 5 5-5"/><path d="m7 9 5-5 5 5"/></svg>"##;
+
+/// Lucide's `info`, for VS Code's `info`.
+pub const INFO: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"/><path d="M12 16v-4"/><path d="M12 8h.01"/></svg>"##;
+
+/// Lucide's `triangle-alert`, for VS Code's `warning`.
+pub const WARNING: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3"/><path d="M12 9v4"/><path d="M12 17h.01"/></svg>"##;
+
+/// Lucide's `circle-x`, for VS Code's `error`.
+pub const ERROR: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"/><path d="m15 9-6 6"/><path d="m9 9 6 6"/></svg>"##;
+
+/// Lucide's `chevron-up`.
+pub const CHEVRON_UP: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m18 15-6-6-6 6"/></svg>"##;
diff --git a/crates/ui/src/lib.rs b/crates/ui/src/lib.rs
index cf3c3ca..4beef63 100644
--- a/crates/ui/src/lib.rs
+++ b/crates/ui/src/lib.rs
@@ -26,8 +26,6 @@ mod goto_line;
 mod icons;
 mod keymap;
 mod layout;
-// The toasts and the center use the model from Task 4 of P25 on; until then it is only tested.
-#[allow(dead_code)]
 mod notifications;
 mod open_recent;
 mod panel;
diff --git a/crates/ui/src/notifications.rs b/crates/ui/src/notifications.rs
index 1d6e0d5..d00270f 100644
--- a/crates/ui/src/notifications.rs
+++ b/crates/ui/src/notifications.rs
@@ -1,6 +1,196 @@
 //! Notifications: VS Code 1.150.0's `workbench/browser/parts/notifications/` (MIT, Copyright (c)
 //! Microsoft Corporation). [`model::Model`] keeps them, newest first, as `NotificationsModel`
-//! does.
+//! does; [`Notifications`] shows them as toasts (`toasts.rs`), each drawn as a row of
+//! `notificationsViewer.ts` (`row.rs`). A button, a link or a command it runs goes to the shell
+//! as a [`NotificationsEvent`].
 
+// Priorities, stickiness and filters are used from Tasks 4 and 7 of P25 on.
+#[allow(dead_code)]
 pub mod model;
+pub mod row;
 pub mod toasts;
+
+use std::collections::HashMap;
+
+use gpui::{Context, EventEmitter, IntoElement, Render, Window};
+use settings::NotificationsPosition;
+
+use crate::notifications::model::{ChangeKind, ItemId, Model, Node, Notification, Priority, Run};
+use crate::notifications::row::RowLayout;
+
+/// What a notification asks the window to do.
+#[derive(Clone)]
+pub enum NotificationsEvent {
+    /// A button of a notification.
+    Run(Run),
+    /// A link to `command:<id>`.
+    Command(String),
+    /// Any other link.
+    OpenUrl(String),
+}
+
+pub struct Notifications {
+    pub model: Model,
+    /// `workbench.notifications.position`.
+    pub position: NotificationsPosition,
+    /// The status bar shows: the toasts are above it.
+    pub status_bar: bool,
+    /// The notifications shown as toasts, newest first.
+    toasts: Vec<ItemId>,
+    /// The toast under the mouse.
+    hovered: Option<ItemId>,
+    /// How each shown notification was laid out at the last draw.
+    layouts: HashMap<ItemId, RowLayout>,
+}
+
+impl EventEmitter<NotificationsEvent> for Notifications {}
+
+impl Default for Notifications {
+    fn default() -> Self {
+        Self::new()
+    }
+}
+
+impl Notifications {
+    pub fn new() -> Self {
+        Self {
+            model: Model::default(),
+            position: NotificationsPosition::BottomRight,
+            status_bar: true,
+            toasts: Vec::new(),
+            hovered: None,
+            layouts: HashMap::new(),
+        }
+    }
+
+    /// Shows a notification: `INotificationService.notify`. `None` when it has nothing to show.
+    // The app shows its first notifications from Task 8 of P25 on.
+    #[cfg_attr(not(test), allow(dead_code))]
+    pub fn add(&mut self, notification: Notification, cx: &mut Context<Self>) -> Option<ItemId> {
+        let id = self.model.add(notification);
+        self.changed(cx);
+        id
+    }
+
+    pub fn close(&mut self, id: ItemId, cx: &mut Context<Self>) {
+        self.model.close(id);
+        self.changed(cx);
+    }
+
+    pub fn expand(&mut self, id: ItemId, cx: &mut Context<Self>) {
+        self.model.expand(id);
+        self.changed(cx);
+    }
+
+    pub fn collapse(&mut self, id: ItemId, cx: &mut Context<Self>) {
+        self.model.collapse(id);
+        self.changed(cx);
+    }
+
+    /// Changes the progress of a notification, or anything else of the model.
+    #[cfg(test)]
+    pub fn update_progress(
+        &mut self,
+        _id: ItemId,
+        change: impl FnOnce(&mut Model),
+        cx: &mut Context<Self>,
+    ) {
+        change(&mut self.model);
+        self.changed(cx);
+    }
+
+    /// Runs a button of the notification, and closes it unless the button keeps it open.
+    pub fn run_button(&mut self, id: ItemId, index: usize, cx: &mut Context<Self>) {
+        let Some(action) = self
+            .model
+            .get(id)
+            .and_then(|item| item.actions.primary.get(index))
+            .filter(|action| action.enabled)
+            .cloned()
+        else {
+            return;
+        };
+        cx.emit(NotificationsEvent::Run(action.run.clone()));
+        if !action.keep_open {
+            self.close(id, cx);
+        }
+    }
+
+    /// Opens the message's link with this index: `command:` runs a command.
+    pub fn open_link(&mut self, id: ItemId, index: usize, cx: &mut Context<Self>) {
+        let Some(item) = self.model.get(id) else {
+            return;
+        };
+        let href = item
+            .message
+            .nodes
+            .iter()
+            .filter_map(|node| match node {
+                Node::Link(link) => Some(link.href.clone()),
+                Node::Text(_) => None,
+            })
+            .nth(index);
+        if let Some(href) = href {
+            match href.strip_prefix("command:") {
+                Some(command) => cx.emit(NotificationsEvent::Command(command.to_owned())),
+                None => cx.emit(NotificationsEvent::OpenUrl(href)),
+            }
+        }
+    }
+
+    /// How many lines the notification's message took at the last draw, expanded.
+    #[cfg(test)]
+    pub fn message_lines(&self, id: ItemId) -> Option<usize> {
+        self.layouts.get(&id).map(|layout| layout.lines)
+    }
+
+    /// What the second row says of the source: `Source: {0}`, while it is expanded.
+    #[cfg(test)]
+    pub fn source_text(&self, id: ItemId) -> Option<String> {
+        let item = self.model.get(id)?;
+        let source = item.source_label()?;
+        item.expanded().then(|| format!("Source: {source}"))
+    }
+
+    fn set_hovered(&mut self, id: ItemId, hovered: bool, cx: &mut Context<Self>) {
+        if hovered {
+            self.hovered = Some(id);
+        } else if self.hovered == Some(id) {
+            self.hovered = None;
+        }
+        cx.notify();
+    }
+
+    /// Takes what changed in the model into the toasts.
+    fn changed(&mut self, cx: &mut Context<Self>) {
+        for change in self.model.take_changes() {
+            match change.kind {
+                ChangeKind::Add => {
+                    let silent = self
+                        .model
+                        .get(change.item)
+                        .is_none_or(|item| item.priority == Priority::Silent);
+                    if !silent {
+                        self.toasts.insert(0, change.item);
+                        self.model.update_visibility(change.item, true);
+                    }
+                }
+                ChangeKind::Remove => {
+                    self.toasts.retain(|id| *id != change.item);
+                    self.layouts.remove(&change.item);
+                    if self.hovered == Some(change.item) {
+                        self.hovered = None;
+                    }
+                }
+                ChangeKind::Content(_) | ChangeKind::ExpandCollapse => {}
+            }
+        }
+        cx.notify();
+    }
+}
+
+impl Render for Notifications {
+    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
+        toasts::render(self, window, cx)
+    }
+}
diff --git a/crates/ui/src/notifications/model.rs b/crates/ui/src/notifications/model.rs
index b0423fc..180ae05 100644
--- a/crates/ui/src/notifications/model.rs
+++ b/crates/ui/src/notifications/model.rs
@@ -10,7 +10,9 @@ use std::collections::HashMap;
 use std::fmt;
 use std::rc::Rc;
 
-use gpui::{App, Window};
+use gpui::{Context, Window};
+
+use crate::shell::Shell;
 
 /// `NotificationViewItem.MAX_MESSAGE_LENGTH`, counted in characters (VS Code counts UTF-16 units).
 const MAX_MESSAGE_LENGTH: usize = 1000;
@@ -196,8 +198,8 @@ impl Source {
     }
 }
 
-/// What a button or a menu item of a notification does.
-pub type Run = Rc<dyn Fn(&mut Window, &mut App)>;
+/// What a button or a menu item of a notification does, in the window.
+pub type Run = Rc<dyn Fn(&mut Shell, &mut Window, &mut Context<Shell>)>;
 
 /// A button, or an item of the notification's gear menu: VS Code's `IAction`, and
 /// `ChoiceAction`'s `keepOpen`.
@@ -212,7 +214,11 @@ pub struct Action {
 }
 
 impl Action {
-    pub fn new(id: &str, label: &str, run: impl Fn(&mut Window, &mut App) + 'static) -> Self {
+    pub fn new(
+        id: &str,
+        label: &str,
+        run: impl Fn(&mut Shell, &mut Window, &mut Context<Shell>) + 'static,
+    ) -> Self {
         Self {
             id: id.to_owned(),
             label: label.to_owned(),
@@ -814,7 +820,7 @@ mod tests {
     use super::*;
 
     fn noop() -> Action {
-        Action::new("id", "label", |_, _| {})
+        Action::new("id", "label", |_, _, _| {})
     }
 
     fn info(message: impl Into<Text>) -> Notification {
@@ -1052,7 +1058,7 @@ mod tests {
         model.update_severity(id, Severity::Warning);
         model.update_actions(
             id,
-            Actions::primary(vec![Action::new("id2", "label", |_, _| {})]),
+            Actions::primary(vec![Action::new("id2", "label", |_, _, _| {})]),
         );
         assert_eq!(
             kinds(&mut model),
diff --git a/crates/ui/src/notifications/row.rs b/crates/ui/src/notifications/row.rs
new file mode 100644
index 0000000..c16f41e
--- /dev/null
+++ b/crates/ui/src/notifications/row.rs
@@ -0,0 +1,411 @@
+//! A notification as a row: VS Code 1.150.0's `NotificationRenderer` and
+//! `NotificationTemplateRenderer` in `notificationsViewer.ts`, its height from
+//! `NotificationsListDelegate`, and its sizes from `media/notificationsList.css` and
+//! `notificationsActions.css` (MIT, Copyright (c) Microsoft Corporation). A row is 42 px: 10 px
+//! above and below a 22 px line with the severity's icon, the message and, under the mouse or
+//! while expanded, the toolbar (expand or collapse, close). Expanded, the message wraps, and a
+//! second row of 42 px shows the source and the buttons. A 2 px bar along the bottom shows the
+//! progress.
+
+use std::ops::Range;
+use std::time::Duration;
+
+use gpui::{
+    Animation, AnimationExt, AnyElement, Context, HighlightStyle, InteractiveText, IntoElement,
+    SharedString, StyledText, Window, div, prelude::*, px, rgba, svg,
+};
+use settings::NotificationsPosition;
+
+use crate::colors::Colors;
+use crate::icons;
+use crate::notifications::Notifications;
+use crate::notifications::model::{Item, ItemId, Node, Severity};
+
+/// `NotificationsListDelegate.ROW_HEIGHT` and `LINE_HEIGHT`.
+pub const ROW_HEIGHT: f32 = 42.0;
+pub const LINE_HEIGHT: f32 = 22.0;
+/// The width VS Code measures a message at: the notifications' widest.
+const MEASURE_WIDTH: f32 = 450.0;
+const PADDING_X: f32 = 5.0;
+const PADDING_Y: f32 = 10.0;
+const ICON_WIDTH: f32 = 16.0;
+const ICON_MARGIN: f32 = 4.0;
+const ACTION_SIZE: f32 = 22.0;
+const ACTION_ICON: f32 = 16.0;
+const ACTION_MARGIN: f32 = 4.0;
+const FONT_SIZE: f32 = 13.0;
+const SOURCE_FONT_SIZE: f32 = 12.0;
+/// `.monaco-text-button`: 4 px by 8 px inside, a 1 px border, 16 px lines of 12 px text; 4 px
+/// by 5 px around it.
+const BUTTON_PADDING_X: f32 = 8.0;
+const BUTTON_PADDING_Y: f32 = 4.0;
+const BUTTON_MARGIN_X: f32 = 5.0;
+const BUTTON_MARGIN_Y: f32 = 4.0;
+const BUTTON_LINE: f32 = 16.0;
+const BUTTON_RADIUS: f32 = 4.0;
+const PROGRESS_HEIGHT: f32 = 2.0;
+/// The moving part of a progress bar without a total: 2% of it, across in 4 s
+/// (`progressbar.css`).
+const PROGRESS_BIT: f32 = 0.02;
+const PROGRESS_DURATION: Duration = Duration::from_secs(4);
+
+/// What a row needs from the text before it is drawn.
+#[derive(Debug, Clone, Copy, PartialEq, Eq)]
+pub struct RowLayout {
+    /// The message's lines, wrapped as when expanded.
+    pub lines: usize,
+}
+
+impl RowLayout {
+    /// The message is longer than its line, so it can be expanded.
+    pub fn overflows(&self) -> bool {
+        self.lines > 1
+    }
+}
+
+/// The buttons of the toolbar: `computePreferredHeight` counts them to know the message's
+/// width.
+fn toolbar_actions(item: &Item) -> usize {
+    usize::from(!item.has_active_progress())
+        + usize::from(item.can_collapse())
+        + usize::from(!item.actions.secondary.is_empty())
+}
+
+/// Wraps the message as `computePreferredHeight` does: at 450 px less the padding, the icon and
+/// the toolbar.
+pub fn measure(item: &Item, window: &mut Window) -> RowLayout {
+    let actions = toolbar_actions(item) as f32;
+    let width = MEASURE_WIDTH - (10.0 + 30.0 + actions * 30.0 - (actions - 1.0).max(0.0) * 4.0);
+    let text: SharedString = item.message.to_string().into();
+    let run = window.text_style().to_run(text.len());
+    let lines = window
+        .text_system()
+        .shape_text(text, px(FONT_SIZE), &[run], Some(px(width)), None)
+        .map(|lines| {
+            lines
+                .iter()
+                .map(|line| line.wrap_boundaries().len() + 1)
+                .sum()
+        })
+        .unwrap_or(1);
+    RowLayout { lines }
+}
+
+/// `NotificationsListDelegate.getHeight`: one row; expanded, the message's other lines, and a
+/// second row for the source and the buttons.
+pub fn height(item: &Item, layout: RowLayout) -> f32 {
+    if !item.expanded() {
+        return ROW_HEIGHT;
+    }
+    let mut height = ROW_HEIGHT + LINE_HEIGHT * layout.lines.saturating_sub(1) as f32;
+    if item.source.is_some() || !item.actions.primary.is_empty() {
+        height += ROW_HEIGHT;
+    }
+    height
+}
+
+/// Whether the expand or collapse button shows: when collapsing is possible and there is
+/// something more to show (`renderSecondaryActions`).
+fn shows_expand_collapse(item: &Item, layout: RowLayout) -> bool {
+    item.can_collapse() && (item.expanded() || item.source.is_some() || layout.overflows())
+}
+
+fn part(part: &str, id: ItemId) -> SharedString {
+    format!("notification-{part}-{}", id.0).into()
+}
+
+fn severity_icon(severity: Severity, colors: &Colors) -> (&'static str, u32) {
+    match severity {
+        Severity::Info => (icons::INFO, colors.notifications_info_icon),
+        Severity::Warning => (icons::WARNING, colors.notifications_warning_icon),
+        Severity::Error => (icons::ERROR, colors.notifications_error_icon),
+    }
+}
+
+/// A notification's row, `width` wide.
+pub fn row(
+    item: &Item,
+    layout: RowLayout,
+    toolbar: bool,
+    position: NotificationsPosition,
+    colors: &Colors,
+    cx: &mut Context<Notifications>,
+) -> AnyElement {
+    let id = item.id;
+    let expanded = item.expanded();
+    let (icon, icon_color) = severity_icon(item.severity, colors);
+    let icon = div()
+        .debug_selector(move || part("icon", id).into())
+        .flex_none()
+        .w(px(ICON_WIDTH))
+        .h(px(LINE_HEIGHT))
+        .mx(px(ICON_MARGIN))
+        .flex()
+        .items_center()
+        .child(
+            svg()
+                .data(icon.as_bytes())
+                .size(px(ICON_WIDTH))
+                .text_color(rgba(icon_color)),
+        );
+    let message = div()
+        .debug_selector(move || part("message", id).into())
+        .flex_1()
+        .min_w_0()
+        .line_height(px(LINE_HEIGHT))
+        .when(!expanded, |message| message.truncate())
+        .child(message_text(item, colors, cx));
+    let main = div()
+        .flex()
+        .flex_row()
+        .flex_1()
+        .child(icon)
+        .child(message)
+        .when(toolbar || expanded, |main| {
+            main.child(toolbar_buttons(item, layout, position, colors, cx))
+        });
+    let details = expanded.then(|| details_row(item, colors, cx));
+    div()
+        .relative()
+        .size_full()
+        .px(px(PADDING_X))
+        .py(px(PADDING_Y))
+        .flex()
+        .flex_col()
+        .child(main)
+        .children(details)
+        .children(progress_bar(item, colors))
+        .into_any_element()
+}
+
+/// The message, with its links in their color; a click on one opens it.
+fn message_text(item: &Item, colors: &Colors, cx: &mut Context<Notifications>) -> AnyElement {
+    let id = item.id;
+    let mut text = String::new();
+    let mut links: Vec<Range<usize>> = Vec::new();
+    for node in &item.message.nodes {
+        let start = text.len();
+        match node {
+            Node::Text(value) => text.push_str(value),
+            Node::Link(link) => {
+                text.push_str(&link.label);
+                links.push(start..text.len());
+            }
+        }
+    }
+    if links.is_empty() {
+        return SharedString::from(text).into_any_element();
+    }
+    let link_color = colors.notification_link_fg;
+    let styled = StyledText::new(text).with_highlights(links.iter().map(|range| {
+        (
+            range.clone(),
+            HighlightStyle {
+                color: Some(rgba(link_color).into()),
+                ..HighlightStyle::default()
+            },
+        )
+    }));
+    let this = cx.weak_entity();
+    InteractiveText::new(part("text", id), styled)
+        .on_click(links, move |index, _, cx| {
+            let _ = this.update(cx, |notifications, cx| {
+                notifications.open_link(id, index, cx)
+            });
+        })
+        .into_any_element()
+}
+
+/// The toolbar at the end of the first row: expand or collapse, and close unless the progress
+/// runs. Each 22 px button has 4 px after it, the first 4 px before it too.
+fn toolbar_buttons(
+    item: &Item,
+    layout: RowLayout,
+    position: NotificationsPosition,
+    colors: &Colors,
+    cx: &mut Context<Notifications>,
+) -> AnyElement {
+    let id = item.id;
+    let top = position == NotificationsPosition::TopRight;
+    let mut buttons = Vec::new();
+    if shows_expand_collapse(item, layout) {
+        if item.expanded() {
+            let icon = if top {
+                icons::CHEVRON_UP
+            } else {
+                icons::CHEVRON_DOWN
+            };
+            buttons.push(
+                action_button(part("collapse", id), icon, colors)
+                    .on_click(
+                        cx.listener(move |notifications, _, _, cx| notifications.collapse(id, cx)),
+                    )
+                    .into_any_element(),
+            );
+        } else {
+            let icon = if top {
+                icons::CHEVRON_DOWN
+            } else {
+                icons::CHEVRON_UP
+            };
+            buttons.push(
+                action_button(part("expand", id), icon, colors)
+                    .on_click(
+                        cx.listener(move |notifications, _, _, cx| notifications.expand(id, cx)),
+                    )
+                    .into_any_element(),
+            );
+        }
+    }
+    if !item.has_active_progress() {
+        buttons.push(
+            action_button(part("close", id), icons::CLOSE, colors)
+                .on_click(cx.listener(move |notifications, _, _, cx| notifications.close(id, cx)))
+                .into_any_element(),
+        );
+    }
+    div()
+        .flex_none()
+        .h(px(ACTION_SIZE))
+        .pl(px(ACTION_MARGIN))
+        .flex()
+        .flex_row()
+        .children(buttons)
+        .into_any_element()
+}
+
+fn action_button(
+    name: SharedString,
+    icon: &'static str,
+    colors: &Colors,
+) -> gpui::Stateful<gpui::Div> {
+    let hover = colors.toolbar_hover;
+    let selector = name.clone();
+    div()
+        .id(name)
+        .debug_selector(move || selector.to_string())
+        .flex_none()
+        .size(px(ACTION_SIZE))
+        .mr(px(ACTION_MARGIN))
+        .rounded(px(5.0))
+        .flex()
+        .items_center()
+        .justify_center()
+        .hover(move |style| style.bg(rgba(hover)))
+        .child(
+            svg()
+                .data(icon.as_bytes())
+                .size(px(ACTION_ICON))
+                .text_color(rgba(colors.icon)),
+        )
+}
+
+/// The second row, while expanded: the source at the start, the buttons at the end.
+fn details_row(item: &Item, colors: &Colors, cx: &mut Context<Notifications>) -> AnyElement {
+    let id = item.id;
+    let source = item.source_label().map(|label| {
+        div()
+            .debug_selector(move || part("source", id).into())
+            .text_size(px(SOURCE_FONT_SIZE))
+            .truncate()
+            .child(SharedString::from(format!("Source: {label}")))
+    });
+    let buttons: Vec<AnyElement> = item
+        .actions
+        .primary
+        .iter()
+        .enumerate()
+        .map(|(index, action)| {
+            let (bg, fg, hover, border) = if index == 0 {
+                (
+                    colors.button_bg,
+                    colors.button_fg,
+                    colors.button_hover_bg,
+                    colors.button_border,
+                )
+            } else {
+                (
+                    colors.button_secondary_bg,
+                    colors.button_secondary_fg,
+                    colors.button_secondary_hover_bg,
+                    colors.button_secondary_border,
+                )
+            };
+            let name: SharedString = format!("notification-button-{}-{index}", id.0).into();
+            let selector = name.clone();
+            div()
+                .id(name)
+                .debug_selector(move || selector.to_string())
+                .flex_none()
+                .mx(px(BUTTON_MARGIN_X))
+                .my(px(BUTTON_MARGIN_Y))
+                .px(px(BUTTON_PADDING_X))
+                .py(px(BUTTON_PADDING_Y))
+                .border_1()
+                .border_color(rgba(border))
+                .rounded(px(BUTTON_RADIUS))
+                .bg(rgba(bg))
+                .text_color(rgba(fg))
+                .text_size(px(SOURCE_FONT_SIZE))
+                .line_height(px(BUTTON_LINE))
+                .truncate()
+                .when(!action.enabled, |button| button.opacity(0.4))
+                .when(action.enabled, |button| {
+                    button.hover(move |style| style.bg(rgba(hover)))
+                })
+                .child(SharedString::from(action.label.clone()))
+                .on_click(cx.listener(move |notifications, _, _, cx| {
+                    notifications.run_button(id, index, cx)
+                }))
+                .into_any_element()
+        })
+        .collect();
+    div()
+        .flex_none()
+        .flex()
+        .flex_row()
+        .items_center()
+        .pl(px(PADDING_X))
+        .overflow_hidden()
+        .child(div().flex_1().min_w_0().children(source))
+        .child(
+            div()
+                .flex_none()
+                .flex()
+                .flex_row()
+                .overflow_hidden()
+                .children(buttons),
+        )
+        .into_any_element()
+}
+
+/// The bar along the bottom while the progress runs: as far as it is with a total, a part that
+/// moves across without one.
+fn progress_bar(item: &Item, colors: &Colors) -> Option<AnyElement> {
+    if !item.has_active_progress() {
+        return None;
+    }
+    let state = item.progress()?;
+    let id = item.id;
+    let bar = div()
+        .debug_selector(move || part("progress", id).into())
+        .absolute()
+        .bottom_0()
+        .h(px(PROGRESS_HEIGHT))
+        .bg(rgba(colors.progress_bar_bg));
+    if state.infinite {
+        return Some(
+            bar.left_0()
+                .w(gpui::relative(PROGRESS_BIT))
+                .with_animation(
+                    ("notification-progress", id.0),
+                    Animation::new(PROGRESS_DURATION).repeat(),
+                    |bar, delta| bar.left(gpui::relative(delta * (1.0 - PROGRESS_BIT))),
+                )
+                .into_any_element(),
+        );
+    }
+    let total = state.total.unwrap_or(100).max(1) as f32;
+    let worked = (state.worked.unwrap_or(0) as f32 / total).min(1.0);
+    Some(bar.left_0().w(gpui::relative(worked)).into_any_element())
+}
diff --git a/crates/ui/src/notifications/toasts.rs b/crates/ui/src/notifications/toasts.rs
index c6076aa..047f663 100644
--- a/crates/ui/src/notifications/toasts.rs
+++ b/crates/ui/src/notifications/toasts.rs
@@ -1,7 +1,102 @@
 //! The toasts: VS Code 1.150.0's `notificationsToasts.ts` and `media/notificationsToasts.css`
 //! (MIT, Copyright (c) Microsoft Corporation). New notifications show at the bottom right, 3 px
-//! from the window's side and above the status bar, newest at the bottom, each 4 px apart and
-//! at most 450 px wide, 4 px corners with VS Code's large shadow.
+//! from the window's side and above the status bar, the newest at the top, each with 4 px
+//! around it and at most 450 px wide, with 4 px corners and VS Code's large shadow.
+
+use gpui::{AnyElement, BoxShadow, Context, IntoElement, Window, div, point, prelude::*, px, rgba};
+
+use crate::active_theme;
+use crate::notifications::Notifications;
+use crate::notifications::row;
+
+/// `NotificationsToasts.MAX_WIDTH`.
+const MAX_WIDTH: f32 = 450.0;
+/// From the window's side, and from the bottom: `notificationsToasts.css`.
+const INSET: f32 = 3.0;
+const STATUS_BAR_HEIGHT: f32 = 22.0;
+/// Around each toast.
+const TOAST_MARGIN: f32 = 4.0;
+const RADIUS: f32 = 4.0;
+/// `--vscode-shadow-lg`.
+const SHADOW_BLUR: f32 = 12.0;
+const SHADOW: u32 = 0x00000024;
+
+/// The toasts, at the bottom right of the window.
+pub fn render(
+    notifications: &mut Notifications,
+    window: &mut Window,
+    cx: &mut Context<Notifications>,
+) -> AnyElement {
+    let colors = active_theme::colors(cx);
+    let viewport = window.viewport_size();
+    // `computeMaxDimensions`: 8 px from each side at most.
+    let width = MAX_WIDTH.min(viewport.width.as_f32() - 2.0 * 8.0).max(0.0);
+    let mut elements = Vec::new();
+    for id in notifications.toasts.clone() {
+        let Some(item) = notifications.model.get(id) else {
+            continue;
+        };
+        let layout = row::measure(item, window);
+        // A notification that shows nothing more expanded is not expanded
+        // (`collapse(true)` in `getHeight`).
+        if item.expanded() && row::height(item, layout) == row::ROW_HEIGHT {
+            notifications.model.collapse_quietly(id);
+        }
+        notifications.layouts.insert(id, layout);
+        let Some(item) = notifications.model.get(id) else {
+            continue;
+        };
+        let height = row::height(item, layout);
+        let hovered = notifications.hovered == Some(id);
+        let content = row::row(item, layout, hovered, notifications.position, &colors, cx);
+        let border = colors.notification_toast_border;
+        let toast = div()
+            .id(("notification-toast", id.0))
+            .m(px(TOAST_MARGIN))
+            .rounded(px(RADIUS))
+            .when(border & 0xff != 0, |toast| {
+                toast.border_1().border_color(rgba(border))
+            })
+            .bg(rgba(colors.notifications_bg))
+            .text_color(rgba(colors.notifications_fg))
+            .text_size(px(13.0))
+            .shadow(vec![BoxShadow {
+                color: rgba(SHADOW).into(),
+                offset: point(px(0.0), px(0.0)),
+                blur_radius: px(SHADOW_BLUR),
+                spread_radius: px(0.0),
+                inset: false,
+            }])
+            .occlude()
+            .on_hover(cx.listener(move |notifications, hovered: &bool, _, cx| {
+                notifications.set_hovered(id, *hovered, cx)
+            }))
+            .child(
+                div()
+                    .debug_selector(move || format!("notification-toast-{}", id.0))
+                    .w(px(width))
+                    .h(px(height))
+                    .overflow_hidden()
+                    .rounded(px(RADIUS))
+                    .child(content),
+            );
+        elements.push(toast.into_any_element());
+    }
+    let bottom = if notifications.status_bar {
+        STATUS_BAR_HEIGHT + INSET
+    } else {
+        INSET
+    };
+    div()
+        .debug_selector(|| "notification-toasts".into())
+        .absolute()
+        .right(px(INSET))
+        .bottom(px(bottom))
+        .flex()
+        .flex_col()
+        .children(elements)
+        .into_any_element()
+}
 
 #[cfg(test)]
 mod tests {
@@ -64,21 +159,22 @@ mod tests {
         let id = notify(&shell, Notification::new(Severity::Info, "Hello"), cx);
 
         // 3 px from the right, 25 px from the bottom (the 22 px status bar and 3), the toast 4 px
-        // inside that; 450 wide and one 42 px row: 10 px above and below a 22 px line.
+        // inside that, in the palette's 1 px border; 450 wide and one 42 px row: 10 px above and
+        // below a 22 px line.
         let toast = bounds(cx, part("toast", id));
         assert_eq!(
             toast,
-            Bounds::new(point(px(743.0), px(729.0)), size(px(450.0), px(42.0)))
+            Bounds::new(point(px(742.0), px(728.0)), size(px(450.0), px(42.0)))
         );
         // The icon 5 px and 4 px in, 16 px wide and as high as the line; the message 4 px after
         // it.
         let icon = bounds(cx, part("icon", id));
         assert_eq!(
             icon,
-            Bounds::new(point(px(752.0), px(739.0)), size(px(16.0), px(22.0)))
+            Bounds::new(point(px(751.0), px(738.0)), size(px(16.0), px(22.0)))
         );
         let message = bounds(cx, part("message", id));
-        assert_eq!(message.origin, point(px(772.0), px(739.0)));
+        assert_eq!(message.origin, point(px(771.0), px(738.0)));
         assert_eq!(message.size.height, px(22.0));
     }
 
diff --git a/crates/ui/src/shell.rs b/crates/ui/src/shell.rs
index 254943b..16321d4 100644
--- a/crates/ui/src/shell.rs
+++ b/crates/ui/src/shell.rs
@@ -28,6 +28,8 @@ use crate::keymap::{self, RunCommand};
 use crate::layout::{
     LayoutInput, PanelInput, SashTarget, Side, default_panel_size, default_side_bar_width,
 };
+use crate::notifications::model::{ItemId, Notification};
+use crate::notifications::{Notifications, NotificationsEvent};
 use crate::panel::{self, PanelAction};
 use crate::parts;
 use crate::quick_access::{Closing, QuickInput};
@@ -119,6 +121,8 @@ pub struct Shell {
     pub quick_closing: Option<Closing>,
     /// How many picks were opened: each animates anew.
     pub quick_opened: usize,
+    /// The notifications, shown as toasts.
+    pub notifications: Entity<Notifications>,
 }
 
 impl Shell {
@@ -231,6 +235,11 @@ impl Shell {
                 })
             })
             .unwrap_or_default();
+        let notifications = cx.new(|_| Notifications::new());
+        cx.subscribe_in(&notifications, window, |shell, _, event, window, cx| {
+            shell.notification_event(event.clone(), window, cx);
+        })
+        .detach();
         let search_view = cx.new(SearchView::new);
         cx.subscribe_in(&search_view, window, |shell, _, event, window, cx| {
             shell.search_view_event(event.clone(), window, cx);
@@ -249,6 +258,7 @@ impl Shell {
             quick_input: None,
             quick_closing: None,
             quick_opened: 0,
+            notifications,
             backend,
             settings: Settings::default(),
             user_files: None,
@@ -278,6 +288,29 @@ impl Shell {
         }
     }
 
+    /// Shows a notification. `None` when it has nothing to show.
+    // The app shows its first notifications from Task 8 of P25 on.
+    #[cfg_attr(not(test), allow(dead_code))]
+    pub fn notify(&mut self, notification: Notification, cx: &mut Context<Self>) -> Option<ItemId> {
+        self.notifications
+            .update(cx, |notifications, cx| notifications.add(notification, cx))
+    }
+
+    fn notification_event(
+        &mut self,
+        event: NotificationsEvent,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        match event {
+            NotificationsEvent::Run(run) => run(self, window, cx),
+            NotificationsEvent::Command(id) => {
+                self.run(&id, window, cx);
+            }
+            NotificationsEvent::OpenUrl(url) => cx.open_url(&url),
+        }
+    }
+
     pub fn save_placement(&mut self, window: &Window, cx: &mut Context<Self>) {
         if let Some(store) = &self.store {
             window_state::save(window, cx, store);
@@ -450,6 +483,16 @@ impl Render for Shell {
             .map(|bounds| self.render_status_bar(bounds, &colors, cx));
 
         let sashes = self.render_sashes(&parts.sashes, &colors, cx);
+        // The toasts sit above the status bar while it shows.
+        let status_bar_shown = parts.status_bar.is_some();
+        let position = self.settings.workbench.notifications_position;
+        let frame = self.notifications.read(cx);
+        if frame.status_bar != status_bar_shown || frame.position != position {
+            self.notifications.update(cx, |notifications, _| {
+                notifications.status_bar = status_bar_shown;
+                notifications.position = position;
+            });
+        }
         let quick_pick = self.render_quick_pick(cx);
 
         div()
@@ -479,6 +522,7 @@ impl Render for Shell {
             .children(panel)
             .children(status_bar)
             .children(sashes)
+            .child(self.notifications.clone())
             .children(quick_pick)
             .children(self.context_menu.as_ref().map(|(menu, _)| menu.clone()))
     }
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p ui --lib notifications`, then `cargo test --workspace --no-fail-fast`.
Expect: PASS: 9 toast tests and Task 1's 14. The workspace passes but for `excluded_paths_are_not_reported` of `backend`, which fails on `main` too.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the code with:

```text
feat(ui): a notification shows as a toast, drawn as VS Code draws it
```

---

### Task 4: Toasts hide, stack and show where VS Code shows them

Commits on `wip/p25-plan`: `ee6ef73` (test(ui): toasts hide, stack and show where VS Code shows them) and `0ce7304` (feat(ui): toasts hide, stack and show where VS Code shows them).

**Files:**
- Modify: `crates/ui/src/notifications/toasts.rs`, `crates/ui/src/notifications.rs`, `crates/ui/src/shell.rs`
- Test: `crates/ui/src/notifications/toasts.rs`

**Interfaces:**
- Consumes: Task 3's `Notifications`, `toasts::render()`, `row::height()`; Task 2's `NotificationsPosition`.
- Produces: in `crates/ui/src/notifications.rs`: `Notifications::set_window_active()`, `FADE_IN` (300 ms); toasts purged after 10 s (info), 12 s (warning) or 15 s (error) while the window is active and the toast not hovered; at most 3 toasts, fewer in a low window; more than 3 in 800 ms show 3; the position setting; the slide and fade in. Test helpers in `toasts.rs`: `notify()` (waits `FADE_IN` and draws a frame), `notify_now()`.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/ui/src/notifications/toasts.rs b/crates/ui/src/notifications/toasts.rs
index 047f663..74723ae 100644
--- a/crates/ui/src/notifications/toasts.rs
+++ b/crates/ui/src/notifications/toasts.rs
@@ -103,6 +103,7 @@ mod tests {
     use std::cell::Cell;
     use std::rc::Rc;
     use std::sync::Arc;
+    use std::time::Duration;
 
     use gpui::{
         Bounds, Entity, Modifiers, Pixels, TestAppContext, VisualTestContext, point, px, size,
@@ -113,6 +114,7 @@ mod tests {
         Action, Actions, ItemId, Notification, ProgressStart, Severity, Source, Text,
     };
     use crate::shell::Shell;
+    use settings::NotificationsPosition;
 
     fn start(cx: &mut TestAppContext) -> (Entity<Shell>, &mut VisualTestContext) {
         cx.update(keymap::install);
@@ -381,4 +383,214 @@ mod tests {
         cx.run_until_parked();
         assert!(cx.debug_bounds("side-bar").is_none());
     }
+
+    fn wait(cx: &mut VisualTestContext, seconds: f32) {
+        cx.executor()
+            .advance_clock(Duration::from_secs_f32(seconds));
+        cx.run_until_parked();
+    }
+
+    fn shown_toasts(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<ItemId> {
+        let ids: Vec<ItemId> = shell.read_with(cx, |shell, cx| {
+            shell
+                .notifications
+                .read(cx)
+                .model
+                .notifications()
+                .iter()
+                .map(|item| item.id)
+                .collect()
+        });
+        ids.into_iter()
+            .filter(|id| shown(cx, part("toast", *id)))
+            .collect()
+    }
+
+    #[gpui::test]
+    fn a_toast_hides_after_its_severitys_time_and_the_notification_stays(cx: &mut TestAppContext) {
+        let (shell, cx) = start(cx);
+        let info = notify(&shell, Notification::new(Severity::Info, "Info"), cx);
+        let warning = notify(&shell, Notification::new(Severity::Warning, "Warning"), cx);
+        let error = notify(&shell, Notification::new(Severity::Error, "Error"), cx);
+        wait(cx, 9.9);
+        assert_eq!(shown_toasts(&shell, cx), [error, warning, info]);
+        // Info after 10 s, warnings after 12 s, errors after 15 s.
+        wait(cx, 0.2);
+        assert_eq!(shown_toasts(&shell, cx), [error, warning]);
+        wait(cx, 2.0);
+        assert_eq!(shown_toasts(&shell, cx), [error]);
+        wait(cx, 3.0);
+        assert!(shown_toasts(&shell, cx).is_empty());
+        // The center still has them.
+        assert_eq!(count(&shell, cx), 3);
+        let visible = shell.read_with(cx, |shell, cx| {
+            shell
+                .notifications
+                .read(cx)
+                .model
+                .notifications()
+                .iter()
+                .any(|item| item.visible)
+        });
+        assert!(!visible);
+    }
+
+    #[gpui::test]
+    fn a_toast_under_the_mouse_stays(cx: &mut TestAppContext) {
+        let (shell, cx) = start(cx);
+        let id = notify(&shell, Notification::new(Severity::Info, "Hello"), cx);
+        let toast = bounds(cx, part("toast", id));
+        cx.simulate_mouse_move(toast.center(), None, Modifiers::none());
+        wait(cx, 25.0);
+        assert!(shown(cx, part("toast", id)));
+        cx.simulate_mouse_move(point(px(10.0), px(300.0)), None, Modifiers::none());
+        // The time starts again from the last time it looked: at 30 s.
+        wait(cx, 4.9);
+        assert!(shown(cx, part("toast", id)));
+        wait(cx, 0.2);
+        assert!(!shown(cx, part("toast", id)));
+    }
+
+    #[gpui::test]
+    fn a_sticky_toast_stays(cx: &mut TestAppContext) {
+        let (shell, cx) = start(cx);
+        let id = notify(
+            &shell,
+            Notification::new(Severity::Info, "Hello").sticky(),
+            cx,
+        );
+        wait(cx, 60.0);
+        assert!(shown(cx, part("toast", id)));
+    }
+
+    #[gpui::test]
+    fn a_toast_waits_for_the_window_to_be_active(cx: &mut TestAppContext) {
+        let (shell, cx) = start(cx);
+        let id = notify(&shell, Notification::new(Severity::Info, "Hello"), cx);
+        cx.deactivate_window();
+        wait(cx, 30.0);
+        assert!(shown(cx, part("toast", id)));
+        // Back in the window, it shows its whole time again.
+        cx.update(|window, _| window.activate_window());
+        cx.run_until_parked();
+        wait(cx, 9.9);
+        assert!(shown(cx, part("toast", id)));
+        wait(cx, 0.2);
+        assert!(!shown(cx, part("toast", id)));
+    }
+
+    #[gpui::test]
+    fn at_most_three_toasts_show_and_the_next_shows_when_one_closes(cx: &mut TestAppContext) {
+        let (shell, cx) = start(cx);
+        let mut ids = Vec::new();
+        for index in 0..4 {
+            let message = format!("Message {index}");
+            ids.push(notify(
+                &shell,
+                Notification::new(Severity::Error, message.as_str()),
+                cx,
+            ));
+            wait(cx, 1.0);
+        }
+        // Newest at the top, each 52 px below the one before: 42 px, 1 px borders and 4 px
+        // around each.
+        assert_eq!(shown_toasts(&shell, cx), [ids[3], ids[2], ids[1]]);
+        let top = bounds(cx, part("toast", ids[3]));
+        let next = bounds(cx, part("toast", ids[2]));
+        assert_eq!(next.origin.y - top.origin.y, px(52.0));
+
+        shell.update(cx, |shell, cx| {
+            shell
+                .notifications
+                .update(cx, |notifications, cx| notifications.close(ids[3], cx))
+        });
+        cx.run_until_parked();
+        assert_eq!(shown_toasts(&shell, cx), [ids[2], ids[1], ids[0]]);
+    }
+
+    #[gpui::test]
+    fn many_notifications_at_once_show_three_toasts(cx: &mut TestAppContext) {
+        let (shell, cx) = start(cx);
+        let ids: Vec<ItemId> = (0..5)
+            .map(|index| {
+                let message = format!("Message {index}");
+                notify(
+                    &shell,
+                    Notification::new(Severity::Error, message.as_str()),
+                    cx,
+                )
+            })
+            .collect();
+        assert_eq!(shown_toasts(&shell, cx), [ids[2], ids[1], ids[0]]);
+        // The two after them never show as toasts, even when one closes.
+        shell.update(cx, |shell, cx| {
+            shell
+                .notifications
+                .update(cx, |notifications, cx| notifications.close(ids[2], cx))
+        });
+        cx.run_until_parked();
+        assert_eq!(shown_toasts(&shell, cx), [ids[1], ids[0]]);
+        assert_eq!(count(&shell, cx), 4);
+        // 800 ms on, they show again.
+        wait(cx, 0.9);
+        let later = notify(&shell, Notification::new(Severity::Error, "Later"), cx);
+        assert_eq!(shown_toasts(&shell, cx), [later, ids[1], ids[0]]);
+    }
+
+    #[gpui::test]
+    fn a_low_window_shows_fewer_toasts(cx: &mut TestAppContext) {
+        let (shell, cx) = start(cx);
+        cx.simulate_resize(size(px(800.0), px(200.0)));
+        let first = notify(&shell, Notification::new(Severity::Error, "First"), cx);
+        // 200 less the status bar, the title bar and 24 px leaves 132 px: the first toast gets
+        // all of it, the others 0.618 of it, 82 px, which two toasts of 52 px do not fit in.
+        let second = notify(&shell, Notification::new(Severity::Error, "Second"), cx);
+        assert_eq!(shown_toasts(&shell, cx), [second]);
+        cx.simulate_resize(size(px(800.0), px(300.0)));
+        cx.run_until_parked();
+        assert_eq!(shown_toasts(&shell, cx), [second, first]);
+    }
+
+    fn set_position(
+        shell: &Entity<Shell>,
+        position: NotificationsPosition,
+        cx: &mut VisualTestContext,
+    ) {
+        shell.update(cx, |shell, cx| {
+            shell.settings.workbench.notifications_position = position;
+            cx.notify();
+        });
+        cx.run_until_parked();
+    }
+
+    #[gpui::test]
+    fn toasts_show_where_the_position_setting_says(cx: &mut TestAppContext) {
+        let (shell, cx) = start(cx);
+        let id = notify(&shell, Notification::new(Severity::Info, "Hello"), cx);
+
+        set_position(&shell, NotificationsPosition::BottomLeft, cx);
+        let toast = bounds(cx, part("toast", id));
+        assert_eq!(toast.origin, point(px(8.0), px(728.0)));
+
+        // At the top right, 3 px below the 35 px title bar.
+        set_position(&shell, NotificationsPosition::TopRight, cx);
+        let toast = bounds(cx, part("toast", id));
+        assert_eq!(toast.origin, point(px(742.0), px(43.0)));
+    }
+
+    #[gpui::test]
+    fn without_the_status_bar_toasts_show_3_px_from_the_bottom(cx: &mut TestAppContext) {
+        let (shell, cx) = start(cx);
+        let id = notify(&shell, Notification::new(Severity::Info, "Hello"), cx);
+        shell.update(cx, |shell, cx| {
+            shell.settings.workbench.status_bar_visible = false;
+            cx.notify();
+        });
+        cx.run_until_parked();
+        let toast = bounds(cx, part("toast", id));
+        assert_eq!(
+            toast.origin.y + toast.size.height,
+            px(800.0 - 3.0 - 4.0 - 1.0)
+        );
+    }
 }
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p ui --lib notifications::toasts`.
Expect: FAIL, 7 of 18: `a_toast_under_the_mouse_stays`, `a_toast_waits_for_the_window_to_be_active`, `a_low_window_shows_fewer_toasts`, `at_most_three_toasts_show_and_the_next_shows_when_one_closes`, `a_toast_hides_after_its_severitys_time_and_the_notification_stays`, `many_notifications_at_once_show_three_toasts`, `toasts_show_where_the_position_setting_says`.

Commit the tests alone:

```text
test(ui): toasts hide, stack and show where VS Code shows them
```

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/ui/src/notifications.rs b/crates/ui/src/notifications.rs
index d00270f..64c634d 100644
--- a/crates/ui/src/notifications.rs
+++ b/crates/ui/src/notifications.rs
@@ -11,11 +11,14 @@ pub mod row;
 pub mod toasts;
 
 use std::collections::HashMap;
+use std::time::{Duration, Instant};
 
-use gpui::{Context, EventEmitter, IntoElement, Render, Window};
+use gpui::{Context, EventEmitter, IntoElement, Render, Task, Window};
 use settings::NotificationsPosition;
 
-use crate::notifications::model::{ChangeKind, ItemId, Model, Node, Notification, Priority, Run};
+use crate::notifications::model::{
+    ChangeKind, ItemId, Model, Node, Notification, Priority, Run, Severity,
+};
 use crate::notifications::row::RowLayout;
 
 /// What a notification asks the window to do.
@@ -35,14 +38,37 @@ pub struct Notifications {
     pub position: NotificationsPosition,
     /// The status bar shows: the toasts are above it.
     pub status_bar: bool,
-    /// The notifications shown as toasts, newest first.
+    /// The title bar shows: toasts at the top right are below it.
+    pub title_bar: bool,
+    /// The notifications that have a toast, newest first; those that do not fit are not drawn.
     toasts: Vec<ItemId>,
     /// The toast under the mouse.
     hovered: Option<ItemId>,
     /// How each shown notification was laid out at the last draw.
     layouts: HashMap<ItemId, RowLayout>,
+    /// The window is the active one: toasts wait for it before they start to hide.
+    window_active: bool,
+    /// The timer that hides each toast.
+    purges: HashMap<ItemId, Task<()>>,
+    /// Toasts whose time ran out while the window was not active.
+    waiting: Vec<ItemId>,
+    /// `IntervalCounter`: when the toasts being counted started, and how many there were.
+    added: Option<(Instant, usize)>,
 }
 
+/// `NotificationsToasts.PURGE_TIMEOUT`.
+fn purge_timeout(severity: Severity) -> Duration {
+    match severity {
+        Severity::Info => Duration::from_secs(10),
+        Severity::Warning => Duration::from_secs(12),
+        Severity::Error => Duration::from_secs(15),
+    }
+}
+
+/// `SPAM_PROTECTION`: no more than 3 toasts in 800 ms.
+const SPAM_INTERVAL: Duration = Duration::from_millis(800);
+const SPAM_LIMIT: usize = 3;
+
 impl EventEmitter<NotificationsEvent> for Notifications {}
 
 impl Default for Notifications {
@@ -57,9 +83,14 @@ impl Notifications {
             model: Model::default(),
             position: NotificationsPosition::BottomRight,
             status_bar: true,
+            title_bar: true,
             toasts: Vec::new(),
             hovered: None,
             layouts: HashMap::new(),
+            window_active: true,
+            purges: HashMap::new(),
+            waiting: Vec::new(),
+            added: None,
         }
     }
 
@@ -152,6 +183,85 @@ impl Notifications {
         item.expanded().then(|| format!("Source: {source}"))
     }
 
+    /// The window became active or stopped being: toasts whose time ran out meanwhile start it
+    /// again.
+    pub fn set_window_active(&mut self, active: bool, cx: &mut Context<Self>) {
+        self.window_active = active;
+        if active {
+            for id in std::mem::take(&mut self.waiting) {
+                self.arm(id, cx);
+            }
+        }
+    }
+
+    /// `addToast`: a toast for the notification, unless too many came at once.
+    fn add_toast(&mut self, id: ItemId, cx: &mut Context<Self>) {
+        let Some(item) = self.model.get(id) else {
+            return;
+        };
+        if item.priority == Priority::Silent {
+            return;
+        }
+        let now = cx.background_executor().now();
+        let count = match self.added {
+            Some((start, count)) if now.duration_since(start) <= SPAM_INTERVAL => count + 1,
+            _ => {
+                self.added = Some((now, 0));
+                1
+            }
+        };
+        if let Some(added) = &mut self.added {
+            added.1 = count;
+        }
+        if count > SPAM_LIMIT {
+            return;
+        }
+        self.toasts.insert(0, id);
+        self.arm(id, cx);
+    }
+
+    /// `purgeNotification`: hides the toast after its severity's time, unless then it is sticky,
+    /// under the mouse or the window is not active.
+    fn arm(&mut self, id: ItemId, cx: &mut Context<Self>) {
+        let Some(item) = self.model.get(id) else {
+            return;
+        };
+        let timeout = purge_timeout(item.severity);
+        let task = cx.spawn(async move |this, cx| {
+            cx.background_executor().timer(timeout).await;
+            let _ = this.update(cx, |this, cx| this.purge(id, cx));
+        });
+        self.purges.insert(id, task);
+    }
+
+    fn purge(&mut self, id: ItemId, cx: &mut Context<Self>) {
+        let Some(item) = self.model.get(id) else {
+            return;
+        };
+        if !self.window_active {
+            if !self.waiting.contains(&id) {
+                self.waiting.push(id);
+            }
+        } else if item.sticky() || self.hovered == Some(id) {
+            self.arm(id, cx);
+        } else {
+            self.remove_toast(id, cx);
+        }
+    }
+
+    /// `removeToast`: the notification stays, without its toast.
+    fn remove_toast(&mut self, id: ItemId, cx: &mut Context<Self>) {
+        self.toasts.retain(|toast| *toast != id);
+        self.purges.remove(&id);
+        self.waiting.retain(|waiting| *waiting != id);
+        self.layouts.remove(&id);
+        if self.hovered == Some(id) {
+            self.hovered = None;
+        }
+        self.model.update_visibility(id, false);
+        cx.notify();
+    }
+
     fn set_hovered(&mut self, id: ItemId, hovered: bool, cx: &mut Context<Self>) {
         if hovered {
             self.hovered = Some(id);
@@ -165,23 +275,8 @@ impl Notifications {
     fn changed(&mut self, cx: &mut Context<Self>) {
         for change in self.model.take_changes() {
             match change.kind {
-                ChangeKind::Add => {
-                    let silent = self
-                        .model
-                        .get(change.item)
-                        .is_none_or(|item| item.priority == Priority::Silent);
-                    if !silent {
-                        self.toasts.insert(0, change.item);
-                        self.model.update_visibility(change.item, true);
-                    }
-                }
-                ChangeKind::Remove => {
-                    self.toasts.retain(|id| *id != change.item);
-                    self.layouts.remove(&change.item);
-                    if self.hovered == Some(change.item) {
-                        self.hovered = None;
-                    }
-                }
+                ChangeKind::Add => self.add_toast(change.item, cx),
+                ChangeKind::Remove => self.remove_toast(change.item, cx),
                 ChangeKind::Content(_) | ChangeKind::ExpandCollapse => {}
             }
         }
diff --git a/crates/ui/src/notifications/toasts.rs b/crates/ui/src/notifications/toasts.rs
index 74723ae..e469f8a 100644
--- a/crates/ui/src/notifications/toasts.rs
+++ b/crates/ui/src/notifications/toasts.rs
@@ -3,14 +3,22 @@
 //! from the window's side and above the status bar, the newest at the top, each with 4 px
 //! around it and at most 450 px wide, with 4 px corners and VS Code's large shadow.
 
-use gpui::{AnyElement, BoxShadow, Context, IntoElement, Window, div, point, prelude::*, px, rgba};
+use std::time::Duration;
+
+use gpui::{
+    Animation, AnimationExt, AnyElement, BoxShadow, Context, IntoElement, Window, div, point,
+    prelude::*, px, rgba,
+};
+use settings::NotificationsPosition;
 
 use crate::active_theme;
+use crate::layout::TITLE_BAR_HEIGHT;
 use crate::notifications::Notifications;
 use crate::notifications::row;
 
-/// `NotificationsToasts.MAX_WIDTH`.
+/// `NotificationsToasts.MAX_WIDTH` and `MAX_NOTIFICATIONS`.
 const MAX_WIDTH: f32 = 450.0;
+const MAX_TOASTS: usize = 3;
 /// From the window's side, and from the bottom: `notificationsToasts.css`.
 const INSET: f32 = 3.0;
 const STATUS_BAR_HEIGHT: f32 = 22.0;
@@ -20,8 +28,15 @@ const RADIUS: f32 = 4.0;
 /// `--vscode-shadow-lg`.
 const SHADOW_BLUR: f32 = 12.0;
 const SHADOW: u32 = 0x00000024;
+/// `transition: transform 300ms ease-out, opacity 300ms ease-out`.
+pub const FADE_IN: Duration = Duration::from_millis(300);
+
+/// CSS's `ease-out`, `cubic-bezier(0, 0, 0.58, 1)`.
+fn ease_out(t: f32) -> f32 {
+    crate::quick_pick::cubic_bezier(0.0, 0.0, 0.58, 1.0)(t)
+}
 
-/// The toasts, at the bottom right of the window.
+/// The toasts, where `workbench.notifications.position` puts them.
 pub fn render(
     notifications: &mut Notifications,
     window: &mut Window,
@@ -29,8 +44,23 @@ pub fn render(
 ) -> AnyElement {
     let colors = active_theme::colors(cx);
     let viewport = window.viewport_size();
-    // `computeMaxDimensions`: 8 px from each side at most.
+    // `computeMaxDimensions`: 8 px from each side at most, and the height less the status bar,
+    // the title bar and 12 px above and below.
     let width = MAX_WIDTH.min(viewport.width.as_f32() - 2.0 * 8.0).max(0.0);
+    let mut available = viewport.height.as_f32() - 2.0 * 12.0;
+    if notifications.status_bar {
+        available -= STATUS_BAR_HEIGHT;
+    }
+    if notifications.title_bar {
+        available -= 22.0;
+    }
+    // `layoutContainer`: the first toast may take all of it, the others together 0.618 of it.
+    let mut single = available;
+    let mut multiple = (available * 0.618).round();
+    let border = colors.notification_toast_border;
+    let bordered = border & 0xff != 0;
+    let top_right = notifications.position == NotificationsPosition::TopRight;
+    let mut shown = 0;
     let mut elements = Vec::new();
     for id in notifications.toasts.clone() {
         let Some(item) = notifications.model.get(id) else {
@@ -43,18 +73,36 @@ pub fn render(
             notifications.model.collapse_quietly(id);
         }
         notifications.layouts.insert(id, layout);
+        let Some(height) = notifications
+            .model
+            .get(id)
+            .map(|item| row::height(item, layout))
+        else {
+            continue;
+        };
+        let toast_height = height + if bordered { 2.0 } else { 0.0 };
+        let outer = toast_height + 2.0 * TOAST_MARGIN;
+        single -= outer;
+        multiple -= outer;
+        let fits =
+            shown < MAX_TOASTS && ((shown == 0 && single >= 0.0) || (shown > 0 && multiple >= 0.0));
+        notifications.model.update_visibility(id, fits);
+        if !fits {
+            continue;
+        }
+        shown += 1;
         let Some(item) = notifications.model.get(id) else {
             continue;
         };
-        let height = row::height(item, layout);
         let hovered = notifications.hovered == Some(id);
         let content = row::row(item, layout, hovered, notifications.position, &colors, cx);
-        let border = colors.notification_toast_border;
+        let toast_width = width + if bordered { 2.0 } else { 0.0 };
         let toast = div()
             .id(("notification-toast", id.0))
+            .relative()
             .m(px(TOAST_MARGIN))
             .rounded(px(RADIUS))
-            .when(border & 0xff != 0, |toast| {
+            .when(bordered, |toast| {
                 toast.border_1().border_color(rgba(border))
             })
             .bg(rgba(colors.notifications_bg))
@@ -79,6 +127,20 @@ pub fn render(
                     .overflow_hidden()
                     .rounded(px(RADIUS))
                     .child(content),
+            )
+            // `notification-fade-in`: from its own height below (at the top right, its width to
+            // the right), and transparent.
+            .with_animation(
+                ("notification-fade-in", id.0),
+                Animation::new(FADE_IN).with_easing(ease_out),
+                move |toast, delta| {
+                    let toast = toast.opacity(delta);
+                    if top_right {
+                        toast.left(px(toast_width * (1.0 - delta)))
+                    } else {
+                        toast.top(px(toast_height * (1.0 - delta)))
+                    }
+                },
             );
         elements.push(toast.into_any_element());
     }
@@ -87,15 +149,22 @@ pub fn render(
     } else {
         INSET
     };
-    div()
+    let top = if notifications.title_bar {
+        INSET + TITLE_BAR_HEIGHT
+    } else {
+        INSET
+    };
+    let container = div()
         .debug_selector(|| "notification-toasts".into())
         .absolute()
-        .right(px(INSET))
-        .bottom(px(bottom))
         .flex()
-        .flex_col()
-        .children(elements)
-        .into_any_element()
+        .flex_col();
+    let container = match notifications.position {
+        NotificationsPosition::BottomRight => container.right(px(INSET)).bottom(px(bottom)),
+        NotificationsPosition::BottomLeft => container.left(px(INSET)).bottom(px(bottom)),
+        NotificationsPosition::TopRight => container.right(px(INSET)).top(px(top)),
+    };
+    container.children(elements).into_any_element()
 }
 
 #[cfg(test)]
@@ -109,6 +178,7 @@ mod tests {
         Bounds, Entity, Modifiers, Pixels, TestAppContext, VisualTestContext, point, px, size,
     };
 
+    use super::FADE_IN;
     use crate::keymap;
     use crate::notifications::model::{
         Action, Actions, ItemId, Notification, ProgressStart, Severity, Source, Text,
@@ -123,13 +193,35 @@ mod tests {
         });
         cx.simulate_resize(size(px(1200.0), px(800.0)));
         cx.run_until_parked();
+        // A test's window starts inactive; the app's is active when it opens.
+        cx.update(|window, _| window.activate_window());
+        cx.run_until_parked();
         (shell, cx)
     }
 
+    /// Adds a notification and waits for its toast to fade in.
     fn notify(
         shell: &Entity<Shell>,
         notification: Notification,
         cx: &mut VisualTestContext,
+    ) -> ItemId {
+        let id = notify_now(shell, notification, cx);
+        cx.executor().advance_clock(FADE_IN);
+        next_frame(cx);
+        id
+    }
+
+    /// Tests have no frames of their own: this delivers the one an animation asked for.
+    fn next_frame(cx: &mut VisualTestContext) {
+        cx.update(|window, cx| window.simulate_next_frame(cx));
+        cx.run_until_parked();
+    }
+
+    /// Adds a notification, and draws its toast as it starts to fade in.
+    fn notify_now(
+        shell: &Entity<Shell>,
+        notification: Notification,
+        cx: &mut VisualTestContext,
     ) -> ItemId {
         let id = shell.update(cx, |shell, cx| shell.notify(notification, cx).unwrap());
         cx.run_until_parked();
@@ -387,7 +479,7 @@ mod tests {
     fn wait(cx: &mut VisualTestContext, seconds: f32) {
         cx.executor()
             .advance_clock(Duration::from_secs_f32(seconds));
-        cx.run_until_parked();
+        next_frame(cx);
     }
 
     fn shown_toasts(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<ItemId> {
@@ -406,12 +498,22 @@ mod tests {
             .collect()
     }
 
+    #[gpui::test]
+    fn a_toast_slides_up_and_fades_in(cx: &mut TestAppContext) {
+        let (shell, cx) = start(cx);
+        // It starts its own height lower, 44 px with its borders, and comes up in 300 ms.
+        let id = notify_now(&shell, Notification::new(Severity::Info, "Hello"), cx);
+        assert_eq!(bounds(cx, part("toast", id)).origin.y, px(728.0 + 44.0));
+        wait(cx, 0.3);
+        assert_eq!(bounds(cx, part("toast", id)).origin.y, px(728.0));
+    }
+
     #[gpui::test]
     fn a_toast_hides_after_its_severitys_time_and_the_notification_stays(cx: &mut TestAppContext) {
         let (shell, cx) = start(cx);
-        let info = notify(&shell, Notification::new(Severity::Info, "Info"), cx);
-        let warning = notify(&shell, Notification::new(Severity::Warning, "Warning"), cx);
-        let error = notify(&shell, Notification::new(Severity::Error, "Error"), cx);
+        let info = notify_now(&shell, Notification::new(Severity::Info, "Info"), cx);
+        let warning = notify_now(&shell, Notification::new(Severity::Warning, "Warning"), cx);
+        let error = notify_now(&shell, Notification::new(Severity::Error, "Error"), cx);
         wait(cx, 9.9);
         assert_eq!(shown_toasts(&shell, cx), [error, warning, info]);
         // Info after 10 s, warnings after 12 s, errors after 15 s.
@@ -441,7 +543,8 @@ mod tests {
         let id = notify(&shell, Notification::new(Severity::Info, "Hello"), cx);
         let toast = bounds(cx, part("toast", id));
         cx.simulate_mouse_move(toast.center(), None, Modifiers::none());
-        wait(cx, 25.0);
+        // 25 s after it showed.
+        wait(cx, 24.7);
         assert!(shown(cx, part("toast", id)));
         cx.simulate_mouse_move(point(px(10.0), px(300.0)), None, Modifiers::none());
         // The time starts again from the last time it looked: at 30 s.
@@ -514,7 +617,7 @@ mod tests {
         let ids: Vec<ItemId> = (0..5)
             .map(|index| {
                 let message = format!("Message {index}");
-                notify(
+                notify_now(
                     &shell,
                     Notification::new(Severity::Error, message.as_str()),
                     cx,
@@ -533,7 +636,7 @@ mod tests {
         assert_eq!(count(&shell, cx), 4);
         // 800 ms on, they show again.
         wait(cx, 0.9);
-        let later = notify(&shell, Notification::new(Severity::Error, "Later"), cx);
+        let later = notify_now(&shell, Notification::new(Severity::Error, "Later"), cx);
         assert_eq!(shown_toasts(&shell, cx), [later, ids[1], ids[0]]);
     }
 
diff --git a/crates/ui/src/shell.rs b/crates/ui/src/shell.rs
index 16321d4..b006001 100644
--- a/crates/ui/src/shell.rs
+++ b/crates/ui/src/shell.rs
@@ -240,6 +240,18 @@ impl Shell {
             shell.notification_event(event.clone(), window, cx);
         })
         .detach();
+        // Toasts wait for the window to be active before they start to hide.
+        let active = window.is_window_active();
+        notifications.update(cx, |notifications, cx| {
+            notifications.set_window_active(active, cx)
+        });
+        cx.observe_window_activation(window, |shell, window, cx| {
+            let active = window.is_window_active();
+            shell.notifications.update(cx, |notifications, cx| {
+                notifications.set_window_active(active, cx)
+            });
+        })
+        .detach();
         let search_view = cx.new(SearchView::new);
         cx.subscribe_in(&search_view, window, |shell, _, event, window, cx| {
             shell.search_view_event(event.clone(), window, cx);
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p ui --lib notifications`, then `cargo test --workspace --no-fail-fast`.
Expect: PASS. The workspace passes but for `excluded_paths_are_not_reported` of `backend`, which fails on `main` too.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the code with:

```text
feat(ui): toasts hide, stack and show where VS Code shows them
```

---

### Task 5: The notification center and the status bar's bell behave as VS Code's

Commits on `wip/p25-plan`: `046d3cb` (test(ui): the notification center and the status bar's bell behave as VS Code's) and `caf9db0` (feat(ui): the notification center and the status bar's bell behave as VS Code's).

**Files:**
- Create: `crates/ui/src/notifications/center.rs`
- Modify: `crates/ui/src/notifications.rs`, `crates/ui/src/command_palette.rs`, `crates/ui/src/commands.rs`, `crates/ui/src/context_menu.rs`, `crates/ui/src/icons.rs`, `crates/ui/src/shell.rs`, `crates/ui/src/status_bar.rs`, `crates/ui/src/workspace.rs`
- Test: `crates/ui/src/notifications.rs`, `crates/ui/src/notifications/center.rs`

**Interfaces:**
- Consumes: Tasks 3–4's `Notifications` and rows; P20's status bar items; P22's `ContextMenu`.
- Produces: in `crates/ui/src/notifications/center.rs`: `Notifications::show_center()`, `hide_center()`, `toggle_center()`, `clear_all()`, `can_clear_all()`, `center_title()`, `bell()`, `render()`; `Shell::show_notifications()`, `hide_notifications()`, `toggle_notifications()`, `clear_all_notifications()`, `notifications_bottom_right()`, `notifications_bottom_left()`, `notifications_top_right()`; `NotificationsEvent::Menu`; `StatusItem.icon`, `StatusItem.tooltip`; `status_items()` takes `&App`; `ContextMenu::items()`; icons `BELL`, `BELL_DOT`, `ARROW_LEFT_RIGHT`; commands `notifications.showList`, `hideList`, `toggleList`, `clearAll`, `workbench.action.setNotificationsPosition.{bottomRight,bottomLeft,topRight}`.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/ui/src/notifications.rs b/crates/ui/src/notifications.rs
index 64c634d..e87725b 100644
--- a/crates/ui/src/notifications.rs
+++ b/crates/ui/src/notifications.rs
@@ -5,6 +5,7 @@
 //! as a [`NotificationsEvent`].
 
 // Priorities, stickiness and filters are used from Tasks 4 and 7 of P25 on.
+pub mod center;
 #[allow(dead_code)]
 pub mod model;
 pub mod row;
diff --git a/crates/ui/src/notifications/center.rs b/crates/ui/src/notifications/center.rs
new file mode 100644
index 0000000..79e8857
--- /dev/null
+++ b/crates/ui/src/notifications/center.rs
@@ -0,0 +1,378 @@
+//! The notification center: VS Code 1.150.0's `notificationsCenter.ts` and
+//! `media/notificationsCenter.css`, and the status bar's bell, `notificationsStatus.ts` (MIT,
+//! Copyright (c) Microsoft Corporation). The center shows every notification, newest first, below
+//! a 35 px header with its title and its actions, 7 px from the window's side and above the status
+//! bar; the bell at the end of the status bar shows and hides it, with a dot while there are new
+//! ones.
+
+#[cfg(test)]
+mod tests {
+    use std::sync::Arc;
+
+    use gpui::{
+        Bounds, Entity, Modifiers, Pixels, TestAppContext, VisualTestContext, point, px, size,
+    };
+    use settings::NotificationsPosition;
+
+    use crate::icons;
+    use crate::keymap;
+    use crate::notifications::model::{ItemId, Notification, ProgressStart, Severity};
+    use crate::notifications::toasts::FADE_IN;
+    use crate::shell::Shell;
+    use crate::status_bar::{Side, StatusItem};
+
+    fn start(cx: &mut TestAppContext) -> (Entity<Shell>, &mut VisualTestContext) {
+        cx.update(keymap::install);
+        let (shell, cx) = cx.add_window_view(|window, cx| {
+            Shell::new(Arc::new(backend::LocalBackend), None, window, cx)
+        });
+        cx.simulate_resize(size(px(1200.0), px(800.0)));
+        cx.update(|window, _| window.activate_window());
+        cx.run_until_parked();
+        (shell, cx)
+    }
+
+    fn notify(
+        shell: &Entity<Shell>,
+        notification: Notification,
+        cx: &mut VisualTestContext,
+    ) -> ItemId {
+        let id = shell.update(cx, |shell, cx| shell.notify(notification, cx).unwrap());
+        cx.executor().advance_clock(FADE_IN);
+        cx.update(|window, cx| window.simulate_next_frame(cx));
+        cx.run_until_parked();
+        id
+    }
+
+    fn run(shell: &Entity<Shell>, command: &str, cx: &mut VisualTestContext) {
+        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.run(command, window, cx)));
+        cx.run_until_parked();
+    }
+
+    fn bounds(cx: &mut VisualTestContext, name: String) -> Bounds<Pixels> {
+        cx.debug_bounds(Box::leak(name.clone().into_boxed_str()))
+            .unwrap_or_else(|| panic!("no element {name}"))
+    }
+
+    fn shown(cx: &mut VisualTestContext, name: String) -> bool {
+        cx.debug_bounds(Box::leak(name.into_boxed_str())).is_some()
+    }
+
+    fn row(id: ItemId) -> String {
+        format!("notification-row-{}", id.0)
+    }
+
+    fn toast(id: ItemId) -> String {
+        format!("notification-toast-{}", id.0)
+    }
+
+    fn bell(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Option<StatusItem> {
+        shell.read_with(cx, |shell, cx| {
+            shell
+                .status_items(cx)
+                .into_iter()
+                .find(|item| item.name == "status-notifications")
+        })
+    }
+
+    fn title(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> String {
+        shell.read_with(cx, |shell, cx| shell.notifications.read(cx).center_title())
+    }
+
+    fn count(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> usize {
+        shell.read_with(cx, |shell, cx| {
+            shell.notifications.read(cx).model.notifications().len()
+        })
+    }
+
+    #[gpui::test]
+    fn the_bell_is_the_last_item_and_shows_the_center(cx: &mut TestAppContext) {
+        let (shell, cx) = start(cx);
+        let items = shell.read_with(cx, |shell, cx| shell.status_items(cx));
+        let last = items.last().unwrap();
+        assert_eq!(last.name, "status-notifications");
+        assert_eq!(last.side, Side::Right);
+        assert_eq!(last.icon, Some(icons::BELL));
+        assert_eq!(last.tooltip.as_deref(), Some("No Notifications"));
+
+        let bell_bounds = bounds(cx, "status-notifications".into());
+        cx.simulate_click(bell_bounds.center(), Modifiers::none());
+        cx.run_until_parked();
+        // 7 px from the right, 29 px from the bottom, 450 px inside its 1 px border; with
+        // nothing to show, only its 35 px header.
+        let center = bounds(cx, "notification-center".into());
+        assert_eq!(
+            center,
+            Bounds::new(point(px(741.0), px(734.0)), size(px(452.0), px(37.0)))
+        );
+        let header = bounds(cx, "notification-center-header".into());
+        assert_eq!(header.size.height, px(35.0));
+        assert_eq!(title(&shell, cx), "No new notifications");
+        assert_eq!(
+            bell(&shell, cx).unwrap().tooltip.as_deref(),
+            Some("Hide Notifications")
+        );
+
+        // The bell hides it again.
+        cx.simulate_click(bell_bounds.center(), Modifiers::none());
+        cx.run_until_parked();
+        assert!(!shown(cx, "notification-center".into()));
+    }
+
+    #[gpui::test]
+    fn the_center_shows_every_notification_newest_first_in_place_of_the_toasts(
+        cx: &mut TestAppContext,
+    ) {
+        let (shell, cx) = start(cx);
+        let first = notify(&shell, Notification::new(Severity::Info, "First"), cx);
+        let second = notify(&shell, Notification::new(Severity::Warning, "Second"), cx);
+        assert!(shown(cx, toast(second)));
+        run(&shell, "notifications.showList", cx);
+        assert!(!shown(cx, toast(first)));
+        assert!(!shown(cx, toast(second)));
+        assert_eq!(title(&shell, cx), "Notifications");
+
+        let header = bounds(cx, "notification-center-header".into());
+        let top = bounds(cx, row(second));
+        let below = bounds(cx, row(first));
+        assert_eq!(top.origin.y, header.origin.y + px(35.0));
+        assert_eq!(top.size, size(px(450.0), px(42.0)));
+        assert_eq!(below.origin.y, top.origin.y + px(42.0));
+        let center = bounds(cx, "notification-center".into());
+        assert_eq!(center.size.height, px(2.0 + 35.0 + 2.0 * 42.0));
+        assert_eq!(center.origin.y + center.size.height, px(800.0 - 29.0));
+
+        // A notification that comes while it shows goes in it, not in a toast.
+        let third = notify(&shell, Notification::new(Severity::Error, "Third"), cx);
+        assert!(!shown(cx, toast(third)));
+        assert_eq!(bounds(cx, row(third)).origin.y, header.origin.y + px(35.0));
+        let visible = shell.read_with(cx, |shell, cx| {
+            shell
+                .notifications
+                .read(cx)
+                .model
+                .notifications()
+                .iter()
+                .all(|item| item.visible)
+        });
+        assert!(visible);
+    }
+
+    #[gpui::test]
+    fn the_center_is_as_high_as_the_window_lets_it_up_to_400_px(cx: &mut TestAppContext) {
+        let (shell, cx) = start(cx);
+        for index in 0..20 {
+            let message = format!("Message {index}");
+            shell.update(cx, |shell, cx| {
+                shell.notify(Notification::new(Severity::Info, message.as_str()), cx)
+            });
+        }
+        run(&shell, "notifications.showList", cx);
+        let center = bounds(cx, "notification-center".into());
+        assert_eq!(center.size.height, px(2.0 + 35.0 + 400.0));
+        // 300 px less the header, the status bar, the title bar and 24 px leaves 197 px.
+        cx.simulate_resize(size(px(1200.0), px(300.0)));
+        cx.run_until_parked();
+        let center = bounds(cx, "notification-center".into());
+        assert_eq!(center.size.height, px(2.0 + 35.0 + 197.0));
+    }
+
+    #[gpui::test]
+    fn clear_all_closes_what_has_no_progress_running_and_hides_the_center(cx: &mut TestAppContext) {
+        let (shell, cx) = start(cx);
+        notify(&shell, Notification::new(Severity::Info, "Done"), cx);
+        let working = notify(
+            &shell,
+            Notification::new(Severity::Info, "Working").with_progress(ProgressStart::Infinite),
+            cx,
+        );
+        run(&shell, "notifications.showList", cx);
+        let clear = bounds(cx, "notification-center-clear-all".into());
+        cx.simulate_click(clear.center(), Modifiers::none());
+        cx.run_until_parked();
+        assert!(!shown(cx, "notification-center".into()));
+        assert_eq!(count(&shell, cx), 1);
+        // With only progress left, Clear All does nothing.
+        run(&shell, "notifications.showList", cx);
+        let enabled = shell.read_with(cx, |shell, cx| shell.notifications.read(cx).can_clear_all());
+        assert!(!enabled);
+        assert!(shown(cx, row(working)));
+    }
+
+    #[gpui::test]
+    fn the_center_hides_when_its_last_notification_closes(cx: &mut TestAppContext) {
+        let (shell, cx) = start(cx);
+        let id = notify(&shell, Notification::new(Severity::Info, "Only"), cx);
+        run(&shell, "notifications.showList", cx);
+        let close = {
+            let row = bounds(cx, row(id));
+            cx.simulate_mouse_move(row.center(), None, Modifiers::none());
+            cx.run_until_parked();
+            bounds(cx, format!("notification-close-{}", id.0))
+        };
+        cx.simulate_click(close.center(), Modifiers::none());
+        cx.run_until_parked();
+        assert_eq!(count(&shell, cx), 0);
+        assert!(!shown(cx, "notification-center".into()));
+    }
+
+    #[gpui::test]
+    fn the_hide_button_hides_the_center(cx: &mut TestAppContext) {
+        let (shell, cx) = start(cx);
+        notify(&shell, Notification::new(Severity::Info, "One"), cx);
+        run(&shell, "notifications.showList", cx);
+        let hide = bounds(cx, "notification-center-hide".into());
+        // The last of the header's actions, 5 px from its end.
+        let header = bounds(cx, "notification-center-header".into());
+        assert_eq!(
+            hide.origin.x + hide.size.width,
+            header.origin.x + header.size.width - px(5.0)
+        );
+        cx.simulate_click(hide.center(), Modifiers::none());
+        cx.run_until_parked();
+        assert!(!shown(cx, "notification-center".into()));
+        run(&shell, "notifications.toggleList", cx);
+        assert!(shown(cx, "notification-center".into()));
+        run(&shell, "notifications.hideList", cx);
+        assert!(!shown(cx, "notification-center".into()));
+    }
+
+    #[gpui::test]
+    fn the_bell_has_a_dot_for_new_notifications_until_the_center_shows(cx: &mut TestAppContext) {
+        let (shell, cx) = start(cx);
+        let first = notify(&shell, Notification::new(Severity::Info, "First"), cx);
+        let bell_item = bell(&shell, cx).unwrap();
+        assert_eq!(bell_item.icon, Some(icons::BELL_DOT));
+        assert_eq!(bell_item.tooltip.as_deref(), Some("1 New Notification"));
+        notify(&shell, Notification::new(Severity::Info, "Second"), cx);
+        assert_eq!(
+            bell(&shell, cx).unwrap().tooltip.as_deref(),
+            Some("2 New Notifications")
+        );
+        // Closing one counts it off.
+        shell.update(cx, |shell, cx| {
+            shell
+                .notifications
+                .update(cx, |notifications, cx| notifications.close(first, cx))
+        });
+        cx.run_until_parked();
+        assert_eq!(
+            bell(&shell, cx).unwrap().tooltip.as_deref(),
+            Some("1 New Notification")
+        );
+        run(&shell, "notifications.showList", cx);
+        run(&shell, "notifications.hideList", cx);
+        let bell_item = bell(&shell, cx).unwrap();
+        assert_eq!(bell_item.icon, Some(icons::BELL));
+        assert_eq!(bell_item.tooltip.as_deref(), Some("No New Notifications"));
+    }
+
+    #[gpui::test]
+    fn the_bell_counts_progress_while_nothing_shows_it(cx: &mut TestAppContext) {
+        let (shell, cx) = start(cx);
+        notify(
+            &shell,
+            Notification::new(Severity::Info, "Working").with_progress(ProgressStart::Infinite),
+            cx,
+        );
+        run(&shell, "notifications.showList", cx);
+        run(&shell, "notifications.hideList", cx);
+        let bell_item = bell(&shell, cx).unwrap();
+        assert_eq!(bell_item.icon, Some(icons::BELL_DOT));
+        assert_eq!(
+            bell_item.tooltip.as_deref(),
+            Some("No New Notifications (1 in progress)")
+        );
+    }
+
+    fn set_position(
+        shell: &Entity<Shell>,
+        position: NotificationsPosition,
+        cx: &mut VisualTestContext,
+    ) {
+        shell.update(cx, |shell, cx| {
+            shell.settings.workbench.notifications_position = position;
+            cx.notify();
+        });
+        cx.run_until_parked();
+    }
+
+    #[gpui::test]
+    fn the_bell_and_the_center_follow_the_position_setting(cx: &mut TestAppContext) {
+        let (shell, cx) = start(cx);
+        set_position(&shell, NotificationsPosition::BottomLeft, cx);
+        let items = shell.read_with(cx, |shell, cx| shell.status_items(cx));
+        let first = items.first().unwrap();
+        assert_eq!(first.name, "status-notifications");
+        assert_eq!(first.side, Side::Left);
+        run(&shell, "notifications.showList", cx);
+        let center = bounds(cx, "notification-center".into());
+        assert_eq!(center.origin.x, px(7.0));
+
+        // At the top right there is no bell; the center is 7 px below the title bar.
+        set_position(&shell, NotificationsPosition::TopRight, cx);
+        assert!(bell(&shell, cx).is_none());
+        let center = bounds(cx, "notification-center".into());
+        assert_eq!(center.origin, point(px(741.0), px(42.0)));
+    }
+
+    #[gpui::test]
+    fn the_position_button_lists_the_positions_with_the_current_one_checked(
+        cx: &mut TestAppContext,
+    ) {
+        let (shell, cx) = start(cx);
+        run(&shell, "notifications.showList", cx);
+        let button = bounds(cx, "notification-center-position".into());
+        cx.simulate_click(button.center(), Modifiers::none());
+        cx.run_until_parked();
+        let items = shell.read_with(cx, |shell, cx| {
+            let (menu, _) = shell.context_menu.as_ref().unwrap();
+            menu.read(cx).items()
+        });
+        let shown: Vec<(String, &str, bool)> = items
+            .iter()
+            .map(|item| (item.label.to_string(), item.command, item.checked))
+            .collect();
+        assert_eq!(
+            shown,
+            [
+                (
+                    "Bottom Right".to_owned(),
+                    "workbench.action.setNotificationsPosition.bottomRight",
+                    true
+                ),
+                (
+                    "Bottom Left".to_owned(),
+                    "workbench.action.setNotificationsPosition.bottomLeft",
+                    false
+                ),
+                (
+                    "Top Right".to_owned(),
+                    "workbench.action.setNotificationsPosition.topRight",
+                    false
+                ),
+            ]
+        );
+    }
+
+    #[gpui::test]
+    fn setting_the_position_writes_the_setting(cx: &mut TestAppContext) {
+        let setup = crate::editors::tests::setup();
+        let (shell, cx) = crate::editors::tests::start(cx, &setup, &[]);
+        run(
+            &shell,
+            "workbench.action.setNotificationsPosition.topRight",
+            cx,
+        );
+        let position = shell.read_with(cx, |shell, _| {
+            shell.settings.workbench.notifications_position
+        });
+        assert_eq!(position, NotificationsPosition::TopRight);
+        let written =
+            std::fs::read_to_string(setup.user.path().join("User/settings.json")).unwrap();
+        assert!(
+            written.contains("\"workbench.notifications.position\": \"top-right\""),
+            "{written}"
+        );
+    }
+}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p ui --lib notifications::center`.
Expect: does not compile: no `icons::BELL` or `BELL_DOT`, no field `icon` or `tooltip` on `StatusItem`, no method `center_title`, `can_clear_all` or `ContextMenu::items`.

Commit the tests alone:

```text
test(ui): the notification center and the status bar's bell behave as VS Code's
```

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/ui/src/command_palette.rs b/crates/ui/src/command_palette.rs
index 8a20117..18baa68 100644
--- a/crates/ui/src/command_palette.rs
+++ b/crates/ui/src/command_palette.rs
@@ -49,6 +49,8 @@ pub enum Shown {
     PanelVisible,
     /// `inSearchEditor`: the active editor is a Search editor.
     SearchEditor,
+    /// `notificationCenterVisible`.
+    NotificationCenterVisible,
 }
 
 /// A command of the palette.
@@ -912,6 +914,24 @@ pub const PALETTE: &[PaletteCommand] = &[
         title: "Toggle Status Bar Visibility",
         shown: Shown::Always,
     },
+    PaletteCommand {
+        id: "notifications.showList",
+        category: Some("Notifications"),
+        title: "Show Notifications",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "notifications.hideList",
+        category: Some("Notifications"),
+        title: "Hide Notifications",
+        shown: Shown::NotificationCenterVisible,
+    },
+    PaletteCommand {
+        id: "notifications.clearAll",
+        category: Some("Notifications"),
+        title: "Clear All Notifications",
+        shown: Shown::Always,
+    },
     PaletteCommand {
         id: "workbench.action.editor.changeEOL",
         category: None,
@@ -1141,6 +1161,7 @@ impl Shell {
             Shown::Workspace => self.workspace.is_some(),
             Shown::SearchEditor => self.active_search_editor().is_some(),
             Shown::PreviewEditors => self.settings.editors.enable_preview,
+            Shown::NotificationCenterVisible => self.notifications.read(cx).center_visible,
             Shown::NotLastInGroup => group
                 .model
                 .active_index()
diff --git a/crates/ui/src/commands.rs b/crates/ui/src/commands.rs
index 914b852..2661419 100644
--- a/crates/ui/src/commands.rs
+++ b/crates/ui/src/commands.rs
@@ -852,6 +852,35 @@ const COMMANDS: &[(&str, Command)] = &[
         "workbench.action.toggleStatusbarVisibility",
         Command::Window(Shell::toggle_status_bar),
     ),
+    // `notificationsCommands.ts`.
+    (
+        "notifications.showList",
+        Command::Window(Shell::show_notifications),
+    ),
+    (
+        "notifications.hideList",
+        Command::Window(Shell::hide_notifications),
+    ),
+    (
+        "notifications.toggleList",
+        Command::Window(Shell::toggle_notifications),
+    ),
+    (
+        "notifications.clearAll",
+        Command::Window(Shell::clear_all_notifications),
+    ),
+    (
+        "workbench.action.setNotificationsPosition.bottomRight",
+        Command::Window(Shell::notifications_bottom_right),
+    ),
+    (
+        "workbench.action.setNotificationsPosition.bottomLeft",
+        Command::Window(Shell::notifications_bottom_left),
+    ),
+    (
+        "workbench.action.setNotificationsPosition.topRight",
+        Command::Window(Shell::notifications_top_right),
+    ),
     (
         "workbench.action.toggleActivityBarVisibility",
         Command::Window(Shell::toggle_activity_bar),
diff --git a/crates/ui/src/context_menu.rs b/crates/ui/src/context_menu.rs
index 9e4666c..d7d7379 100644
--- a/crates/ui/src/context_menu.rs
+++ b/crates/ui/src/context_menu.rs
@@ -101,6 +101,18 @@ impl ContextMenu {
         }
     }
 
+    /// The items, without the lines between them.
+    #[cfg(test)]
+    pub fn items(&self) -> Vec<MenuItem> {
+        self.entries
+            .iter()
+            .filter_map(|entry| match entry {
+                MenuEntry::Item(item) => Some(item.clone()),
+                MenuEntry::Separator => None,
+            })
+            .collect()
+    }
+
     /// The items, as `label (keys)`, `-` for a line, and `(disabled)` after those that are.
     #[cfg(test)]
     pub fn labels(&self) -> Vec<String> {
diff --git a/crates/ui/src/icons.rs b/crates/ui/src/icons.rs
index cfda31c..a1ef797 100644
--- a/crates/ui/src/icons.rs
+++ b/crates/ui/src/icons.rs
@@ -170,3 +170,12 @@ pub const ERROR: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0
 
 /// Lucide's `chevron-up`.
 pub const CHEVRON_UP: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m18 15-6-6-6 6"/></svg>"##;
+
+/// Lucide's `bell`, for VS Code's `bell`.
+pub const BELL: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M10.268 21a2 2 0 0 0 3.464 0"/><path d="M3.262 15.326A1 1 0 0 0 4 17h16a1 1 0 0 0 .74-1.673C19.41 13.956 18 12.499 18 8A6 6 0 0 0 6 8c0 4.499-1.411 5.956-2.738 7.326"/></svg>"##;
+
+/// Lucide's `bell-dot`, for VS Code's `bell-dot`.
+pub const BELL_DOT: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M10.268 21a2 2 0 0 0 3.464 0"/><path d="M11.68 2.009A6 6 0 0 0 6 8c0 4.499-1.411 5.956-2.738 7.326A1 1 0 0 0 4 17h16a1 1 0 0 0 .74-1.673c-.824-.85-1.678-1.731-2.21-3.348"/><circle cx="18" cy="5" r="3"/></svg>"##;
+
+/// Lucide's `arrow-left-right`, for VS Code's `arrow-swap`.
+pub const ARROW_LEFT_RIGHT: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M8 3 4 7l4 4"/><path d="M4 7h16"/><path d="m16 21 4-4-4-4"/><path d="M20 17H4"/></svg>"##;
diff --git a/crates/ui/src/notifications.rs b/crates/ui/src/notifications.rs
index e87725b..bb20dce 100644
--- a/crates/ui/src/notifications.rs
+++ b/crates/ui/src/notifications.rs
@@ -1,8 +1,8 @@
 //! Notifications: VS Code 1.150.0's `workbench/browser/parts/notifications/` (MIT, Copyright (c)
 //! Microsoft Corporation). [`model::Model`] keeps them, newest first, as `NotificationsModel`
-//! does; [`Notifications`] shows them as toasts (`toasts.rs`), each drawn as a row of
-//! `notificationsViewer.ts` (`row.rs`). A button, a link or a command it runs goes to the shell
-//! as a [`NotificationsEvent`].
+//! does; [`Notifications`] shows them as toasts (`toasts.rs`) or in the center (`center.rs`),
+//! each drawn as a row of `notificationsViewer.ts` (`row.rs`). A button, a link or a menu goes
+//! to the shell as a [`NotificationsEvent`].
 
 // Priorities, stickiness and filters are used from Tasks 4 and 7 of P25 on.
 pub mod center;
@@ -14,9 +14,12 @@ pub mod toasts;
 use std::collections::HashMap;
 use std::time::{Duration, Instant};
 
-use gpui::{Context, EventEmitter, IntoElement, Render, Task, Window};
+use gpui::{
+    Context, EventEmitter, IntoElement, Pixels, Point, Render, Task, Window, div, prelude::*,
+};
 use settings::NotificationsPosition;
 
+use crate::context_menu::MenuEntry;
 use crate::notifications::model::{
     ChangeKind, ItemId, Model, Node, Notification, Priority, Run, Severity,
 };
@@ -31,6 +34,8 @@ pub enum NotificationsEvent {
     Command(String),
     /// Any other link.
     OpenUrl(String),
+    /// A dropdown of the center, at the mouse.
+    Menu(Vec<MenuEntry>, Point<Pixels>),
 }
 
 pub struct Notifications {
@@ -55,6 +60,11 @@ pub struct Notifications {
     waiting: Vec<ItemId>,
     /// `IntervalCounter`: when the toasts being counted started, and how many there were.
     added: Option<(Instant, usize)>,
+    /// The center shows, in place of the toasts.
+    pub center_visible: bool,
+    /// The notifications added while the center did not show, less those closed meanwhile: the
+    /// bell's dot (`newNotificationsCount`).
+    new_count: usize,
 }
 
 /// `NotificationsToasts.PURGE_TIMEOUT`.
@@ -92,6 +102,8 @@ impl Notifications {
             purges: HashMap::new(),
             waiting: Vec::new(),
             added: None,
+            center_visible: false,
+            new_count: 0,
         }
     }
 
@@ -276,17 +288,40 @@ impl Notifications {
     fn changed(&mut self, cx: &mut Context<Self>) {
         for change in self.model.take_changes() {
             match change.kind {
-                ChangeKind::Add => self.add_toast(change.item, cx),
-                ChangeKind::Remove => self.remove_toast(change.item, cx),
+                ChangeKind::Add => {
+                    if self.center_visible {
+                        self.model.update_visibility(change.item, true);
+                    } else {
+                        self.new_count += 1;
+                        self.add_toast(change.item, cx);
+                    }
+                }
+                ChangeKind::Remove => {
+                    if !self.center_visible {
+                        self.new_count = self.new_count.saturating_sub(1);
+                    }
+                    self.remove_toast(change.item, cx);
+                }
                 ChangeKind::Content(_) | ChangeKind::ExpandCollapse => {}
             }
         }
+        if self.center_visible && self.model.notifications().is_empty() {
+            self.hide_center(cx);
+        }
         cx.notify();
     }
 }
 
 impl Render for Notifications {
     fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
-        toasts::render(self, window, cx)
+        let center = center::render(self, window, cx);
+        let toasts = toasts::render(self, window, cx);
+        div()
+            .absolute()
+            .top_0()
+            .left_0()
+            .size_full()
+            .child(toasts)
+            .children(center)
     }
 }
diff --git a/crates/ui/src/notifications/center.rs b/crates/ui/src/notifications/center.rs
index 79e8857..b055ef8 100644
--- a/crates/ui/src/notifications/center.rs
+++ b/crates/ui/src/notifications/center.rs
@@ -5,6 +5,493 @@
 //! bar; the bell at the end of the status bar shows and hides it, with a dot while there are new
 //! ones.
 
+use gpui::{
+    AnyElement, BoxShadow, Context, IntoElement, SharedString, Window, div, point, prelude::*, px,
+    rgba, svg,
+};
+use settings::{NotificationsPosition, Value};
+
+use crate::active_theme;
+use crate::colors::Colors;
+use crate::context_menu::{MenuItem, entries};
+use crate::icons;
+use crate::layout::TITLE_BAR_HEIGHT;
+use crate::notifications::{Notifications, NotificationsEvent, row};
+use crate::shell::Shell;
+use crate::status_bar::{Side, StatusItem};
+
+/// `NotificationsCenter.MAX_DIMENSIONS`.
+const MAX_WIDTH: f32 = 450.0;
+const MAX_HEIGHT: f32 = 400.0;
+const HEADER_HEIGHT: f32 = 35.0;
+/// From the window's side, and from the status bar (`notificationsCenter.css`).
+const INSET: f32 = 7.0;
+const STATUS_BAR_HEIGHT: f32 = 22.0;
+const HEADER_PADDING_LEFT: f32 = 8.0;
+const HEADER_PADDING_RIGHT: f32 = 5.0;
+const TITLE_FONT_SIZE: f32 = 11.0;
+/// An action of the header: a 16 px icon, 3 px around it.
+const ACTION_SIZE: f32 = 22.0;
+const ACTION_ICON: f32 = 16.0;
+const RADIUS: f32 = 4.0;
+const SHADOW_BLUR: f32 = 12.0;
+const SHADOW: u32 = 0x00000024;
+
+impl Notifications {
+    /// `NotificationsCenter.show`, after `toasts.hide()`: every notification shows in the center,
+    /// and none is new any more.
+    pub fn show_center(&mut self, cx: &mut Context<Self>) {
+        for id in std::mem::take(&mut self.toasts) {
+            self.model.update_visibility(id, false);
+        }
+        self.purges.clear();
+        self.waiting.clear();
+        self.hovered = None;
+        self.center_visible = true;
+        self.new_count = 0;
+        let ids: Vec<_> = self
+            .model
+            .notifications()
+            .iter()
+            .map(|item| item.id)
+            .collect();
+        for id in ids {
+            self.model.update_visibility(id, true);
+        }
+        cx.notify();
+    }
+
+    pub fn hide_center(&mut self, cx: &mut Context<Self>) {
+        if !self.center_visible {
+            return;
+        }
+        self.center_visible = false;
+        self.new_count = 0;
+        self.hovered = None;
+        let ids: Vec<_> = self
+            .model
+            .notifications()
+            .iter()
+            .map(|item| item.id)
+            .collect();
+        for id in ids {
+            self.model.update_visibility(id, false);
+        }
+        cx.notify();
+    }
+
+    pub fn toggle_center(&mut self, cx: &mut Context<Self>) {
+        if self.center_visible {
+            self.hide_center(cx);
+        } else {
+            self.show_center(cx);
+        }
+    }
+
+    /// `clearAll`: hides the center and closes every notification without progress running.
+    pub fn clear_all(&mut self, cx: &mut Context<Self>) {
+        self.hide_center(cx);
+        let ids: Vec<_> = self
+            .model
+            .notifications()
+            .iter()
+            .filter(|item| !item.has_active_progress())
+            .map(|item| item.id)
+            .collect();
+        for id in ids {
+            self.model.close(id);
+        }
+        self.changed(cx);
+    }
+
+    /// Clear All is enabled while a notification has no progress running.
+    pub fn can_clear_all(&self) -> bool {
+        self.model
+            .notifications()
+            .iter()
+            .any(|item| !item.has_active_progress())
+    }
+
+    /// `updateTitle`.
+    pub fn center_title(&self) -> String {
+        if self.model.notifications().is_empty() {
+            "No new notifications".to_owned()
+        } else {
+            "Notifications".to_owned()
+        }
+    }
+
+    /// `updateNotificationsCenterStatusItem`: the bell, the first item on the left for
+    /// notifications at the bottom left, the last on the right for those at the bottom right,
+    /// and none for those at the top right.
+    pub fn bell(&self, position: NotificationsPosition) -> Option<StatusItem> {
+        let side = match position {
+            NotificationsPosition::TopRight => return None,
+            NotificationsPosition::BottomLeft => Side::Left,
+            NotificationsPosition::BottomRight => Side::Right,
+        };
+        // Progress counts only while nothing else shows it.
+        let in_progress = if !self.center_visible && self.toasts.is_empty() {
+            self.model
+                .notifications()
+                .iter()
+                .filter(|item| item.has_active_progress())
+                .count()
+        } else {
+            0
+        };
+        let icon = if in_progress > 0 || self.new_count > 0 {
+            icons::BELL_DOT
+        } else {
+            icons::BELL
+        };
+        let command = if self.center_visible {
+            "notifications.hideList"
+        } else {
+            "notifications.showList"
+        };
+        Some(StatusItem {
+            name: "status-notifications",
+            side,
+            text: "Notifications".to_owned(),
+            icon: Some(icon),
+            tooltip: Some(self.bell_tooltip(in_progress)),
+            command: Some(command),
+            error: false,
+        })
+    }
+
+    /// `getTooltip`.
+    fn bell_tooltip(&self, in_progress: usize) -> String {
+        if self.center_visible {
+            return "Hide Notifications".to_owned();
+        }
+        if self.model.notifications().is_empty() {
+            return "No Notifications".to_owned();
+        }
+        let new = match self.new_count {
+            0 => "No New Notifications".to_owned(),
+            1 => "1 New Notification".to_owned(),
+            count => format!("{count} New Notifications"),
+        };
+        if in_progress == 0 {
+            new
+        } else {
+            format!("{new} ({in_progress} in progress)")
+        }
+    }
+
+    /// The position dropdown: `MenuId.NotificationsCenterPositionMenu`, the current one checked.
+    fn position_menu(&self) -> Vec<crate::context_menu::MenuEntry> {
+        let item = |label: &str, command: &'static str, position| MenuItem {
+            label: label.to_owned().into(),
+            command,
+            keys: None,
+            enabled: true,
+            checked: self.position == position,
+        };
+        entries(vec![vec![
+            item(
+                "Bottom Right",
+                "workbench.action.setNotificationsPosition.bottomRight",
+                NotificationsPosition::BottomRight,
+            ),
+            item(
+                "Bottom Left",
+                "workbench.action.setNotificationsPosition.bottomLeft",
+                NotificationsPosition::BottomLeft,
+            ),
+            item(
+                "Top Right",
+                "workbench.action.setNotificationsPosition.topRight",
+                NotificationsPosition::TopRight,
+            ),
+        ]])
+    }
+}
+
+/// An action of the header.
+fn header_action(
+    name: &'static str,
+    icon: &'static str,
+    enabled: bool,
+    colors: &Colors,
+) -> gpui::Stateful<gpui::Div> {
+    let hover = colors.toolbar_hover;
+    div()
+        .id(name)
+        .debug_selector(move || name.into())
+        .flex_none()
+        .size(px(ACTION_SIZE))
+        .rounded(px(5.0))
+        .flex()
+        .items_center()
+        .justify_center()
+        .when(!enabled, |action| action.opacity(0.4))
+        .when(enabled, |action| {
+            action.hover(move |style| style.bg(rgba(hover)))
+        })
+        .child(
+            svg()
+                .data(icon.as_bytes())
+                .size(px(ACTION_ICON))
+                .text_color(rgba(colors.icon)),
+        )
+}
+
+/// The center, where `workbench.notifications.position` puts it, while it shows.
+pub fn render(
+    notifications: &mut Notifications,
+    window: &mut Window,
+    cx: &mut Context<Notifications>,
+) -> Option<AnyElement> {
+    if !notifications.center_visible {
+        return None;
+    }
+    let colors = active_theme::colors(cx);
+    let viewport = window.viewport_size();
+    // `layout`: 8 px from each side at most, and the height less the header, the status bar,
+    // the title bar and 12 px above and below, up to 400 px.
+    let width = MAX_WIDTH.min(viewport.width.as_f32() - 2.0 * 8.0).max(0.0);
+    let mut available = viewport.height.as_f32() - HEADER_HEIGHT - 2.0 * 12.0;
+    if notifications.status_bar {
+        available -= STATUS_BAR_HEIGHT;
+    }
+    if notifications.title_bar {
+        available -= 22.0;
+    }
+    let max_height = MAX_HEIGHT.min(available).max(0.0);
+
+    let ids: Vec<_> = notifications
+        .model
+        .notifications()
+        .iter()
+        .map(|item| item.id)
+        .collect();
+    let count = ids.len();
+    let mut rows = Vec::new();
+    for (index, id) in ids.into_iter().enumerate() {
+        let Some(item) = notifications.model.get(id) else {
+            continue;
+        };
+        let layout = row::measure(item, window);
+        if item.expanded() && row::height(item, layout) == row::ROW_HEIGHT {
+            notifications.model.collapse_quietly(id);
+        }
+        notifications.layouts.insert(id, layout);
+        let Some(item) = notifications.model.get(id) else {
+            continue;
+        };
+        let height = row::height(item, layout);
+        let hovered = notifications.hovered == Some(id);
+        let content = row::row(item, layout, hovered, notifications.position, &colors, cx);
+        let last = index + 1 == count;
+        let border = colors.notifications_border;
+        rows.push(
+            div()
+                .id(("notification-row", id.0))
+                .debug_selector(move || format!("notification-row-{}", id.0))
+                .relative()
+                .flex_none()
+                .w(px(width))
+                .h(px(height))
+                .on_hover(cx.listener(move |notifications, hovered: &bool, _, cx| {
+                    notifications.set_hovered(id, *hovered, cx)
+                }))
+                .child(content)
+                // `border-bottom: 1px solid notifications.border`, but under the last.
+                .when(!last && border & 0xff != 0, |row| {
+                    row.child(
+                        div()
+                            .absolute()
+                            .bottom_0()
+                            .left_0()
+                            .w_full()
+                            .h(px(1.0))
+                            .bg(rgba(border)),
+                    )
+                })
+                .into_any_element(),
+        );
+    }
+
+    let top_right = notifications.position == NotificationsPosition::TopRight;
+    let clear_enabled = notifications.can_clear_all();
+    let header_fg = colors.notification_center_header_fg;
+    let header = div()
+        .debug_selector(|| "notification-center-header".into())
+        .flex_none()
+        .w(px(width))
+        .h(px(HEADER_HEIGHT))
+        .pl(px(HEADER_PADDING_LEFT))
+        .pr(px(HEADER_PADDING_RIGHT))
+        .flex()
+        .flex_row()
+        .items_center()
+        .bg(rgba(colors.notification_center_header_bg))
+        .when(header_fg & 0xff != 0, |header| {
+            header.text_color(rgba(header_fg))
+        })
+        .child(
+            div()
+                .flex_none()
+                .text_size(px(TITLE_FONT_SIZE))
+                .child(SharedString::from(
+                    notifications.center_title().to_uppercase(),
+                )),
+        )
+        .child(
+            div()
+                .flex_1()
+                .flex()
+                .flex_row()
+                .justify_end()
+                .child(
+                    header_action(
+                        "notification-center-clear-all",
+                        icons::LIST_X,
+                        clear_enabled,
+                        &colors,
+                    )
+                    .when(clear_enabled, |action| {
+                        action.on_click(
+                            cx.listener(|notifications, _, _, cx| notifications.clear_all(cx)),
+                        )
+                    }),
+                )
+                .child(
+                    header_action(
+                        "notification-center-position",
+                        icons::ARROW_LEFT_RIGHT,
+                        true,
+                        &colors,
+                    )
+                    .on_click(cx.listener(
+                        |notifications, event: &gpui::ClickEvent, _, cx| {
+                            let menu = notifications.position_menu();
+                            cx.emit(NotificationsEvent::Menu(menu, event.position()));
+                        },
+                    )),
+                )
+                .child(
+                    header_action(
+                        "notification-center-hide",
+                        if top_right {
+                            icons::CHEVRON_UP
+                        } else {
+                            icons::CHEVRON_DOWN
+                        },
+                        true,
+                        &colors,
+                    )
+                    .on_click(cx.listener(|notifications, _, _, cx| notifications.hide_center(cx))),
+                ),
+        );
+
+    let border = colors.notification_center_border;
+    let bordered = border & 0xff != 0;
+    let bottom = if notifications.status_bar {
+        STATUS_BAR_HEIGHT + INSET
+    } else {
+        INSET + 4.0
+    };
+    let top = if notifications.title_bar {
+        INSET + TITLE_BAR_HEIGHT
+    } else {
+        INSET
+    };
+    let center = div()
+        .id("notification-center")
+        .debug_selector(|| "notification-center".into())
+        .absolute()
+        .flex()
+        .flex_col()
+        .overflow_hidden()
+        .rounded(px(RADIUS))
+        .when(bordered, |center| {
+            center.border_1().border_color(rgba(border))
+        })
+        .bg(rgba(colors.notifications_bg))
+        .text_color(rgba(colors.notifications_fg))
+        .text_size(px(13.0))
+        .shadow(vec![BoxShadow {
+            color: rgba(SHADOW).into(),
+            offset: point(px(0.0), px(0.0)),
+            blur_radius: px(SHADOW_BLUR),
+            spread_radius: px(0.0),
+            inset: false,
+        }])
+        .occlude()
+        .child(header)
+        .child(
+            div()
+                .id("notification-center-list")
+                .flex_none()
+                .max_h(px(max_height))
+                .overflow_y_scroll()
+                .flex()
+                .flex_col()
+                .children(rows),
+        );
+    let center = match notifications.position {
+        NotificationsPosition::BottomRight => center.right(px(INSET)).bottom(px(bottom)),
+        NotificationsPosition::BottomLeft => center.left(px(INSET)).bottom(px(bottom)),
+        NotificationsPosition::TopRight => center.right(px(INSET)).top(px(top)),
+    };
+    Some(center.into_any_element())
+}
+
+impl Shell {
+    /// `notifications.showList`
+    pub fn show_notifications(&mut self, _: &mut Window, cx: &mut Context<Self>) {
+        self.notifications
+            .update(cx, |notifications, cx| notifications.show_center(cx));
+    }
+
+    /// `notifications.hideList`
+    pub fn hide_notifications(&mut self, _: &mut Window, cx: &mut Context<Self>) {
+        self.notifications
+            .update(cx, |notifications, cx| notifications.hide_center(cx));
+    }
+
+    /// `notifications.toggleList`
+    pub fn toggle_notifications(&mut self, _: &mut Window, cx: &mut Context<Self>) {
+        self.notifications
+            .update(cx, |notifications, cx| notifications.toggle_center(cx));
+    }
+
+    /// `notifications.clearAll`
+    pub fn clear_all_notifications(&mut self, _: &mut Window, cx: &mut Context<Self>) {
+        self.notifications
+            .update(cx, |notifications, cx| notifications.clear_all(cx));
+    }
+
+    fn set_notifications_position(
+        &mut self,
+        position: NotificationsPosition,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        let value = Value::String(position.as_str().into());
+        self.set_user_setting("workbench.notifications.position", value, window, cx);
+    }
+
+    /// `workbench.action.setNotificationsPosition.bottomRight`
+    pub fn notifications_bottom_right(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        self.set_notifications_position(NotificationsPosition::BottomRight, window, cx);
+    }
+
+    /// `workbench.action.setNotificationsPosition.bottomLeft`
+    pub fn notifications_bottom_left(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        self.set_notifications_position(NotificationsPosition::BottomLeft, window, cx);
+    }
+
+    /// `workbench.action.setNotificationsPosition.topRight`
+    pub fn notifications_top_right(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        self.set_notifications_position(NotificationsPosition::TopRight, window, cx);
+    }
+}
+
 #[cfg(test)]
 mod tests {
     use std::sync::Arc;
@@ -145,6 +632,8 @@ mod tests {
         // A notification that comes while it shows goes in it, not in a toast.
         let third = notify(&shell, Notification::new(Severity::Error, "Third"), cx);
         assert!(!shown(cx, toast(third)));
+        // The center grows upwards.
+        let header = bounds(cx, "notification-center-header".into());
         assert_eq!(bounds(cx, row(third)).origin.y, header.origin.y + px(35.0));
         let visible = shell.read_with(cx, |shell, cx| {
             shell
diff --git a/crates/ui/src/shell.rs b/crates/ui/src/shell.rs
index b006001..15ce023 100644
--- a/crates/ui/src/shell.rs
+++ b/crates/ui/src/shell.rs
@@ -320,6 +320,9 @@ impl Shell {
                 self.run(&id, window, cx);
             }
             NotificationsEvent::OpenUrl(url) => cx.open_url(&url),
+            NotificationsEvent::Menu(entries, position) => {
+                self.show_context_menu(entries, position, MenuOwner::Notifications, window, cx);
+            }
         }
     }
 
diff --git a/crates/ui/src/status_bar.rs b/crates/ui/src/status_bar.rs
index 709e50b..82e521a 100644
--- a/crates/ui/src/status_bar.rs
+++ b/crates/ui/src/status_bar.rs
@@ -9,7 +9,7 @@
 
 use buffer::Eol;
 use editor::Editor;
-use gpui::{AnyElement, Context, IntoElement, SharedString, div, prelude::*, px, rgba};
+use gpui::{AnyElement, App, Context, IntoElement, SharedString, div, prelude::*, px, rgba, svg};
 
 use crate::colors::Colors;
 use crate::keymap;
@@ -23,6 +23,8 @@ const ITEM_PADDING: f32 = 5.0;
 const COLORED_ITEM_PADDING: f32 = 8.0;
 const BORDER: f32 = 1.0;
 const FONT_SIZE: f32 = 12.0;
+/// A codicon's size: `font: 16px codicon`.
+const ICON_SIZE: f32 = 16.0;
 
 #[derive(Debug, Clone, Copy, PartialEq, Eq)]
 pub enum Side {
@@ -36,6 +38,10 @@ pub struct StatusItem {
     pub name: &'static str,
     pub side: Side,
     pub text: String,
+    /// An icon in place of the text, as VS Code's `$(bell)`.
+    pub icon: Option<&'static str>,
+    /// What shows under the mouse.
+    pub tooltip: Option<String>,
     /// The command a click runs.
     pub command: Option<&'static str>,
     /// VS Code's `statusBarItem.errorBackground`.
@@ -111,12 +117,30 @@ pub fn eol_label(eol: Eol) -> &'static str {
 }
 
 impl Shell {
-    /// The items, left ones first, each side in the order they are shown.
-    pub fn status_items(&self, cx: &Context<Self>) -> Vec<StatusItem> {
+    /// The items, left ones first, each side in the order they are shown. The notifications' bell
+    /// is the first on the left or the last on the right (`notificationsStatus.ts`).
+    pub fn status_items(&self, cx: &App) -> Vec<StatusItem> {
+        let mut items = self.editor_status_items(cx);
+        if let Some(bell) = self
+            .notifications
+            .read(cx)
+            .bell(self.settings.workbench.notifications_position)
+        {
+            match bell.side {
+                Side::Left => items.insert(0, bell),
+                Side::Right => items.push(bell),
+            }
+        }
+        items
+    }
+
+    fn editor_status_items(&self, cx: &App) -> Vec<StatusItem> {
         let item = |name, side, text: String| StatusItem {
             name,
             side,
             text,
+            icon: None,
+            tooltip: None,
             command: None,
             error: false,
         };
@@ -259,7 +283,15 @@ fn status_item(item: &StatusItem, colors: &Colors, cx: &mut Context<Shell>) -> A
         .when(command.is_some(), |element| {
             element.hover(move |style| style.bg(rgba(hover_bg)).text_color(rgba(hover_fg)))
         })
-        .child(SharedString::from(item.text.clone()))
+        .map(|element| match item.icon {
+            Some(icon) => element.child(
+                svg()
+                    .data(icon.as_bytes())
+                    .size(px(ICON_SIZE))
+                    .text_color(rgba(fg)),
+            ),
+            None => element.child(SharedString::from(item.text.clone())),
+        })
         .when_some(command, |element, command| {
             element.on_click(cx.listener(move |shell, _, window, cx| {
                 shell.run(command, window, cx);
@@ -342,6 +374,8 @@ mod tests {
             shell
                 .status_items(cx)
                 .into_iter()
+                // The notifications' bell has tests of its own (`notifications/center.rs`).
+                .filter(|item| item.name != "status-notifications")
                 .map(|item| item.text)
                 .collect()
         })
@@ -357,11 +391,14 @@ mod tests {
         cx.simulate_keystrokes("end");
         cx.run_until_parked();
         assert_eq!(texts(&shell, cx)[0], "Ln 1, Col 6");
-        // The last item 3 px inside its edge, 2 px from the window's, as high as the bar.
+        // The last item, the notifications' bell, 3 px inside its edge, 2 px from the window's;
+        // the language 3 px before it, with its own 3 px.
+        let bell = cx.debug_bounds("status-notifications").unwrap();
+        assert_eq!(bell.origin.x + bell.size.width, px(1200.0 - 2.0 - 3.0));
         let language = cx.debug_bounds("status-language").unwrap();
         assert_eq!(
             language.origin.x + language.size.width,
-            px(1200.0 - 2.0 - 3.0)
+            bell.origin.x - px(3.0 + 3.0)
         );
         let bar = cx.debug_bounds("status-bar").unwrap();
         assert_eq!(bar.size.height, px(22.0));
diff --git a/crates/ui/src/workspace.rs b/crates/ui/src/workspace.rs
index dd4d2cf..edb88ae 100644
--- a/crates/ui/src/workspace.rs
+++ b/crates/ui/src/workspace.rs
@@ -315,6 +315,8 @@ pub enum MenuOwner {
     /// A tab, or the actions beside the tabs: the items work on the editor or the group the
     /// menu was opened on (`editors.menu_editor`), and the editor has the keyboard after them.
     Editors,
+    /// A dropdown of the notification center: its items run in the window.
+    Notifications,
 }
 
 impl Shell {
@@ -354,6 +356,10 @@ impl Shell {
                         shell.focus_active_editor(window, cx);
                     }
                 }
+                (MenuOwner::Notifications, MenuEvent::Picked(command)) => {
+                    shell.run(command, window, cx);
+                }
+                (MenuOwner::Notifications, MenuEvent::Dismissed { .. }) => {}
             }
             shell.editors.menu_editor = None;
             explorer.update(cx, |explorer, _| explorer.menu_closed());
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p ui --lib`, then `cargo test --workspace --no-fail-fast`.
Expect: PASS. The workspace passes but for `excluded_paths_are_not_reported` of `backend`, which fails on `main` too.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the code with:

```text
feat(ui): the notification center and the status bar's bell behave as VS Code's
```

---

### Task 6: Notifications work from the keyboard as in VS Code

Commits on `wip/p25-plan`: `5e97dd5` (test(ui): notifications work from the keyboard as in VS Code) and `98e7459` (feat(ui): notifications work from the keyboard as in VS Code).

**Files:**
- Create: `crates/ui/src/notifications/keyboard.rs`
- Modify: `crates/ui/src/notifications.rs`, `crates/settings/src/default_keybindings.json`, `crates/ui/src/command_palette.rs`, `crates/ui/src/commands.rs`, `crates/ui/src/editors/menu.rs`, `crates/ui/src/notifications/center.rs`, `crates/ui/src/notifications/row.rs`, `crates/ui/src/notifications/toasts.rs`, `crates/ui/src/shell.rs`
- Test: `crates/ui/src/notifications.rs`, `crates/ui/src/notifications/keyboard.rs`

**Interfaces:**
- Consumes: Task 5's center and Task 4's toasts.
- Produces: in `crates/ui/src/notifications/keyboard.rs`: `Notifications::focused()`, `toasts_visible()`, `hide_toasts()`, `forget_focus()`; `Shell::focus_toasts()`, `hide_toasts()`, `focus_next_toast()`, `focus_previous_toast()`, `focus_first_toast()`, `focus_last_toast()`, `expand_notification()`, `collapse_notification()`, `toggle_notification()`, `clear_notification()`, `accept_notification_primary_action()`; `Shell::key_context()` now takes `&App`; key contexts `notificationCenterVisible`, `notificationToastsVisible`, `notificationFocus`; `NotificationsEvent::FocusEditor`; their keys in `default_keybindings.json`.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/ui/src/notifications.rs b/crates/ui/src/notifications.rs
index bb20dce..480e805 100644
--- a/crates/ui/src/notifications.rs
+++ b/crates/ui/src/notifications.rs
@@ -6,6 +6,7 @@
 
 // Priorities, stickiness and filters are used from Tasks 4 and 7 of P25 on.
 pub mod center;
+pub mod keyboard;
 #[allow(dead_code)]
 pub mod model;
 pub mod row;
diff --git a/crates/ui/src/notifications/keyboard.rs b/crates/ui/src/notifications/keyboard.rs
new file mode 100644
index 0000000..c4f944b
--- /dev/null
+++ b/crates/ui/src/notifications/keyboard.rs
@@ -0,0 +1,228 @@
+//! The notifications from the keyboard: VS Code 1.150.0's `notificationsCommands.ts` (MIT,
+//! Copyright (c) Microsoft Corporation). Ctrl+K Ctrl+Shift+N shows the center with its first
+//! notification focused; Escape hides the center, or the toasts; with a notification focused,
+//! Up and Down move between toasts (in the center, between its rows), Right and Left expand and
+//! collapse it, Space and Enter toggle it, and Delete closes it. The window's keys know
+//! `notificationCenterVisible` and `notificationToastsVisible`, and a focused notification
+//! `notificationFocus`.
+
+#[cfg(test)]
+mod tests {
+    use std::sync::Arc;
+
+    use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, px, size};
+
+    use crate::keymap;
+    use crate::notifications::model::{ItemId, Notification, Severity, Source};
+    use crate::notifications::toasts::FADE_IN;
+    use crate::shell::Shell;
+
+    fn start(cx: &mut TestAppContext) -> (Entity<Shell>, &mut VisualTestContext) {
+        cx.update(keymap::install);
+        let (shell, cx) = cx.add_window_view(|window, cx| {
+            Shell::new(Arc::new(backend::LocalBackend), None, window, cx)
+        });
+        cx.simulate_resize(size(px(1200.0), px(800.0)));
+        cx.update(|window, _| window.activate_window());
+        cx.run_until_parked();
+        (shell, cx)
+    }
+
+    fn notify(shell: &Entity<Shell>, message: &str, cx: &mut VisualTestContext) -> ItemId {
+        let notification = Notification::new(Severity::Error, message);
+        let id = shell.update(cx, |shell, cx| shell.notify(notification, cx).unwrap());
+        cx.executor().advance_clock(FADE_IN);
+        cx.update(|window, cx| window.simulate_next_frame(cx));
+        cx.run_until_parked();
+        id
+    }
+
+    fn run(shell: &Entity<Shell>, command: &str, cx: &mut VisualTestContext) {
+        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.run(command, window, cx)));
+        cx.run_until_parked();
+    }
+
+    fn keys(cx: &mut VisualTestContext, keys: &str) {
+        cx.simulate_keystrokes(keys);
+        cx.run_until_parked();
+    }
+
+    fn shown(cx: &mut VisualTestContext, name: String) -> bool {
+        cx.debug_bounds(Box::leak(name.into_boxed_str())).is_some()
+    }
+
+    fn focused(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Option<ItemId> {
+        cx.update(|window, cx| {
+            let notifications = shell.read(cx).notifications.read(cx);
+            notifications.focused(window)
+        })
+    }
+
+    fn center_visible(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> bool {
+        shell.read_with(cx, |shell, cx| shell.notifications.read(cx).center_visible)
+    }
+
+    fn count(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> usize {
+        shell.read_with(cx, |shell, cx| {
+            shell.notifications.read(cx).model.notifications().len()
+        })
+    }
+
+    fn expanded(shell: &Entity<Shell>, id: ItemId, cx: &mut VisualTestContext) -> bool {
+        shell.read_with(cx, |shell, cx| {
+            shell
+                .notifications
+                .read(cx)
+                .model
+                .get(id)
+                .unwrap()
+                .expanded()
+        })
+    }
+
+    fn contexts(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> (bool, bool) {
+        shell.read_with(cx, |shell, _| {
+            let context = shell.key_context();
+            (
+                context.contains("notificationCenterVisible"),
+                context.contains("notificationToastsVisible"),
+            )
+        })
+    }
+
+    #[gpui::test]
+    fn ctrl_k_ctrl_shift_n_shows_the_center_with_its_first_notification_focused(
+        cx: &mut TestAppContext,
+    ) {
+        let (shell, cx) = start(cx);
+        let older = notify(&shell, "Older", cx);
+        let newer = notify(&shell, "Newer", cx);
+        assert_eq!(contexts(&shell, cx), (false, true));
+        keys(cx, "ctrl-k ctrl-shift-n");
+        assert!(center_visible(&shell, cx));
+        assert_eq!(contexts(&shell, cx), (true, false));
+        assert_eq!(focused(&shell, cx), Some(newer));
+        // The focused row shows its actions without the mouse.
+        assert!(shown(cx, format!("notification-close-{}", newer.0)));
+        assert!(!shown(cx, format!("notification-close-{}", older.0)));
+
+        keys(cx, "down");
+        assert_eq!(focused(&shell, cx), Some(older));
+        assert!(shown(cx, format!("notification-close-{}", older.0)));
+        keys(cx, "up");
+        assert_eq!(focused(&shell, cx), Some(newer));
+        keys(cx, "end");
+        assert_eq!(focused(&shell, cx), Some(older));
+        keys(cx, "home");
+        assert_eq!(focused(&shell, cx), Some(newer));
+
+        keys(cx, "escape");
+        assert!(!center_visible(&shell, cx));
+        assert_eq!(focused(&shell, cx), None);
+        assert_eq!(count(&shell, cx), 2);
+    }
+
+    #[gpui::test]
+    fn a_focused_notification_expands_collapses_toggles_and_closes(cx: &mut TestAppContext) {
+        let (shell, cx) = start(cx);
+        let older = shell.update(cx, |shell, cx| {
+            let notification =
+                Notification::new(Severity::Info, "Older").with_source(Source::label("Git"));
+            shell.notify(notification, cx).unwrap()
+        });
+        let newer = shell.update(cx, |shell, cx| {
+            let notification =
+                Notification::new(Severity::Info, "Newer").with_source(Source::label("Git"));
+            shell.notify(notification, cx).unwrap()
+        });
+        keys(cx, "ctrl-k ctrl-shift-n");
+        keys(cx, "right");
+        assert!(expanded(&shell, newer, cx));
+        keys(cx, "left");
+        assert!(!expanded(&shell, newer, cx));
+        keys(cx, "space");
+        assert!(expanded(&shell, newer, cx));
+        keys(cx, "enter");
+        assert!(!expanded(&shell, newer, cx));
+        // Delete closes it; the next takes the focus.
+        keys(cx, "delete");
+        assert_eq!(count(&shell, cx), 1);
+        assert_eq!(focused(&shell, cx), Some(older));
+        keys(cx, "delete");
+        assert_eq!(count(&shell, cx), 0);
+        assert!(!center_visible(&shell, cx));
+    }
+
+    #[gpui::test]
+    fn the_toasts_can_be_focused_and_gone_through(cx: &mut TestAppContext) {
+        let (shell, cx) = start(cx);
+        let first = notify(&shell, "First", cx);
+        let second = notify(&shell, "Second", cx);
+        let third = notify(&shell, "Third", cx);
+        run(&shell, "notifications.focusToasts", cx);
+        // The newest, at the top.
+        assert_eq!(focused(&shell, cx), Some(third));
+        assert!(shown(cx, format!("notification-close-{}", third.0)));
+        keys(cx, "down");
+        assert_eq!(focused(&shell, cx), Some(second));
+        keys(cx, "down");
+        assert_eq!(focused(&shell, cx), Some(first));
+        // There is none below the last.
+        keys(cx, "down");
+        assert_eq!(focused(&shell, cx), Some(first));
+        keys(cx, "pageup");
+        assert_eq!(focused(&shell, cx), Some(third));
+        keys(cx, "pagedown");
+        assert_eq!(focused(&shell, cx), Some(first));
+        keys(cx, "up");
+        assert_eq!(focused(&shell, cx), Some(second));
+
+        // Closing the focused toast moves the focus to the next.
+        keys(cx, "delete");
+        assert_eq!(focused(&shell, cx), Some(first));
+
+        // Escape hides the toasts, and the notifications stay.
+        keys(cx, "escape");
+        assert!(!shown(cx, format!("notification-toast-{}", first.0)));
+        assert!(!shown(cx, format!("notification-toast-{}", third.0)));
+        assert_eq!(count(&shell, cx), 2);
+        assert_eq!(focused(&shell, cx), None);
+        assert_eq!(contexts(&shell, cx), (false, false));
+    }
+
+    #[gpui::test]
+    fn escape_hides_the_toasts_without_their_focus(cx: &mut TestAppContext) {
+        let (shell, cx) = start(cx);
+        let id = notify(&shell, "Hello", cx);
+        keys(cx, "escape");
+        assert!(!shown(cx, format!("notification-toast-{}", id.0)));
+        assert_eq!(count(&shell, cx), 1);
+    }
+
+    #[gpui::test]
+    fn a_focused_toast_stays(cx: &mut TestAppContext) {
+        let (shell, cx) = start(cx);
+        let id = notify(&shell, "Hello", cx);
+        run(&shell, "notifications.focusToasts", cx);
+        cx.executor()
+            .advance_clock(std::time::Duration::from_secs(60));
+        cx.run_until_parked();
+        assert!(shown(cx, format!("notification-toast-{}", id.0)));
+    }
+
+    #[gpui::test]
+    fn a_click_on_a_row_focuses_it(cx: &mut TestAppContext) {
+        let (shell, cx) = start(cx);
+        let older = notify(&shell, "Older", cx);
+        notify(&shell, "Newer", cx);
+        run(&shell, "notifications.showList", cx);
+        let row = cx
+            .debug_bounds(Box::leak(
+                format!("notification-row-{}", older.0).into_boxed_str(),
+            ))
+            .unwrap();
+        cx.simulate_click(row.center(), Modifiers::none());
+        cx.run_until_parked();
+        assert_eq!(focused(&shell, cx), Some(older));
+    }
+}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p ui --lib notifications::keyboard`.
Expect: does not compile: "no method named `focused` found for struct `Notifications`".

Commit the tests alone:

```text
test(ui): notifications work from the keyboard as in VS Code
```

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/settings/src/default_keybindings.json b/crates/settings/src/default_keybindings.json
index 680bdb3..cb304a9 100644
--- a/crates/settings/src/default_keybindings.json
+++ b/crates/settings/src/default_keybindings.json
@@ -230,6 +230,7 @@
     { "key": "ctrl+alt+down", "command": "quickInput.nextSeparator", "when": "inQuickInput && quickInputType == 'quickPick' || inQuickInput && quickInputType == 'quickTree'" },
     { "key": "alt+up", "command": "quickInput.previousSeparatorWithQuickAccessFallback", "when": "inQuickInput && quickInputType == 'quickPick' || inQuickInput && quickInputType == 'quickTree'" },
     { "key": "ctrl+alt+up", "command": "quickInput.previousSeparator", "when": "inQuickInput && quickInputType == 'quickPick' || inQuickInput && quickInputType == 'quickTree'" },
+    { "key": "escape", "command": "notifications.hideToasts", "when": "notificationToastsVisible" },
     { "key": "escape", "command": "quickInput.hide", "when": "inQuickInput" },
     { "key": "down", "command": "quickInput.next", "when": "inQuickInput" },
     { "key": "up", "command": "quickInput.previous", "when": "inQuickInput" },
@@ -310,5 +311,19 @@
     { "key": "f12", "command": "editor.action.revealDefinition", "when": "inSearchEditor && editorTextFocus" },
     { "key": "alt+l", "command": "toggleSearchEditorContextLines", "when": "inSearchEditor" },
     { "key": "alt+=", "command": "increaseSearchEditorContextLines", "when": "inSearchEditor" },
-    { "key": "alt+-", "command": "decreaseSearchEditorContextLines", "when": "inSearchEditor" }
+    { "key": "alt+-", "command": "decreaseSearchEditorContextLines", "when": "inSearchEditor" },
+    { "key": "ctrl+k ctrl+shift+n", "command": "notifications.showList" },
+    { "key": "escape", "command": "notifications.hideList", "when": "notificationCenterVisible" },
+    { "key": "delete", "command": "notification.clear", "when": "notificationFocus" },
+    { "key": "right", "command": "notification.expand", "when": "notificationFocus" },
+    { "key": "left", "command": "notification.collapse", "when": "notificationFocus" },
+    { "key": "space", "command": "notification.toggle", "when": "notificationFocus" },
+    { "key": "enter", "command": "notification.toggle", "when": "notificationFocus" },
+    { "key": "down", "command": "notifications.focusNextToast", "when": "notificationFocus && notificationToastsVisible" },
+    { "key": "up", "command": "notifications.focusPreviousToast", "when": "notificationFocus && notificationToastsVisible" },
+    { "key": "pageup", "command": "notifications.focusFirstToast", "when": "notificationFocus && notificationToastsVisible" },
+    { "key": "home", "command": "notifications.focusFirstToast", "when": "notificationFocus && notificationToastsVisible" },
+    { "key": "pagedown", "command": "notifications.focusLastToast", "when": "notificationFocus && notificationToastsVisible" },
+    { "key": "end", "command": "notifications.focusLastToast", "when": "notificationFocus && notificationToastsVisible" },
+    { "key": "escape", "command": "notifications.hideToasts", "when": "notificationFocus && notificationToastsVisible" }
 ]
diff --git a/crates/ui/src/command_palette.rs b/crates/ui/src/command_palette.rs
index 18baa68..2f52cbe 100644
--- a/crates/ui/src/command_palette.rs
+++ b/crates/ui/src/command_palette.rs
@@ -51,6 +51,8 @@ pub enum Shown {
     SearchEditor,
     /// `notificationCenterVisible`.
     NotificationCenterVisible,
+    /// `notificationToastsVisible`.
+    NotificationToastsVisible,
 }
 
 /// A command of the palette.
@@ -932,6 +934,18 @@ pub const PALETTE: &[PaletteCommand] = &[
         title: "Clear All Notifications",
         shown: Shown::Always,
     },
+    PaletteCommand {
+        id: "notification.acceptPrimaryAction",
+        category: Some("Notifications"),
+        title: "Accept Notification Primary Action",
+        shown: Shown::Always,
+    },
+    PaletteCommand {
+        id: "notifications.focusToasts",
+        category: Some("Notifications"),
+        title: "Focus Notification Toast",
+        shown: Shown::NotificationToastsVisible,
+    },
     PaletteCommand {
         id: "workbench.action.editor.changeEOL",
         category: None,
@@ -1162,6 +1176,7 @@ impl Shell {
             Shown::SearchEditor => self.active_search_editor().is_some(),
             Shown::PreviewEditors => self.settings.editors.enable_preview,
             Shown::NotificationCenterVisible => self.notifications.read(cx).center_visible,
+            Shown::NotificationToastsVisible => self.notifications.read(cx).toasts_visible(),
             Shown::NotLastInGroup => group
                 .model
                 .active_index()
diff --git a/crates/ui/src/commands.rs b/crates/ui/src/commands.rs
index 2661419..2acf2a5 100644
--- a/crates/ui/src/commands.rs
+++ b/crates/ui/src/commands.rs
@@ -869,6 +869,50 @@ const COMMANDS: &[(&str, Command)] = &[
         "notifications.clearAll",
         Command::Window(Shell::clear_all_notifications),
     ),
+    (
+        "notifications.focusToasts",
+        Command::Window(Shell::focus_toasts),
+    ),
+    (
+        "notifications.hideToasts",
+        Command::Window(Shell::hide_toasts),
+    ),
+    (
+        "notifications.focusNextToast",
+        Command::Window(Shell::focus_next_toast),
+    ),
+    (
+        "notifications.focusPreviousToast",
+        Command::Window(Shell::focus_previous_toast),
+    ),
+    (
+        "notifications.focusFirstToast",
+        Command::Window(Shell::focus_first_toast),
+    ),
+    (
+        "notifications.focusLastToast",
+        Command::Window(Shell::focus_last_toast),
+    ),
+    (
+        "notification.expand",
+        Command::Window(Shell::expand_notification),
+    ),
+    (
+        "notification.collapse",
+        Command::Window(Shell::collapse_notification),
+    ),
+    (
+        "notification.toggle",
+        Command::Window(Shell::toggle_notification),
+    ),
+    (
+        "notification.clear",
+        Command::Window(Shell::clear_notification),
+    ),
+    (
+        "notification.acceptPrimaryAction",
+        Command::Window(Shell::accept_notification_primary_action),
+    ),
     (
         "workbench.action.setNotificationsPosition.bottomRight",
         Command::Window(Shell::notifications_bottom_right),
diff --git a/crates/ui/src/editors/menu.rs b/crates/ui/src/editors/menu.rs
index 9590b0d..3aab6d6 100644
--- a/crates/ui/src/editors/menu.rs
+++ b/crates/ui/src/editors/menu.rs
@@ -45,7 +45,7 @@ impl Shell {
         MenuItem {
             label: label.to_owned().into(),
             command,
-            keys: keymap::label_for(command, &[self.key_context()], cx).map(Into::into),
+            keys: keymap::label_for(command, &[self.key_context(cx)], cx).map(Into::into),
             enabled: true,
             checked: false,
         }
diff --git a/crates/ui/src/notifications.rs b/crates/ui/src/notifications.rs
index 480e805..f083a2e 100644
--- a/crates/ui/src/notifications.rs
+++ b/crates/ui/src/notifications.rs
@@ -4,9 +4,9 @@
 //! each drawn as a row of `notificationsViewer.ts` (`row.rs`). A button, a link or a menu goes
 //! to the shell as a [`NotificationsEvent`].
 
-// Priorities, stickiness and filters are used from Tasks 4 and 7 of P25 on.
 pub mod center;
 pub mod keyboard;
+// Priorities and filters are used from Task 7 of P25 on.
 #[allow(dead_code)]
 pub mod model;
 pub mod row;
@@ -16,7 +16,8 @@ use std::collections::HashMap;
 use std::time::{Duration, Instant};
 
 use gpui::{
-    Context, EventEmitter, IntoElement, Pixels, Point, Render, Task, Window, div, prelude::*,
+    Context, EventEmitter, FocusHandle, IntoElement, Pixels, Point, Render, Task, Window, div,
+    prelude::*,
 };
 use settings::NotificationsPosition;
 
@@ -37,6 +38,8 @@ pub enum NotificationsEvent {
     OpenUrl(String),
     /// A dropdown of the center, at the mouse.
     Menu(Vec<MenuEntry>, Point<Pixels>),
+    /// The focused notification went: the editor gets the keyboard if they had it.
+    FocusEditor,
 }
 
 pub struct Notifications {
@@ -63,6 +66,12 @@ pub struct Notifications {
     added: Option<(Instant, usize)>,
     /// The center shows, in place of the toasts.
     pub center_visible: bool,
+    /// The keyboard in the center or in a toast: `notificationFocus`.
+    pub focus: FocusHandle,
+    /// The focused notification of the center or of the toasts, while they have the keyboard.
+    focused_id: Option<ItemId>,
+    /// The toasts drawn at the last draw, newest first.
+    shown_toasts: Vec<ItemId>,
     /// The notifications added while the center did not show, less those closed meanwhile: the
     /// bell's dot (`newNotificationsCount`).
     new_count: usize,
@@ -83,15 +92,12 @@ const SPAM_LIMIT: usize = 3;
 
 impl EventEmitter<NotificationsEvent> for Notifications {}
 
-impl Default for Notifications {
-    fn default() -> Self {
-        Self::new()
-    }
-}
-
 impl Notifications {
-    pub fn new() -> Self {
+    pub fn new(cx: &mut Context<Self>) -> Self {
         Self {
+            focus: cx.focus_handle(),
+            focused_id: None,
+            shown_toasts: Vec::new(),
             model: Model::default(),
             position: NotificationsPosition::BottomRight,
             status_bar: true,
@@ -256,7 +262,7 @@ impl Notifications {
             if !self.waiting.contains(&id) {
                 self.waiting.push(id);
             }
-        } else if item.sticky() || self.hovered == Some(id) {
+        } else if item.sticky() || self.hovered == Some(id) || self.focused_id == Some(id) {
             self.arm(id, cx);
         } else {
             self.remove_toast(id, cx);
@@ -301,6 +307,9 @@ impl Notifications {
                     if !self.center_visible {
                         self.new_count = self.new_count.saturating_sub(1);
                     }
+                    if self.focused_id == Some(change.item) {
+                        self.focus_after_removal(change.item, change.index, cx);
+                    }
                     self.remove_toast(change.item, cx);
                 }
                 ChangeKind::Content(_) | ChangeKind::ExpandCollapse => {}
diff --git a/crates/ui/src/notifications/center.rs b/crates/ui/src/notifications/center.rs
index b055ef8..6f0ff4a 100644
--- a/crates/ui/src/notifications/center.rs
+++ b/crates/ui/src/notifications/center.rs
@@ -49,6 +49,8 @@ impl Notifications {
         self.hovered = None;
         self.center_visible = true;
         self.new_count = 0;
+        // `focusFirst`.
+        self.focused_id = self.model.notifications().first().map(|item| item.id);
         let ids: Vec<_> = self
             .model
             .notifications()
@@ -68,6 +70,8 @@ impl Notifications {
         self.center_visible = false;
         self.new_count = 0;
         self.hovered = None;
+        self.focused_id = None;
+        cx.emit(NotificationsEvent::FocusEditor);
         let ids: Vec<_> = self
             .model
             .notifications()
@@ -80,14 +84,6 @@ impl Notifications {
         cx.notify();
     }
 
-    pub fn toggle_center(&mut self, cx: &mut Context<Self>) {
-        if self.center_visible {
-            self.hide_center(cx);
-        } else {
-            self.show_center(cx);
-        }
-    }
-
     /// `clearAll`: hides the center and closes every notification without progress running.
     pub fn clear_all(&mut self, cx: &mut Context<Self>) {
         self.hide_center(cx);
@@ -284,7 +280,16 @@ pub fn render(
         };
         let height = row::height(item, layout);
         let hovered = notifications.hovered == Some(id);
-        let content = row::row(item, layout, hovered, notifications.position, &colors, cx);
+        let focused = notifications.row_focused(id, window);
+        let content = row::row(
+            item,
+            layout,
+            hovered || focused,
+            focused,
+            notifications.position,
+            &colors,
+            cx,
+        );
         let last = index + 1 == count;
         let border = colors.notifications_border;
         rows.push(
@@ -298,6 +303,12 @@ pub fn render(
                 .on_hover(cx.listener(move |notifications, hovered: &bool, _, cx| {
                     notifications.set_hovered(id, *hovered, cx)
                 }))
+                .on_mouse_down(
+                    gpui::MouseButton::Left,
+                    cx.listener(move |notifications, _, window, cx| {
+                        notifications.focus_on(id, window, cx)
+                    }),
+                )
                 .child(content)
                 // `border-bottom: 1px solid notifications.border`, but under the last.
                 .when(!last && border & 0xff != 0, |row| {
@@ -422,6 +433,10 @@ pub fn render(
             inset: false,
         }])
         .occlude()
+        // The list of the center: `notificationFocus` and `listFocus`.
+        .track_focus(&notifications.focus)
+        .key_context("notificationFocus listFocus")
+        .on_action(cx.listener(super::keyboard::on_list_command))
         .child(header)
         .child(
             div()
@@ -442,10 +457,12 @@ pub fn render(
 }
 
 impl Shell {
-    /// `notifications.showList`
-    pub fn show_notifications(&mut self, _: &mut Window, cx: &mut Context<Self>) {
-        self.notifications
-            .update(cx, |notifications, cx| notifications.show_center(cx));
+    /// `notifications.showList`: the center, with the keyboard on its first notification.
+    pub fn show_notifications(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        self.notifications.update(cx, |notifications, cx| {
+            notifications.show_center(cx);
+            window.focus(&notifications.focus, cx);
+        });
     }
 
     /// `notifications.hideList`
@@ -455,9 +472,12 @@ impl Shell {
     }
 
     /// `notifications.toggleList`
-    pub fn toggle_notifications(&mut self, _: &mut Window, cx: &mut Context<Self>) {
-        self.notifications
-            .update(cx, |notifications, cx| notifications.toggle_center(cx));
+    pub fn toggle_notifications(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        if self.notifications.read(cx).center_visible {
+            self.hide_notifications(window, cx);
+        } else {
+            self.show_notifications(window, cx);
+        }
     }
 
     /// `notifications.clearAll`
diff --git a/crates/ui/src/notifications/keyboard.rs b/crates/ui/src/notifications/keyboard.rs
index c4f944b..74dcdf1 100644
--- a/crates/ui/src/notifications/keyboard.rs
+++ b/crates/ui/src/notifications/keyboard.rs
@@ -6,6 +6,270 @@
 //! `notificationCenterVisible` and `notificationToastsVisible`, and a focused notification
 //! `notificationFocus`.
 
+use gpui::{App, Context, Window};
+
+use crate::keymap::RunCommand;
+use crate::notifications::model::ItemId;
+use crate::notifications::{Notifications, NotificationsEvent};
+use crate::shell::Shell;
+
+impl Notifications {
+    /// The focused notification, while the center or a toast has the keyboard.
+    pub fn focused(&self, window: &Window) -> Option<ItemId> {
+        self.focused_id.filter(|_| self.focus.is_focused(window))
+    }
+
+    /// Whether the row of this notification is the focused one, as `.monaco-list:focus
+    /// .monaco-list-row.focused`.
+    pub(super) fn row_focused(&self, id: ItemId, window: &Window) -> bool {
+        self.focused(window) == Some(id)
+    }
+
+    /// The keyboard went elsewhere.
+    pub fn forget_focus(&mut self, cx: &mut Context<Self>) {
+        self.focused_id = None;
+        cx.notify();
+    }
+
+    /// `notificationToastsVisible`.
+    pub fn toasts_visible(&self) -> bool {
+        !self.toasts.is_empty()
+    }
+
+    /// Takes the keyboard to this notification, in the center or in its toast.
+    pub(super) fn focus_on(&mut self, id: ItemId, window: &mut Window, cx: &mut Context<Self>) {
+        self.focused_id = Some(id);
+        window.focus(&self.focus, cx);
+        cx.notify();
+    }
+
+    /// The focused notification went: in the center the row now at its place, or the one above
+    /// it; among the toasts the next, or the one before (`removeToast`); otherwise the editor.
+    pub(super) fn focus_after_removal(&mut self, id: ItemId, index: usize, cx: &mut Context<Self>) {
+        let next = if self.center_visible {
+            let notifications = self.model.notifications();
+            notifications
+                .get(index)
+                .or_else(|| {
+                    index
+                        .checked_sub(1)
+                        .and_then(|index| notifications.get(index))
+                })
+                .map(|item| item.id)
+        } else {
+            self.shown_toasts
+                .iter()
+                .position(|toast| *toast == id)
+                .and_then(|at| {
+                    self.shown_toasts
+                        .get(at + 1)
+                        .or_else(|| at.checked_sub(1).and_then(|at| self.shown_toasts.get(at)))
+                        .copied()
+                })
+        };
+        self.focused_id = next;
+        if next.is_none() {
+            cx.emit(NotificationsEvent::FocusEditor);
+        }
+    }
+
+    /// `notifications.hideToasts`: the notifications stay, in the center.
+    pub fn hide_toasts(&mut self, cx: &mut Context<Self>) {
+        for id in self.toasts.clone() {
+            self.remove_toast(id, cx);
+        }
+        if !self.center_visible {
+            self.focused_id = None;
+            cx.emit(NotificationsEvent::FocusEditor);
+        }
+    }
+
+    /// The notification the keyboard is on (`getNotificationFromContext`).
+    fn current(&self) -> Option<ItemId> {
+        self.focused_id.filter(|id| self.model.get(*id).is_some())
+    }
+
+    /// Moves the focus among the shown toasts, or in the center among its rows: `by` rows, or to
+    /// the first or the last.
+    fn move_focus(&mut self, to: Move, window: &mut Window, cx: &mut Context<Self>) -> bool {
+        let ids: Vec<ItemId> = if self.center_visible {
+            self.model
+                .notifications()
+                .iter()
+                .map(|item| item.id)
+                .collect()
+        } else {
+            self.shown_toasts.clone()
+        };
+        let Some(last) = ids.len().checked_sub(1) else {
+            return false;
+        };
+        let at = self
+            .focused_id
+            .and_then(|id| ids.iter().position(|other| *other == id));
+        let target = match (to, at) {
+            (Move::First, _) => 0,
+            (Move::Last, _) => last,
+            (Move::Next, Some(at)) => (at + 1).min(last),
+            (Move::Previous, Some(at)) => at.saturating_sub(1),
+            (Move::Next | Move::Previous, None) => 0,
+        };
+        self.focus_on(ids[target], window, cx);
+        true
+    }
+
+    /// The commands of a focused notification, and those of the list of the center; `false` for
+    /// any other.
+    pub(super) fn run_key(
+        &mut self,
+        id: &str,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) -> bool {
+        let center = self.center_visible;
+        match id {
+            "list.focusDown" if center => self.move_focus(Move::Next, window, cx),
+            "list.focusUp" if center => self.move_focus(Move::Previous, window, cx),
+            "list.focusFirst" | "list.focusPageUp" if center => {
+                self.move_focus(Move::First, window, cx)
+            }
+            "list.focusLast" | "list.focusPageDown" if center => {
+                self.move_focus(Move::Last, window, cx)
+            }
+            _ => false,
+        }
+    }
+
+    /// `notifications.focusNextToast` and the others, while a toast has the keyboard.
+    fn focus_toast(&mut self, to: Move, window: &mut Window, cx: &mut Context<Self>) {
+        if self.center_visible || !self.focus.is_focused(window) {
+            return;
+        }
+        self.move_focus(to, window, cx);
+    }
+}
+
+#[derive(Debug, Clone, Copy)]
+enum Move {
+    First,
+    Last,
+    Next,
+    Previous,
+}
+
+impl Shell {
+    fn with_notifications<R>(
+        &mut self,
+        cx: &mut App,
+        update: impl FnOnce(&mut Notifications, &mut Context<Notifications>) -> R,
+    ) -> R {
+        self.notifications.update(cx, update)
+    }
+
+    /// `notifications.focusToasts`: the newest toast.
+    pub fn focus_toasts(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        self.with_notifications(cx, |notifications, cx| {
+            if notifications.center_visible {
+                return;
+            }
+            if let Some(first) = notifications.shown_toasts.first().copied() {
+                notifications.focus_on(first, window, cx);
+            }
+        });
+    }
+
+    /// `notifications.hideToasts`
+    pub fn hide_toasts(&mut self, _: &mut Window, cx: &mut Context<Self>) {
+        self.with_notifications(cx, |notifications, cx| notifications.hide_toasts(cx));
+    }
+
+    /// `notifications.focusNextToast`
+    pub fn focus_next_toast(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        self.with_notifications(cx, |n, cx| n.focus_toast(Move::Next, window, cx));
+    }
+
+    /// `notifications.focusPreviousToast`
+    pub fn focus_previous_toast(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        self.with_notifications(cx, |n, cx| n.focus_toast(Move::Previous, window, cx));
+    }
+
+    /// `notifications.focusFirstToast`
+    pub fn focus_first_toast(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        self.with_notifications(cx, |n, cx| n.focus_toast(Move::First, window, cx));
+    }
+
+    /// `notifications.focusLastToast`
+    pub fn focus_last_toast(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        self.with_notifications(cx, |n, cx| n.focus_toast(Move::Last, window, cx));
+    }
+
+    /// `notification.expand`
+    pub fn expand_notification(&mut self, _: &mut Window, cx: &mut Context<Self>) {
+        self.with_notifications(cx, |n, cx| {
+            if let Some(id) = n.current() {
+                n.expand(id, cx);
+            }
+        });
+    }
+
+    /// `notification.collapse`
+    pub fn collapse_notification(&mut self, _: &mut Window, cx: &mut Context<Self>) {
+        self.with_notifications(cx, |n, cx| {
+            if let Some(id) = n.current() {
+                n.collapse(id, cx);
+            }
+        });
+    }
+
+    /// `notification.toggle`
+    pub fn toggle_notification(&mut self, _: &mut Window, cx: &mut Context<Self>) {
+        self.with_notifications(cx, |n, cx| {
+            if let Some(id) = n.current() {
+                n.model.toggle(id);
+                n.changed(cx);
+            }
+        });
+    }
+
+    /// `notification.clear`: closes it, unless its progress runs.
+    pub fn clear_notification(&mut self, _: &mut Window, cx: &mut Context<Self>) {
+        self.with_notifications(cx, |n, cx| {
+            let Some(id) = n.current() else {
+                return;
+            };
+            if n.model
+                .get(id)
+                .is_some_and(|item| !item.has_active_progress())
+            {
+                n.close(id, cx);
+            }
+        });
+    }
+
+    /// `notification.acceptPrimaryAction`: the first button of the focused notification, or of
+    /// the newest toast.
+    pub fn accept_notification_primary_action(&mut self, _: &mut Window, cx: &mut Context<Self>) {
+        self.with_notifications(cx, |n, cx| {
+            let id = n.current().or_else(|| n.shown_toasts.first().copied());
+            if let Some(id) = id {
+                n.run_button(id, 0, cx);
+            }
+        });
+    }
+}
+
+/// The list commands of the center, which the window would not know.
+pub(super) fn on_list_command(
+    notifications: &mut Notifications,
+    command: &RunCommand,
+    window: &mut Window,
+    cx: &mut Context<Notifications>,
+) {
+    if !notifications.run_key(&command.id, window, cx) {
+        cx.propagate();
+    }
+}
+
 #[cfg(test)]
 mod tests {
     use std::sync::Arc;
@@ -81,8 +345,8 @@ mod tests {
     }
 
     fn contexts(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> (bool, bool) {
-        shell.read_with(cx, |shell, _| {
-            let context = shell.key_context();
+        shell.read_with(cx, |shell, cx| {
+            let context = shell.key_context(cx);
             (
                 context.contains("notificationCenterVisible"),
                 context.contains("notificationToastsVisible"),
diff --git a/crates/ui/src/notifications/row.rs b/crates/ui/src/notifications/row.rs
index c16f41e..1dc8db5 100644
--- a/crates/ui/src/notifications/row.rs
+++ b/crates/ui/src/notifications/row.rs
@@ -127,6 +127,7 @@ pub fn row(
     item: &Item,
     layout: RowLayout,
     toolbar: bool,
+    focused: bool,
     position: NotificationsPosition,
     colors: &Colors,
     cx: &mut Context<Notifications>,
@@ -175,6 +176,18 @@ pub fn row(
         .child(main)
         .children(details)
         .children(progress_bar(item, colors))
+        // `.monaco-list:focus .monaco-list-row.focused`: a 1 px outline inside the row.
+        .when(focused && colors.list_focus_outline & 0xff != 0, |row| {
+            row.child(
+                div()
+                    .absolute()
+                    .top_0()
+                    .left_0()
+                    .size_full()
+                    .border_1()
+                    .border_color(rgba(colors.list_focus_outline)),
+            )
+        })
         .into_any_element()
 }
 
diff --git a/crates/ui/src/notifications/toasts.rs b/crates/ui/src/notifications/toasts.rs
index e469f8a..eade347 100644
--- a/crates/ui/src/notifications/toasts.rs
+++ b/crates/ui/src/notifications/toasts.rs
@@ -62,6 +62,7 @@ pub fn render(
     let top_right = notifications.position == NotificationsPosition::TopRight;
     let mut shown = 0;
     let mut elements = Vec::new();
+    notifications.shown_toasts.clear();
     for id in notifications.toasts.clone() {
         let Some(item) = notifications.model.get(id) else {
             continue;
@@ -91,11 +92,21 @@ pub fn render(
             continue;
         }
         shown += 1;
+        notifications.shown_toasts.push(id);
         let Some(item) = notifications.model.get(id) else {
             continue;
         };
         let hovered = notifications.hovered == Some(id);
-        let content = row::row(item, layout, hovered, notifications.position, &colors, cx);
+        let focused = notifications.row_focused(id, window);
+        let content = row::row(
+            item,
+            layout,
+            hovered || focused,
+            focused,
+            notifications.position,
+            &colors,
+            cx,
+        );
         let toast_width = width + if bordered { 2.0 } else { 0.0 };
         let toast = div()
             .id(("notification-toast", id.0))
@@ -119,6 +130,12 @@ pub fn render(
             .on_hover(cx.listener(move |notifications, hovered: &bool, _, cx| {
                 notifications.set_hovered(id, *hovered, cx)
             }))
+            .on_mouse_down(
+                gpui::MouseButton::Left,
+                cx.listener(move |notifications, _, window, cx| {
+                    notifications.focus_on(id, window, cx)
+                }),
+            )
             .child(
                 div()
                     .debug_selector(move || format!("notification-toast-{}", id.0))
@@ -158,7 +175,13 @@ pub fn render(
         .debug_selector(|| "notification-toasts".into())
         .absolute()
         .flex()
-        .flex_col();
+        .flex_col()
+        // While the center shows, it has the keyboard.
+        .when(!notifications.center_visible, |container| {
+            container
+                .track_focus(&notifications.focus)
+                .key_context("notificationFocus")
+        });
     let container = match notifications.position {
         NotificationsPosition::BottomRight => container.right(px(INSET)).bottom(px(bottom)),
         NotificationsPosition::BottomLeft => container.left(px(INSET)).bottom(px(bottom)),
diff --git a/crates/ui/src/shell.rs b/crates/ui/src/shell.rs
index 15ce023..694dc52 100644
--- a/crates/ui/src/shell.rs
+++ b/crates/ui/src/shell.rs
@@ -6,8 +6,8 @@ use std::sync::Arc;
 
 use backend::Backend;
 use gpui::{
-    Context, Entity, FocusHandle, IntoElement, Render, SharedString, Task, Window, div, prelude::*,
-    rgba,
+    App, Context, Entity, FocusHandle, IntoElement, Render, SharedString, Task, Window, div,
+    prelude::*, rgba,
 };
 use settings::{ActivityBarLocation, PanelLocation, Settings, SideBarLocation};
 use state::{
@@ -235,11 +235,19 @@ impl Shell {
                 })
             })
             .unwrap_or_default();
-        let notifications = cx.new(|_| Notifications::new());
+        let notifications = cx.new(Notifications::new);
         cx.subscribe_in(&notifications, window, |shell, _, event, window, cx| {
             shell.notification_event(event.clone(), window, cx);
         })
         .detach();
+        // A notification is focused only while the center or a toast has the keyboard.
+        let notification_focus = notifications.read(cx).focus.clone();
+        cx.on_blur(&notification_focus, window, |shell, _, cx| {
+            shell.notifications.update(cx, |notifications, cx| {
+                notifications.forget_focus(cx);
+            });
+        })
+        .detach();
         // Toasts wait for the window to be active before they start to hide.
         let active = window.is_window_active();
         notifications.update(cx, |notifications, cx| {
@@ -320,6 +328,11 @@ impl Shell {
                 self.run(&id, window, cx);
             }
             NotificationsEvent::OpenUrl(url) => cx.open_url(&url),
+            NotificationsEvent::FocusEditor => {
+                if self.notifications.read(cx).focus.is_focused(window) {
+                    self.focus_active_editor(window, cx);
+                }
+            }
             NotificationsEvent::Menu(entries, position) => {
                 self.show_context_menu(entries, position, MenuOwner::Notifications, window, cx);
             }
@@ -383,8 +396,9 @@ pub fn panel_location(position: PanelPosition) -> PanelLocation {
 }
 
 impl Shell {
-    /// The window's context for keys: `editorIsOpen`, `activeEditorIsPinned`, and the groups'.
-    pub(crate) fn key_context(&self) -> gpui::KeyContext {
+    /// The window's context for keys: `editorIsOpen`, `activeEditorIsPinned`, the groups', and
+    /// whether the notification center or toasts show.
+    pub(crate) fn key_context(&self, cx: &App) -> gpui::KeyContext {
         let mut context = gpui::KeyContext::default();
         if self.active_doc().is_some() {
             context.add("editorIsOpen");
@@ -399,6 +413,13 @@ impl Shell {
         if self.editors.history.can_go_forward() {
             context.add("canNavigateForward");
         }
+        let notifications = self.notifications.read(cx);
+        if notifications.center_visible {
+            context.add("notificationCenterVisible");
+        }
+        if notifications.toasts_visible() {
+            context.add("notificationToastsVisible");
+        }
         context
     }
 }
@@ -511,7 +532,7 @@ impl Render for Shell {
         let quick_pick = self.render_quick_pick(cx);
 
         div()
-            .key_context(self.key_context())
+            .key_context(self.key_context(cx))
             .track_focus(&self.focus)
             .on_action(cx.listener(|shell, command: &RunCommand, window, cx| {
                 if shell.run(&command.id, window, cx) {
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p ui --lib`, then `cargo test --workspace --no-fail-fast`.
Expect: PASS. The workspace passes but for `excluded_paths_are_not_reported` of `backend`, which fails on `main` too.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the code with:

```text
feat(ui): notifications work from the keyboard as in VS Code
```

---

### Task 7: Do Not Disturb shows only errors, as in VS Code

Commits on `wip/p25-plan`: `117adc9` (test(ui): Do Not Disturb shows only errors, as in VS Code) and `2cd9e01` (feat(ui): Do Not Disturb shows only errors, as in VS Code).

**Files:**
- Create: `crates/ui/src/notifications/do_not_disturb.rs`
- Modify: `crates/ui/src/notifications.rs`, `crates/ui/src/command_palette.rs`, `crates/ui/src/commands.rs`, `crates/ui/src/icons.rs`, `crates/ui/src/notifications/center.rs`, `crates/ui/src/shell.rs`
- Test: `crates/ui/src/notifications.rs`, `crates/ui/src/notifications/do_not_disturb.rs`

**Interfaces:**
- Consumes: Task 1's `Filter`, `Filters`, `Model::set_filters()`; Task 2's `StateStore::load_do_not_disturb()`/`save_do_not_disturb()`; Task 5's bell and center header.
- Produces: in `crates/ui/src/notifications/do_not_disturb.rs`: `Notifications::do_not_disturb()`, `set_do_not_disturb(on, cx)` (hides the toasts and the center when on), `do_not_disturb_menu()`, `Shell::toggle_do_not_disturb()`; icon `BELL_OFF`; command `notifications.toggleDoNotDisturbMode`, "Notifications: Toggle Do Not Disturb Mode".

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/ui/src/notifications.rs b/crates/ui/src/notifications.rs
index f083a2e..dbd70d4 100644
--- a/crates/ui/src/notifications.rs
+++ b/crates/ui/src/notifications.rs
@@ -5,6 +5,7 @@
 //! to the shell as a [`NotificationsEvent`].
 
 pub mod center;
+pub mod do_not_disturb;
 pub mod keyboard;
 // Priorities and filters are used from Task 7 of P25 on.
 #[allow(dead_code)]
diff --git a/crates/ui/src/notifications/do_not_disturb.rs b/crates/ui/src/notifications/do_not_disturb.rs
new file mode 100644
index 0000000..38b6fe5
--- /dev/null
+++ b/crates/ui/src/notifications/do_not_disturb.rs
@@ -0,0 +1,167 @@
+//! Do Not Disturb: VS Code 1.150.0's `notifications.toggleDoNotDisturbMode` and the filter of
+//! `notificationService.ts` (MIT, Copyright (c) Microsoft Corporation). While it is on, only
+//! errors show as toasts: the others go to the center without one; turning it on hides the
+//! toasts and the center, the bell is crossed out, and the app keeps it for every window
+//! (`notifications.doNotDisturbMode`).
+
+#[cfg(test)]
+mod tests {
+    use std::rc::Rc;
+    use std::sync::Arc;
+
+    use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, px, size};
+    use state::StateStore;
+
+    use crate::icons;
+    use crate::keymap;
+    use crate::notifications::model::{ItemId, Notification, Severity};
+    use crate::notifications::toasts::FADE_IN;
+    use crate::shell::Shell;
+    use crate::status_bar::StatusItem;
+
+    fn start(
+        store: Option<Rc<StateStore>>,
+        cx: &mut TestAppContext,
+    ) -> (Entity<Shell>, &mut VisualTestContext) {
+        cx.update(keymap::install);
+        let (shell, cx) = cx.add_window_view(|window, cx| {
+            Shell::new(Arc::new(backend::LocalBackend), store, window, cx)
+        });
+        cx.simulate_resize(size(px(1200.0), px(800.0)));
+        cx.update(|window, _| window.activate_window());
+        cx.run_until_parked();
+        (shell, cx)
+    }
+
+    fn notify(
+        shell: &Entity<Shell>,
+        severity: Severity,
+        message: &str,
+        cx: &mut VisualTestContext,
+    ) -> ItemId {
+        let notification = Notification::new(severity, message);
+        let id = shell.update(cx, |shell, cx| shell.notify(notification, cx).unwrap());
+        cx.executor().advance_clock(FADE_IN);
+        cx.update(|window, cx| window.simulate_next_frame(cx));
+        cx.run_until_parked();
+        id
+    }
+
+    fn run(shell: &Entity<Shell>, command: &str, cx: &mut VisualTestContext) {
+        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.run(command, window, cx)));
+        cx.run_until_parked();
+    }
+
+    fn toast(cx: &mut VisualTestContext, id: ItemId) -> bool {
+        let name = format!("notification-toast-{}", id.0);
+        cx.debug_bounds(Box::leak(name.into_boxed_str())).is_some()
+    }
+
+    fn bell(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> StatusItem {
+        shell.read_with(cx, |shell, cx| {
+            shell
+                .status_items(cx)
+                .into_iter()
+                .find(|item| item.name == "status-notifications")
+                .unwrap()
+        })
+    }
+
+    #[gpui::test]
+    fn do_not_disturb_shows_only_errors_as_toasts(cx: &mut TestAppContext) {
+        let (shell, cx) = start(None, cx);
+        let before = notify(&shell, Severity::Info, "Before", cx);
+        run(&shell, "notifications.toggleDoNotDisturbMode", cx);
+        // The toasts go; the notification stays.
+        assert!(!toast(cx, before));
+        let bell_item = bell(&shell, cx);
+        assert_eq!(bell_item.icon, Some(icons::BELL_OFF));
+        assert_eq!(
+            bell_item.tooltip.as_deref(),
+            Some("Do Not Disturb Mode is Enabled")
+        );
+
+        let info = notify(&shell, Severity::Info, "Info", cx);
+        let warning = notify(&shell, Severity::Warning, "Warning", cx);
+        let error = notify(&shell, Severity::Error, "Error", cx);
+        assert!(!toast(cx, info));
+        assert!(!toast(cx, warning));
+        assert!(toast(cx, error));
+        // The center has them all.
+        let count = shell.read_with(cx, |shell, cx| {
+            shell.notifications.read(cx).model.notifications().len()
+        });
+        assert_eq!(count, 4);
+
+        run(&shell, "notifications.toggleDoNotDisturbMode", cx);
+        assert_eq!(bell(&shell, cx).icon, Some(icons::BELL_DOT));
+        let later = notify(&shell, Severity::Info, "Later", cx);
+        assert!(toast(cx, later));
+    }
+
+    #[gpui::test]
+    fn turning_do_not_disturb_on_hides_the_center(cx: &mut TestAppContext) {
+        let (shell, cx) = start(None, cx);
+        notify(&shell, Severity::Info, "One", cx);
+        run(&shell, "notifications.showList", cx);
+        assert!(cx.debug_bounds("notification-center").is_some());
+        run(&shell, "notifications.toggleDoNotDisturbMode", cx);
+        assert!(cx.debug_bounds("notification-center").is_none());
+    }
+
+    #[gpui::test]
+    fn the_center_turns_do_not_disturb_on_and_off(cx: &mut TestAppContext) {
+        let (shell, cx) = start(None, cx);
+        run(&shell, "notifications.showList", cx);
+        let button = cx
+            .debug_bounds("notification-center-do-not-disturb")
+            .unwrap();
+        // Between Clear All and the position.
+        let clear = cx.debug_bounds("notification-center-clear-all").unwrap();
+        let position = cx.debug_bounds("notification-center-position").unwrap();
+        assert_eq!(button.origin.x, clear.origin.x + clear.size.width);
+        assert_eq!(position.origin.x, button.origin.x + button.size.width);
+        cx.simulate_click(button.center(), Modifiers::none());
+        cx.run_until_parked();
+        let items = shell.read_with(cx, |shell, cx| {
+            let (menu, _) = shell.context_menu.as_ref().unwrap();
+            menu.read(cx).items()
+        });
+        assert_eq!(items.len(), 1);
+        assert_eq!(items[0].label.as_ref(), "Enable Do Not Disturb Mode");
+        assert_eq!(items[0].command, "notifications.toggleDoNotDisturbMode");
+        run(&shell, "notifications.toggleDoNotDisturbMode", cx);
+        let on = shell.read_with(cx, |shell, cx| {
+            shell.notifications.read(cx).do_not_disturb()
+        });
+        assert!(on);
+        let label = shell.read_with(cx, |shell, cx| {
+            shell.notifications.read(cx).do_not_disturb_menu()[0].clone()
+        });
+        let crate::context_menu::MenuEntry::Item(item) = label else {
+            panic!("a line");
+        };
+        assert_eq!(item.label.as_ref(), "Disable Do Not Disturb Mode");
+    }
+
+    #[gpui::test]
+    fn do_not_disturb_is_kept_for_the_next_window(cx: &mut TestAppContext) {
+        let dir = tempfile::tempdir().unwrap();
+        let store = Rc::new(StateStore::open(dir.path()).unwrap());
+        let (shell, cx) = start(Some(store.clone()), cx);
+        run(&shell, "notifications.toggleDoNotDisturbMode", cx);
+        assert!(store.load_do_not_disturb().unwrap());
+        let (next, cx) = cx.add_window_view(|window, cx| {
+            Shell::new(
+                Arc::new(backend::LocalBackend),
+                Some(store.clone()),
+                window,
+                cx,
+            )
+        });
+        let on = next.read_with(cx, |shell, cx| {
+            shell.notifications.read(cx).do_not_disturb()
+        });
+        assert!(on);
+    }
+}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p ui --lib notifications::do_not_disturb`.
Expect: does not compile: no `icons::BELL_OFF`, no method `do_not_disturb` or `do_not_disturb_menu`.

Commit the tests alone:

```text
test(ui): Do Not Disturb shows only errors, as in VS Code
```

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/ui/src/command_palette.rs b/crates/ui/src/command_palette.rs
index 2f52cbe..ddaf731 100644
--- a/crates/ui/src/command_palette.rs
+++ b/crates/ui/src/command_palette.rs
@@ -940,6 +940,12 @@ pub const PALETTE: &[PaletteCommand] = &[
         title: "Accept Notification Primary Action",
         shown: Shown::Always,
     },
+    PaletteCommand {
+        id: "notifications.toggleDoNotDisturbMode",
+        category: Some("Notifications"),
+        title: "Toggle Do Not Disturb Mode",
+        shown: Shown::Always,
+    },
     PaletteCommand {
         id: "notifications.focusToasts",
         category: Some("Notifications"),
diff --git a/crates/ui/src/commands.rs b/crates/ui/src/commands.rs
index 2acf2a5..5b41c2a 100644
--- a/crates/ui/src/commands.rs
+++ b/crates/ui/src/commands.rs
@@ -869,6 +869,10 @@ const COMMANDS: &[(&str, Command)] = &[
         "notifications.clearAll",
         Command::Window(Shell::clear_all_notifications),
     ),
+    (
+        "notifications.toggleDoNotDisturbMode",
+        Command::Window(Shell::toggle_do_not_disturb),
+    ),
     (
         "notifications.focusToasts",
         Command::Window(Shell::focus_toasts),
diff --git a/crates/ui/src/icons.rs b/crates/ui/src/icons.rs
index a1ef797..84b9bec 100644
--- a/crates/ui/src/icons.rs
+++ b/crates/ui/src/icons.rs
@@ -179,3 +179,7 @@ pub const BELL_DOT: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="
 
 /// Lucide's `arrow-left-right`, for VS Code's `arrow-swap`.
 pub const ARROW_LEFT_RIGHT: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M8 3 4 7l4 4"/><path d="M4 7h16"/><path d="m16 21 4-4-4-4"/><path d="M20 17H4"/></svg>"##;
+
+/// Lucide's `bell-off`, for VS Code's `bell-slash` and `bell-slash-dot`: Lucide has no crossed
+/// out bell with a dot.
+pub const BELL_OFF: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M10.268 21a2 2 0 0 0 3.464 0"/><path d="M17 17H4a1 1 0 0 1-.74-1.673C4.59 13.956 6 12.499 6 8a6 6 0 0 1 .258-1.742"/><path d="m2 2 20 20"/><path d="M8.668 3.01A6 6 0 0 1 18 8c0 2.687.77 4.653 1.707 6.05"/></svg>"##;
diff --git a/crates/ui/src/notifications.rs b/crates/ui/src/notifications.rs
index dbd70d4..b9c2872 100644
--- a/crates/ui/src/notifications.rs
+++ b/crates/ui/src/notifications.rs
@@ -7,7 +7,7 @@
 pub mod center;
 pub mod do_not_disturb;
 pub mod keyboard;
-// Priorities and filters are used from Task 7 of P25 on.
+// Not every priority is used yet: those of VS Code's extensions.
 #[allow(dead_code)]
 pub mod model;
 pub mod row;
diff --git a/crates/ui/src/notifications/center.rs b/crates/ui/src/notifications/center.rs
index 6f0ff4a..19237e5 100644
--- a/crates/ui/src/notifications/center.rs
+++ b/crates/ui/src/notifications/center.rs
@@ -136,7 +136,9 @@ impl Notifications {
         } else {
             0
         };
-        let icon = if in_progress > 0 || self.new_count > 0 {
+        let icon = if self.do_not_disturb() {
+            icons::BELL_OFF
+        } else if in_progress > 0 || self.new_count > 0 {
             icons::BELL_DOT
         } else {
             icons::BELL
@@ -151,7 +153,11 @@ impl Notifications {
             side,
             text: "Notifications".to_owned(),
             icon: Some(icon),
-            tooltip: Some(self.bell_tooltip(in_progress)),
+            tooltip: Some(if self.do_not_disturb() {
+                "Do Not Disturb Mode is Enabled".to_owned()
+            } else {
+                self.bell_tooltip(in_progress)
+            }),
             command: Some(command),
             error: false,
         })
@@ -370,6 +376,20 @@ pub fn render(
                         )
                     }),
                 )
+                .child(
+                    header_action(
+                        "notification-center-do-not-disturb",
+                        icons::BELL_OFF,
+                        true,
+                        &colors,
+                    )
+                    .on_click(cx.listener(
+                        |notifications, event: &gpui::ClickEvent, _, cx| {
+                            let menu = notifications.do_not_disturb_menu();
+                            cx.emit(NotificationsEvent::Menu(menu, event.position()));
+                        },
+                    )),
+                )
                 .child(
                     header_action(
                         "notification-center-position",
diff --git a/crates/ui/src/notifications/do_not_disturb.rs b/crates/ui/src/notifications/do_not_disturb.rs
index 38b6fe5..d9ef168 100644
--- a/crates/ui/src/notifications/do_not_disturb.rs
+++ b/crates/ui/src/notifications/do_not_disturb.rs
@@ -4,6 +4,66 @@
 //! toasts and the center, the bell is crossed out, and the app keeps it for every window
 //! (`notifications.doNotDisturbMode`).
 
+use gpui::{Context, Window};
+
+use crate::context_menu::{MenuEntry, MenuItem, entries};
+use crate::notifications::Notifications;
+use crate::notifications::model::{Filter, Filters};
+use crate::shell::Shell;
+
+impl Notifications {
+    /// The global filter is `ERROR`.
+    pub fn do_not_disturb(&self) -> bool {
+        self.model.filters().global == Filter::Error
+    }
+
+    /// `setFilter`: on, the toasts and the center hide (`onDidChangeFilter`), and new
+    /// notifications that are no errors come without a toast.
+    pub fn set_do_not_disturb(&mut self, on: bool, cx: &mut Context<Self>) {
+        let filters = Filters {
+            global: if on { Filter::Error } else { Filter::Off },
+            ..self.model.filters().clone()
+        };
+        self.model.set_filters(filters);
+        if on {
+            self.hide_toasts(cx);
+            self.hide_center(cx);
+        }
+        cx.notify();
+    }
+
+    /// The center's Configure Do Not Disturb dropdown, without sources: they have none here.
+    pub fn do_not_disturb_menu(&self) -> Vec<MenuEntry> {
+        let label = if self.do_not_disturb() {
+            "Disable Do Not Disturb Mode"
+        } else {
+            "Enable Do Not Disturb Mode"
+        };
+        entries(vec![vec![MenuItem {
+            label: label.into(),
+            command: "notifications.toggleDoNotDisturbMode",
+            keys: None,
+            enabled: true,
+            checked: false,
+        }]])
+    }
+}
+
+impl Shell {
+    /// `notifications.toggleDoNotDisturbMode`, kept for every window.
+    pub fn toggle_do_not_disturb(&mut self, _: &mut Window, cx: &mut Context<Self>) {
+        let on = !self.notifications.read(cx).do_not_disturb();
+        self.notifications.update(cx, |notifications, cx| {
+            notifications.set_do_not_disturb(on, cx)
+        });
+        if let Some(store) = &self.store
+            && let Err(error) = store.save_do_not_disturb(on)
+        {
+            eprintln!("could not keep Do Not Disturb: {error}");
+        }
+    }
+}
+
 #[cfg(test)]
 mod tests {
     use std::rc::Rc;
diff --git a/crates/ui/src/shell.rs b/crates/ui/src/shell.rs
index 694dc52..ee1a70c 100644
--- a/crates/ui/src/shell.rs
+++ b/crates/ui/src/shell.rs
@@ -240,6 +240,14 @@ impl Shell {
             shell.notification_event(event.clone(), window, cx);
         })
         .detach();
+        // Do Not Disturb is the app's, for every window.
+        let do_not_disturb = store
+            .as_ref()
+            .and_then(|store| store.load_do_not_disturb().ok())
+            .unwrap_or(false);
+        notifications.update(cx, |notifications, cx| {
+            notifications.set_do_not_disturb(do_not_disturb, cx)
+        });
         // A notification is focused only while the center or a toast has the keyboard.
         let notification_focus = notifications.read(cx).focus.clone();
         cx.on_blur(&notification_focus, window, |shell, _, cx| {
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p ui --lib`, then `cargo test --workspace --no-fail-fast`.
Expect: PASS. The workspace passes but for `excluded_paths_are_not_reported` of `backend`, which fails on `main` too.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the code with:

```text
feat(ui): Do Not Disturb shows only errors, as in VS Code
```

---

### Task 8: A failed save is VS Code's error notification, with its buttons

Commits on `wip/p25-plan`: `f686995` (test(ui): a failed save is VS Code's error notification, with its buttons) and `546aa4a` (feat(ui): a failed save is VS Code's error notification, with its buttons).

**Files:**
- Create: `crates/ui/src/notifications/testing.rs`
- Modify: `crates/ui/src/files/auto_save/tests.rs`, `crates/ui/src/files/tests.rs`, `crates/ui/src/notifications.rs`, `crates/ui/src/files.rs`, `crates/ui/src/files/auto_save.rs`, `crates/ui/src/files/encoding_picker.rs`, `crates/ui/src/files/outside.rs`, `crates/ui/src/shell.rs`, `crates/ui/src/status_bar.rs`
- Test: `crates/ui/src/files/auto_save/tests.rs`, `crates/ui/src/files/tests.rs`, `crates/ui/src/notifications.rs`, `crates/ui/src/notifications/testing.rs`

**Interfaces:**
- Consumes: Task 3's `Shell::notify()`, `Notification::with_id()`, `with_actions()`, `Action::new()`; P17's `save_in()`, P18's `outside.rs`, P19's auto save.
- Produces: in `crates/ui/src/notifications/testing.rs` (tests only): `struct Listed` (`severity`, `message`, `buttons`), `listed()`, `press()`; in `crates/ui/src/files.rs`: `Document.save_failed`, `Document.save_error: Option<ItemId>`, `save_in(.., again: Option<(PathBuf, WriteOptions)>, ..)`, `Shell::save_failed()`, `close_save_error()`; in `crates/ui/src/files/outside.rs`: `revert()`, `read_again()`; the status bar's save-error item is gone.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/ui/src/files/auto_save/tests.rs b/crates/ui/src/files/auto_save/tests.rs
index ceefe0c..e90215a 100644
--- a/crates/ui/src/files/auto_save/tests.rs
+++ b/crates/ui/src/files/auto_save/tests.rs
@@ -1,3 +1,4 @@
+use crate::notifications::testing::{listed, press};
 use std::fs;
 use std::path::{Path, PathBuf};
 use std::sync::Arc;
@@ -145,17 +146,18 @@ fn after_a_failed_auto_save_only_a_save_that_was_asked_for_saves(cx: &mut TestAp
     let (shell, cx) = window(cx, dir.path(), Some(path.clone()), files);
     cx.simulate_input("x");
     wait(cx, Duration::from_secs(2));
-    // No question: it failed quietly.
+    // No question: a notification.
     assert!(!cx.has_pending_prompt());
+    assert_eq!(listed(&shell, cx).len(), 1);
     shows(&shell, cx, &format!("{DIRTY}a.txt"), "xone");
     cx.simulate_input("y");
     wait(cx, Duration::from_secs(2));
     assert!(!cx.has_pending_prompt());
     assert_eq!(fs::read(&path).unwrap(), b"one");
-    // A save that was asked for asks, and can make the file writable.
+    // A save that was asked for can make the file writable.
     cx.simulate_keystrokes("ctrl-s");
-    cx.simulate_prompt_answer("Overwrite");
     cx.run_until_parked();
+    press(&shell, "Overwrite", cx);
     assert_eq!(fs::read(&path).unwrap(), b"xyone");
     // And then it saves itself again.
     cx.simulate_input("z");
@@ -318,9 +320,8 @@ fn a_file_changed_since_its_backup_asks_before_it_is_overwritten(cx: &mut TestAp
     shows(&shell, cx, &format!("{DIRTY}a.txt"), "xone");
     cx.simulate_keystrokes("ctrl-s");
     cx.run_until_parked();
-    assert!(cx.has_pending_prompt());
-    cx.simulate_prompt_answer("Overwrite");
-    cx.run_until_parked();
+    assert_eq!(fs::read(&path).unwrap(), b"theirs");
+    press(&shell, "Overwrite", cx);
     assert_eq!(fs::read(&path).unwrap(), b"xone");
 }
 
@@ -429,7 +430,7 @@ fn a_backup_that_fails_keeps_the_window_unless_told_otherwise(cx: &mut TestAppCo
 }
 
 #[gpui::test]
-fn a_failed_auto_save_stays_in_the_status_bar_until_a_save_works(cx: &mut TestAppContext) {
+fn a_failed_auto_save_is_a_notification_until_a_save_works(cx: &mut TestAppContext) {
     let dir = tempdir().unwrap();
     let path = file(&dir, b"one");
     let files = FileOptions {
@@ -444,18 +445,21 @@ fn a_failed_auto_save_stays_in_the_status_bar_until_a_save_works(cx: &mut TestAp
     cx.simulate_input("x");
     wait(cx, Duration::from_millis(1000));
     let error = |shell: &Entity<Shell>, cx: &mut VisualTestContext| {
-        shell.update(cx, |shell, cx| {
-            shell
-                .status_items(cx)
-                .into_iter()
-                .find(|item| item.error)
-                .map(|item| item.text)
-        })
+        listed(shell, cx)
+            .first()
+            .map(|listed| listed.message.clone())
     };
     assert_eq!(
         error(&shell, cx).as_deref(),
-        Some("Failed to save 'a.txt': The file is read-only.")
+        Some(
+            "Failed to save 'a.txt': File is read-only. Select 'Overwrite' to attempt to make \
+             it writeable."
+        )
     );
+    // Not in the status bar.
+    shell.update(cx, |shell, cx| {
+        assert!(shell.status_items(cx).iter().all(|item| !item.error));
+    });
     // More typing does not take it away; a save that works does.
     cx.simulate_input("y");
     wait(cx, Duration::from_millis(1000));
diff --git a/crates/ui/src/files/tests.rs b/crates/ui/src/files/tests.rs
index 0dcfa61..fe71d3d 100644
--- a/crates/ui/src/files/tests.rs
+++ b/crates/ui/src/files/tests.rs
@@ -7,6 +7,8 @@ use gpui::{EntityInputHandler, TestAppContext, VisualTestContext};
 use tempfile::{TempDir, tempdir};
 
 use super::*;
+use crate::notifications::model::Severity;
+use crate::notifications::testing::{Listed, listed, press};
 
 /// A window that shows a file with these bytes. `None` is a file that does not exist.
 fn open<'a>(
@@ -157,35 +159,114 @@ fn saving_under_another_name_leaves_the_first_file(cx: &mut TestAppContext) {
     assert_eq!(fs::read(&other).unwrap(), b"xone");
 }
 
+/// VS Code's `staleSaveError`.
+const NEWER: &str = "Failed to save 'a.txt': The content of the file is newer. Please compare \
+                     your version with the file contents or overwrite the content of the file \
+                     with your changes.";
+
+fn read_only(path: &Path, on: bool) {
+    let mut permissions = fs::metadata(path).unwrap().permissions();
+    #[allow(clippy::permissions_set_readonly_false)]
+    permissions.set_readonly(on);
+    fs::set_permissions(path, permissions).unwrap();
+}
+
 #[gpui::test]
-fn a_changed_file_is_overwritten_only_after_a_question(cx: &mut TestAppContext) {
+fn a_changed_file_is_overwritten_only_from_the_notification(cx: &mut TestAppContext) {
     let (_dir, path, shell, cx) = open(cx, Some(b"one"));
     cx.simulate_input("x");
     change(&path, b"theirs");
     cx.simulate_keystrokes("ctrl-s");
-    cx.simulate_prompt_answer("Cancel");
     cx.run_until_parked();
+    // An error notification, not a question.
+    assert!(!cx.has_pending_prompt());
+    assert_eq!(
+        listed(&shell, cx),
+        [Listed {
+            severity: Severity::Error,
+            message: NEWER.to_owned(),
+            buttons: vec!["Overwrite".to_owned()],
+        }]
+    );
     assert_eq!(fs::read(&path).unwrap(), b"theirs");
     shows(&shell, cx, "\u{25cf} a.txt", "xone");
+    press(&shell, "Overwrite", cx);
+    assert_eq!(fs::read(&path).unwrap(), b"xone");
+    shows(&shell, cx, "a.txt", "xone");
+    assert_eq!(listed(&shell, cx), []);
+}
+
+#[gpui::test]
+fn a_read_only_file_is_overwritten_from_the_notification(cx: &mut TestAppContext) {
+    let (_dir, path, shell, cx) = open(cx, Some(b"one"));
+    read_only(&path, true);
+    cx.simulate_input("x");
     cx.simulate_keystrokes("ctrl-s");
-    cx.simulate_prompt_answer("Overwrite");
     cx.run_until_parked();
+    assert_eq!(fs::read(&path).unwrap(), b"one");
+    assert_eq!(
+        listed(&shell, cx),
+        [Listed {
+            severity: Severity::Error,
+            message: "Failed to save 'a.txt': File is read-only. Select 'Overwrite' to attempt \
+                      to make it writeable."
+                .to_owned(),
+            buttons: vec![
+                "Overwrite".to_owned(),
+                "Save As...".to_owned(),
+                "Revert".to_owned()
+            ],
+        }]
+    );
+    press(&shell, "Overwrite", cx);
     assert_eq!(fs::read(&path).unwrap(), b"xone");
-    shows(&shell, cx, "a.txt", "xone");
+    assert_eq!(listed(&shell, cx), []);
 }
 
 #[gpui::test]
-fn a_read_only_file_is_overwritten_after_a_question(cx: &mut TestAppContext) {
-    let (_dir, path, _, cx) = open(cx, Some(b"one"));
-    let mut permissions = fs::metadata(&path).unwrap().permissions();
-    permissions.set_readonly(true);
-    fs::set_permissions(&path, permissions).unwrap();
+fn revert_takes_the_text_of_the_file(cx: &mut TestAppContext) {
+    let (_dir, path, shell, cx) = open(cx, Some(b"one"));
+    read_only(&path, true);
+    cx.simulate_input("x");
+    cx.simulate_keystrokes("ctrl-s");
+    cx.run_until_parked();
+    press(&shell, "Revert", cx);
+    shows(&shell, cx, "a.txt", "one");
+    assert_eq!(listed(&shell, cx), []);
+}
+
+#[gpui::test]
+fn save_as_saves_under_another_name(cx: &mut TestAppContext) {
+    let (dir, path, shell, cx) = open(cx, Some(b"one"));
+    read_only(&path, true);
     cx.simulate_input("x");
     cx.simulate_keystrokes("ctrl-s");
+    cx.run_until_parked();
+    press(&shell, "Save As...", cx);
+    let other = dir.path().join("b.txt");
+    cx.simulate_new_path_selection(|_| Some(other.clone()));
+    cx.run_until_parked();
+    shows(&shell, cx, "b.txt", "xone");
+    assert_eq!(fs::read(&other).unwrap(), b"xone");
     assert_eq!(fs::read(&path).unwrap(), b"one");
-    cx.simulate_prompt_answer("Overwrite");
+}
+
+#[gpui::test]
+fn the_notification_closes_when_the_file_is_saved(cx: &mut TestAppContext) {
+    let (_dir, path, shell, cx) = open(cx, Some(b"one"));
+    read_only(&path, true);
+    cx.simulate_input("x");
+    cx.simulate_keystrokes("ctrl-s");
+    cx.run_until_parked();
+    // A second failure is the same notification.
+    cx.simulate_keystrokes("ctrl-s");
+    cx.run_until_parked();
+    assert_eq!(listed(&shell, cx).len(), 1);
+    read_only(&path, false);
+    cx.simulate_keystrokes("ctrl-s");
     cx.run_until_parked();
     assert_eq!(fs::read(&path).unwrap(), b"xone");
+    assert_eq!(listed(&shell, cx), []);
 }
 
 #[gpui::test]
@@ -307,16 +388,16 @@ fn the_window_waits_for_a_running_save(cx: &mut TestAppContext) {
 
 #[gpui::test]
 fn a_file_created_by_another_program_is_not_overwritten(cx: &mut TestAppContext) {
-    let (_dir, path, _, cx) = open(cx, None);
+    let (_dir, path, shell, cx) = open(cx, None);
     fs::write(&path, "theirs").unwrap();
     cx.simulate_keystrokes("ctrl-s");
-    cx.simulate_prompt_answer("Cancel");
     cx.run_until_parked();
     assert_eq!(fs::read(&path).unwrap(), b"theirs");
+    assert_eq!(listed(&shell, cx)[0].message, NEWER);
     cx.simulate_input("x");
     cx.simulate_keystrokes("ctrl-s");
-    cx.simulate_prompt_answer("Overwrite");
     cx.run_until_parked();
+    press(&shell, "Overwrite", cx);
     assert_eq!(fs::read(&path).unwrap(), b"x");
 }
 
@@ -368,8 +449,13 @@ fn after_a_failed_write_the_text_counts_as_unsaved(cx: &mut TestAppContext) {
     shell.update(cx, |shell, _| shell.backend = Arc::new(FullDisk));
     cx.simulate_input("x");
     cx.simulate_keystrokes("ctrl-s");
-    cx.simulate_prompt_answer("Cancel");
     cx.run_until_parked();
+    let message = "Failed to save 'a.txt': The file may now be incomplete. The disk is full.";
+    assert_eq!(listed(&shell, cx)[0].message, message);
+    assert_eq!(
+        listed(&shell, cx)[0].buttons,
+        ["Retry", "Save As...", "Revert"]
+    );
     // The text is as it was opened, but the file is not.
     cx.simulate_keystrokes("ctrl-z");
     shows(&shell, cx, "\u{25cf} a.txt", "one");
diff --git a/crates/ui/src/notifications.rs b/crates/ui/src/notifications.rs
index b9c2872..15b4645 100644
--- a/crates/ui/src/notifications.rs
+++ b/crates/ui/src/notifications.rs
@@ -11,6 +11,8 @@ pub mod keyboard;
 #[allow(dead_code)]
 pub mod model;
 pub mod row;
+#[cfg(test)]
+pub mod testing;
 pub mod toasts;
 
 use std::collections::HashMap;
diff --git a/crates/ui/src/notifications/testing.rs b/crates/ui/src/notifications/testing.rs
new file mode 100644
index 0000000..ebea747
--- /dev/null
+++ b/crates/ui/src/notifications/testing.rs
@@ -0,0 +1,54 @@
+//! What tests read of the notifications, and how they press a button.
+
+use gpui::{Entity, VisualTestContext};
+
+use crate::notifications::model::Severity;
+use crate::shell::Shell;
+
+/// A notification as the center lists it: newest first.
+#[derive(Debug, Clone, PartialEq, Eq)]
+pub struct Listed {
+    pub severity: Severity,
+    pub message: String,
+    pub buttons: Vec<String>,
+}
+
+pub fn listed(shell: &Entity<Shell>, cx: &VisualTestContext) -> Vec<Listed> {
+    shell.read_with(cx, |shell, cx| {
+        let notifications = shell.notifications.read(cx);
+        notifications
+            .model
+            .notifications()
+            .iter()
+            .map(|item| Listed {
+                severity: item.severity,
+                message: item.message.raw.clone(),
+                buttons: item
+                    .actions
+                    .primary
+                    .iter()
+                    .map(|action| action.label.clone())
+                    .collect(),
+            })
+            .collect()
+    })
+}
+
+/// Presses the button with this label of the newest notification that has one, as a click does.
+#[track_caller]
+pub fn press(shell: &Entity<Shell>, label: &str, cx: &mut VisualTestContext) {
+    let notifications = shell.read_with(cx, |shell, _| shell.notifications.clone());
+    notifications.update(cx, |notifications, cx| {
+        let (id, index) = notifications
+            .model
+            .notifications()
+            .iter()
+            .find_map(|item| {
+                let index = item.actions.primary.iter().position(|a| a.label == label)?;
+                Some((item.id, index))
+            })
+            .unwrap_or_else(|| panic!("no notification has a '{label}' button"));
+        notifications.run_button(id, index, cx);
+    });
+    cx.run_until_parked();
+}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p ui --lib files`.
Expect: FAIL, 10 tests: each finds no notification (`listed()` is empty) where a dialog or the status bar item shows, among them `a_changed_file_is_overwritten_only_from_the_notification`, `a_read_only_file_is_overwritten_from_the_notification`, `revert_takes_the_text_of_the_file`, `save_as_saves_under_another_name`, `the_notification_closes_when_the_file_is_saved` and `a_failed_auto_save_is_a_notification_until_a_save_works`.

Commit the tests alone:

```text
test(ui): a failed save is VS Code's error notification, with its buttons
```

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/ui/src/files.rs b/crates/ui/src/files.rs
index 5b856f3..99fd2f8 100644
--- a/crates/ui/src/files.rs
+++ b/crates/ui/src/files.rs
@@ -26,6 +26,7 @@ use crate::WINDOW_TITLE;
 use crate::editor_view::EditorView;
 use crate::editors::part::{DocId, GroupId};
 use crate::file_icons;
+use crate::notifications::model::{Action, Actions, ItemId, Notification, Severity};
 use crate::shell::Shell;
 use editor::Editor;
 
@@ -57,9 +58,11 @@ pub struct Document {
     pub deleted: bool,
     /// `Editor::alternative_version` when the text was the same as the file.
     saved_version: u64,
-    /// Why the last save without asking failed: no more of them until a save the user asked for
-    /// works. VS Code's error mode. The status bar shows it.
-    save_failed: Option<String>,
+    /// The last save without asking failed: no more of them until a save the user asked for
+    /// works. VS Code's error mode.
+    save_failed: bool,
+    /// The notification of the last save that failed, until the file is saved or reverted.
+    save_error: Option<ItemId>,
     /// What the backup is of, and the version it has.
     backed_up: Option<(Resource, u64)>,
     /// The version the timers of auto-save and of the backup were started for.
@@ -125,11 +128,6 @@ impl SaveError {
 }
 
 impl Document {
-    /// Why the last save without asking failed, as VS Code's notification says it.
-    pub fn save_failure(&self) -> Option<&str> {
-        self.save_failed.as_deref()
-    }
-
     pub fn encoding(&self) -> Encoding {
         self.encoding
     }
@@ -543,7 +541,8 @@ impl Shell {
             on_disk: loaded.on_disk,
             deleted: false,
             saved_version: version,
-            save_failed: None,
+            save_failed: false,
+            save_error: None,
             backed_up: None,
             seen_version: version,
             auto_save: None,
@@ -837,7 +836,7 @@ async fn save(
     save_as: bool,
     cx: &mut AsyncWindowContext,
 ) -> bool {
-    save_in(shell, id, save_as, None, cx).await
+    save_in(shell, id, save_as, None, None, cx).await
 }
 
 /// Saves the file, in this encoding when one is given, which the document takes only once the
@@ -847,6 +846,7 @@ async fn save_in(
     id: DocId,
     save_as: bool,
     with: Option<Encoding>,
+    again: Option<(PathBuf, WriteOptions)>,
     cx: &mut AsyncWindowContext,
 ) -> bool {
     let start = shell.read_with(cx, |shell, cx| {
@@ -881,6 +881,11 @@ async fn save_in(
         expected: on_disk,
         unlock: false,
     };
+    // A button of the notification of a save that failed: to the same file, as it says.
+    if let Some((path, again)) = again {
+        target = Some(path);
+        options = again;
+    }
     loop {
         let path = match target.take() {
             Some(path) => path,
@@ -899,9 +904,9 @@ async fn save_in(
             None => return false,
         };
 
-        let message = format!("Failed to save '{}'.", name(&path));
         match error {
             SaveError::Encoding(error) => {
+                let message = format!("Failed to save '{}'.", name(&path));
                 let detail = format!("{error}.");
                 let buttons = ["Save as UTF-8", "Cancel"];
                 if ask(cx, &message, Some(&detail), &buttons).await != 0 {
@@ -910,33 +915,136 @@ async fn save_in(
                 encoding = Encoding::UTF8;
                 target = Some(path);
             }
-            SaveError::File(error) => {
-                let mut next = options;
-                let first = match error {
-                    FileError::Changed | FileError::Exists => {
-                        next.expected = Expected::Anything;
-                        "Overwrite"
-                    }
-                    FileError::ReadOnly => {
-                        next.unlock = true;
-                        "Overwrite"
-                    }
-                    FileError::Incomplete(_) => {
-                        next.expected = Expected::Anything;
-                        "Retry"
-                    }
-                    _ => "Retry",
-                };
-                let buttons = [first, "Save As...", "Cancel"];
-                match ask(cx, &message, Some(&error.to_string()), &buttons).await {
-                    0 => {
-                        options = next;
-                        target = Some(path);
-                    }
-                    1 => {}
-                    _ => return false,
+            error @ SaveError::File(_) => {
+                let _ = shell.update(cx, |shell, cx| {
+                    shell.save_failed(id, &path, options, &error, cx)
+                });
+                return false;
+            }
+        }
+    }
+}
+
+impl Shell {
+    /// `TextFileSaveErrorHandler.onSaveError`: an error notification, one for each file, with
+    /// VS Code's message and buttons. `options` are those of the write that failed.
+    fn save_failed(
+        &mut self,
+        id: DocId,
+        path: &Path,
+        options: WriteOptions,
+        error: &SaveError,
+        cx: &mut Context<Self>,
+    ) {
+        let name = name(path);
+        let target = path.to_owned();
+        let save_again = move |options: WriteOptions| {
+            let target = target.clone();
+            move |shell: &mut Shell, window: &mut Window, cx: &mut Context<Shell>| {
+                let again = Some((target.clone(), options));
+                shell.start(window, cx, async move |shell, cx| {
+                    save_in(&shell, id, false, None, again, cx).await;
+                });
+            }
+        };
+        let save_as = || {
+            Action::new(
+                "workbench.files.action.saveModelAs",
+                "Save As...",
+                move |shell, window, cx| {
+                    shell.start(window, cx, async move |shell, cx| {
+                        save(&shell, id, true, cx).await;
+                    });
+                },
+            )
+        };
+        let revert = || {
+            Action::new(
+                "workbench.files.action.revertModel",
+                "Revert",
+                move |shell, window, cx| {
+                    shell.start(window, cx, async move |shell, cx| {
+                        outside::revert(&shell, id, cx).await;
+                    });
+                },
+            )
+        };
+        let (message, primary) = match error {
+            // Dirty write prevention. VS Code's Compare needs a diff editor.
+            SaveError::File(FileError::Changed | FileError::Exists) => (
+                format!(
+                    "Failed to save '{name}': The content of the file is newer. Please compare \
+                     your version with the file contents or overwrite the content of the file \
+                     with your changes."
+                ),
+                vec![Action::new(
+                    "workbench.files.action.saveIgnoreModifiedSince",
+                    "Overwrite",
+                    save_again(WriteOptions {
+                        expected: Expected::Anything,
+                        ..options
+                    }),
+                )],
+            ),
+            SaveError::File(FileError::ReadOnly) => (
+                format!(
+                    "Failed to save '{name}': File is read-only. Select 'Overwrite' to attempt \
+                     to make it writeable."
+                ),
+                vec![
+                    Action::new(
+                        "workbench.files.action.unlock",
+                        "Overwrite",
+                        save_again(WriteOptions {
+                            unlock: true,
+                            ..options
+                        }),
+                    ),
+                    save_as(),
+                    revert(),
+                ],
+            ),
+            error => {
+                let mut again = options;
+                // A write that stopped halfway changed the file.
+                if let SaveError::File(FileError::Incomplete(_)) = error {
+                    again.expected = Expected::Anything;
                 }
+                (
+                    format!("Failed to save '{name}': {}", error.message()),
+                    vec![
+                        Action::new(
+                            "workbench.files.action.saveModel",
+                            "Retry",
+                            save_again(again),
+                        ),
+                        save_as(),
+                        revert(),
+                    ],
+                )
             }
+        };
+        let notification = Notification::new(Severity::Error, message)
+            .with_id(&format!("save-error-{id}"))
+            .with_actions(Actions {
+                primary,
+                secondary: Vec::new(),
+            });
+        let item = self.notify(notification, cx);
+        if let Some(doc) = self.doc_mut(id) {
+            doc.save_error = item;
+        }
+    }
+
+    /// The file was saved or reverted: its save error goes, with its notification.
+    fn close_save_error(&mut self, id: DocId, cx: &mut Context<Self>) {
+        let Some(doc) = self.doc_mut(id) else {
+            return;
+        };
+        doc.save_failed = false;
+        if let Some(item) = doc.save_error.take() {
+            self.notifications
+                .update(cx, |notifications, cx| notifications.close(item, cx));
         }
     }
 }
@@ -1031,8 +1139,8 @@ async fn write(
         doc.deleted = false;
         doc.exact = true;
         doc.saved_version = version;
-        doc.save_failed = None;
         let saved = !doc.is_dirty(cx);
+        shell.close_save_error(id, cx);
         if renamed {
             shell.editor_changed(window, cx);
         }
diff --git a/crates/ui/src/files/auto_save.rs b/crates/ui/src/files/auto_save.rs
index df91116..69e934b 100644
--- a/crates/ui/src/files/auto_save.rs
+++ b/crates/ui/src/files/auto_save.rs
@@ -13,7 +13,7 @@ use gpui::{AsyncWindowContext, Context, WeakEntity, Window, prelude::*};
 use settings::{AutoSave, HotExit};
 use state::{Backup, Backups, EditorsState, Meta, Resource};
 
-use super::{Document, Loaded, ask, name, open, write};
+use super::{Document, Loaded, ask, open, write};
 use crate::editors::part::DocId;
 
 #[cfg(test)]
@@ -60,7 +60,7 @@ impl Document {
     /// `files.autoSaveWorkspaceFilesOnly`, files outside the folder.
     fn can_auto_save(&self, shell: &Shell) -> bool {
         self.exact
-            && self.save_failed.is_none()
+            && !self.save_failed
             && self
                 .path
                 .as_deref()
@@ -411,10 +411,10 @@ async fn save_quietly(shell: &WeakEntity<Shell>, id: DocId, cx: &mut AsyncWindow
         unlock: false,
     };
     if let Some(Err(error)) = write(shell, id, &path, encoding, options, cx).await {
-        let message = format!("Failed to save '{}': {}", name(&path), error.message());
         let _ = shell.update(cx, |shell, cx| {
+            shell.save_failed(id, &path, options, &error, cx);
             if let Some(doc) = shell.doc_mut(id) {
-                doc.save_failed = Some(message);
+                doc.save_failed = true;
             }
             cx.notify();
         });
diff --git a/crates/ui/src/files/encoding_picker.rs b/crates/ui/src/files/encoding_picker.rs
index 00d6212..0653b28 100644
--- a/crates/ui/src/files/encoding_picker.rs
+++ b/crates/ui/src/files/encoding_picker.rs
@@ -191,7 +191,7 @@ impl Shell {
             return;
         }
         self.start(window, cx, async move |shell, cx| {
-            save_in(&shell, id, false, Some(encoding), cx).await;
+            save_in(&shell, id, false, Some(encoding), None, cx).await;
         });
     }
 }
diff --git a/crates/ui/src/files/outside.rs b/crates/ui/src/files/outside.rs
index 513d51b..f34af2a 100644
--- a/crates/ui/src/files/outside.rs
+++ b/crates/ui/src/files/outside.rs
@@ -11,6 +11,7 @@ use std::time::Duration;
 use backend::{ChangeKind, Expected, FileChange, FileError, relative};
 use gpui::{AppContext, AsyncWindowContext, Context, WeakEntity, Window};
 
+use crate::editors::part::DocId;
 use crate::shell::Shell;
 use crate::user_files::edit_between;
 
@@ -100,8 +101,28 @@ async fn check(shell: &WeakEntity<Shell>, path: PathBuf, cx: &mut AsyncWindowCon
     }
 }
 
+/// `workbench.files.action.revertModel`: reads the file again into the editor, unsaved changes
+/// or not.
+pub(super) async fn revert(shell: &WeakEntity<Shell>, id: DocId, cx: &mut AsyncWindowContext) {
+    let path = shell.read_with(cx, |shell, _| shell.doc(id)?.path.clone());
+    if let Ok(Some(path)) = path {
+        read_again(shell, &path, true, cx).await;
+    }
+}
+
 /// Reads the file again into the editor, which has no unsaved changes, as one edit.
 async fn reload(shell: &WeakEntity<Shell>, path: &Path, cx: &mut AsyncWindowContext) {
+    read_again(shell, path, false, cx).await;
+}
+
+/// Reads the file again into the editor as one edit: unless `revert`, only while it has no unsaved
+/// changes.
+async fn read_again(
+    shell: &WeakEntity<Shell>,
+    path: &Path,
+    revert: bool,
+    cx: &mut AsyncWindowContext,
+) {
     let start = shell.read_with(cx, |shell, _| {
         let doc = shell.doc(shell.doc_by_path(path)?)?;
         Some((shell.backend.read(path), doc.encoding))
@@ -118,7 +139,7 @@ async fn reload(shell: &WeakEntity<Shell>, path: &Path, cx: &mut AsyncWindowCont
             return;
         };
         // Typed into meanwhile.
-        if doc.is_dirty(cx) {
+        if !revert && doc.is_dirty(cx) {
             return;
         }
         doc.view.update(cx, |view, cx| {
@@ -140,6 +161,8 @@ async fn reload(shell: &WeakEntity<Shell>, path: &Path, cx: &mut AsyncWindowCont
         doc.on_disk = Expected::Same(content.stat);
         doc.exact = decoded.exact;
         doc.deleted = false;
+        let id = doc.id;
+        shell.close_save_error(id, cx);
         shell.update_title(window, cx);
         cx.notify();
     });
diff --git a/crates/ui/src/notifications.rs b/crates/ui/src/notifications.rs
index 15b4645..a7b61ba 100644
--- a/crates/ui/src/notifications.rs
+++ b/crates/ui/src/notifications.rs
@@ -118,8 +118,6 @@ impl Notifications {
     }
 
     /// Shows a notification: `INotificationService.notify`. `None` when it has nothing to show.
-    // The app shows its first notifications from Task 8 of P25 on.
-    #[cfg_attr(not(test), allow(dead_code))]
     pub fn add(&mut self, notification: Notification, cx: &mut Context<Self>) -> Option<ItemId> {
         let id = self.model.add(notification);
         self.changed(cx);
diff --git a/crates/ui/src/shell.rs b/crates/ui/src/shell.rs
index ee1a70c..5a2ab10 100644
--- a/crates/ui/src/shell.rs
+++ b/crates/ui/src/shell.rs
@@ -317,8 +317,6 @@ impl Shell {
     }
 
     /// Shows a notification. `None` when it has nothing to show.
-    // The app shows its first notifications from Task 8 of P25 on.
-    #[cfg_attr(not(test), allow(dead_code))]
     pub fn notify(&mut self, notification: Notification, cx: &mut Context<Self>) -> Option<ItemId> {
         self.notifications
             .update(cx, |notifications, cx| notifications.add(notification, cx))
diff --git a/crates/ui/src/status_bar.rs b/crates/ui/src/status_bar.rs
index 82e521a..bc78de5 100644
--- a/crates/ui/src/status_bar.rs
+++ b/crates/ui/src/status_bar.rs
@@ -145,13 +145,6 @@ impl Shell {
             error: false,
         };
         let mut items = Vec::new();
-        if let Some(failure) = self.active_doc().and_then(|doc| doc.save_failure()) {
-            items.push(StatusItem {
-                command: Some("workbench.action.files.save"),
-                error: true,
-                ..item("status-save-error", Side::Left, failure.to_owned())
-            });
-        }
         if let Some(message) = keymap::status_message(cx) {
             items.push(item("status-message", Side::Left, message.to_owned()));
         }
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p ui --lib`, then `cargo test --workspace --no-fail-fast`.
Expect: PASS. The workspace passes but for `excluded_paths_are_not_reported` of `backend`, which fails on `main` too.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the code with:

```text
feat(ui): a failed save is VS Code's error notification, with its buttons
```

---

### Task 9: The messages VS Code shows as notifications are notifications

Commits on `wip/p25-plan`: `a735de1` (test(ui): the messages VS Code shows as notifications are notifications) and `58f112c` (feat(ui): the messages VS Code shows as notifications are notifications).

**Files:**
- Modify: `crates/ui/src/explorer/edit.rs`, `crates/ui/src/explorer/operations.rs`, `crates/ui/src/search_view/replace.rs`, `crates/ui/src/user_files/tests.rs`, `crates/ui/src/explorer/dnd.rs`, `crates/ui/src/explorer/undo.rs`, `crates/ui/src/notifications.rs`, `crates/ui/src/user_files.rs`
- Test: `crates/ui/src/explorer/edit.rs`, `crates/ui/src/explorer/operations.rs`, `crates/ui/src/search_view/replace.rs`, `crates/ui/src/user_files/tests.rs`

**Interfaces:**
- Consumes: Task 8's `testing::listed()`/`press()`; Task 3's `Shell::notify()`.
- Produces: in `crates/ui/src/notifications.rs`: `show(Notification, &mut AsyncWindowContext)`, `show_in(Notification, &mut Window, &mut App)` (deferred, to the window's `Shell`), `error(message) -> Notification`; in `crates/ui/src/user_files.rs`: `enum WriteError { Invalid, File(String) }`, `invalid_settings()`, `open_settings()`; in `crates/ui/src/explorer/edit.rs`: `Explorer::make()`, `edit_failed()`.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/ui/src/explorer/edit.rs b/crates/ui/src/explorer/edit.rs
index 27d52a6..f441fae 100644
--- a/crates/ui/src/explorer/edit.rs
+++ b/crates/ui/src/explorer/edit.rs
@@ -370,3 +370,138 @@ pub fn message_box(message: &Message, colors: &Colors) -> impl IntoElement {
         .border_color(rgba(border))
         .child(StyledText::new(text).with_highlights(bold))
 }
+
+#[cfg(test)]
+mod tests {
+    use std::fs;
+    use std::path::Path;
+    use std::sync::Arc;
+
+    use gpui::{Entity, TestAppContext, VisualTestContext, px, size};
+
+    use crate::keymap;
+    use crate::notifications::model::Severity;
+    use crate::notifications::testing::{Listed, listed, press};
+    use crate::shell::Shell;
+
+    /// A window whose explorer shows a folder with `src/lib.rs` in it.
+    fn start(
+        cx: &mut TestAppContext,
+    ) -> (tempfile::TempDir, Entity<Shell>, &mut VisualTestContext) {
+        let dir = tempfile::tempdir().unwrap();
+        fs::create_dir(dir.path().join("src")).unwrap();
+        fs::write(dir.path().join("src").join("lib.rs"), "").unwrap();
+        cx.update(keymap::install);
+        let (shell, cx) = cx.add_window_view(|window, cx| {
+            Shell::new(Arc::new(backend::LocalBackend), None, window, cx)
+        });
+        cx.simulate_resize(size(px(1200.0), px(800.0)));
+        let root = dir.path().to_owned();
+        shell.update(cx, |shell, cx| {
+            shell.explorer.update(cx, |explorer, cx| {
+                explorer.set_root(Some(root), &[], 0.0, cx)
+            });
+        });
+        cx.run_until_parked();
+        (dir, shell, cx)
+    }
+
+    fn run(shell: &Entity<Shell>, id: &str, cx: &mut VisualTestContext) {
+        cx.update(|window, cx| {
+            shell.update(cx, |shell, cx| {
+                shell
+                    .explorer
+                    .update(cx, |explorer, cx| explorer.run(id, window, cx))
+            })
+        });
+        cx.run_until_parked();
+    }
+
+    fn select(shell: &Entity<Shell>, path: &Path, cx: &mut VisualTestContext) {
+        shell.update(cx, |shell, cx| {
+            shell.explorer.update(cx, |explorer, cx| {
+                explorer.reveal_file(path, cx);
+                explorer.selection.set(path);
+            });
+        });
+        cx.run_until_parked();
+    }
+
+    #[gpui::test]
+    fn a_file_that_cannot_be_made_is_an_error_with_retry(cx: &mut TestAppContext) {
+        let (dir, shell, cx) = start(cx);
+        let src = dir.path().join("src");
+        select(&shell, &src, cx);
+        run(&shell, "explorer.newFile", cx);
+        cx.simulate_input("new.txt");
+        // Another program makes it meanwhile.
+        fs::write(src.join("new.txt"), "theirs").unwrap();
+        cx.simulate_keystrokes("enter");
+        cx.run_until_parked();
+        assert!(!cx.has_pending_prompt());
+        let error = listed(&shell, cx).remove(0);
+        assert_eq!(error.severity, Severity::Error);
+        assert!(
+            error
+                .message
+                .starts_with("Unable to create file 'new.txt'."),
+            "{}",
+            error.message
+        );
+        assert_eq!(error.buttons, ["Retry"]);
+        fs::remove_file(src.join("new.txt")).unwrap();
+        press(&shell, "Retry", cx);
+        assert_eq!(fs::read(src.join("new.txt")).unwrap(), b"");
+        assert_eq!(listed(&shell, cx), []);
+    }
+
+    #[gpui::test]
+    fn a_rename_that_fails_is_an_error(cx: &mut TestAppContext) {
+        let (dir, shell, cx) = start(cx);
+        let src = dir.path().join("src");
+        select(&shell, &src, cx);
+        run(&shell, "renameFile", cx);
+        cx.simulate_keystrokes("ctrl-a");
+        cx.simulate_input("main");
+        // Another program takes it away meanwhile.
+        fs::remove_dir_all(&src).unwrap();
+        cx.simulate_keystrokes("enter");
+        cx.run_until_parked();
+        assert!(!cx.has_pending_prompt());
+        let listed = listed(&shell, cx);
+        assert_eq!(listed.len(), 1);
+        assert!(
+            listed[0].message.starts_with("Unable to rename to 'main'."),
+            "{:?}",
+            listed[0]
+        );
+        assert_eq!(
+            listed[0],
+            Listed {
+                buttons: Vec::new(),
+                ..listed[0].clone()
+            }
+        );
+    }
+
+    #[gpui::test]
+    fn pasting_a_folder_into_itself_is_an_error(cx: &mut TestAppContext) {
+        let (dir, shell, cx) = start(cx);
+        let inner = dir.path().join("src").join("inner");
+        fs::create_dir(&inner).unwrap();
+        cx.run_until_parked();
+        select(&shell, &dir.path().join("src"), cx);
+        run(&shell, "filesExplorer.copy", cx);
+        select(&shell, &inner, cx);
+        run(&shell, "filesExplorer.paste", cx);
+        assert!(!cx.has_pending_prompt());
+        assert_eq!(
+            listed(&shell, cx),
+            [Listed {
+                severity: Severity::Error,
+                message: "File to paste is an ancestor of the destination folder".to_owned(),
+                buttons: Vec::new(),
+            }]
+        );
+    }
+}
diff --git a/crates/ui/src/explorer/operations.rs b/crates/ui/src/explorer/operations.rs
index c8a9e2a..1d9a4b1 100644
--- a/crates/ui/src/explorer/operations.rs
+++ b/crates/ui/src/explorer/operations.rs
@@ -727,7 +727,8 @@ pub(crate) mod tests {
         // The click opened src: lib.rs, in it, is next.
         keys(cx, "down");
         keys(cx, "ctrl-v");
-        answer(cx, "OK");
+        // An error notification, not a question.
+        assert!(!cx.has_pending_prompt());
         assert!(!dir.path().join("src").join("src").exists());
         assert_eq!(fs::read_dir(dir.path().join("src")).unwrap().count(), 1);
     }
diff --git a/crates/ui/src/search_view/replace.rs b/crates/ui/src/search_view/replace.rs
index 381a87d..2981c83 100644
--- a/crates/ui/src/search_view/replace.rs
+++ b/crates/ui/src/search_view/replace.rs
@@ -568,6 +568,8 @@ mod tests {
     use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext};
 
     use super::*;
+    use crate::notifications::model::Severity;
+    use crate::notifications::testing::{Listed, listed};
     use crate::search_view::run::tests::{found, press_alt, setup, start, view};
 
     fn search(text: &str, cx: &mut VisualTestContext) {
@@ -832,6 +834,43 @@ mod tests {
         assert_eq!(read("notes.md"), "Hello\n");
     }
 
+    #[gpui::test]
+    fn undo_after_a_file_changed_is_a_warning(cx: &mut TestAppContext) {
+        let setup = setup();
+        let (shell, cx) = start(cx, &setup);
+        search("hello", cx);
+        replace_with(&shell, "bye", cx);
+        run(&shell, "search.action.replaceAll", cx);
+        cx.simulate_prompt_answer("Replace");
+        cx.run_until_parked();
+        let a = setup.project.path().join("a.txt");
+        let modified = fs::metadata(&a).unwrap().modified().unwrap();
+        fs::write(&a, "theirs\n").unwrap();
+        let file = fs::File::options().write(true).open(&a).unwrap();
+        file.set_modified(modified + std::time::Duration::from_secs(2))
+            .unwrap();
+        cx.update(|window, cx| {
+            shell.update(cx, |shell, cx| {
+                shell
+                    .search_view
+                    .update(cx, |view, cx| window.focus(&view.list.focus, cx));
+            })
+        });
+        cx.simulate_keystrokes("ctrl-z");
+        cx.run_until_parked();
+        assert!(!cx.has_pending_prompt());
+        assert_eq!(
+            listed(&shell, cx),
+            [Listed {
+                severity: Severity::Warning,
+                message: "Could not undo 'Replace' across all files. Changes were made to a.txt"
+                    .to_owned(),
+                buttons: Vec::new(),
+            }]
+        );
+        assert_eq!(fs::read_to_string(&a).unwrap(), "theirs\n");
+    }
+
     #[gpui::test]
     fn a_match_that_changed_since_the_search_stays(cx: &mut TestAppContext) {
         let setup = setup();
diff --git a/crates/ui/src/user_files/tests.rs b/crates/ui/src/user_files/tests.rs
index 19876f0..cd857e5 100644
--- a/crates/ui/src/user_files/tests.rs
+++ b/crates/ui/src/user_files/tests.rs
@@ -1,5 +1,7 @@
 use std::sync::Arc;
 
+use crate::notifications::model::Severity;
+use crate::notifications::testing::{Listed, listed, press};
 use backend::LocalBackend;
 use editor::{EditorOptions, LineNumbers};
 use gpui::{Entity, TestAppContext, VisualTestContext};
@@ -138,13 +140,20 @@ fn a_mistake_is_reported_once_and_changes_nothing(cx: &mut TestAppContext) {
     let (dir, shell, cx) = start(cx, Some(r#"{ "editor.tabSize": 2 }"#), None);
     write(&dir, SETTINGS, "{\n  \"editor.tabSize\": \n}");
     come_back(cx);
-    let (message, detail) = cx.pending_prompt().unwrap();
-    assert_eq!(message, "There is a problem in 'settings.json'.");
-    assert!(detail.contains("line 3"), "{detail}");
-    cx.simulate_prompt_answer("OK");
+    // An error notification, not a question.
+    assert!(!cx.has_pending_prompt());
+    let problems = listed(&shell, cx);
+    assert_eq!(problems.len(), 1);
+    assert_eq!(problems[0].severity, Severity::Error);
+    let message = &problems[0].message;
+    assert!(
+        message.starts_with("There is a problem in 'settings.json': "),
+        "{message}"
+    );
+    assert!(message.contains("line 3"), "{message}");
     assert_eq!(options(&shell, cx).tab_size, 2);
     come_back(cx);
-    assert!(!cx.has_pending_prompt());
+    assert_eq!(listed(&shell, cx).len(), 1);
 }
 
 #[gpui::test]
@@ -154,13 +163,12 @@ fn one_bad_keybinding_does_not_stop_the_others(cx: &mut TestAppContext) {
         { "key": "ctrl+e", "command": "type", "args": { "text": "x" } }
     ]"#;
     let (_dir, shell, cx) = start(cx, None, Some(keys));
-    let (message, detail) = cx.pending_prompt().unwrap();
-    assert_eq!(message, "There is a problem in 'keybindings.json'.");
+    assert!(!cx.has_pending_prompt());
     assert_eq!(
-        detail,
-        "Keybinding 1: The key 'ctrl+numpad1' is not supported."
+        listed(&shell, cx)[0].message,
+        "There is a problem in 'keybindings.json': Keybinding 1: The key 'ctrl+numpad1' is not \
+         supported."
     );
-    cx.simulate_prompt_answer("OK");
     cx.simulate_keystrokes("ctrl-e");
     assert_eq!(text(&shell, cx), "x");
 }
@@ -226,16 +234,20 @@ fn a_theme_of_an_extension_is_used(cx: &mut TestAppContext) {
 
 #[gpui::test]
 fn a_theme_that_cannot_be_read_is_reported_and_the_old_one_stays(cx: &mut TestAppContext) {
-    let (dir, _shell, cx) = start(cx, Some(r#"{ "workbench.colorTheme": "Dark+" }"#), None);
+    let (dir, shell, cx) = start(cx, Some(r#"{ "workbench.colorTheme": "Dark+" }"#), None);
     write_night(&dir, "{ \"include\": \"./missing.json\" }");
     write(&dir, SETTINGS, r#"{ "workbench.colorTheme": "Night" }"#);
     come_back(cx);
-    let (message, _) = cx.pending_prompt().unwrap();
+    assert!(!cx.has_pending_prompt());
+    let problem = listed(&shell, cx).remove(0);
+    assert_eq!(problem.severity, Severity::Error);
     assert!(
-        message.starts_with("Could not load the color theme 'Night'"),
-        "{message}"
+        problem
+            .message
+            .starts_with("Could not load the color theme 'Night'"),
+        "{}",
+        problem.message
     );
-    cx.simulate_prompt_answer("OK");
     assert_eq!(theme_id(cx), "Dark+");
 }
 
@@ -280,23 +292,47 @@ fn settings_with_a_mistake_or_unsaved_changes_are_not_written(cx: &mut TestAppCo
     let (dir, shell, cx) = start(cx, Some(r#"{ "editor.tabSize": 2 }"#), None);
     cx.simulate_keystrokes("ctrl-,");
     cx.run_until_parked();
-    cx.simulate_keystrokes("ctrl-end x");
+    cx.simulate_keystrokes("ctrl-end enter");
     run(&shell, "editor.action.toggleStickyScroll", cx);
-    let (message, _) = cx.pending_prompt().unwrap();
-    assert!(message.contains("unsaved changes"), "{message}");
-    cx.simulate_prompt_answer("OK");
+    assert!(!cx.has_pending_prompt());
+    assert_eq!(
+        listed(&shell, cx),
+        [Listed {
+            severity: Severity::Error,
+            message: "Unable to write into user settings because the file has unsaved changes. \
+                      Please save the user settings file first and then try again."
+                .to_owned(),
+            buttons: vec!["Save and Retry".to_owned(), "Open Settings".to_owned()],
+        }]
+    );
     assert_eq!(
         fs::read_to_string(path(&dir, SETTINGS)).unwrap(),
         r#"{ "editor.tabSize": 2 }"#
     );
+    // Save and Retry saves the file, then writes the setting.
+    press(&shell, "Save and Retry", cx);
+    let written = fs::read_to_string(path(&dir, SETTINGS)).unwrap();
+    assert!(
+        written.contains(r#""editor.stickyScroll.enabled": false"#),
+        "{written}"
+    );
+    assert_eq!(listed(&shell, cx), []);
+
     write(&dir, SETTINGS, "{ \"a\": ");
     shell.update(cx, |shell, _| shell.forget_editors());
     run(&shell, "editor.action.toggleStickyScroll", cx);
-    let (message, _) = cx.pending_prompt().unwrap();
-    assert!(
-        message.starts_with("Unable to write into user settings"),
-        "{message}"
+    assert!(!cx.has_pending_prompt());
+    let mistake = listed(&shell, cx).remove(0);
+    assert_eq!(
+        mistake.message,
+        "Unable to write into user settings. Please open the user settings to correct \
+         errors/warnings in it and try again."
     );
+    assert_eq!(mistake.buttons, ["Open Settings"]);
+    // Open Settings opens the file.
+    press(&shell, "Open Settings", cx);
+    let title = shell.read_with(cx, |shell, _| shell.title.clone());
+    assert!(title.starts_with("settings.json"), "{title}");
 }
 
 /// An open `settings.json` with nothing unsaved takes the change and is saved, as VS Code's
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p ui --lib`.
Expect: FAIL, 9 tests: a dialog shows where a notification should (`user_files`, `explorer::edit`, `search_view::replace`).

Commit the tests alone:

```text
test(ui): the messages VS Code shows as notifications are notifications
```

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/ui/src/explorer/dnd.rs b/crates/ui/src/explorer/dnd.rs
index a401017..2b00f93 100644
--- a/crates/ui/src/explorer/dnd.rs
+++ b/crates/ui/src/explorer/dnd.rs
@@ -21,6 +21,7 @@ use super::tree::Row;
 use super::{Explorer, ExplorerEvent, ROW_HEIGHT, undo};
 use crate::active_theme;
 use crate::files::ask;
+use crate::notifications;
 
 /// How long a closed folder is held over before it opens.
 const AUTO_EXPAND: Duration = Duration::from_millis(500);
@@ -349,7 +350,7 @@ async fn move_items(
         explorer.transferred(true, &moved, cx);
     });
     if let Some(err) = failed {
-        ask(cx, &err.to_string(), None, &["OK"]).await;
+        notifications::show(notifications::error(err.to_string()), cx);
     }
 }
 
diff --git a/crates/ui/src/explorer/edit.rs b/crates/ui/src/explorer/edit.rs
index f441fae..bba37f1 100644
--- a/crates/ui/src/explorer/edit.rs
+++ b/crates/ui/src/explorer/edit.rs
@@ -10,13 +10,17 @@ use std::path::{Path, PathBuf};
 
 use backend::{ChangeKind, Expected, FileChange, FileError, WriteOptions};
 use gpui::{
-    AppContext, Context, Entity, Focusable, FontWeight, HighlightStyle, PromptLevel, StyledText,
-    Subscription, Window, div, prelude::*, px, rgba,
+    AppContext, Context, Entity, Focusable, FontWeight, HighlightStyle, StyledText, Subscription,
+    Window, div, prelude::*, px, rgba,
 };
 
 use super::names::{self, Message, Severity};
 use super::{Explorer, ExplorerEvent, IGNORE_CASE, undo};
 use crate::colors::Colors;
+use crate::notifications::{
+    self,
+    model::{Action, Actions},
+};
 use crate::text_field::{FieldEvent, TextField};
 
 const MESSAGE_FONT: f32 = 12.0;
@@ -200,16 +204,27 @@ impl Explorer {
         if name == edit.original() {
             return;
         }
-        let target = edit.parent.join(&name);
+        self.make(edit.kind.clone(), edit.parent.clone(), name, window, cx);
+    }
+
+    /// Makes or renames the item: also the Retry of its error.
+    fn make(
+        &mut self,
+        kind: EditKind,
+        parent: PathBuf,
+        name: String,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) {
+        let target = parent.join(&name);
         // The folders a name with slashes makes, and the item.
         let mut made = Vec::new();
-        let mut path = edit.parent.clone();
+        let mut path = parent.clone();
         for part in name.split(['/', '\\']).filter(|part| !part.is_empty()) {
             path.push(part);
             made.push(path.clone());
         }
         let backend = self.backend.clone();
-        let kind = edit.kind.clone();
         let work = {
             let target = target.clone();
             let kind = kind.clone();
@@ -237,7 +252,7 @@ impl Explorer {
                     explorer.record_edit(&kind, &name, &target);
                     explorer.edit_done(&kind, &made, &target, cx);
                 }
-                Err(err) => explorer.edit_failed(&kind, &target, &err, window, cx),
+                Err(err) => explorer.edit_failed(kind, parent, name, &err, window, cx),
             });
         })
         .detach();
@@ -315,27 +330,38 @@ impl Explorer {
         cx.notify();
     }
 
-    /// Says why the item could not be made or renamed.
+    /// Says why the item could not be made or renamed: an error notification, with Retry for an
+    /// item to make (`onErrorWithRetry`).
     fn edit_failed(
         &mut self,
-        kind: &EditKind,
-        target: &Path,
+        kind: EditKind,
+        parent: PathBuf,
+        name: String,
         err: &FileError,
         window: &mut Window,
         cx: &mut Context<Self>,
     ) {
-        let name = target.file_name().unwrap_or_default().to_string_lossy();
+        let shown = parent.join(&name);
+        let shown = shown.file_name().unwrap_or_default().to_string_lossy();
         let message = match kind {
-            EditKind::NewFile => format!("Unable to create file '{name}'."),
-            EditKind::NewFolder => format!("Unable to create folder '{name}'."),
-            EditKind::Rename(_) => format!("Unable to rename to '{name}'."),
+            EditKind::NewFile => format!("Unable to create file '{shown}'. {err}"),
+            EditKind::NewFolder => format!("Unable to create folder '{shown}'. {err}"),
+            EditKind::Rename(_) => format!("Unable to rename to '{shown}'. {err}"),
         };
-        let detail = err.to_string();
-        let answer = window.prompt(PromptLevel::Critical, &message, Some(&detail), &["OK"], cx);
-        cx.spawn(async move |_, _| {
-            let _ = answer.await;
-        })
-        .detach();
+        let mut notification = notifications::error(message);
+        if !matches!(kind, EditKind::Rename(_)) {
+            let retry = Action::new("retry", "Retry", move |shell, window, cx| {
+                let (kind, parent, name) = (kind.clone(), parent.clone(), name.clone());
+                shell.explorer.update(cx, |explorer, cx| {
+                    explorer.make(kind, parent, name, window, cx)
+                });
+            });
+            notification = notification.with_actions(Actions {
+                primary: vec![retry],
+                secondary: Vec::new(),
+            });
+        }
+        notifications::show_in(notification, window, cx);
     }
 }
 
diff --git a/crates/ui/src/explorer/operations.rs b/crates/ui/src/explorer/operations.rs
index 1d9a4b1..f2bd999 100644
--- a/crates/ui/src/explorer/operations.rs
+++ b/crates/ui/src/explorer/operations.rs
@@ -15,6 +15,7 @@ use settings::IncrementalNaming;
 use super::names::increment_name;
 use super::{Explorer, ExplorerEvent, undo};
 use crate::files::ask;
+use crate::notifications;
 
 /// `MAX_CONFIRM_FILES`: more names than this are counted, not listed.
 const MAX_CONFIRM_FILES: usize = 10;
@@ -452,7 +453,7 @@ pub(super) async fn paste_items(
     for source in &clipboard.paths {
         if element.path != *source && relative(source, &element.path).is_some() {
             let message = "File to paste is an ancestor of the destination folder";
-            ask(cx, message, None, &["OK"]).await;
+            notifications::show(notifications::error(message), cx);
             return pasted;
         }
         let Ok(stat) = cx.background_spawn(backend.stat(source)).await else {
@@ -497,7 +498,7 @@ pub(super) async fn paste_items(
         match done {
             Ok(()) => pasted.push((source.clone(), target)),
             Err(err) => {
-                ask(cx, &err.to_string(), None, &["OK"]).await;
+                notifications::show(notifications::error(err.to_string()), cx);
                 return pasted;
             }
         }
diff --git a/crates/ui/src/explorer/undo.rs b/crates/ui/src/explorer/undo.rs
index 11a4812..a1fb6eb 100644
--- a/crates/ui/src/explorer/undo.rs
+++ b/crates/ui/src/explorer/undo.rs
@@ -17,6 +17,7 @@ use settings::UndoConfirm;
 
 use super::{Explorer, ExplorerEvent};
 use crate::files::ask;
+use crate::notifications;
 
 /// `MAX_UNDO_FILE_SIZE`: a larger deleted file does not come back.
 pub const MAX_UNDO_FILE_SIZE: u64 = 5_000_000;
@@ -388,7 +389,7 @@ async fn apply(
         }
     });
     if let Some(err) = failed {
-        ask(cx, &err.to_string(), None, &["OK"]).await;
+        notifications::show(notifications::error(err.to_string()), cx);
     }
 }
 
diff --git a/crates/ui/src/notifications.rs b/crates/ui/src/notifications.rs
index a7b61ba..e3ce518 100644
--- a/crates/ui/src/notifications.rs
+++ b/crates/ui/src/notifications.rs
@@ -19,8 +19,8 @@ use std::collections::HashMap;
 use std::time::{Duration, Instant};
 
 use gpui::{
-    Context, EventEmitter, FocusHandle, IntoElement, Pixels, Point, Render, Task, Window, div,
-    prelude::*,
+    App, AsyncWindowContext, Context, EventEmitter, FocusHandle, IntoElement, Pixels, Point,
+    Render, Task, Window, div, prelude::*,
 };
 use settings::NotificationsPosition;
 
@@ -29,6 +29,7 @@ use crate::notifications::model::{
     ChangeKind, ItemId, Model, Node, Notification, Priority, Run, Severity,
 };
 use crate::notifications::row::RowLayout;
+use crate::shell::Shell;
 
 /// What a notification asks the window to do.
 #[derive(Clone)]
@@ -93,6 +94,26 @@ fn purge_timeout(severity: Severity) -> Duration {
 const SPAM_INTERVAL: Duration = Duration::from_millis(800);
 const SPAM_LIMIT: usize = 3;
 
+/// Shows a notification in the window's shell, from work that has no handle on it.
+pub fn show(notification: Notification, cx: &mut AsyncWindowContext) {
+    let _ = cx.update(|window, cx| show_in(notification, window, cx));
+}
+
+/// Shows a notification in the window's shell once the current update is done, from a view that
+/// has no handle on it.
+pub fn show_in(notification: Notification, window: &mut Window, cx: &mut App) {
+    if let Some(Some(shell)) = window.root::<Shell>() {
+        window.defer(cx, move |_, cx| {
+            shell.update(cx, |shell, cx| shell.notify(notification, cx));
+        });
+    }
+}
+
+/// An error notification without buttons: `INotificationService.error`.
+pub fn error(message: impl Into<model::Text>) -> Notification {
+    Notification::new(Severity::Error, message)
+}
+
 impl EventEmitter<NotificationsEvent> for Notifications {}
 
 impl Notifications {
diff --git a/crates/ui/src/search_view/replace.rs b/crates/ui/src/search_view/replace.rs
index 2981c83..8801098 100644
--- a/crates/ui/src/search_view/replace.rs
+++ b/crates/ui/src/search_view/replace.rs
@@ -21,6 +21,10 @@ use super::list::RowKey;
 use super::results::{Row, replaced_text, text_at};
 use crate::editors::part::DocId;
 use crate::files::{self, ask};
+use crate::notifications::{
+    self,
+    model::{Notification, Severity},
+};
 use crate::shell::Shell;
 
 /// What to replace or dismiss: a row of the results, or all of them.
@@ -440,7 +444,8 @@ impl Shell {
                     let message = format!(
                         "Could not undo 'Replace' across all files. Changes were made to {name}"
                     );
-                    ask(cx, &message, None, &["OK"]).await;
+                    let warning = Notification::new(Severity::Warning, message);
+                    notifications::show(warning, cx);
                     return;
                 }
             }
diff --git a/crates/ui/src/user_files.rs b/crates/ui/src/user_files.rs
index bf3d723..37a1a52 100644
--- a/crates/ui/src/user_files.rs
+++ b/crates/ui/src/user_files.rs
@@ -16,8 +16,12 @@ use settings::{AutoSave, Settings, Value, set_setting, user_rules};
 
 use crate::active_theme;
 use crate::file_icons;
-use crate::files::{Document, ask, open};
+use crate::files::{Document, open, save_doc};
 use crate::keymap;
+use crate::notifications::{
+    self,
+    model::{Action, Actions, Notification},
+};
 use crate::shell::Shell;
 
 const SETTINGS: &str = "settings.json";
@@ -165,13 +169,10 @@ impl Shell {
                 Err(error) => problems.push((KEYBINDINGS, error)),
             }
         }
-        if !problems.is_empty() {
-            self.start(window, cx, async move |_, cx| {
-                for (name, problem) in problems {
-                    let message = format!("There is a problem in '{name}'.");
-                    ask(cx, &message, Some(&problem), &["OK"]).await;
-                }
-            });
+        // VS Code has only its Problems view for these.
+        for (name, problem) in problems {
+            let message = format!("There is a problem in '{name}': {problem}");
+            self.notify(notifications::error(message), cx);
         }
     }
 
@@ -188,9 +189,7 @@ impl Shell {
             file_icons::use_icon_theme(icon_theme, extensions.as_deref(), cx),
         ];
         for error in errors.into_iter().filter_map(Result::err) {
-            self.start(window, cx, async move |_, cx| {
-                ask(cx, &error, None, &["OK"]).await;
-            });
+            self.notify(notifications::error(error), cx);
         }
         for view in self.documents.iter().flat_map(Document::views) {
             let options = settings.editor.clone();
@@ -250,12 +249,29 @@ impl Shell {
         };
         let path = files.folder.join(SETTINGS);
         let open = self.doc_by_path(&path).and_then(|id| self.doc(id));
-        if open.is_some_and(|doc| doc.is_dirty(cx)) {
+        if let Some(doc) = open.filter(|doc| doc.is_dirty(cx)) {
+            let id = doc.id;
             let message = "Unable to write into user settings because the file has unsaved \
                            changes. Please save the user settings file first and then try again.";
-            self.start(window, cx, async move |_, cx| {
-                ask(cx, message, None, &["OK"]).await;
+            let save_and_retry = Action::new(
+                "saveAndRetry",
+                "Save and Retry",
+                move |shell, window, cx| {
+                    let value = value.clone();
+                    shell.start(window, cx, async move |shell, cx| {
+                        if save_doc(&shell, id, cx).await {
+                            let _ = shell.update_in(cx, |shell, window, cx| {
+                                shell.set_user_setting(key, value, window, cx)
+                            });
+                        }
+                    });
+                },
+            );
+            let notification = notifications::error(message).with_actions(Actions {
+                primary: vec![save_and_retry, open_settings()],
+                secondary: Vec::new(),
             });
+            self.notify(notification, cx);
             return;
         }
         if let Some(doc) = open {
@@ -271,16 +287,20 @@ impl Shell {
                     // Saving applies the settings.
                     self.save_file(window, cx);
                 }
-                Err(error) => self.start(window, cx, async move |_, cx| {
-                    ask(cx, &error, None, &["OK"]).await;
-                }),
+                Err(_) => {
+                    self.notify(invalid_settings(), cx);
+                }
             }
             return;
         }
         self.start(window, cx, async move |shell, cx| {
             let written = cx.background_spawn(async move { write_setting(&path, key, &value) });
             if let Err(error) = written.await {
-                ask(cx, &error, None, &["OK"]).await;
+                let notification = match error {
+                    WriteError::Invalid => invalid_settings(),
+                    WriteError::File(error) => notifications::error(error),
+                };
+                notifications::show(notification, cx);
                 return;
             }
             let _ = shell.update_in(cx, |shell, window, cx| shell.reload_user_files(window, cx));
@@ -313,8 +333,8 @@ impl Shell {
             let target = path.clone();
             let created = cx.background_spawn(async move { create(&target, content) });
             if let Err(error) = created.await {
-                let message = format!("Could not create '{name}'.");
-                ask(cx, &message, Some(&error.to_string()), &["OK"]).await;
+                let message = format!("Could not create '{name}': {error}");
+                notifications::show(notifications::error(message), cx);
                 return;
             }
             open(&shell, path, false, cx).await;
@@ -352,17 +372,42 @@ pub(crate) fn edit_between(buffer: &TextBuffer, old: &str, new: &str) -> Edit {
 }
 
 /// Changes one setting in the file, or makes the file with it.
-fn write_setting(path: &Path, key: &str, value: &Value) -> Result<(), String> {
+/// Why a setting was not written.
+enum WriteError {
+    /// The file has mistakes: `ERROR_INVALID_CONFIGURATION`.
+    Invalid,
+    File(String),
+}
+
+fn write_setting(path: &Path, key: &str, value: &Value) -> Result<(), WriteError> {
+    let file = |err: io::Error| WriteError::File(err.to_string());
     let text = match fs::read(path) {
         Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
         Err(err) if err.kind() == io::ErrorKind::NotFound => String::new(),
-        Err(err) => return Err(err.to_string()),
+        Err(err) => return Err(file(err)),
     };
-    let text = set_setting(&text, key, value)?;
+    let text = set_setting(&text, key, value).map_err(|_| WriteError::Invalid)?;
     if let Some(folder) = path.parent() {
-        fs::create_dir_all(folder).map_err(|err| err.to_string())?;
+        fs::create_dir_all(folder).map_err(file)?;
     }
-    fs::write(path, text).map_err(|err| err.to_string())
+    fs::write(path, text).map_err(file)
+}
+
+/// `ConfigurationEditing.onInvalidConfigurationError`.
+fn invalid_settings() -> Notification {
+    let message = "Unable to write into user settings. Please open the user settings to correct \
+                   errors/warnings in it and try again.";
+    notifications::error(message).with_actions(Actions {
+        primary: vec![open_settings()],
+        secondary: Vec::new(),
+    })
+}
+
+/// The Open Settings button of `ConfigurationEditing`: the JSON file.
+fn open_settings() -> Action {
+    Action::new("open", "Open Settings", |shell, window, cx| {
+        shell.open_settings(window, cx)
+    })
 }
 
 /// Writes a new file. One that exists stays as it is.
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p ui --lib`, then `cargo test --workspace --no-fail-fast`.
Expect: PASS. The workspace passes but for `excluded_paths_are_not_reported` of `backend`, which fails on `main` too.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the code with:

```text
feat(ui): the messages VS Code shows as notifications are notifications
```

---

### Task 10: The centered layout behaves as VS Code's

Commits on `wip/p25-plan`: `64904e6` (test(ui): the centered layout behaves as VS Code's) and `6fb407d` (feat(ui): the centered layout behaves as VS Code's).

**Files:**
- Create: `crates/ui/src/editors/centered.rs`
- Modify: `crates/ui/src/editors.rs`, `crates/theme/src/defaults.rs`, `crates/ui/src/colors.rs`, `crates/ui/src/command_palette.rs`, `crates/ui/src/commands.rs`, `crates/ui/src/editors/area.rs`, `crates/ui/src/editors/grid.rs`, `crates/ui/src/editors/part.rs`, `crates/ui/src/shell.rs`
- Test: `crates/ui/src/editors.rs`, `crates/ui/src/editors/centered.rs`

**Interfaces:**
- Consumes: Task 2's `CenteredViewState`, `LayoutState.editor_centered`/`centered_view`, `EditorPartOptions.centered_layout_auto_resize`/`centered_layout_fixed_width`; P22's editor grid.
- Produces: in `crates/ui/src/editors/centered.rs`: `MARGIN_MIN` (60), `struct Split { left, center, right }` (`Split::new(width, state, fixed, center_min)`, `dragged(sash, delta, alt, center_min)`, `state()`), `struct CenteredDrag`; `Shell::toggle_centered_layout()`, `editors_centered()`, `centered_split()`; `Grid::has_more_than_one_column()`, `minimum_width()`; key context `isCenteredLayout`; command `workbench.action.toggleCenteredLayout`, "View: Toggle Centered Layout"; colors `editor_pane_bg` (`editorPane.background`), `editor_group_border` (`editorGroup.border`).

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/ui/src/editors.rs b/crates/ui/src/editors.rs
index 61d959c..d8f81a1 100644
--- a/crates/ui/src/editors.rs
+++ b/crates/ui/src/editors.rs
@@ -1,6 +1,7 @@
 //! The editor area: its groups, their tabs and the grid they are laid out in.
 
 pub mod area;
+pub mod centered;
 pub mod dnd;
 pub mod grid;
 pub mod group_model;
diff --git a/crates/ui/src/editors/centered.rs b/crates/ui/src/editors/centered.rs
new file mode 100644
index 0000000..32e0dee
--- /dev/null
+++ b/crates/ui/src/editors/centered.rs
@@ -0,0 +1,193 @@
+//! The centered layout: VS Code 1.150.0's `centeredViewLayout.ts` (MIT, Copyright (c) Microsoft
+//! Corporation) around the editor groups, as `layout.ts` `centerMainEditorLayout` turns it on and
+//! off. Margins on both sides, at least 60 px, take a share of the width each, or with
+//! `workbench.editor.centeredLayoutFixedWidth` leave the editors 900 px; a sash beside each moves
+//! both margins, or with Alt only its own.
+
+#[cfg(test)]
+mod tests {
+    use std::sync::Arc;
+
+    use gpui::{
+        Bounds, Entity, Modifiers, MouseButton, Pixels, TestAppContext, VisualTestContext, point,
+        px, size,
+    };
+
+    use crate::editors::tests::{setup, start};
+    use crate::keymap;
+    use crate::shell::Shell;
+
+    fn bounds(cx: &mut VisualTestContext, name: &str) -> Bounds<Pixels> {
+        let name: &'static str = Box::leak(name.to_owned().into_boxed_str());
+        cx.debug_bounds(name)
+            .unwrap_or_else(|| panic!("{name} is not drawn"))
+    }
+
+    fn group(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Bounds<Pixels> {
+        let id = shell.read_with(cx, |shell, _| shell.editors.active_group);
+        bounds(cx, &format!("editor-group-{id}"))
+    }
+
+    fn run(shell: &Entity<Shell>, id: &str, cx: &mut VisualTestContext) {
+        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.run(id, window, cx)));
+        cx.run_until_parked();
+    }
+
+    #[track_caller]
+    fn near(a: Pixels, b: f32) {
+        let a: f32 = a.into();
+        assert!((a - b).abs() < 1.0, "{a} is not {b}");
+    }
+
+    fn drag(cx: &mut VisualTestContext, sash: &str, by: f32, modifiers: Modifiers) {
+        let at = bounds(cx, sash).center();
+        cx.simulate_mouse_down(at, MouseButton::Left, modifiers);
+        let to = point(at.x + px(by), at.y);
+        cx.simulate_mouse_move(to, Some(MouseButton::Left), modifiers);
+        cx.simulate_mouse_up(to, MouseButton::Left, modifiers);
+        cx.run_until_parked();
+    }
+
+    #[gpui::test]
+    fn toggle_centered_layout_puts_margins_beside_the_editors(cx: &mut TestAppContext) {
+        let setup = setup();
+        let (shell, cx) = start(cx, &setup, &["a.txt"]);
+        let area = bounds(cx, "editor-area");
+        assert_eq!(group(&shell, cx), area);
+        assert!(cx.debug_bounds("editor-centered-margin-left").is_none());
+
+        run(&shell, "workbench.action.toggleCenteredLayout", cx);
+        let width: f32 = area.size.width.into();
+        let margin = 0.1909 * width;
+        let left = bounds(cx, "editor-centered-margin-left");
+        let right = bounds(cx, "editor-centered-margin-right");
+        near(left.size.width, margin);
+        near(right.size.width, margin);
+        let editors = group(&shell, cx);
+        near(editors.origin.x - area.origin.x, margin);
+        near(editors.size.width, width - 2.0 * margin);
+        assert_eq!(editors.size.height, area.size.height);
+        let context = shell.read_with(cx, |shell, cx| shell.key_context(cx));
+        assert!(context.contains("isCenteredLayout"), "{context:?}");
+
+        run(&shell, "workbench.action.toggleCenteredLayout", cx);
+        assert_eq!(group(&shell, cx), area);
+        assert!(cx.debug_bounds("editor-centered-margin-left").is_none());
+    }
+
+    #[gpui::test]
+    fn two_columns_are_not_centered_while_it_resizes_itself(cx: &mut TestAppContext) {
+        let setup = setup();
+        let (shell, cx) = start(cx, &setup, &["a.txt"]);
+        let area = bounds(cx, "editor-area");
+        run(&shell, "workbench.action.toggleCenteredLayout", cx);
+        run(&shell, "workbench.action.splitEditor", cx);
+        assert!(cx.debug_bounds("editor-centered-margin-left").is_none());
+        // Still wanted: one group again is centered again.
+        run(&shell, "workbench.action.joinAllGroups", cx);
+        assert!(cx.debug_bounds("editor-centered-margin-left").is_some());
+        // Without auto resize, two columns are centered too.
+        shell.update(cx, |shell, cx| {
+            shell.settings.editors.centered_layout_auto_resize = false;
+            cx.notify();
+        });
+        run(&shell, "workbench.action.splitEditor", cx);
+        let left = bounds(cx, "editor-centered-margin-left");
+        near(left.size.width, 0.1909 * f32::from(area.size.width));
+    }
+
+    #[gpui::test]
+    fn a_fixed_width_leaves_the_editors_900_wide(cx: &mut TestAppContext) {
+        let setup = setup();
+        let (shell, cx) = start(cx, &setup, &["a.txt"]);
+        // Room for 900 px and both margins.
+        cx.simulate_resize(size(px(1600.0), px(800.0)));
+        shell.update(cx, |shell, cx| {
+            shell.settings.editors.centered_layout_fixed_width = true;
+            cx.notify();
+        });
+        run(&shell, "workbench.action.toggleCenteredLayout", cx);
+        let area = bounds(cx, "editor-area");
+        let editors = group(&shell, cx);
+        assert_eq!(editors.size.width, px(900.0));
+        let margin = (f32::from(area.size.width) - 900.0) / 2.0;
+        near(editors.origin.x - area.origin.x, margin.floor());
+    }
+
+    #[gpui::test]
+    fn a_sash_moves_both_margins_and_with_alt_only_its_own(cx: &mut TestAppContext) {
+        let setup = setup();
+        let (shell, cx) = start(cx, &setup, &["a.txt"]);
+        run(&shell, "workbench.action.toggleCenteredLayout", cx);
+        let before = group(&shell, cx);
+        let right_before = bounds(cx, "editor-centered-margin-right");
+        drag(cx, "editor-centered-sash-0", 50.0, Modifiers::none());
+        let after = group(&shell, cx);
+        near(after.origin.x - before.origin.x, 50.0);
+        near(after.size.width, f32::from(before.size.width) - 100.0);
+        let right = bounds(cx, "editor-centered-margin-right");
+        near(right.size.width, f32::from(right_before.size.width) + 50.0);
+
+        // With Alt, the right sash moves only the right margin.
+        drag(cx, "editor-centered-sash-1", 30.0, Modifiers::alt());
+        let alt = group(&shell, cx);
+        assert_eq!(alt.origin.x, after.origin.x);
+        near(alt.size.width, f32::from(after.size.width) + 30.0);
+
+        // A margin is at least 60 px.
+        drag(cx, "editor-centered-sash-0", -200.0, Modifiers::alt());
+        near(bounds(cx, "editor-centered-margin-left").size.width, 60.0);
+    }
+
+    #[gpui::test]
+    fn a_double_click_on_a_sash_puts_the_margins_back(cx: &mut TestAppContext) {
+        let setup = setup();
+        let (shell, cx) = start(cx, &setup, &["a.txt"]);
+        run(&shell, "workbench.action.toggleCenteredLayout", cx);
+        let before = group(&shell, cx);
+        drag(cx, "editor-centered-sash-0", 50.0, Modifiers::none());
+        let at = bounds(cx, "editor-centered-sash-0").center();
+        cx.simulate_event(gpui::MouseDownEvent {
+            button: MouseButton::Left,
+            position: at,
+            modifiers: Modifiers::none(),
+            click_count: 2,
+            first_mouse: false,
+        });
+        cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
+        cx.run_until_parked();
+        assert_eq!(group(&shell, cx), before);
+        let kept = shell.read_with(cx, |shell, _| shell.layout.centered_view);
+        assert_eq!(kept, None);
+    }
+
+    #[gpui::test]
+    fn the_layout_and_its_margins_are_kept_for_the_next_window(cx: &mut TestAppContext) {
+        let setup = setup();
+        let (shell, window_cx) = start(cx, &setup, &["a.txt"]);
+        run(&shell, "workbench.action.toggleCenteredLayout", window_cx);
+        drag(window_cx, "editor-centered-sash-0", 50.0, Modifiers::none());
+        let before = group(&shell, window_cx);
+        let store = shell.read_with(window_cx, |shell, _| shell.store.clone());
+
+        cx.update(keymap::install);
+        let (next, cx) = cx.add_window_view(|window, cx| {
+            let mut shell = Shell::new(Arc::new(backend::LocalBackend), store, window, cx);
+            shell.show_text("", window, cx);
+            shell
+        });
+        cx.simulate_resize(size(px(1200.0), px(800.0)));
+        cx.run_until_parked();
+        let editors = group(&next, cx);
+        assert_eq!(editors.size.width, before.size.width);
+    }
+
+    #[test]
+    fn the_command_palette_has_it_under_view() {
+        let entry = crate::command_palette::PALETTE
+            .iter()
+            .find(|entry| entry.id == "workbench.action.toggleCenteredLayout")
+            .unwrap();
+        assert_eq!(entry.label(), "View: Toggle Centered Layout");
+    }
+}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p ui --lib editors::centered`.
Expect: FAIL, 7 tests: the margins are not drawn (`editor-centered-margin-left` has no bounds) and the palette has no "View: Toggle Centered Layout".

Commit the tests alone:

```text
test(ui): the centered layout behaves as VS Code's
```

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/theme/src/defaults.rs b/crates/theme/src/defaults.rs
index eaaade2..4364529 100644
--- a/crates/theme/src/defaults.rs
+++ b/crates/theme/src/defaults.rs
@@ -652,6 +652,16 @@ const DEFAULTS: &[(&str, [Fallback; 4])] = &[
         "editorGroup.dropBackground",
         [Hex(0x53595d80), Hex(0x2677cb2e), Unset, Hex(0x0f4a8580)],
     ),
+    (
+        "editorGroup.border",
+        [
+            Hex(0x444444ff),
+            Hex(0xe7e7e7ff),
+            Ref("contrastBorder"),
+            Ref("contrastBorder"),
+        ],
+    ),
+    ("editorPane.background", [Ref("editor.background"); 4]),
     (
         "tab.inactiveModifiedBorder",
         [
diff --git a/crates/ui/src/colors.rs b/crates/ui/src/colors.rs
index 910e306..5b064bc 100644
--- a/crates/ui/src/colors.rs
+++ b/crates/ui/src/colors.rs
@@ -391,6 +391,9 @@ pub struct Colors {
     pub activity_item_active_bg: u32,
     /// A sash under the mouse.
     pub sash_hover: u32,
+    /// The margins of the centered layout, and the lines beside the editors.
+    pub editor_pane_bg: u32,
+    pub editor_group_border: u32,
     pub side_bar_bg: u32,
     pub side_bar_border: u32,
     pub panel_bg: u32,
@@ -603,6 +606,8 @@ impl Colors {
             activity_item_active_border: opaque(ICON_ACTIVE),
             activity_item_active_bg: 0,
             sash_hover: opaque(BORDER_FOCUS),
+            editor_pane_bg: opaque(EDITOR_BG),
+            editor_group_border: opaque(BORDER_DEFAULT),
             side_bar_bg: opaque(SIDE_BAR_BG),
             side_bar_border: opaque(BORDER),
             panel_bg: opaque(PANEL_BG),
@@ -786,6 +791,8 @@ impl Colors {
             activity_item_active_border: color("activityBar.activeBorder"),
             activity_item_active_bg: color("activityBar.activeBackground"),
             sash_hover: color("sash.hoverBorder"),
+            editor_pane_bg: color("editorPane.background"),
+            editor_group_border: color("editorGroup.border"),
             side_bar_bg: color("sideBar.background"),
             side_bar_border: color("sideBar.border"),
             panel_bg: color("panel.background"),
diff --git a/crates/ui/src/command_palette.rs b/crates/ui/src/command_palette.rs
index ddaf731..bd16fbf 100644
--- a/crates/ui/src/command_palette.rs
+++ b/crates/ui/src/command_palette.rs
@@ -880,6 +880,12 @@ pub const PALETTE: &[PaletteCommand] = &[
         title: "Toggle Maximized Panel",
         shown: Shown::Always,
     },
+    PaletteCommand {
+        id: "workbench.action.toggleCenteredLayout",
+        category: Some("View"),
+        title: "Toggle Centered Layout",
+        shown: Shown::Always,
+    },
     PaletteCommand {
         id: "workbench.action.positionPanelLeft",
         category: Some("View"),
diff --git a/crates/ui/src/commands.rs b/crates/ui/src/commands.rs
index 5b41c2a..96dfea4 100644
--- a/crates/ui/src/commands.rs
+++ b/crates/ui/src/commands.rs
@@ -828,6 +828,10 @@ const COMMANDS: &[(&str, Command)] = &[
         "workbench.action.toggleMaximizedPanel",
         Command::Window(Shell::toggle_maximized_panel),
     ),
+    (
+        "workbench.action.toggleCenteredLayout",
+        Command::Window(Shell::toggle_centered_layout),
+    ),
     (
         "workbench.action.positionPanelLeft",
         Command::Window(Shell::position_panel_left),
diff --git a/crates/ui/src/editors/area.rs b/crates/ui/src/editors/area.rs
index 3c29db0..eebd2c3 100644
--- a/crates/ui/src/editors/area.rs
+++ b/crates/ui/src/editors/area.rs
@@ -39,8 +39,11 @@ impl Shell {
         window: &Window,
         cx: &mut Context<Self>,
     ) -> impl IntoElement + use<> {
-        if self.editors.grid.size() != (width, height) {
-            self.editors.grid.layout(width, height);
+        // Centered, the groups have the middle of the area.
+        let split = self.editors_centered().then(|| self.centered_split(width));
+        let (left, grid_width) = split.map_or((0.0, width), |split| (split.left, split.center));
+        if self.editors.grid.size() != (grid_width, height) {
+            self.editors.grid.layout(grid_width, height);
         }
         let visible: Vec<GroupId> = self
             .editors
@@ -79,6 +82,10 @@ impl Shell {
                 )
             })
             .collect();
+        let centered = match split {
+            Some(split) => self.render_centered(split, colors, cx),
+            None => Vec::new(),
+        };
         let hover = colors.sash_hover;
         let sashes: Vec<AnyElement> = self
             .editors
@@ -145,6 +152,7 @@ impl Shell {
                 shell.items_dropped(dragged, window, cx);
             }))
             .on_mouse_move(cx.listener(|shell, event: &MouseMoveEvent, _, cx| {
+                shell.centered_drag_moved(event, cx);
                 let Some(drag) = &shell.editors.sash_drag else {
                     return;
                 };
@@ -161,10 +169,22 @@ impl Shell {
             }))
             .on_mouse_up(
                 MouseButton::Left,
-                cx.listener(|shell, _, _, _| shell.editors.sash_drag = None),
+                cx.listener(|shell, _, _, _| {
+                    shell.editors.sash_drag = None;
+                    shell.centered_drag_ended();
+                }),
+            )
+            .child(
+                div()
+                    .absolute()
+                    .left(px(left))
+                    .top_0()
+                    .w(px(grid_width))
+                    .h_full()
+                    .children(groups)
+                    .children(sashes),
             )
-            .children(groups)
-            .children(sashes)
+            .children(centered)
     }
 
     /// A group: its tabs above its active editor.
diff --git a/crates/ui/src/editors/centered.rs b/crates/ui/src/editors/centered.rs
index 32e0dee..f2f981a 100644
--- a/crates/ui/src/editors/centered.rs
+++ b/crates/ui/src/editors/centered.rs
@@ -4,6 +4,269 @@
 //! `workbench.editor.centeredLayoutFixedWidth` leave the editors 900 px; a sash beside each moves
 //! both margins, or with Alt only its own.
 
+use gpui::{
+    AnyElement, Context, CursorStyle, MouseButton, MouseDownEvent, MouseMoveEvent, Window, div,
+    prelude::*, px, rgba,
+};
+use state::CenteredViewState;
+
+use crate::colors::Colors;
+use crate::shell::Shell;
+
+/// `createEmptyView`'s `minimumSize`.
+pub const MARGIN_MIN: f32 = 60.0;
+/// How wide a sash is to the mouse.
+const SASH_SIZE: f32 = 4.0;
+
+/// The widths of the left margin, the editors and the right margin.
+#[derive(Debug, Clone, Copy, PartialEq)]
+pub struct Split {
+    pub left: f32,
+    pub center: f32,
+    pub right: f32,
+}
+
+impl Split {
+    /// `resizeSplitViews`, with the least sizes `SplitView` keeps: 60 px for a margin, the
+    /// groups' least width for the editors, which the margins give up first.
+    pub fn new(width: f32, state: &CenteredViewState, fixed: bool, center_min: f32) -> Self {
+        let (left, right) = if fixed {
+            let center = width.min(state.target_width);
+            let margin = (width - center) / 2.0;
+            (margin.floor(), margin.ceil())
+        } else {
+            (
+                state.left_margin_ratio * width,
+                state.right_margin_ratio * width,
+            )
+        };
+        let (mut left, mut right) = (left.max(MARGIN_MIN), right.max(MARGIN_MIN));
+        let short = center_min - (width - left - right);
+        if short > 0.0 {
+            let from_left = (short / 2.0).min(left - MARGIN_MIN);
+            let from_right = (short - from_left).min(right - MARGIN_MIN);
+            let from_left = (short - from_right).min(left - MARGIN_MIN);
+            left -= from_left;
+            right -= from_right;
+        }
+        Split {
+            left,
+            center: (width - left - right).max(0.0),
+            right,
+        }
+    }
+
+    /// `onSashChange` with `inverseAltBehavior`: without Alt a sash moves both margins, the
+    /// editors staying in the middle; with Alt only its own.
+    pub fn dragged(self, sash: usize, delta: f32, alt: bool, center_min: f32) -> Self {
+        let Split {
+            left,
+            center,
+            right,
+        } = self;
+        let clamp = |delta: f32, low: f32, high: f32| {
+            if low > high {
+                0.0
+            } else {
+                delta.clamp(low, high)
+            }
+        };
+        match (sash, alt) {
+            (0, false) => {
+                let low = (MARGIN_MIN - left).max(MARGIN_MIN - right);
+                let d = clamp(delta, low, (center - center_min) / 2.0);
+                Split {
+                    left: left + d,
+                    center: center - 2.0 * d,
+                    right: right + d,
+                }
+            }
+            (_, false) => {
+                let high = (left - MARGIN_MIN).min(right - MARGIN_MIN);
+                let d = clamp(delta, -(center - center_min) / 2.0, high);
+                Split {
+                    left: left - d,
+                    center: center + 2.0 * d,
+                    right: right - d,
+                }
+            }
+            (0, true) => {
+                let d = clamp(delta, MARGIN_MIN - left, center - center_min);
+                Split {
+                    left: left + d,
+                    center: center - d,
+                    right,
+                }
+            }
+            (_, true) => {
+                let d = clamp(delta, center_min - center, right - MARGIN_MIN);
+                Split {
+                    left,
+                    center: center + d,
+                    right: right - d,
+                }
+            }
+        }
+    }
+
+    /// `updateState`.
+    fn state(self) -> CenteredViewState {
+        let width = self.left + self.center + self.right;
+        CenteredViewState {
+            target_width: self.center,
+            left_margin_ratio: self.left / width,
+            right_margin_ratio: self.right / width,
+        }
+    }
+}
+
+/// A sash of the centered layout being dragged: the split when the drag began, and where the
+/// mouse was then.
+#[derive(Debug, Clone, Copy)]
+pub struct CenteredDrag {
+    sash: usize,
+    start: f32,
+    split: Split,
+}
+
+impl Shell {
+    /// `workbench.action.toggleCenteredLayout`: kept, and the keyboard goes to the editors.
+    pub fn toggle_centered_layout(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        self.layout.editor_centered = !self.layout.editor_centered;
+        self.save_layout();
+        self.focus_editor(window, cx);
+        cx.notify();
+    }
+
+    /// The editors are centered: wanted, unless `workbench.editor.centeredLayoutAutoResize`
+    /// turns it off for groups side by side that are not maximized.
+    pub(crate) fn editors_centered(&self) -> bool {
+        let grid = &self.editors.grid;
+        let columns = grid.has_more_than_one_column() && grid.maximized().is_none();
+        self.layout.editor_centered
+            && !(self.settings.editors.centered_layout_auto_resize && columns)
+    }
+
+    fn centered_state(&self) -> CenteredViewState {
+        self.layout.centered_view.unwrap_or_default()
+    }
+
+    /// The margins and the editors across an editor area this wide.
+    pub(crate) fn centered_split(&self, width: f32) -> Split {
+        let fixed = self.settings.editors.centered_layout_fixed_width;
+        let center_min = self.editors.grid.minimum_width();
+        Split::new(width, &self.centered_state(), fixed, center_min)
+    }
+
+    /// Keeps the sizes, none while they are VS Code's (`isDefault`).
+    fn set_centered_state(&mut self, state: CenteredViewState) {
+        let default = CenteredViewState::default();
+        let is_default = if self.settings.editors.centered_layout_fixed_width {
+            state.target_width == default.target_width
+        } else {
+            state.left_margin_ratio == default.left_margin_ratio
+                && state.right_margin_ratio == default.right_margin_ratio
+        };
+        self.layout.centered_view = (!is_default).then_some(state);
+        self.save_layout();
+    }
+
+    /// A move of the mouse while a sash of the centered layout is dragged.
+    pub(crate) fn centered_drag_moved(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
+        let Some(drag) = self.editors.centered_drag else {
+            return;
+        };
+        let center_min = self.editors.grid.minimum_width();
+        let delta = f32::from(event.position.x) - drag.start;
+        let split = drag
+            .split
+            .dragged(drag.sash, delta, event.modifiers.alt, center_min);
+        // `onDidSashChange` keeps the state as the sash moves.
+        self.layout.centered_view = Some(split.state());
+        cx.notify();
+    }
+
+    /// The drag ended: the sizes are kept.
+    pub(crate) fn centered_drag_ended(&mut self) {
+        if self.editors.centered_drag.take().is_some()
+            && let Some(state) = self.layout.centered_view
+        {
+            self.set_centered_state(state);
+        }
+    }
+
+    /// The margins, the lines beside the editors, and the sashes on them.
+    pub(crate) fn render_centered(
+        &mut self,
+        split: Split,
+        colors: &Colors,
+        cx: &mut Context<Self>,
+    ) -> Vec<AnyElement> {
+        let margin = |name: &'static str, left: f32, width: f32| {
+            div()
+                .debug_selector(move || name.to_owned())
+                .absolute()
+                .left(px(left))
+                .top_0()
+                .w(px(width))
+                .h_full()
+                .bg(rgba(colors.editor_pane_bg))
+                .into_any_element()
+        };
+        // `separator-border`: a line on the left of each view but the first.
+        let line = |left: f32| {
+            div()
+                .absolute()
+                .left(px(left))
+                .top_0()
+                .w(px(1.0))
+                .h_full()
+                .bg(rgba(colors.editor_group_border))
+                .into_any_element()
+        };
+        let right_edge = split.left + split.center;
+        let mut elements = vec![
+            margin("editor-centered-margin-left", 0.0, split.left),
+            margin("editor-centered-margin-right", right_edge, split.right),
+            line(split.left),
+            line(right_edge),
+        ];
+        let hover = colors.sash_hover;
+        for (sash, at) in [(0, split.left), (1, right_edge)] {
+            let sash_div = div()
+                .id(("editor-centered-sash", sash))
+                .debug_selector(move || format!("editor-centered-sash-{sash}"))
+                .absolute()
+                .left(px(at - SASH_SIZE / 2.0))
+                .top_0()
+                .w(px(SASH_SIZE))
+                .h_full()
+                .cursor(CursorStyle::ResizeLeftRight)
+                .hover(move |style| style.bg(rgba(hover)))
+                .on_mouse_down(
+                    MouseButton::Left,
+                    cx.listener(move |shell, event: &MouseDownEvent, _, cx| {
+                        cx.stop_propagation();
+                        // `onDidSashReset`: VS Code's sizes again.
+                        if event.click_count == 2 {
+                            shell.editors.centered_drag = None;
+                            shell.set_centered_state(CenteredViewState::default());
+                            cx.notify();
+                            return;
+                        }
+                        shell.editors.centered_drag = Some(CenteredDrag {
+                            sash,
+                            start: event.position.x.into(),
+                            split,
+                        });
+                    }),
+                );
+            elements.push(sash_div.into_any_element());
+        }
+        elements
+    }
+}
+
 #[cfg(test)]
 mod tests {
     use std::sync::Arc;
diff --git a/crates/ui/src/editors/grid.rs b/crates/ui/src/editors/grid.rs
index e5bb30d..e74c4c9 100644
--- a/crates/ui/src/editors/grid.rs
+++ b/crates/ui/src/editors/grid.rs
@@ -869,6 +869,23 @@ impl Grid {
         self.root.orientation
     }
 
+    /// Groups side by side: `hasMoreThanOneColumn` of `centerMainEditorLayout`, from
+    /// `getLayout`.
+    pub fn has_more_than_one_column(&self) -> bool {
+        match self.root.orientation {
+            Orientation::Horizontal => self.root.items.len() > 1,
+            Orientation::Vertical => self.root.items.iter().any(|item| match &item.node {
+                Node::Branch(branch) => branch.items.len() > 1,
+                Node::Leaf(_) => false,
+            }),
+        }
+    }
+
+    /// The least width the groups can have.
+    pub fn minimum_width(&self) -> f32 {
+        Node::Branch(self.root.clone()).minimum(Orientation::Horizontal, self.ctx())
+    }
+
     /// Turns every row into a column and back: `toggleEditorGroupLayout` (gridview.ts
     /// `set orientation`).
     pub fn set_orientation(&mut self, orientation: Orientation) {
diff --git a/crates/ui/src/editors/part.rs b/crates/ui/src/editors/part.rs
index 548f5e9..0896a46 100644
--- a/crates/ui/src/editors/part.rs
+++ b/crates/ui/src/editors/part.rs
@@ -53,6 +53,8 @@ pub struct EditorPart {
     options: ModelOptions,
     /// A sash between groups being dragged.
     pub sash_drag: Option<super::area::GroupSashDrag>,
+    /// A sash of the centered layout being dragged.
+    pub centered_drag: Option<super::centered::CenteredDrag>,
     /// Where a tab dragged over tabs would go.
     pub tab_drop: Option<super::dnd::TabDrop>,
     /// Where something dragged over an editor would go.
@@ -73,6 +75,7 @@ impl EditorPart {
             next_group: 1,
             options,
             sash_drag: None,
+            centered_drag: None,
             tab_drop: None,
             editor_drop: None,
             menu_editor: None,
diff --git a/crates/ui/src/shell.rs b/crates/ui/src/shell.rs
index 5a2ab10..6237c05 100644
--- a/crates/ui/src/shell.rs
+++ b/crates/ui/src/shell.rs
@@ -419,6 +419,9 @@ impl Shell {
         if self.editors.history.can_go_forward() {
             context.add("canNavigateForward");
         }
+        if self.layout.editor_centered {
+            context.add("isCenteredLayout");
+        }
         let notifications = self.notifications.read(cx);
         if notifications.center_visible {
             context.add("notificationCenterVisible");
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p ui --lib`, then `cargo test --workspace --no-fail-fast`.
Expect: PASS. The workspace passes but for `excluded_paths_are_not_reported` of `backend`, which fails on `main` too.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the code with:

```text
feat(ui): the centered layout behaves as VS Code's
```

---

### Task 11: Full screen behaves as VS Code's

Commits on `wip/p25-plan`: `d94a02b` (test(ui): full screen behaves as VS Code's) and `b3c0fc2` (feat(ui): full screen behaves as VS Code's).

**Files:**
- Create: `crates/ui/src/full_screen.rs`
- Modify: `crates/ui/src/lib.rs`, `crates/settings/src/default_keybindings.json`, `crates/ui/src/command_palette.rs`, `crates/ui/src/commands.rs`, `crates/ui/src/shell.rs`, `crates/ui/src/title_bar.rs`
- Test: `crates/ui/src/full_screen.rs`, `crates/ui/src/lib.rs`

**Interfaces:**
- Consumes: P20's title bar; GPUI's `Window::toggle_fullscreen()` and `is_fullscreen()`.
- Produces: in `crates/ui/src/full_screen.rs`: `Shell::toggle_full_screen()`; `Shell.full_screen` (kept in step with the window in `render`); key context `isFullscreen`; command `workbench.action.toggleFullScreen`, "View: Toggle Full Screen", on F11; the title bar hides its window buttons and drag area in full screen.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/ui/src/full_screen.rs b/crates/ui/src/full_screen.rs
new file mode 100644
index 0000000..8cf43fb
--- /dev/null
+++ b/crates/ui/src/full_screen.rs
@@ -0,0 +1,62 @@
+//! Full screen: VS Code 1.150.0's `workbench.action.toggleFullScreen` (`windowActions.ts`, MIT,
+//! Copyright (c) Microsoft Corporation). The title bar stays, as it has the layout controls, but
+//! without the window's buttons, as `titlebarpart.css` hides them in `.fullscreen`.
+
+#[cfg(test)]
+mod tests {
+    use std::sync::Arc;
+
+    use gpui::{Entity, TestAppContext, VisualTestContext, px, size};
+
+    use crate::keymap;
+    use crate::shell::Shell;
+
+    fn start(cx: &mut TestAppContext) -> (Entity<Shell>, &mut VisualTestContext) {
+        cx.update(keymap::install);
+        let (shell, cx) = cx.add_window_view(|window, cx| {
+            let mut shell = Shell::new(Arc::new(backend::LocalBackend), None, window, cx);
+            shell.show_text("", window, cx);
+            shell
+        });
+        cx.simulate_resize(size(px(1200.0), px(800.0)));
+        cx.run_until_parked();
+        (shell, cx)
+    }
+
+    fn full_screen(cx: &mut VisualTestContext) -> bool {
+        cx.update(|window, _| window.is_fullscreen())
+    }
+
+    #[gpui::test]
+    fn f11_turns_full_screen_on_and_off(cx: &mut TestAppContext) {
+        let (shell, cx) = start(cx);
+        assert!(!full_screen(cx));
+        assert!(cx.debug_bounds("caption-close").is_some());
+        cx.simulate_keystrokes("f11");
+        cx.run_until_parked();
+        assert!(full_screen(cx));
+        // The title bar stays, without the window's buttons.
+        assert!(cx.debug_bounds("title-bar").is_some());
+        for button in ["caption-min", "caption-max", "caption-close"] {
+            assert!(cx.debug_bounds(button).is_none(), "{button}");
+        }
+        let context = shell.read_with(cx, |shell, cx| shell.key_context(cx));
+        assert!(context.contains("isFullscreen"), "{context:?}");
+
+        cx.simulate_keystrokes("f11");
+        cx.run_until_parked();
+        assert!(!full_screen(cx));
+        assert!(cx.debug_bounds("caption-close").is_some());
+        let context = shell.read_with(cx, |shell, cx| shell.key_context(cx));
+        assert!(!context.contains("isFullscreen"), "{context:?}");
+    }
+
+    #[test]
+    fn the_command_palette_has_it_under_view() {
+        let entry = crate::command_palette::PALETTE
+            .iter()
+            .find(|entry| entry.id == "workbench.action.toggleFullScreen")
+            .unwrap();
+        assert_eq!(entry.label(), "View: Toggle Full Screen");
+    }
+}
diff --git a/crates/ui/src/lib.rs b/crates/ui/src/lib.rs
index 4beef63..d5fc6e0 100644
--- a/crates/ui/src/lib.rs
+++ b/crates/ui/src/lib.rs
@@ -20,6 +20,7 @@ mod explorer;
 mod file_icons;
 mod files;
 mod find_widget;
+mod full_screen;
 mod go_to_file;
 mod go_to_symbol;
 mod goto_line;
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p ui --lib full_screen`.
Expect: FAIL, 2 tests: F11 does nothing, and the palette has no "View: Toggle Full Screen".

Commit the tests alone:

```text
test(ui): full screen behaves as VS Code's
```

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/settings/src/default_keybindings.json b/crates/settings/src/default_keybindings.json
index cb304a9..770ba92 100644
--- a/crates/settings/src/default_keybindings.json
+++ b/crates/settings/src/default_keybindings.json
@@ -194,6 +194,7 @@
     { "key": "ctrl+k ctrl+s", "command": "workbench.action.openGlobalKeybindings" },
     { "key": "ctrl+,", "command": "workbench.action.openSettings" },
     { "key": "ctrl+b", "command": "workbench.action.toggleSidebarVisibility" },
+    { "key": "f11", "command": "workbench.action.toggleFullScreen" },
     { "key": "ctrl+shift+e", "command": "workbench.view.explorer" },
     { "key": "ctrl+shift+f", "command": "workbench.action.findInFiles" },
     { "key": "ctrl+shift+h", "command": "workbench.action.replaceInFiles" },
diff --git a/crates/ui/src/command_palette.rs b/crates/ui/src/command_palette.rs
index bd16fbf..ddc3508 100644
--- a/crates/ui/src/command_palette.rs
+++ b/crates/ui/src/command_palette.rs
@@ -886,6 +886,12 @@ pub const PALETTE: &[PaletteCommand] = &[
         title: "Toggle Centered Layout",
         shown: Shown::Always,
     },
+    PaletteCommand {
+        id: "workbench.action.toggleFullScreen",
+        category: Some("View"),
+        title: "Toggle Full Screen",
+        shown: Shown::Always,
+    },
     PaletteCommand {
         id: "workbench.action.positionPanelLeft",
         category: Some("View"),
diff --git a/crates/ui/src/commands.rs b/crates/ui/src/commands.rs
index 96dfea4..b2aa9d1 100644
--- a/crates/ui/src/commands.rs
+++ b/crates/ui/src/commands.rs
@@ -832,6 +832,10 @@ const COMMANDS: &[(&str, Command)] = &[
         "workbench.action.toggleCenteredLayout",
         Command::Window(Shell::toggle_centered_layout),
     ),
+    (
+        "workbench.action.toggleFullScreen",
+        Command::Window(Shell::toggle_full_screen),
+    ),
     (
         "workbench.action.positionPanelLeft",
         Command::Window(Shell::position_panel_left),
diff --git a/crates/ui/src/full_screen.rs b/crates/ui/src/full_screen.rs
index 8cf43fb..aa3968c 100644
--- a/crates/ui/src/full_screen.rs
+++ b/crates/ui/src/full_screen.rs
@@ -2,6 +2,18 @@
 //! Copyright (c) Microsoft Corporation). The title bar stays, as it has the layout controls, but
 //! without the window's buttons, as `titlebarpart.css` hides them in `.fullscreen`.
 
+use gpui::{Context, Window};
+
+use crate::shell::Shell;
+
+impl Shell {
+    /// `workbench.action.toggleFullScreen`.
+    pub fn toggle_full_screen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        window.toggle_fullscreen();
+        cx.notify();
+    }
+}
+
 #[cfg(test)]
 mod tests {
     use std::sync::Arc;
diff --git a/crates/ui/src/shell.rs b/crates/ui/src/shell.rs
index 6237c05..2153889 100644
--- a/crates/ui/src/shell.rs
+++ b/crates/ui/src/shell.rs
@@ -107,6 +107,8 @@ pub struct Shell {
     pub search_view: Entity<SearchView>,
     /// What is shown, where and how big.
     pub layout: LayoutState,
+    /// The window is full screen, as it was at the last frame: `isFullscreen`.
+    pub full_screen: bool,
     /// The panel is in the editor's place.
     pub panel_maximized: bool,
     /// The sash that is dragged.
@@ -279,6 +281,7 @@ impl Shell {
             // A panel that was maximized when it was last shown opens so again.
             panel_maximized: !layout.panel_hidden && layout.panel_was_last_maximized,
             layout,
+            full_screen: false,
             sash_drag: None,
             sash_hover: None,
             sash_hover_task: None,
@@ -422,6 +425,9 @@ impl Shell {
         if self.layout.editor_centered {
             context.add("isCenteredLayout");
         }
+        if self.full_screen {
+            context.add("isFullscreen");
+        }
         let notifications = self.notifications.read(cx);
         if notifications.center_visible {
             context.add("notificationCenterVisible");
@@ -435,6 +441,7 @@ impl Shell {
 
 impl Render for Shell {
     fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
+        self.full_screen = window.is_fullscreen();
         let viewport = window.viewport_size();
         let parts = self
             .layout_input(viewport.width.as_f32(), viewport.height.as_f32())
diff --git a/crates/ui/src/title_bar.rs b/crates/ui/src/title_bar.rs
index acc9c44..0202179 100644
--- a/crates/ui/src/title_bar.rs
+++ b/crates/ui/src/title_bar.rs
@@ -95,6 +95,8 @@ pub fn title_bar(
     } else {
         Icon::Maximize
     };
+    // `.fullscreen` hides the window's buttons, and nothing drags the window.
+    let full_screen = window.is_fullscreen();
 
     div()
         .debug_selector(|| "title-bar".into())
@@ -111,7 +113,9 @@ pub fn title_bar(
             div()
                 .id("title-drag")
                 .debug_selector(|| "title-drag".into())
-                .window_control_area(WindowControlArea::Drag)
+                .when(!full_screen, |area| {
+                    area.window_control_area(WindowControlArea::Drag)
+                })
                 .flex_1()
                 .h_full()
                 .flex()
@@ -133,33 +137,35 @@ pub fn title_bar(
                 .gap(px(CONTROL_GAP))
                 .children(controls),
         )
-        .child(caption_button(
-            "caption-min",
-            Icon::Minimize,
-            WindowControlArea::Min,
-            fg,
-            (fg, colors.caption_hover_bg),
-            scale,
-            false,
-        ))
-        .child(caption_button(
-            "caption-max",
-            maximize,
-            WindowControlArea::Max,
-            fg,
-            (fg, colors.caption_hover_bg),
-            scale,
-            false,
-        ))
-        .child(caption_button(
-            "caption-close",
-            Icon::Close,
-            WindowControlArea::Close,
-            fg,
-            (colors.caption_close_hover_fg, colors.caption_close_hover_bg),
-            scale,
-            true,
-        ))
+        .when(!full_screen, |bar| {
+            bar.child(caption_button(
+                "caption-min",
+                Icon::Minimize,
+                WindowControlArea::Min,
+                fg,
+                (fg, colors.caption_hover_bg),
+                scale,
+                false,
+            ))
+            .child(caption_button(
+                "caption-max",
+                maximize,
+                WindowControlArea::Max,
+                fg,
+                (fg, colors.caption_hover_bg),
+                scale,
+                false,
+            ))
+            .child(caption_button(
+                "caption-close",
+                Icon::Close,
+                WindowControlArea::Close,
+                fg,
+                (colors.caption_close_hover_fg, colors.caption_close_hover_bg),
+                scale,
+                true,
+            ))
+        })
 }
 
 /// A layout control: Toggle Primary Side Bar or Toggle Panel, its icon `icon`.
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p ui --lib`, then `cargo test --workspace --no-fail-fast`.
Expect: PASS. The workspace passes but for `excluded_paths_are_not_reported` of `backend`, which fails on `main` too.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the code with:

```text
feat(ui): full screen behaves as VS Code's
```

---

### Task 12: Zen mode behaves as VS Code's

Commits on `wip/p25-plan`: `b4e194b` (test(ui): zen mode behaves as VS Code's) and `e72fbdb` (feat(ui): zen mode behaves as VS Code's).

**Files:**
- Create: `crates/ui/src/zen_mode.rs`
- Modify: `crates/ui/src/editors/tests.rs`, `crates/ui/src/lib.rs`, `crates/settings/src/default_keybindings.json`, `crates/ui/src/command_palette.rs`, `crates/ui/src/commands.rs`, `crates/ui/src/editors/area.rs`, `crates/ui/src/editors/menu.rs`, `crates/ui/src/files.rs`, `crates/ui/src/notifications/do_not_disturb.rs`, `crates/ui/src/shell.rs`, `crates/ui/src/user_files.rs`, `crates/ui/src/workbench_layout.rs`, `crates/ui/src/workspace.rs`
- Test: `crates/ui/src/editors/tests.rs`, `crates/ui/src/lib.rs`, `crates/ui/src/zen_mode.rs`

**Interfaces:**
- Consumes: Task 2's `ZenModeOptions`, `ZenModeExitInfo`, `LayoutState.zen_mode_active`; Task 7's `set_do_not_disturb()`; Task 10's `LayoutState.editor_centered`, `Shell::editors_centered()`; Task 11's `Shell.full_screen`; P20's `hide_panel()`/`show_panel()`; `user_files::set_settings()`.
- Produces: in `crates/ui/src/zen_mode.rs`: `editor_options(settings, zen_mode) -> EditorOptions`, `Shell::in_zen_mode()`, `toggle_zen_mode()`, `exit_zen_mode()`, `restore_zen_mode()`, `tab_options()`, `zen_hides_activity_bar()`, `zen_hides_status_bar()`, `zen_settings_changed()`, `full_screen_left()`; `Shell::set_do_not_disturb()` (keeps the value, as VS Code's `setFilter`); `start_again()` and `close_window()` of `editors::tests` are `pub(crate)`; key context `inZenMode`; commands `workbench.action.toggleZenMode` (Ctrl+K Z, "View: Toggle Zen Mode") and `workbench.action.exitZenMode` (Escape Escape when `inZenMode`).

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/ui/src/editors/tests.rs b/crates/ui/src/editors/tests.rs
index a995582..aa5e833 100644
--- a/crates/ui/src/editors/tests.rs
+++ b/crates/ui/src/editors/tests.rs
@@ -1727,7 +1727,7 @@ fn ctrl_shift_t_opens_the_last_closed_editor_where_it_was(cx: &mut TestAppContex
 }
 
 /// The project open again in a new window, without the keymap installed a second time.
-fn start_again<'a>(
+pub(crate) fn start_again<'a>(
     cx: &'a mut TestAppContext,
     setup: &Setup,
 ) -> (Entity<Shell>, &'a mut VisualTestContext) {
@@ -1747,7 +1747,7 @@ fn start_again<'a>(
     (shell, cx)
 }
 
-fn close_window(shell: &Entity<Shell>, cx: &mut VisualTestContext) {
+pub(crate) fn close_window(shell: &Entity<Shell>, cx: &mut VisualTestContext) {
     cx.update(|window, cx| shell.update(cx, |shell, cx| shell.close_window(window, cx)));
     cx.run_until_parked();
 }
diff --git a/crates/ui/src/lib.rs b/crates/ui/src/lib.rs
index d5fc6e0..07641d0 100644
--- a/crates/ui/src/lib.rs
+++ b/crates/ui/src/lib.rs
@@ -50,6 +50,7 @@ mod window_icon;
 mod window_state;
 mod workbench_layout;
 mod workspace;
+mod zen_mode;
 
 use std::path::{Path, PathBuf};
 use std::rc::Rc;
diff --git a/crates/ui/src/zen_mode.rs b/crates/ui/src/zen_mode.rs
new file mode 100644
index 0000000..8dadd73
--- /dev/null
+++ b/crates/ui/src/zen_mode.rs
@@ -0,0 +1,227 @@
+//! Zen mode: VS Code 1.150.0's `toggleZenMode` (`workbench/browser/layout.ts`) and
+//! `workbench.zenMode.contribution.ts` (MIT, Copyright (c) Microsoft Corporation). It hides the
+//! side bar and the panel, and as the `zenMode.*` settings say the activity bar, the status bar
+//! and the line numbers; it can go full screen, center the editors and keep notifications quiet.
+//! What it turned on it turns off again, from what it kept when it began.
+
+#[cfg(test)]
+mod tests {
+    use editor::LineNumbers;
+    use gpui::{Entity, TestAppContext, VisualTestContext};
+    use settings::ShowTabs;
+
+    use crate::editors::tests::{Setup, close_window, setup, start, start_again};
+    use crate::shell::Shell;
+
+    fn shown(cx: &mut VisualTestContext, part: &'static str) -> bool {
+        cx.debug_bounds(part).is_some()
+    }
+
+    fn run(shell: &Entity<Shell>, id: &str, cx: &mut VisualTestContext) {
+        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.run(id, window, cx)));
+        cx.run_until_parked();
+    }
+
+    fn line_numbers(shell: &Entity<Shell>, cx: &VisualTestContext) -> LineNumbers {
+        shell.read_with(cx, |shell, cx| {
+            let doc = shell.active_doc().unwrap();
+            doc.view.read(cx).editor.options().line_numbers
+        })
+    }
+
+    fn full_screen(cx: &mut VisualTestContext) -> bool {
+        cx.update(|window, _| window.is_fullscreen())
+    }
+
+    fn quiet(shell: &Entity<Shell>, cx: &VisualTestContext) -> bool {
+        shell.read_with(cx, |shell, cx| {
+            shell.notifications.read(cx).do_not_disturb()
+        })
+    }
+
+    fn centered(shell: &Entity<Shell>, cx: &VisualTestContext) -> bool {
+        shell.read_with(cx, |shell, _| shell.editors_centered())
+    }
+
+    fn in_zen_mode(shell: &Entity<Shell>, cx: &VisualTestContext) -> bool {
+        shell.read_with(cx, |shell, cx| shell.key_context(cx).contains("inZenMode"))
+    }
+
+    /// The project with `a.txt` open and the panel showing.
+    fn window<'a>(
+        cx: &'a mut TestAppContext,
+        setup: &Setup,
+    ) -> (Entity<Shell>, &'a mut VisualTestContext) {
+        let (shell, cx) = start(cx, setup, &["a.txt"]);
+        run(&shell, "workbench.action.togglePanel", cx);
+        (shell, cx)
+    }
+
+    #[gpui::test]
+    fn ctrl_k_z_hides_everything_but_the_editors_and_puts_it_back(cx: &mut TestAppContext) {
+        let setup = setup();
+        let (shell, cx) = window(cx, &setup);
+        for part in ["side-bar", "panel", "activity-bar", "status-bar"] {
+            assert!(shown(cx, part), "{part}");
+        }
+        assert_eq!(line_numbers(&shell, cx), LineNumbers::On);
+
+        cx.simulate_keystrokes("ctrl-k z");
+        cx.run_until_parked();
+        assert!(in_zen_mode(&shell, cx));
+        for part in ["side-bar", "panel", "activity-bar", "status-bar"] {
+            assert!(!shown(cx, part), "{part}");
+        }
+        assert!(shown(cx, "tab-bar"));
+        assert_eq!(line_numbers(&shell, cx), LineNumbers::Off);
+        assert!(full_screen(cx));
+        assert!(centered(&shell, cx));
+        assert!(quiet(&shell, cx));
+
+        cx.simulate_keystrokes("ctrl-k z");
+        cx.run_until_parked();
+        assert!(!in_zen_mode(&shell, cx));
+        for part in ["side-bar", "panel", "activity-bar", "status-bar"] {
+            assert!(shown(cx, part), "{part}");
+        }
+        assert_eq!(line_numbers(&shell, cx), LineNumbers::On);
+        assert!(!full_screen(cx));
+        assert!(!centered(&shell, cx));
+        assert!(!quiet(&shell, cx));
+    }
+
+    #[gpui::test]
+    fn the_settings_say_what_it_does(cx: &mut TestAppContext) {
+        let setup = setup();
+        let (shell, cx) = window(cx, &setup);
+        shell.update(cx, |shell, cx| {
+            let zen = &mut shell.settings.zen_mode;
+            zen.full_screen = false;
+            zen.center_layout = false;
+            zen.hide_status_bar = false;
+            zen.hide_activity_bar = false;
+            zen.hide_line_numbers = false;
+            zen.silent_notifications = false;
+            zen.show_tabs = ShowTabs::None;
+            cx.notify();
+        });
+        run(&shell, "workbench.action.toggleZenMode", cx);
+        assert!(!shown(cx, "side-bar") && !shown(cx, "panel"));
+        assert!(shown(cx, "activity-bar") && shown(cx, "status-bar"));
+        assert!(!shown(cx, "tab-bar"));
+        assert_eq!(line_numbers(&shell, cx), LineNumbers::On);
+        assert!(!full_screen(cx) && !centered(&shell, cx) && !quiet(&shell, cx));
+        run(&shell, "workbench.action.toggleZenMode", cx);
+        assert!(shown(cx, "tab-bar"));
+    }
+
+    #[gpui::test]
+    fn what_was_on_before_stays_on(cx: &mut TestAppContext) {
+        let setup = setup();
+        let (shell, cx) = window(cx, &setup);
+        run(&shell, "workbench.action.toggleCenteredLayout", cx);
+        run(&shell, "notifications.toggleDoNotDisturbMode", cx);
+        cx.simulate_keystrokes("f11");
+        cx.run_until_parked();
+        run(&shell, "workbench.action.toggleSidebarVisibility", cx);
+        run(&shell, "workbench.action.toggleZenMode", cx);
+        run(&shell, "workbench.action.toggleZenMode", cx);
+        assert!(centered(&shell, cx) && quiet(&shell, cx) && full_screen(cx));
+        // The side bar was hidden, the panel was not.
+        assert!(!shown(cx, "side-bar"));
+        assert!(shown(cx, "panel"));
+    }
+
+    #[gpui::test]
+    fn escape_twice_leaves_it(cx: &mut TestAppContext) {
+        let setup = setup();
+        let (shell, cx) = window(cx, &setup);
+        run(&shell, "workbench.action.toggleZenMode", cx);
+        cx.simulate_keystrokes("escape escape");
+        cx.run_until_parked();
+        assert!(!in_zen_mode(&shell, cx));
+        assert!(shown(cx, "side-bar"));
+        // Outside it, escape twice does nothing of the kind.
+        run(&shell, "workbench.action.exitZenMode", cx);
+        assert!(!in_zen_mode(&shell, cx));
+    }
+
+    #[gpui::test]
+    fn settings_changed_in_it_apply_at_once(cx: &mut TestAppContext) {
+        let setup = setup();
+        let (shell, cx) = window(cx, &setup);
+        run(&shell, "workbench.action.toggleZenMode", cx);
+        shell.update_in(cx, |shell, window, cx| {
+            let mut settings = shell.settings.clone();
+            settings.zen_mode.hide_status_bar = false;
+            settings.zen_mode.hide_line_numbers = false;
+            settings.zen_mode.center_layout = false;
+            settings.zen_mode.silent_notifications = false;
+            settings.zen_mode.show_tabs = ShowTabs::None;
+            shell.set_settings(settings, window, cx);
+        });
+        cx.run_until_parked();
+        assert!(shown(cx, "status-bar"));
+        assert!(!shown(cx, "activity-bar"));
+        assert!(!shown(cx, "tab-bar"));
+        assert_eq!(line_numbers(&shell, cx), LineNumbers::On);
+        assert!(!centered(&shell, cx));
+        assert!(!quiet(&shell, cx));
+    }
+
+    #[gpui::test]
+    fn leaving_full_screen_leaves_it(cx: &mut TestAppContext) {
+        let setup = setup();
+        let (shell, cx) = window(cx, &setup);
+        run(&shell, "workbench.action.toggleZenMode", cx);
+        cx.simulate_keystrokes("f11");
+        cx.run_until_parked();
+        assert!(!full_screen(cx));
+        assert!(!in_zen_mode(&shell, cx));
+        assert!(shown(cx, "side-bar"));
+    }
+
+    #[gpui::test]
+    fn the_next_window_comes_back_in_it(cx: &mut TestAppContext) {
+        let setup = setup();
+        {
+            let (shell, cx) = window(cx, &setup);
+            run(&shell, "workbench.action.toggleZenMode", cx);
+            close_window(&shell, cx);
+        }
+        let (next, cx) = start_again(cx, &setup);
+        assert!(in_zen_mode(&next, cx));
+        assert!(!shown(cx, "side-bar") && !shown(cx, "status-bar"));
+        // Leaving it brings back what it hid.
+        run(&next, "workbench.action.toggleZenMode", cx);
+        assert!(shown(cx, "side-bar") && shown(cx, "panel"));
+    }
+
+    #[gpui::test]
+    fn without_restore_the_next_window_is_not_in_it(cx: &mut TestAppContext) {
+        let setup = setup();
+        std::fs::create_dir_all(setup.user.path().join("User")).unwrap();
+        std::fs::write(
+            setup.user.path().join("User").join("settings.json"),
+            r#"{ "zenMode.restore": false }"#,
+        )
+        .unwrap();
+        {
+            let (shell, cx) = window(cx, &setup);
+            run(&shell, "workbench.action.toggleZenMode", cx);
+            close_window(&shell, cx);
+        }
+        let (next, cx) = start_again(cx, &setup);
+        assert!(!in_zen_mode(&next, cx));
+        assert!(shown(cx, "side-bar") && shown(cx, "panel") && shown(cx, "status-bar"));
+    }
+
+    #[test]
+    fn the_command_palette_has_it_under_view() {
+        let entry = crate::command_palette::PALETTE
+            .iter()
+            .find(|entry| entry.id == "workbench.action.toggleZenMode")
+            .unwrap();
+        assert_eq!(entry.label(), "View: Toggle Zen Mode");
+    }
+}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p ui --lib zen_mode`.
Expect: does not compile: "method `set_settings` is private". With `set_settings` made `pub(crate)`, as Step 3 makes it: FAIL, 6 of 9: Ctrl+K Z does nothing, the palette has no "View: Toggle Zen Mode", and the next window is not in zen mode.

Commit the tests alone:

```text
test(ui): zen mode behaves as VS Code's
```

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/settings/src/default_keybindings.json b/crates/settings/src/default_keybindings.json
index 770ba92..812bf42 100644
--- a/crates/settings/src/default_keybindings.json
+++ b/crates/settings/src/default_keybindings.json
@@ -2,6 +2,8 @@
 // commands that exist here, in VS Code's order: a later line wins. Taken from its "Open Default
 // Keyboard Shortcuts (JSON)". A phase that adds a command adds its line.
 [
+    // Weight `EditorContrib - 1000`: before every other line.
+    { "key": "escape escape", "command": "workbench.action.exitZenMode", "when": "inZenMode" },
     // Not in VS Code's list: there a hidden text box handles Enter.
     { "key": "enter", "command": "type", "when": "textInputFocus && !editorReadonly", "args": { "text": "\n" } },
     { "key": "shift+enter", "command": "type", "when": "textInputFocus && !editorReadonly", "args": { "text": "\n" } },
@@ -195,6 +197,7 @@
     { "key": "ctrl+,", "command": "workbench.action.openSettings" },
     { "key": "ctrl+b", "command": "workbench.action.toggleSidebarVisibility" },
     { "key": "f11", "command": "workbench.action.toggleFullScreen" },
+    { "key": "ctrl+k z", "command": "workbench.action.toggleZenMode" },
     { "key": "ctrl+shift+e", "command": "workbench.view.explorer" },
     { "key": "ctrl+shift+f", "command": "workbench.action.findInFiles" },
     { "key": "ctrl+shift+h", "command": "workbench.action.replaceInFiles" },
diff --git a/crates/ui/src/command_palette.rs b/crates/ui/src/command_palette.rs
index ddc3508..da2e7bf 100644
--- a/crates/ui/src/command_palette.rs
+++ b/crates/ui/src/command_palette.rs
@@ -892,6 +892,12 @@ pub const PALETTE: &[PaletteCommand] = &[
         title: "Toggle Full Screen",
         shown: Shown::Always,
     },
+    PaletteCommand {
+        id: "workbench.action.toggleZenMode",
+        category: Some("View"),
+        title: "Toggle Zen Mode",
+        shown: Shown::Always,
+    },
     PaletteCommand {
         id: "workbench.action.positionPanelLeft",
         category: Some("View"),
diff --git a/crates/ui/src/commands.rs b/crates/ui/src/commands.rs
index b2aa9d1..8455d04 100644
--- a/crates/ui/src/commands.rs
+++ b/crates/ui/src/commands.rs
@@ -836,6 +836,14 @@ const COMMANDS: &[(&str, Command)] = &[
         "workbench.action.toggleFullScreen",
         Command::Window(Shell::toggle_full_screen),
     ),
+    (
+        "workbench.action.toggleZenMode",
+        Command::Window(Shell::toggle_zen_mode),
+    ),
+    (
+        "workbench.action.exitZenMode",
+        Command::Window(Shell::exit_zen_mode),
+    ),
     (
         "workbench.action.positionPanelLeft",
         Command::Window(Shell::position_panel_left),
diff --git a/crates/ui/src/editors/area.rs b/crates/ui/src/editors/area.rs
index eebd2c3..84197b9 100644
--- a/crates/ui/src/editors/area.rs
+++ b/crates/ui/src/editors/area.rs
@@ -241,10 +241,11 @@ impl Shell {
                 })
             })
             .collect();
+        let tab_options = self.tab_options();
         let bar = tab_bar::TabBar {
             group,
             tabs,
-            options: &self.settings.editors,
+            options: &tab_options,
             hover: self.tab_hover,
             scroll: &state.scroll,
             drop: self
diff --git a/crates/ui/src/editors/menu.rs b/crates/ui/src/editors/menu.rs
index 3aab6d6..cc0fe16 100644
--- a/crates/ui/src/editors/menu.rs
+++ b/crates/ui/src/editors/menu.rs
@@ -82,7 +82,7 @@ impl Shell {
                 count == 1,
             ),
         ];
-        if self.settings.editors.show_tabs == settings::ShowTabs::Multiple {
+        if self.tab_options().show_tabs == settings::ShowTabs::Multiple {
             let right = item(
                 "Close to the Right",
                 "workbench.action.closeEditorsToTheRight",
diff --git a/crates/ui/src/files.rs b/crates/ui/src/files.rs
index 99fd2f8..965a93d 100644
--- a/crates/ui/src/files.rs
+++ b/crates/ui/src/files.rs
@@ -527,7 +527,8 @@ impl Shell {
     ) -> Document {
         let language = path.as_deref().and_then(Language::for_path);
         let language_id = language_id(path.as_deref(), &loaded.buffer);
-        let editor = Editor::new(loaded.buffer, self.settings.editor.clone());
+        let options = crate::zen_mode::editor_options(&self.settings, self.in_zen_mode());
+        let editor = Editor::new(loaded.buffer, options);
         let (view, subscriptions) = self.new_view(id, editor, language, window, cx);
         let version = view.read(cx).editor.alternative_version();
         Document {
diff --git a/crates/ui/src/notifications/do_not_disturb.rs b/crates/ui/src/notifications/do_not_disturb.rs
index d9ef168..d6ebd03 100644
--- a/crates/ui/src/notifications/do_not_disturb.rs
+++ b/crates/ui/src/notifications/do_not_disturb.rs
@@ -53,6 +53,11 @@ impl Shell {
     /// `notifications.toggleDoNotDisturbMode`, kept for every window.
     pub fn toggle_do_not_disturb(&mut self, _: &mut Window, cx: &mut Context<Self>) {
         let on = !self.notifications.read(cx).do_not_disturb();
+        self.set_do_not_disturb(on, cx);
+    }
+
+    /// `setFilter`, kept for every window.
+    pub(crate) fn set_do_not_disturb(&mut self, on: bool, cx: &mut Context<Self>) {
         self.notifications.update(cx, |notifications, cx| {
             notifications.set_do_not_disturb(on, cx)
         });
diff --git a/crates/ui/src/shell.rs b/crates/ui/src/shell.rs
index 2153889..f075948 100644
--- a/crates/ui/src/shell.rs
+++ b/crates/ui/src/shell.rs
@@ -374,8 +374,9 @@ impl Shell {
             width,
             height,
             // Above or below the side bar is not ported: no bar.
-            activity_bar: workbench.activity_bar_location == ActivityBarLocation::Default,
-            status_bar: workbench.status_bar_visible,
+            activity_bar: workbench.activity_bar_location == ActivityBarLocation::Default
+                && !self.zen_hides_activity_bar(),
+            status_bar: workbench.status_bar_visible && !self.zen_hides_status_bar(),
             side_bar: (!self.layout.side_bar_hidden).then(|| {
                 self.layout
                     .side_bar_width
@@ -428,6 +429,9 @@ impl Shell {
         if self.full_screen {
             context.add("isFullscreen");
         }
+        if self.in_zen_mode() {
+            context.add("inZenMode");
+        }
         let notifications = self.notifications.read(cx);
         if notifications.center_visible {
             context.add("notificationCenterVisible");
@@ -441,7 +445,11 @@ impl Shell {
 
 impl Render for Shell {
     fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
+        let was_full_screen = self.full_screen;
         self.full_screen = window.is_fullscreen();
+        if was_full_screen && !self.full_screen {
+            self.full_screen_left(window, cx);
+        }
         let viewport = window.viewport_size();
         let parts = self
             .layout_input(viewport.width.as_f32(), viewport.height.as_f32())
diff --git a/crates/ui/src/user_files.rs b/crates/ui/src/user_files.rs
index 37a1a52..c1ce2ed 100644
--- a/crates/ui/src/user_files.rs
+++ b/crates/ui/src/user_files.rs
@@ -176,7 +176,12 @@ impl Shell {
         }
     }
 
-    fn set_settings(&mut self, settings: Settings, window: &Window, cx: &mut Context<Self>) {
+    pub(crate) fn set_settings(
+        &mut self,
+        settings: Settings,
+        window: &Window,
+        cx: &mut Context<Self>,
+    ) {
         // Extensions are next to the user's files, as in a VS Code profile folder.
         let extensions = self
             .user_files
@@ -191,8 +196,9 @@ impl Shell {
         for error in errors.into_iter().filter_map(Result::err) {
             self.notify(notifications::error(error), cx);
         }
+        let options = crate::zen_mode::editor_options(&settings, self.in_zen_mode());
         for view in self.documents.iter().flat_map(Document::views) {
-            let options = settings.editor.clone();
+            let options = options.clone();
             view.update(cx, |view, cx| view.set_options(options, cx));
         }
         self.editors
@@ -205,7 +211,9 @@ impl Shell {
         // Turning auto-save on saves what is unsaved, as in VS Code.
         let auto_save_on = self.settings.files.auto_save == AutoSave::Off
             && settings.files.auto_save != AutoSave::Off;
+        let zen_before = self.settings.zen_mode;
         self.settings = settings;
+        self.zen_settings_changed(zen_before, cx);
         self.index_files(cx);
         self.refresh_untitled_names(cx);
         if auto_save_on {
diff --git a/crates/ui/src/workbench_layout.rs b/crates/ui/src/workbench_layout.rs
index 5b2a97a..fbd3861 100644
--- a/crates/ui/src/workbench_layout.rs
+++ b/crates/ui/src/workbench_layout.rs
@@ -94,7 +94,7 @@ impl Shell {
     }
 
     /// Shows the panel, maximized as `workbench.panel.opensMaximized` says.
-    fn show_panel(&mut self, cx: &mut Context<Self>) {
+    pub(crate) fn show_panel(&mut self, cx: &mut Context<Self>) {
         self.layout.panel_hidden = false;
         self.panel_maximized = match self.settings.workbench.panel_opens_maximized {
             OpensMaximized::Always => true,
@@ -105,7 +105,7 @@ impl Shell {
         cx.notify();
     }
 
-    fn hide_panel(&mut self, cx: &mut Context<Self>) {
+    pub(crate) fn hide_panel(&mut self, cx: &mut Context<Self>) {
         if !self.layout.panel_hidden {
             self.layout.panel_was_last_maximized = self.panel_maximized;
         }
diff --git a/crates/ui/src/workspace.rs b/crates/ui/src/workspace.rs
index edb88ae..7382c16 100644
--- a/crates/ui/src/workspace.rs
+++ b/crates/ui/src/workspace.rs
@@ -96,6 +96,7 @@ impl Shell {
             self.remember_recent_file(file);
         }
         self.open_or_restore(file, kept, window, cx);
+        self.restore_zen_mode(window, cx);
     }
 
     /// Makes `folder` the workspace, or none, now: what was kept of the folder before is saved,
diff --git a/crates/ui/src/zen_mode.rs b/crates/ui/src/zen_mode.rs
index 8dadd73..f46fee0 100644
--- a/crates/ui/src/zen_mode.rs
+++ b/crates/ui/src/zen_mode.rs
@@ -4,6 +4,164 @@
 //! and the line numbers; it can go full screen, center the editors and keep notifications quiet.
 //! What it turned on it turns off again, from what it kept when it began.
 
+use editor::{EditorOptions, LineNumbers};
+use gpui::{Context, Focusable, Window};
+use settings::{EditorPartOptions, Settings, ZenModeOptions};
+
+use crate::files::Document;
+use crate::shell::Shell;
+
+/// The editor's options as the settings give them, without line numbers in zen mode with
+/// `zenMode.hideLineNumbers`.
+pub fn editor_options(settings: &Settings, zen_mode: bool) -> EditorOptions {
+    let mut options = settings.editor.clone();
+    if zen_mode && settings.zen_mode.hide_line_numbers {
+        options.line_numbers = LineNumbers::Off;
+    }
+    options
+}
+
+impl Shell {
+    pub(crate) fn in_zen_mode(&self) -> bool {
+        self.layout.zen_mode_active
+    }
+
+    /// `workbench.action.toggleZenMode`.
+    pub fn toggle_zen_mode(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        self.toggle_zen(false, window, cx);
+    }
+
+    /// `workbench.action.exitZenMode`: Escape twice.
+    pub fn exit_zen_mode(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        if self.in_zen_mode() {
+            self.toggle_zen(false, window, cx);
+        }
+    }
+
+    /// `restoreParts`: a window that was closed in zen mode comes back in it with
+    /// `zenMode.restore`, and otherwise leaves it as it starts.
+    pub(crate) fn restore_zen_mode(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        if self.in_zen_mode() {
+            self.layout.zen_mode_active = !self.settings.zen_mode.restore;
+            self.toggle_zen(true, window, cx);
+        }
+    }
+
+    /// `toggleZenMode`. `restoring` keeps what was kept when it began.
+    fn toggle_zen(&mut self, restoring: bool, window: &mut Window, cx: &mut Context<Self>) {
+        let config = self.settings.zen_mode;
+        self.layout.zen_mode_active = !self.layout.zen_mode_active;
+        let side_bar_focused = {
+            let explorer = self.explorer.focus_handle(cx);
+            let search = self.search_view.focus_handle(cx);
+            explorer.contains_focused(window, cx) || search.contains_focused(window, cx)
+        };
+        let toggle_full_screen;
+        if self.layout.zen_mode_active {
+            toggle_full_screen = !window.is_fullscreen() && config.full_screen;
+            if !restoring {
+                let quiet = self.notifications.read(cx).do_not_disturb();
+                let info = &mut self.layout.zen_mode_exit_info;
+                info.transitioned_to_full_screen = toggle_full_screen;
+                info.transitioned_to_centered_editor_layout =
+                    !self.layout.editor_centered && config.center_layout;
+                info.handle_notifications_do_not_disturb_mode = !quiet;
+                info.was_visible.side_bar = !self.layout.side_bar_hidden;
+                info.was_visible.panel = !self.layout.panel_hidden;
+            }
+            self.hide_panel(cx);
+            self.layout.side_bar_hidden = true;
+            let info = self.layout.zen_mode_exit_info;
+            if config.silent_notifications && info.handle_notifications_do_not_disturb_mode {
+                self.set_do_not_disturb(true, cx);
+            }
+            if config.center_layout {
+                self.layout.editor_centered = true;
+            }
+        } else {
+            let info = self.layout.zen_mode_exit_info;
+            if info.was_visible.panel {
+                self.show_panel(cx);
+            }
+            if info.was_visible.side_bar {
+                self.layout.side_bar_hidden = false;
+            }
+            if info.transitioned_to_centered_editor_layout {
+                self.layout.editor_centered = false;
+            }
+            if info.handle_notifications_do_not_disturb_mode {
+                self.set_do_not_disturb(false, cx);
+            }
+            toggle_full_screen = info.transitioned_to_full_screen && window.is_fullscreen();
+        }
+        self.apply_editor_options(cx);
+        self.save_layout();
+        if toggle_full_screen {
+            window.toggle_fullscreen();
+        }
+        // The keyboard stays where it was if that still shows, and otherwise goes to the editor.
+        if side_bar_focused && self.layout.side_bar_hidden {
+            self.focus_editor(window, cx);
+        }
+        cx.notify();
+    }
+
+    /// The editors take the options again, as zen mode or its settings changed.
+    fn apply_editor_options(&mut self, cx: &mut Context<Self>) {
+        let options = editor_options(&self.settings, self.in_zen_mode());
+        for view in self.documents.iter().flat_map(Document::views) {
+            let options = options.clone();
+            view.update(cx, |view, cx| view.set_options(options, cx));
+        }
+    }
+
+    /// The tab bar's options: `zenMode.showTabs` in zen mode.
+    pub(crate) fn tab_options(&self) -> EditorPartOptions {
+        let mut options = self.settings.editors;
+        if self.in_zen_mode() {
+            options.show_tabs = self.settings.zen_mode.show_tabs;
+        }
+        options
+    }
+
+    /// The activity bar shows, unless zen mode hides it.
+    pub(crate) fn zen_hides_activity_bar(&self) -> bool {
+        self.in_zen_mode() && self.settings.zen_mode.hide_activity_bar
+    }
+
+    /// The status bar shows, unless zen mode hides it.
+    pub(crate) fn zen_hides_status_bar(&self) -> bool {
+        self.in_zen_mode() && self.settings.zen_mode.hide_status_bar
+    }
+
+    /// Zen mode's settings changed while in it: what is not drawn from them afresh follows them.
+    pub(crate) fn zen_settings_changed(&mut self, before: ZenModeOptions, cx: &mut Context<Self>) {
+        if !self.in_zen_mode() {
+            return;
+        }
+        let config = self.settings.zen_mode;
+        if config.center_layout != before.center_layout {
+            self.layout.editor_centered = config.center_layout;
+            self.save_layout();
+        }
+        let info = self.layout.zen_mode_exit_info;
+        if config.silent_notifications != before.silent_notifications
+            && info.handle_notifications_do_not_disturb_mode
+        {
+            self.set_do_not_disturb(config.silent_notifications, cx);
+        }
+    }
+
+    /// The window left full screen: zen mode, which went full screen, ends with it.
+    pub(crate) fn full_screen_left(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        if self.in_zen_mode() && self.layout.zen_mode_exit_info.transitioned_to_full_screen {
+            cx.defer_in(window, |shell, window, cx| {
+                shell.toggle_zen_mode(window, cx)
+            });
+        }
+    }
+}
+
 #[cfg(test)]
 mod tests {
     use editor::LineNumbers;
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p ui --lib`, then `cargo test --workspace --no-fail-fast`.
Expect: PASS. The workspace passes but for `excluded_paths_are_not_reported` of `backend`, which fails on `main` too.

- [ ] **Step 5: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit the code with:

```text
feat(ui): zen mode behaves as VS Code's
```

---

### Task 13: Compare with VS Code in the app

No commit unless a difference is found. This is the first time the app runs with P25's code.

**Files:** whatever a difference found needs.

**Interfaces:**
- Consumes: everything above.
- Produces: nothing new; fixes only.

- [ ] **Step 1: Build and open both**

Run `cargo build --release -p app`. Open the same folder (this repository) in VS Code 1.150.0 and in `target\release\app.exe`, side by side on the laptop screen, with the same window size and no extensions in VS Code (`code --disable-extensions`). Do it by hand: nothing drives the mouse or keyboard.

- [ ] **Step 2: Go through VS Code's notifications and zen mode in both**

1. Make a notification of each severity: a file made read-only and saved (error), a settings file with a mistake (error here, see the decisions), Replace All undone after a file changed (warning). Look at the toast: its icon, text, buttons, the gear and close actions on hover, the source line, expand and collapse; a long message; a link.
2. Leave a toast: it hides after 10, 12 or 15 s, stays while the mouse is over it, waits while the window is not active. Make four at once, then close one. Make the window low. `workbench.notifications.position` bottom right, bottom left and top right, from the setting and from the center's button.
3. The center: the bell and its dot, a click, Ctrl+K Ctrl+Shift+N (`notifications.showList`), Clear All, Hide, the title ("No new notifications", and the count when there are some), the list's height with many, a progress notification.
4. The keyboard: Ctrl+K Ctrl+Shift+N, Up and Down, Home and End, Left and Right to collapse and expand, Space and Enter, Delete, Escape; `notifications.focusToasts` from the palette and the keys between toasts.
5. Do Not Disturb from the bell's menu, the center's button and the palette: only errors show; the bell's icon and tooltip; restart and look again.
6. Each message of Task 9 in both: the explorer's new file and folder where one cannot be made, a rename that fails, pasting a folder into itself, a move and an undo that fail; Save and Retry and Open Settings when `settings.json` is unsaved or wrong.
7. View: Toggle Centered Layout with one group and two side by side, `workbench.editor.centeredLayoutAutoResize` and `centeredLayoutFixedWidth`, dragging a sash with and without Alt, a double click on a sash, restart.
8. F11 and View: Toggle Full Screen: the title bar's buttons.
9. Ctrl+K Z with each `zenMode.*` setting on and off; Escape Escape; F11 while in zen mode; a setting changed in zen mode; the keyboard in the side bar when it begins; restart with `zenMode.restore` on and off.

Take a screenshot of both for 1, 3, 5, 7 and 9 into `D:\bench\p25`.

- [ ] **Step 3: Fix each difference**

For each difference: write a failing test in the module it concerns that shows VS Code's behaviour, fix it, and run `cargo test --workspace --no-fail-fast`. Note each one under "Changes made while building".

- [ ] **Step 4: Commit**

Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`, then commit each fix on its own with `fix(ui): <what now behaves as in VS Code>`.

---

## Done when

- A notification shows as a toast drawn as VS Code's, hides after its severity's time unless the mouse is over it or the window is not active, at most three at once, where `workbench.notifications.position` says.
- The center shows every notification, opens from the bell, the keys and the palette, clears and hides; the bell shows a dot for new ones.
- Toasts and the center work from the keyboard as VS Code's.
- Do Not Disturb shows only errors and is kept for every window.
- A failed save is an error notification with VS Code's buttons, and every message VS Code shows as a notification is one (Tasks 8–9).
- Toggle Centered Layout, Toggle Full Screen and Toggle Zen Mode behave as VS Code's, with every `zenMode.*` setting, and zen mode comes back at start with `zenMode.restore`.
- Task 13 found no difference from VS Code that is left unfixed, apart from those listed below.
- `cargo test --workspace --no-fail-fast` passes but for `backend --test watch excluded_paths_are_not_reported` (fails on `main` too); clippy, `cargo fmt --check`, `cargo deny check bans licenses sources` and `scripts/check-gpui-boundary.ps1` are clean.

## Not in this phase

- Notifications of extensions: per-source filters, "Toggle Do Not Disturb Mode By Source...", the gear's "Turn Off Notifications" for a source, and Markdown links in an extension's message.
- `PendingNotificationToasts` (VS Code waits a frame before a toast shows), the check that keeps an optional notification back while an input has the keyboard, and the accessibility mode's `acceptPrimaryAction` key.
- Tooltips: the bell's and the buttons' are kept but not drawn (the app draws no tooltips yet). The position menu opens at the mouse, not under its button.
- In save errors: Compare (no diff editor), Configure, Retry as Admin and Overwrite as Admin; a `workbench.action.files.revert` command.
- The centered layout's `isEditorComplex` (no diff editor), its menubar items, and its sashes' snapping.
- Zen mode's tab bar actions ("Hide Editor Tabs in Zen Mode" and the others), its menubar items, and the auxiliary bar (none yet).
- The Problems view and the log, where VS Code shows a problem in the settings or a theme (see the decisions).

## Changes made while building

The plan was written from its own build, so most of what was learned is already in the tasks. These are the places where the code does not follow VS Code one for one, or where a later task changed an earlier one:

1. **Task 3:** a toast's position in the tests is 1 px in from VS Code's, for the toast's 1 px border; a link is tested by a click at the start of the message, since `InteractiveText` gives no bounds for a link.
2. **Task 4:** GPUI's test windows have no frame loop: the tests' `notify` waits `FADE_IN` and draws a frame (`window.simulate_next_frame(cx)`), `notify_now` does not, and `start` activates the window. A toast under the mouse is tested 25 s after it shows.
3. **Task 5:** the center grows upward, so its test reads the header's bounds again after it fills; the status bar's own tests leave the bell out of the item texts, and the last item is now the bell.
4. **Task 6:** `Shell::key_context` takes `&App`, for the notifications' contexts. A shadowed `focus` in `Shell::new` gave the shell the notifications' focus handle, which broke Ctrl+B and Ctrl+J; it is `notification_focus` now.
5. **Task 8:** two more tests expected dialogs (an incomplete write, a file changed since its backup) and were changed in the test commit. A failed auto save is a notification, not a status bar item.
6. **Task 9:** the backend makes missing parent folders, so a create that fails is tested with another program making the file meanwhile; a row in a closed folder cannot be renamed, so the rename test renames `src`. Pasting a folder into itself now shows a notification and asks nothing.
7. **Task 10:** the fixed-width test needs a 1600 px window (the editor area is 852 px wide in a 1200 px one); a drag that leaves the window is not delivered, so the drag is 200 px; the next window shares the first one's store.
8. **Task 12:** restarting in a test closes the window (`close_window`) and opens it with `start_again`, both made `pub(crate)` in `editors::tests`. Zen mode turns Do Not Disturb on and off through `Shell::set_do_not_disturb`, which keeps it as VS Code's `setFilter` does, so a window closed in zen mode with silent notifications opens quiet. Leaving full screen while in zen mode leaves zen mode on the next frame (`full_screen_left`, deferred from `render`).
9. **The review after Task 12** found four differences from VS Code, each fixed with a failing test first: Overwrite, Retry and Save As... of a failed "Save with Encoding" wrote the file in its old encoding; a file closed without saving left its save error behind, with buttons that had no file; a drag of a centered layout's sash went on when the button went up outside the editor area; and with `workbench.notifications.position` at the top right there was no bell, as `workbench.notifications.showInTitleBar` was read and not used: it is in the title bar now, after the layout controls (`notifications.toggleList`).
10. **The code review of the branch** found thirteen more, and one of its tests a fourteenth, each fixed with a failing test first. Zen mode: Windows makes a window full screen only after it is built, so a restored zen mode toggled it back out, or with `zenMode.restore` off left it full screen (`Shell.opens_full_screen`; tested headless only, so step 9 of Task 13 has to confirm it); and the settings read at the start counted as changes, which turned off centering and Do Not Disturb. Save errors: Revert was offered when Save As failed for another file; Overwrite and Retry wrote the old name after a rename; the error stayed when the window changed folder or a preview was replaced; a Revert that could not read the file said nothing; and Revert put a `.code-search` file's settings into its results. Settings: with `settings.json` in a background tab, a changed setting saved the active file instead. Keyboard: the focused notification was lost after another app or a dropdown of the center, the center did not scroll to it, Accept Notification Primary Action needed a toast, and Escape in a menu closed the center or the toasts behind it.

## Self-review

1. **Spec coverage.** Notification toasts: Tasks 1, 3, 4. The center: Task 5, with the keyboard (Task 6) and Do Not Disturb (Task 7). The messages: Tasks 8–9. Zen mode: Task 12, with the centered layout (Task 10) and full screen (Task 11) it uses. "Both behave as in VS Code": each task's tests follow VS Code's source, and Task 13 compares them in the app. The user's choices: built from commits (every task), all of VS Code's messages (Tasks 8–9), the center with Do Not Disturb (Tasks 5, 7), zen mode with every setting (Tasks 2, 12).
2. **Placeholders.** None: every step has its command or its block; Task 13 is by hand and lists its steps.
3. **Names.** The Interfaces blocks list what each task's commits add; the blocks are the commits' own code. `Action::new` (Task 1) takes the shell's closure from Task 3 on, and Task 3 changes every caller. `set_do_not_disturb` is `Notifications`' in Task 7 and the shell's, which also keeps it, in Task 12. `Shell::key_context` takes `&App` from Task 6.
4. **Order.** Each Step 1 is the test commit after the previous task's implementation commit; Step 3 brings the tree to that task's commit. The model (Task 1) and settings (Task 2) come before what draws them (Tasks 3–7); the messages (Tasks 8–9) after the notifications they use; zen mode (Task 12) after the centered layout and full screen it turns on.
