use desktop_kit::fuzzy_match;
use desktop_state::{
    AppState, CommitForm, FilteredCommitConfirmation, FilteredFiles, PathMatch, Popup,
    RepositoryState, UnknownCoAuthorsRequest, UnknownCoAuthorsTarget, filter_files,
    is_committing_hidden_file,
};
use gpui_kit::{App, Entity};

use crate::multi_commit_operation::{CommitCheck, confirm_conflicted_commit};

fn path_match(query: &str, path: &str) -> Option<PathMatch> {
    fuzzy_match(query, path).map(|found| PathMatch {
        score: found.score,
        ranges: found.ranges,
    })
}

pub(super) fn filtered_files(repository: &RepositoryState, cx: &App) -> FilteredFiles {
    let visibility = AppState::global(cx).read(cx).changes_filter_visibility();
    filter_files(
        repository.changes().working_directory().files(),
        repository.file_list_filter(),
        visibility,
        path_match,
    )
}

pub(super) fn is_hiding_committed_files(repository: &RepositoryState, cx: &App) -> bool {
    is_committing_hidden_file(
        repository.changes().working_directory().files(),
        &filtered_files(repository, cx),
        repository.file_list_filter(),
    )
}

pub(super) fn request_commit(repository: &Entity<RepositoryState>, cx: &mut App) {
    let state = repository.read(cx);
    let usernames = state.unknown_co_authors();
    let is_ready = !state.is_committing() && CommitForm::of(state).context().is_some();
    if usernames.is_empty() || !is_ready {
        continue_commit(repository, cx);
        return;
    }
    let request = UnknownCoAuthorsRequest {
        usernames,
        target: UnknownCoAuthorsTarget::Changes,
    };
    AppState::global(cx).update(cx, |app_state, cx| {
        app_state.show_popup(Popup::UnknownCoAuthors(Box::new(request)), cx);
    });
}

pub(crate) fn continue_commit(repository: &Entity<RepositoryState>, cx: &mut App) {
    let app_state = AppState::global(cx);
    let confirmation = app_state.read(cx).filtered_commit_confirmation();
    let state = repository.read(cx);
    let should_confirm = confirmation == FilteredCommitConfirmation::Ask
        && !state.is_committing()
        && CommitForm::of(state).context().is_some()
        && is_hiding_committed_files(state, cx);
    if should_confirm {
        app_state.update(cx, |app_state, cx| {
            app_state.show_popup(Popup::ConfirmCommitFilteredChanges, cx);
        });
    } else {
        commit_included_files(repository, cx);
    }
}

pub(crate) fn commit_included_files(repository: &Entity<RepositoryState>, cx: &mut App) {
    if confirm_conflicted_commit(repository, cx) == CommitCheck::Proceed {
        commit_now(repository, cx);
    }
}

pub(crate) fn commit_now(repository: &Entity<RepositoryState>, cx: &mut App) {
    repository.update(cx, |repository, cx| {
        if let Some(context) = CommitForm::of(repository).context() {
            let context = repository.with_co_author_trailers(context);
            repository.commit(context, cx);
        }
    });
}
