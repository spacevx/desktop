mod cherry_pick;
mod choose_branch;
mod commit_conflicts_warning;
mod confirm_abort;
mod confirm_force_push;
mod conflicts_dialog;
mod file_list;
mod flow;
mod local_changes_overwritten;
mod progress_dialog;
mod squash_message;
mod warn_force_push;

use desktop_kit::Availability;
use desktop_state::{OperationPopup, Popup};
use gpui_kit::{AnyElement, App, AppContext, Context, Entity, IntoElement, Window};

pub(crate) use self::{
    choose_branch::{MergeButton, MergeOption, OptionsPopover},
    commit_conflicts_warning::{CommitCheck, confirm_conflicted_commit},
};
use self::{
    commit_conflicts_warning::CommitConflictsWarningDialog,
    confirm_force_push::ConfirmForcePushDialog, flow::MultiCommitOperationPopup,
    local_changes_overwritten::LocalChangesOverwrittenDialog, squash_message::SquashMessageDialog,
};
use crate::popups::{PopupLayer, focus_default, mark_closed};

const fn availability_of(is_enabled: bool) -> Availability {
    if is_enabled {
        Availability::Enabled
    } else {
        Availability::Disabled
    }
}

pub(crate) enum OperationPopupView {
    Flow(Entity<MultiCommitOperationPopup>),
    LocalChangesOverwritten(Entity<LocalChangesOverwrittenDialog>),
    CommitConflictsWarning(Entity<CommitConflictsWarningDialog>),
    ConfirmForcePush(Entity<ConfirmForcePushDialog>),
    SquashMessage(Entity<SquashMessageDialog>),
}

impl OperationPopupView {
    pub(crate) fn new(
        popup: Popup,
        operation: OperationPopup,
        window: &mut Window,
        cx: &mut Context<'_, PopupLayer>,
    ) -> Self {
        match operation {
            OperationPopup::MultiCommitOperation => {
                Self::Flow(cx.new(|cx| MultiCommitOperationPopup::new(popup, window, cx)))
            }
            OperationPopup::LocalChangesOverwritten { retry, files } => {
                Self::LocalChangesOverwritten(
                    cx.new(|cx| LocalChangesOverwrittenDialog::new(popup, retry, files, cx)),
                )
            }
            OperationPopup::CommitConflictsWarning { files } => Self::CommitConflictsWarning(
                cx.new(|cx| CommitConflictsWarningDialog::new(popup, files, cx)),
            ),
            OperationPopup::ConfirmForcePush { upstream_branch } => Self::ConfirmForcePush(
                cx.new(|cx| ConfirmForcePushDialog::new(popup, upstream_branch, cx)),
            ),
            OperationPopup::SquashMessage(request) => Self::SquashMessage(
                cx.new(|cx| SquashMessageDialog::new(popup, *request, window, cx)),
            ),
        }
    }

    pub(crate) fn element(&self) -> AnyElement {
        match self {
            Self::Flow(view) => view.clone().into_any_element(),
            Self::LocalChangesOverwritten(view) => view.clone().into_any_element(),
            Self::CommitConflictsWarning(view) => view.clone().into_any_element(),
            Self::ConfirmForcePush(view) => view.clone().into_any_element(),
            Self::SquashMessage(view) => view.clone().into_any_element(),
        }
    }

    pub(crate) fn focus_default(&self, window: &mut Window, cx: &mut App) {
        match self {
            Self::Flow(view) => view.update(cx, |flow, cx| flow.focus_default(window, cx)),
            Self::LocalChangesOverwritten(view) => focus_default(view, window, cx),
            Self::CommitConflictsWarning(view) => focus_default(view, window, cx),
            Self::ConfirmForcePush(view) => focus_default(view, window, cx),
            Self::SquashMessage(view) => focus_default(view, window, cx),
        }
    }

    pub(crate) fn mark_closed(&self, cx: &mut App) {
        match self {
            Self::Flow(view) => view.update(cx, |flow, cx| flow.mark_closed(cx)),
            Self::LocalChangesOverwritten(view) => mark_closed(view, cx),
            Self::CommitConflictsWarning(view) => mark_closed(view, cx),
            Self::ConfirmForcePush(view) => mark_closed(view, cx),
            Self::SquashMessage(view) => mark_closed(view, cx),
        }
    }
}
