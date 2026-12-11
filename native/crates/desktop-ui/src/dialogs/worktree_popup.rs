use desktop_state::{Popup, WorktreePopup};
use gpui_kit::{AnyElement, App, AppContext, Context, Entity, IntoElement, Window};

use super::{
    add_worktree::AddWorktreeDialog,
    delete_worktree::DeleteWorktreeDialog,
    delete_worktree_failed::{DeleteFailure, DeleteWorktreeFailedDialog},
    rename_worktree::RenameWorktreeDialog,
};
use crate::popups::{PopupLayer, focus_default, mark_closed};

pub(crate) enum WorktreePopupView {
    Add(Entity<AddWorktreeDialog>),
    Rename(Entity<RenameWorktreeDialog>),
    Delete(Entity<DeleteWorktreeDialog>),
    DeleteFailed(Entity<DeleteWorktreeFailedDialog>),
}

impl WorktreePopupView {
    pub(crate) fn new(
        popup: &WorktreePopup,
        window: &mut Window,
        cx: &mut Context<'_, PopupLayer>,
    ) -> Self {
        let shown = Popup::Worktree(Box::new(popup.clone()));
        match popup.clone() {
            WorktreePopup::Add {
                initial_branch_name,
            } => Self::Add(cx.new(|cx| {
                AddWorktreeDialog::new(shown, initial_branch_name.as_deref(), window, cx)
            })),
            WorktreePopup::Rename { path } => {
                Self::Rename(cx.new(|cx| RenameWorktreeDialog::new(shown, path, window, cx)))
            }
            WorktreePopup::Delete { path, options } => {
                Self::Delete(cx.new(|cx| DeleteWorktreeDialog::new(shown, path, options, cx)))
            }
            WorktreePopup::DeleteFailed {
                path,
                options,
                failure,
                original,
            } => {
                let failure = DeleteFailure {
                    path,
                    options,
                    failure,
                    original: original.map(|original| *original),
                };
                Self::DeleteFailed(cx.new(|cx| DeleteWorktreeFailedDialog::new(shown, failure, cx)))
            }
        }
    }

    pub(crate) fn element(&self) -> AnyElement {
        match self {
            Self::Add(view) => view.clone().into_any_element(),
            Self::Rename(view) => view.clone().into_any_element(),
            Self::Delete(view) => view.clone().into_any_element(),
            Self::DeleteFailed(view) => view.clone().into_any_element(),
        }
    }

    pub(crate) fn focus_default(&self, window: &mut Window, cx: &mut App) {
        match self {
            Self::Add(view) => focus_default(view, window, cx),
            Self::Rename(view) => focus_default(view, window, cx),
            Self::Delete(view) => focus_default(view, window, cx),
            Self::DeleteFailed(view) => focus_default(view, window, cx),
        }
    }

    pub(crate) fn mark_closed(&self, cx: &mut App) {
        match self {
            Self::Add(view) => mark_closed(view, cx),
            Self::Rename(view) => mark_closed(view, cx),
            Self::Delete(view) => mark_closed(view, cx),
            Self::DeleteFailed(view) => mark_closed(view, cx),
        }
    }
}
