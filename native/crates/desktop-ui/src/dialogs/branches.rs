mod create_branch;
mod create_tag;
mod delete_branch;
mod delete_tag;
mod ref_name;
mod rename_branch;

use desktop_state::{AppState, BranchPopup, Popup, RepositoryState};
use gpui_kit::{AnyElement, App, AppContext, Context, Entity, IntoElement, Window};

pub(crate) use self::create_branch::{CreateBranchDialog, CreateBranchPurpose};
use self::{
    create_tag::CreateTagDialog,
    delete_branch::{DeleteBranchDialog, DeleteRemoteBranchDialog},
    delete_tag::DeleteTagDialog,
    rename_branch::RenameBranchDialog,
};
use crate::popups::{PopupLayer, focus_default, mark_closed};

pub(crate) enum BranchDialogs {
    Create(Entity<CreateBranchDialog>),
    Rename(Entity<RenameBranchDialog>),
    Delete(Entity<DeleteBranchDialog>),
    DeleteRemote(Entity<DeleteRemoteBranchDialog>),
    CreateTag(Entity<CreateTagDialog>),
    DeleteTag(Entity<DeleteTagDialog>),
}

pub(super) fn selected_repository(cx: &App) -> Option<Entity<RepositoryState>> {
    AppState::global(cx).read(cx).selected_repository().cloned()
}

impl BranchDialogs {
    pub(crate) fn new(
        shown: Popup,
        popup: BranchPopup,
        window: &mut Window,
        cx: &mut Context<'_, PopupLayer>,
    ) -> Self {
        match popup {
            BranchPopup::CreateBranch {
                initial_name,
                target,
            } => Self::Create(
                cx.new(|cx| CreateBranchDialog::new(shown, &initial_name, target, window, cx)),
            ),
            BranchPopup::RenameBranch { branch } => {
                Self::Rename(cx.new(|cx| RenameBranchDialog::new(shown, branch, window, cx)))
            }
            BranchPopup::DeleteBranch { branch, remote } => {
                Self::Delete(cx.new(|cx| DeleteBranchDialog::new(shown, branch, remote, cx)))
            }
            BranchPopup::DeleteRemoteBranch { branch } => {
                Self::DeleteRemote(cx.new(|cx| DeleteRemoteBranchDialog::new(shown, branch, cx)))
            }
            BranchPopup::CreateTag {
                target,
                initial_name,
            } => Self::CreateTag(
                cx.new(|cx| CreateTagDialog::new(shown, target, &initial_name, window, cx)),
            ),
            BranchPopup::DeleteTag { name } => {
                Self::DeleteTag(cx.new(|cx| DeleteTagDialog::new(shown, name, cx)))
            }
        }
    }

    pub(crate) fn element(&self) -> AnyElement {
        match self {
            Self::Create(view) => view.clone().into_any_element(),
            Self::Rename(view) => view.clone().into_any_element(),
            Self::Delete(view) => view.clone().into_any_element(),
            Self::DeleteRemote(view) => view.clone().into_any_element(),
            Self::CreateTag(view) => view.clone().into_any_element(),
            Self::DeleteTag(view) => view.clone().into_any_element(),
        }
    }

    pub(crate) fn focus_default(&self, window: &mut Window, cx: &mut App) {
        match self {
            Self::Create(view) => focus_default(view, window, cx),
            Self::Rename(view) => focus_default(view, window, cx),
            Self::Delete(view) => focus_default(view, window, cx),
            Self::DeleteRemote(view) => focus_default(view, window, cx),
            Self::CreateTag(view) => focus_default(view, window, cx),
            Self::DeleteTag(view) => focus_default(view, window, cx),
        }
    }

    pub(crate) fn mark_closed(&self, cx: &mut App) {
        match self {
            Self::Create(view) => mark_closed(view, cx),
            Self::Rename(view) => mark_closed(view, cx),
            Self::Delete(view) => mark_closed(view, cx),
            Self::DeleteRemote(view) => mark_closed(view, cx),
            Self::CreateTag(view) => mark_closed(view, cx),
            Self::DeleteTag(view) => mark_closed(view, cx),
        }
    }
}
