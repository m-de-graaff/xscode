//! The notifications of a window and what can happen to them, as VS Code 1.150.0's
//! `workbench/common/notifications.ts` keeps them (`NotificationsModel`, `NotificationViewItem`,
//! `NotificationViewItemProgress`; MIT, Copyright (c) Microsoft Corporation). The newest is
//! first. A notification equal to one that is shown takes its place. What changed is kept as
//! [`Change`]s, which the toasts, the center and the status bar take, in place of VS Code's
//! events. A message is plain text with links only where the caller made them: VS Code no longer
//! reads Markdown links in a message, except from extensions, which this app does not have yet.

#[cfg(test)]
mod tests {
    use super::*;

    fn noop() -> Action {
        Action::new("id", "label", |_, _| {})
    }

    fn info(message: impl Into<Text>) -> Notification {
        Notification::new(Severity::Info, message)
    }

    fn error(message: impl Into<Text>) -> Notification {
        Notification::new(Severity::Error, message)
    }

    fn warning(message: impl Into<Text>) -> Notification {
        Notification::new(Severity::Warning, message)
    }

    fn add(model: &mut Model, notification: Notification) -> ItemId {
        model
            .add(notification)
            .expect("a notification with a message")
    }

    fn text(value: &str) -> Node {
        Node::Text(value.to_owned())
    }

    fn link(label: &str, href: &str) -> Node {
        Node::Link(Link {
            label: label.to_owned(),
            href: href.to_owned(),
            title: None,
        })
    }

    fn kinds(model: &mut Model) -> Vec<ChangeKind> {
        model
            .take_changes()
            .into_iter()
            .map(|change| change.kind)
            .collect()
    }

    #[test]
    fn strings_are_shown_as_they_are() {
        let message = "README.md [Open](command:workbench.action.files.newUntitledFile \"Open README\") [Help](https://example.com) <b>text</b>";
        for severity in [Severity::Info, Severity::Error, Severity::Warning] {
            let item =
                Item::create(Notification::new(severity, message), &Filters::default()).unwrap();
            assert_eq!(item.message.raw, message);
            assert_eq!(item.message.nodes, [text(message)]);
        }
    }

    #[test]
    fn links_made_by_the_caller_are_kept_and_text_like_a_link_is_not_read() {
        let filename = "[Open](command:unexpected)";
        let details = Link {
            label: filename.to_owned(),
            href: "command:showLogs?%5B%22file%22%5D".to_owned(),
            title: Some("Show Logs".to_owned()),
        };
        let message = Text::concat([
            Text::from("Cannot open "),
            Text::from(filename),
            Text::from(". "),
            Text(vec![Node::Link(details.clone())]),
        ]);
        let mut model = Model::default();
        let id = add(&mut model, error(message));
        let item = model.get(id).unwrap();
        assert_eq!(
            item.message.raw,
            format!("Cannot open {filename}. {filename}")
        );
        assert_eq!(
            item.message.nodes,
            [
                text(&format!("Cannot open {filename}. ")),
                Node::Link(details)
            ]
        );
    }

    #[test]
    fn plain_text_in_place_of_a_link_with_the_same_label_changes_the_message() {
        let mut model = Model::default();
        let id = add(
            &mut model,
            info(Text::link("Details", "command:showDetails")),
        );
        model.take_changes();
        model.update_message(id, "Details");
        model.update_message(id, "Details");
        assert_eq!(model.get(id).unwrap().message.nodes, [text("Details")]);
        assert_eq!(
            kinds(&mut model),
            [ChangeKind::Content(ContentChange::Message)]
        );
    }

    #[test]
    fn a_link_to_somewhere_else_changes_the_message() {
        let mut model = Model::default();
        let id = add(&mut model, info(Text::link("Details", "command:first")));
        model.take_changes();
        model.update_message(id, Text::link("Details", "command:second"));
        model.update_message(id, Text::link("Details", "command:second"));
        assert_eq!(
            model.get(id).unwrap().message.nodes,
            [link("Details", "command:second")]
        );
        assert_eq!(
            kinds(&mut model),
            [ChangeKind::Content(ContentChange::Message)]
        );
    }

    #[test]
    fn text_and_links_with_the_same_label_are_not_the_same() {
        let literal = Item::create(info("Details"), &Filters::default()).unwrap();
        let first = Item::create(
            info(Text::link("Details", "command:first")),
            &Filters::default(),
        )
        .unwrap();
        let duplicate = Item::create(
            info(Text::link("Details", "command:first")),
            &Filters::default(),
        )
        .unwrap();
        let second = Item::create(
            info(Text::link("Details", "command:second")),
            &Filters::default(),
        )
        .unwrap();
        assert!(!literal.equals(&first));
        assert!(!first.equals(&second));
        assert!(first.equals(&duplicate));
    }

    #[test]
    fn a_message_is_one_line_of_at_most_1000_characters_and_keeps_its_text() {
        let message = format!("  line one\r\nline two\rline three\n{}", "x".repeat(1000));
        let item = Item::create(info(message.as_str()), &Filters::default()).unwrap();
        let shown: String = message.chars().take(1000).collect();
        let shown = shown.replace("\r\n", " ").replace(['\r', '\n'], " ");
        assert_eq!(item.message.raw, message);
        assert_eq!(
            item.message.to_string(),
            format!("{}...", shown.trim_start())
        );
    }

    #[test]
    fn a_long_message_cuts_a_links_label_and_keeps_where_it_goes() {
        let href = format!("command:showLogs?{}", "x".repeat(1100));
        let message = Text::concat([Text::from("x".repeat(999)), Text::link("Details", &href)]);
        let item = Item::create(info(message), &Filters::default()).unwrap();
        assert_eq!(
            item.message.nodes,
            [text(&"x".repeat(999)), link("D", &href), text("...")]
        );
    }

    #[test]
    fn items() {
        let filters = Filters::default();
        let create = |notification| Item::create(notification, &filters).unwrap();
        // Without a message there is nothing to show.
        assert!(Item::create(error(""), &filters).is_none());

        // The same.
        let item1 = create(error("Error Message"));
        let item2 = create(error("Error Message"));
        let item3 = create(info("Info Message"));
        let item4 = create(error("Error Message").with_source(Source::label("Source")));
        let item5 = create(error("Error Message").with_actions(Actions::primary(vec![noop()])));
        let item6 = create(
            error("Error Message")
                .with_actions(Actions::primary(vec![noop()]))
                .with_progress(ProgressStart::Infinite),
        );
        for item in [&item1, &item2, &item3, &item4, &item5] {
            assert!(item.equals(item));
        }
        assert!(item1.equals(&item2));
        assert!(!item1.equals(&item3));
        assert!(!item1.equals(&item4));
        assert!(!item1.equals(&item5));
        let same1 = create(info("Info Message").with_id("same"));
        let same2 = create(error("Error Message").with_id("same"));
        assert!(same1.equals(&same2));
        assert!(!same1.equals(&item3));

        // Progress.
        assert!(!item1.has_progress());
        assert!(!item1.has_active_progress());
        assert!(item6.has_progress());
        assert!(item6.has_active_progress());

        // With buttons it shows them, and does not collapse.
        assert!(!item5.can_collapse());
        assert!(item5.expanded());
    }

    #[test]
    fn what_changes_in_an_item() {
        let mut model = Model::default();
        let id = add(&mut model, error("Error Message"));
        model.take_changes();

        // Expanded and collapsed once each.
        model.expand(id);
        model.expand(id);
        model.collapse(id);
        model.collapse(id);
        assert_eq!(
            kinds(&mut model),
            [ChangeKind::ExpandCollapse, ChangeKind::ExpandCollapse]
        );

        model.start_progress(id, ProgressStart::Infinite);
        model.progress_done(id);
        assert_eq!(
            kinds(&mut model),
            [
                ChangeKind::Content(ContentChange::Progress {
                    active_changed: true
                }),
                ChangeKind::Content(ContentChange::Progress {
                    active_changed: true
                })
            ]
        );

        model.update_message(id, "message update");
        model.update_severity(id, Severity::Warning);
        model.update_actions(
            id,
            Actions::primary(vec![Action::new("id2", "label", |_, _| {})]),
        );
        assert_eq!(
            kinds(&mut model),
            [
                ChangeKind::Content(ContentChange::Message),
                ChangeKind::Content(ContentChange::Severity),
                ChangeKind::Content(ContentChange::Actions)
            ]
        );

        // Visibility is not a change of the list: it says whether it changed.
        assert!(model.update_visibility(id, true));
        assert!(model.update_visibility(id, false));
        assert!(!model.update_visibility(id, false));

        model.close(id);
        assert_eq!(kinds(&mut model), [ChangeKind::Remove]);
        assert!(model.get(id).is_none());
    }

    #[test]
    fn do_not_disturb_silences_what_is_not_an_error() {
        let off = Filters::default();
        let global = Filters {
            global: Filter::Error,
            sources: Default::default(),
        };
        let priority =
            |notification, filters: &Filters| Item::create(notification, filters).unwrap().priority;
        assert_eq!(priority(error("Error Message"), &off), Priority::Default);
        assert_eq!(priority(error("Error Message"), &global), Priority::Default);
        assert_eq!(
            priority(warning("Error Message"), &global),
            Priority::Silent
        );

        let mut by_source = Filters::default();
        by_source
            .sources
            .insert("test.source".to_owned(), Filter::Error);
        // A source by its label alone has no id to be filtered by.
        let labeled = warning("Error Message").with_source(Source::label("test.source"));
        assert_eq!(priority(labeled, &by_source), Priority::Default);
        let named = warning("Error Message").with_source(Source::named("test.source", "foo"));
        assert_eq!(priority(named, &by_source), Priority::Silent);
        let other = warning("Error Message").with_source(Source::named("test.source2", "foo"));
        assert_eq!(priority(other, &by_source), Priority::Default);
    }

    #[test]
    fn progress_is_active_from_its_start_until_it_is_done() {
        let mut model = Model::default();
        let id = add(&mut model, info("Progress"));
        model.take_changes();
        let state = |model: &mut Model| {
            let active_changed =
                model
                    .take_changes()
                    .into_iter()
                    .find_map(|change| match change.kind {
                        ChangeKind::Content(ContentChange::Progress { active_changed }) => {
                            Some(active_changed)
                        }
                        _ => None,
                    });
            let item = model.get(id).unwrap();
            (
                item.has_progress(),
                item.has_active_progress(),
                item.sticky(),
                active_changed,
            )
        };
        assert_eq!(state(&mut model), (false, false, false, None));
        model.start_progress(id, ProgressStart::None);
        assert_eq!(state(&mut model), (true, false, false, None));
        model.progress_infinite(id);
        assert_eq!(state(&mut model), (true, true, true, Some(true)));
        model.progress_total(id, 100);
        assert_eq!(state(&mut model), (true, true, true, Some(false)));
        model.progress_worked(id, 10);
        assert_eq!(state(&mut model), (true, true, true, Some(false)));
        model.progress_done(id);
        assert_eq!(state(&mut model), (true, false, false, Some(true)));
        model.progress_infinite(id);
        assert_eq!(state(&mut model), (true, true, true, Some(true)));
    }

    #[test]
    fn a_notification_with_progress_is_never_replaced() {
        let mut model = Model::default();
        let first = add(&mut model, info("Same message"));
        model.start_progress(first, ProgressStart::Infinite);
        model.progress_done(first);
        let second = add(&mut model, info("Same message"));
        assert_eq!(model.notifications().len(), 2);
        assert!(model.get(first).is_some());
        assert!(model.get(second).is_some());
    }

    #[test]
    fn the_same_message_or_severity_again_is_no_change() {
        let mut model = Model::default();
        let id = add(&mut model, error("Error Message"));
        model.take_changes();
        model.update_message(id, "Error Message");
        model.update_severity(id, Severity::Error);
        assert!(model.take_changes().is_empty());
    }

    #[test]
    fn the_model_adds_replaces_and_removes() {
        let mut model = Model::default();
        let last = |model: &mut Model| model.take_changes().pop().unwrap();

        let item1 = add(
            &mut model,
            error("Error Message").with_actions(Actions::primary(vec![noop()])),
        );
        let change = last(&mut model);
        assert_eq!((change.index, change.kind), (0, ChangeKind::Add));
        assert_eq!(model.get(change.item).unwrap().severity, Severity::Error);
        assert_eq!(
            model.get(change.item).unwrap().message.to_string(),
            "Error Message"
        );

        model.update_message(item1, "Different Error Message");
        assert_eq!(
            last(&mut model).kind,
            ChangeKind::Content(ContentChange::Message)
        );
        model.update_severity(item1, Severity::Warning);
        assert_eq!(
            last(&mut model).kind,
            ChangeKind::Content(ContentChange::Severity)
        );
        model.update_actions(item1, Actions::default());
        assert_eq!(
            last(&mut model).kind,
            ChangeKind::Content(ContentChange::Actions)
        );
        model.start_progress(item1, ProgressStart::Infinite);
        assert_eq!(
            last(&mut model).kind,
            ChangeKind::Content(ContentChange::Progress {
                active_changed: true
            })
        );

        let source = Source::label("Some Source");
        let item2 = add(
            &mut model,
            warning("Warning Message").with_source(source.clone()),
        );
        let change = last(&mut model);
        assert_eq!((change.index, change.kind), (0, ChangeKind::Add));
        assert_eq!(change.item, item2);
        let item3 = add(&mut model, info("Info Message"));
        let change = last(&mut model);
        assert_eq!(
            (change.index, change.kind, change.item),
            (0, ChangeKind::Add, item3)
        );
        assert_eq!(model.notifications().len(), 3);

        // The oldest is last.
        model.close(item1);
        let change = last(&mut model);
        assert_eq!(
            (change.index, change.kind, change.item),
            (2, ChangeKind::Remove, item1)
        );
        assert_eq!(model.notifications().len(), 2);

        // The same again takes the place of the first: the first goes, the new one comes first.
        let duplicate = add(&mut model, warning("Warning Message").with_source(source));
        let changes = model.take_changes();
        assert_eq!(model.notifications().len(), 2);
        assert_eq!(
            changes
                .iter()
                .map(|change| (change.index, change.kind, change.item))
                .collect::<Vec<_>>(),
            [
                (1, ChangeKind::Remove, item2),
                (0, ChangeKind::Add, duplicate)
            ]
        );

        // Closing the one it replaced closes it.
        model.close(item2);
        let change = last(&mut model);
        assert_eq!(
            (change.index, change.kind, change.item),
            (0, ChangeKind::Remove, duplicate)
        );
        assert_eq!(model.notifications().len(), 1);

        model.expand(model.notifications()[0].id);
        let change = last(&mut model);
        assert_eq!(
            (change.index, change.kind, change.item),
            (0, ChangeKind::ExpandCollapse, item3)
        );
    }
}
