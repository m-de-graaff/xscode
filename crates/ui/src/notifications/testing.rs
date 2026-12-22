//! What tests read of the notifications, and how they press a button.

use gpui::{Entity, VisualTestContext};

use crate::notifications::model::Severity;
use crate::shell::Shell;

/// A notification as the center lists it: newest first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    pub severity: Severity,
    pub message: String,
    pub buttons: Vec<String>,
}

pub fn listed(shell: &Entity<Shell>, cx: &VisualTestContext) -> Vec<Listed> {
    shell.read_with(cx, |shell, cx| {
        let notifications = shell.notifications.read(cx);
        notifications
            .model
            .notifications()
            .iter()
            .map(|item| Listed {
                severity: item.severity,
                message: item.message.raw.clone(),
                buttons: item
                    .actions
                    .primary
                    .iter()
                    .map(|action| action.label.clone())
                    .collect(),
            })
            .collect()
    })
}

/// Presses the button with this label of the newest notification that has one, as a click does.
#[track_caller]
pub fn press(shell: &Entity<Shell>, label: &str, cx: &mut VisualTestContext) {
    let notifications = shell.read_with(cx, |shell, _| shell.notifications.clone());
    notifications.update(cx, |notifications, cx| {
        let (id, index) = notifications
            .model
            .notifications()
            .iter()
            .find_map(|item| {
                let index = item.actions.primary.iter().position(|a| a.label == label)?;
                Some((item.id, index))
            })
            .unwrap_or_else(|| panic!("no notification has a '{label}' button"));
        notifications.run_button(id, index, cx);
    });
    cx.run_until_parked();
}
