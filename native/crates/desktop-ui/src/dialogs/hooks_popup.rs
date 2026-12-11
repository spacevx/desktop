use desktop_state::Popup;
use gpui_kit::{AnyElement, App, AppContext, Context, Entity, IntoElement, Window};

use super::{commit_progress::CommitProgressDialog, hook_failed::HookFailedDialog};
use crate::popups::{PopupLayer, focus_default, mark_closed};

pub(crate) enum HooksPopup {
    CommitProgress(Entity<CommitProgressDialog>),
    HookFailed(Entity<HookFailedDialog>),
    Unsupported,
}

impl HooksPopup {
    pub(crate) fn new(popup: Popup, cx: &mut Context<'_, PopupLayer>) -> Self {
        let shown = popup.clone();
        match popup {
            Popup::CommitProgress(output) => {
                Self::CommitProgress(cx.new(|cx| CommitProgressDialog::new(shown, &output, cx)))
            }
            Popup::HookFailed(request) => {
                Self::HookFailed(cx.new(|cx| HookFailedDialog::new(shown, *request, cx)))
            }
            Popup::AddExistingRepository { .. }
            | Popup::CreateRepository { .. }
            | Popup::CloneRepository { .. }
            | Popup::RemoveRepository { .. }
            | Popup::Error(_)
            | Popup::ConfirmCommitFilteredChanges
            | Popup::ConfirmDiscardChanges(_)
            | Popup::ConfirmDiscardSelection(_)
            | Popup::DiscardChangesRetry { .. }
            | Popup::ConfirmDiscardStash { .. }
            | Popup::ConfirmOverwriteStash { .. }
            | Popup::StashAndSwitchBranch { .. }
            | Popup::Commit(_)
            | Popup::Worktree(_)
            | Popup::Branches(_)
            | Popup::Operation(_)
            | Popup::UnknownCoAuthors(_)
            | Popup::Integration(_)
            | Popup::Credentials(_)
            | Popup::SignIn
            | Popup::Preferences(_) => Self::Unsupported,
        }
    }

    pub(crate) fn element(&self) -> AnyElement {
        match self {
            Self::CommitProgress(view) => view.clone().into_any_element(),
            Self::HookFailed(view) => view.clone().into_any_element(),
            Self::Unsupported => gpui_kit::div().into_any_element(),
        }
    }

    pub(crate) fn focus_default(&self, window: &mut Window, cx: &mut App) {
        match self {
            Self::CommitProgress(view) => focus_default(view, window, cx),
            Self::HookFailed(view) => focus_default(view, window, cx),
            Self::Unsupported => {}
        }
    }

    pub(crate) fn mark_closed(&self, cx: &mut App) {
        match self {
            Self::CommitProgress(view) => mark_closed(view, cx),
            Self::HookFailed(view) => mark_closed(view, cx),
            Self::Unsupported => {}
        }
    }
}
