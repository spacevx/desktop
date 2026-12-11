use desktop_state::Popup;
use gpui_kit::{AnyElement, App, AppContext, Context, Entity, IntoElement, Window};

use super::{
    discard_changes::{ConfirmDiscardChangesDialog, DiscardChangesRetryDialog},
    discard_selection::ConfirmDiscardSelectionDialog,
    stash::{ConfirmDiscardStashDialog, ConfirmOverwriteStashDialog},
    stash_and_switch_branch::StashAndSwitchBranchDialog,
};
use crate::popups::{PopupLayer, focus_default, mark_closed};

pub(crate) enum StashPopup {
    DiscardChanges(Entity<ConfirmDiscardChangesDialog>),
    DiscardSelection(Entity<ConfirmDiscardSelectionDialog>),
    DiscardRetry(Entity<DiscardChangesRetryDialog>),
    DiscardStash(Entity<ConfirmDiscardStashDialog>),
    OverwriteStash(Entity<ConfirmOverwriteStashDialog>),
    SwitchBranch(Entity<StashAndSwitchBranchDialog>),
    Unsupported,
}

impl StashPopup {
    pub(crate) fn new(popup: Popup, cx: &mut Context<'_, PopupLayer>) -> Self {
        let shown = popup.clone();
        match popup {
            Popup::ConfirmDiscardChanges(request) => Self::DiscardChanges(
                cx.new(|cx| ConfirmDiscardChangesDialog::new(shown, *request, cx)),
            ),
            Popup::ConfirmDiscardSelection(request) => Self::DiscardSelection(
                cx.new(|cx| ConfirmDiscardSelectionDialog::new(shown, *request, cx)),
            ),
            Popup::DiscardChangesRetry { files } => {
                Self::DiscardRetry(cx.new(|cx| DiscardChangesRetryDialog::new(shown, files, cx)))
            }
            Popup::ConfirmDiscardStash { stash } => {
                Self::DiscardStash(cx.new(|cx| ConfirmDiscardStashDialog::new(shown, *stash, cx)))
            }
            Popup::ConfirmOverwriteStash { branch } => Self::OverwriteStash(cx.new(|cx| {
                ConfirmOverwriteStashDialog::new(shown, branch.map(|branch| *branch), cx)
            })),
            Popup::StashAndSwitchBranch { branch } => {
                Self::SwitchBranch(cx.new(|cx| StashAndSwitchBranchDialog::new(shown, *branch, cx)))
            }
            Popup::ConfirmCommitFilteredChanges
            | Popup::AddExistingRepository { .. }
            | Popup::CreateRepository { .. }
            | Popup::CloneRepository { .. }
            | Popup::RemoveRepository { .. }
            | Popup::Error(_)
            | Popup::Commit(_)
            | Popup::CommitProgress(_)
            | Popup::HookFailed(_)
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
            Self::DiscardChanges(view) => view.clone().into_any_element(),
            Self::DiscardSelection(view) => view.clone().into_any_element(),
            Self::DiscardRetry(view) => view.clone().into_any_element(),
            Self::DiscardStash(view) => view.clone().into_any_element(),
            Self::OverwriteStash(view) => view.clone().into_any_element(),
            Self::SwitchBranch(view) => view.clone().into_any_element(),
            Self::Unsupported => gpui_kit::div().into_any_element(),
        }
    }

    pub(crate) fn focus_default(&self, window: &mut Window, cx: &mut App) {
        match self {
            Self::DiscardChanges(view) => focus_default(view, window, cx),
            Self::DiscardSelection(view) => focus_default(view, window, cx),
            Self::DiscardRetry(view) => focus_default(view, window, cx),
            Self::DiscardStash(view) => focus_default(view, window, cx),
            Self::OverwriteStash(view) => focus_default(view, window, cx),
            Self::SwitchBranch(view) => focus_default(view, window, cx),
            Self::Unsupported => {}
        }
    }

    pub(crate) fn mark_closed(&self, cx: &mut App) {
        match self {
            Self::DiscardChanges(view) => mark_closed(view, cx),
            Self::DiscardSelection(view) => mark_closed(view, cx),
            Self::DiscardRetry(view) => mark_closed(view, cx),
            Self::DiscardStash(view) => mark_closed(view, cx),
            Self::OverwriteStash(view) => mark_closed(view, cx),
            Self::SwitchBranch(view) => mark_closed(view, cx),
            Self::Unsupported => {}
        }
    }
}
