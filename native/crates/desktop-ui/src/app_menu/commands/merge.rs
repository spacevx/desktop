use desktop_git::MergeMethod;
use desktop_state::AppState;
use gpui_kit::App;

use super::on;
use crate::actions::{MergeBranch, SquashAndMergeBranch};

fn start_merge(method: MergeMethod, cx: &mut App) {
    let repository = AppState::global(cx).read(cx).selected_repository().cloned();
    if let Some(repository) = repository {
        repository.update(cx, |repository, cx| {
            repository.start_merge_operation(method, None, cx);
        });
    }
}

fn merge_branch(cx: &mut App) {
    start_merge(MergeMethod::MergeCommit, cx);
}

fn squash_and_merge_branch(cx: &mut App) {
    start_merge(MergeMethod::Squash, cx);
}

pub(super) fn register(cx: &mut App) {
    on::<MergeBranch>(cx, merge_branch);
    on::<SquashAndMergeBranch>(cx, squash_and_merge_branch);
}
