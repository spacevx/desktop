mod add_existing_repository;
mod add_worktree;
mod app_error;
mod branches;
mod clone_repository;
mod commit_operation;
mod commit_operation_text;
mod commit_progress;
mod confirm_commit_filtered_changes;
mod create_repository;
mod credentials;
mod custom_integration_form;
mod delete_worktree;
mod delete_worktree_failed;
mod discard_changes;
mod discard_selection;
mod hook_failed;
mod hooks_popup;
mod install_git;
mod integration_errors;
mod integration_popup;
mod open_with_external_editor;
pub(crate) mod parts;
mod remove_repository;
mod rename_worktree;
mod stash;
mod stash_and_switch_branch;
mod stash_popup;
mod worktree_popup;

use std::rc::Rc;

use desktop_kit::{Dialog, DialogHandle, DialogPresence};
use desktop_state::{AppState, Popup};
use gpui_kit::{App, ClickEvent, Context, SharedString, Window};

pub(crate) use self::{
    add_existing_repository::AddExistingRepositoryDialog,
    app_error::AppErrorDialog,
    branches::{BranchDialogs, CreateBranchDialog, CreateBranchPurpose},
    clone_repository::CloneRepositoryDialog,
    commit_operation::CommitOperationDialog,
    confirm_commit_filtered_changes::ConfirmCommitFilteredChangesDialog,
    create_repository::CreateRepositoryDialog,
    credentials::CredentialPopupView,
    custom_integration_form::{CustomIntegrationEvent, CustomIntegrationForm},
    hooks_popup::HooksPopup,
    integration_popup::IntegrationPopupView,
    remove_repository::RemoveRepositoryDialog,
    stash_popup::StashPopup,
    worktree_popup::WorktreePopupView,
};

pub(crate) struct DialogShell {
    popup: Rc<Popup>,
    handle: DialogHandle,
    presence: DialogPresence,
}

impl DialogShell {
    pub(crate) fn new(popup: Popup, cx: &mut App) -> Self {
        Self {
            popup: Rc::new(popup),
            handle: DialogHandle::new(cx),
            presence: DialogPresence::Open,
        }
    }

    pub(crate) fn dismiss(&self, cx: &mut App) {
        dismiss_popup(&self.popup, cx);
    }

    pub(crate) fn dismissal(&self) -> impl Fn(&mut Window, &mut App) + Clone + 'static {
        let popup = Rc::clone(&self.popup);
        move |_window, cx| dismiss_popup(&popup, cx)
    }

    pub(crate) fn cancellation(&self) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
        let popup = Rc::clone(&self.popup);
        move |_event, _window, cx| dismiss_popup(&popup, cx)
    }

    pub(crate) fn dialog(&self, id: &'static str, title: impl Into<SharedString>) -> Dialog {
        Dialog::new(id, &self.handle, title)
            .presence(self.presence)
            .on_dismissed(self.dismissal())
    }

    pub(crate) const fn mark_closed(&mut self) {
        self.presence = DialogPresence::Closed;
    }
}

fn dismiss_popup(popup: &Popup, cx: &mut App) {
    AppState::global(cx).update(cx, |state, cx| state.dismiss_popup(popup, cx));
}

pub(crate) trait PopupDialog: Sized + 'static {
    fn shell_mut(&mut self) -> &mut DialogShell;

    fn focus_default(&mut self, window: &mut Window, cx: &mut Context<'_, Self>);
}

pub(crate) fn action<T: 'static>(
    cx: &Context<'_, T>,
    handler: fn(&mut T, &mut Window, &mut Context<'_, T>),
) -> impl Fn(&mut Window, &mut App) + Clone + 'static {
    let entity = cx.weak_entity();
    move |window, cx| {
        entity.update(cx, |this, cx| handler(this, window, cx)).ok();
    }
}
