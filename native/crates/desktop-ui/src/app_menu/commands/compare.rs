use desktop_state::{AppState, RepositoryState};
use gpui_kit::{App, Context, Entity};

use super::on;
use crate::actions::{CompareToBranch, UpdateFromDefaultBranch};

fn selected_repository(cx: &mut App) -> Option<Entity<RepositoryState>> {
    AppState::global(cx).update(cx, |state, cx| {
        if let Some(foldout) = state.foldout() {
            state.close_foldout(foldout, cx);
        }
        state.selected_repository().cloned()
    })
}

fn run(operation: fn(&mut RepositoryState, &mut Context<'_, RepositoryState>), cx: &mut App) {
    if let Some(repository) = selected_repository(cx) {
        repository.update(cx, operation);
    }
}

pub(super) fn register(cx: &mut App) {
    on::<CompareToBranch>(cx, |cx| run(RepositoryState::show_compare_branch_list, cx));
    on::<UpdateFromDefaultBranch>(cx, |cx| {
        run(RepositoryState::update_from_default_branch, cx);
    });
}
