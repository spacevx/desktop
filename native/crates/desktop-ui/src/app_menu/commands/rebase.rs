use desktop_state::AppState;
use gpui_kit::App;

use super::on;
use crate::actions::RebaseBranch;

fn rebase_branch(cx: &mut App) {
    let repository = AppState::global(cx).read(cx).selected_repository().cloned();
    if let Some(repository) = repository {
        repository.update(cx, |repository, cx| {
            repository.start_rebase_operation(None, cx);
        });
    }
}

pub(super) fn register(cx: &mut App) {
    on::<RebaseBranch>(cx, rebase_branch);
}
