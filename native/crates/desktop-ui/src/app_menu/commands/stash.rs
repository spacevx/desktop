use desktop_state::{AppState, DiscardOrigin, OverwriteConfirmation, RepositoryState};
use gpui_kit::{App, Entity};

use super::on;
use crate::actions::{DiscardAllChanges, StashAllChanges, ToggleStashedChanges};

fn selected_repository(cx: &App) -> Option<Entity<RepositoryState>> {
    AppState::global(cx).read(cx).selected_repository().cloned()
}

fn discard_all_changes(cx: &mut App) {
    let Some(repository) = selected_repository(cx) else {
        return;
    };
    let files = repository
        .read(cx)
        .changes()
        .working_directory()
        .files()
        .to_vec();
    AppState::global(cx).update(cx, |state, cx| {
        state.request_discard(&repository, files, DiscardOrigin::SeveralFiles, cx);
    });
}

fn stash_all_changes(cx: &mut App) {
    if let Some(repository) = selected_repository(cx) {
        repository
            .update(cx, |repository, cx| {
                repository.stash_all_changes(OverwriteConfirmation::AskFirst, cx)
            })
            .detach();
    }
}

fn toggle_stashed_changes(cx: &mut App) {
    if let Some(repository) = selected_repository(cx) {
        repository.update(cx, RepositoryState::toggle_stash);
    }
}

pub(super) fn register(cx: &mut App) {
    on::<DiscardAllChanges>(cx, discard_all_changes);
    on::<StashAllChanges>(cx, stash_all_changes);
    on::<ToggleStashedChanges>(cx, toggle_stashed_changes);
}
