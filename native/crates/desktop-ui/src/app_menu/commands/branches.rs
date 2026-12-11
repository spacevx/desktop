use desktop_models::Branch;
use desktop_state::{AppState, BranchPopup, Popup, RepositoryState, Tip};
use gpui_kit::{App, Entity};

use super::on;
use crate::actions::{DeleteBranch, NewBranch, RenameBranch};

fn selected_repository(cx: &App) -> Option<Entity<RepositoryState>> {
    AppState::global(cx).read(cx).selected_repository().cloned()
}

fn current_branch(cx: &App) -> Option<(Entity<RepositoryState>, Branch)> {
    let repository = selected_repository(cx)?;
    let branch = match repository.read(cx).tip() {
        Tip::Valid(branch) => branch.clone(),
        Tip::Unknown | Tip::Unborn { .. } | Tip::Detached { .. } => return None,
    };
    Some((repository, branch))
}

fn show_branch_popup(popup: BranchPopup, cx: &mut App) {
    let popup = Popup::Branches(Box::new(popup));
    AppState::global(cx).update(cx, |state, cx| state.show_popup(popup, cx));
}

fn new_branch(cx: &mut App) {
    if selected_repository(cx).is_some() {
        show_branch_popup(BranchPopup::create_branch(), cx);
    }
}

fn rename_branch(cx: &mut App) {
    if let Some((_, branch)) = current_branch(cx) {
        show_branch_popup(BranchPopup::RenameBranch { branch }, cx);
    }
}

fn delete_branch(cx: &mut App) {
    if let Some((repository, branch)) = current_branch(cx) {
        let remote = repository.read(cx).remote_branch_presence();
        show_branch_popup(BranchPopup::DeleteBranch { branch, remote }, cx);
    }
}

pub(super) fn register(cx: &mut App) {
    on::<NewBranch>(cx, new_branch);
    on::<RenameBranch>(cx, rename_branch);
    on::<DeleteBranch>(cx, delete_branch);
}
