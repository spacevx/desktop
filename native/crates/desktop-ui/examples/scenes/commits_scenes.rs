use std::{cell::Cell, rc::Rc};

use desktop_models::{Commit, CommitOneLine, CommitSha};
use desktop_state::{
    AppState, CommitLocation, CommitPopup, ForcePushOperation, Popup, RepositorySection,
    RepositoryState, WorkingDirectory, one_line,
};
use gpui_kit::{Context, Entity};

const COMMITS_REPOSITORY: &str = "commits-fixture";
const DETACHED_REPOSITORY: &str = "commits-detached";
const FIRST_PUSHED_ROW: usize = 2;
const SECOND_PARENT: &str = "89abcdef0123456789abcdef0123456789abcdef";

#[derive(Clone, Copy)]
enum Action {
    UndoRow,
    History,
    Amend,
    Undo,
    Popup(fn(Commit) -> CommitPopup, usize),
    CheckoutParent,
}

fn undo_warning(commit: Commit) -> CommitPopup {
    CommitPopup::WarnLocalChangesBeforeUndo {
        commit: Box::new(commit),
        working_directory: WorkingDirectory::HasChanges,
    }
}

fn undo_merge_warning(mut commit: Commit) -> CommitPopup {
    if let Ok(parent) = CommitSha::new(SECOND_PARENT) {
        commit.parent_shas.push(parent);
    }
    CommitPopup::WarnLocalChangesBeforeUndo {
        commit: Box::new(commit),
        working_directory: WorkingDirectory::Clean,
    }
}

fn reset_warning(commit: Commit) -> CommitPopup {
    CommitPopup::WarningBeforeReset {
        commit: Box::new(commit),
    }
}

fn checkout_warning(commit: Commit) -> CommitPopup {
    let one_line = CommitOneLine {
        sha: commit.sha,
        summary: commit.summary,
    };
    CommitPopup::ConfirmCheckoutCommit { commit: one_line }
}

fn force_push_warning(commit: Commit) -> CommitPopup {
    CommitPopup::WarnForcePush(ForcePushOperation::Amend(Box::new(commit)))
}

fn scene(name: &str) -> Option<(&'static str, Action)> {
    let found = match name {
        "commits-undo-row" => (COMMITS_REPOSITORY, Action::UndoRow),
        "commits-history" => (COMMITS_REPOSITORY, Action::History),
        "commits-amend" => (COMMITS_REPOSITORY, Action::Amend),
        "commits-undone" => (COMMITS_REPOSITORY, Action::Undo),
        "commits-undo-warning" => (COMMITS_REPOSITORY, Action::Popup(undo_warning, 0)),
        "commits-undo-merge" => (COMMITS_REPOSITORY, Action::Popup(undo_merge_warning, 0)),
        "commits-reset-warning" => (
            COMMITS_REPOSITORY,
            Action::Popup(reset_warning, FIRST_PUSHED_ROW),
        ),
        "commits-checkout-warning" => (COMMITS_REPOSITORY, Action::Popup(checkout_warning, 0)),
        "commits-force-push" => (COMMITS_REPOSITORY, Action::Popup(force_push_warning, 0)),
        "commits-detached" => (DETACHED_REPOSITORY, Action::CheckoutParent),
        _ => return None,
    };
    Some(found)
}

fn head_commit(repository: &RepositoryState, row: usize) -> Option<Commit> {
    let history = repository.history();
    if !history.has_loaded() {
        return None;
    }
    history.commit_at(row).map(|commit| Commit::clone(commit))
}

fn perform(
    action: Action,
    state: &mut AppState,
    repository: &Entity<RepositoryState>,
    cx: &mut Context<'_, AppState>,
) -> bool {
    let row = match action {
        Action::CheckoutParent => 1,
        Action::Popup(_, row) => row,
        Action::UndoRow | Action::History | Action::Amend | Action::Undo => 0,
    };
    let Some(commit) = head_commit(repository.read(cx), row) else {
        return false;
    };
    match action {
        Action::UndoRow => {}
        Action::History => repository.update(cx, |repository, cx| {
            repository.select_section(RepositorySection::History, cx);
        }),
        Action::Amend => {
            state.request_amend_commit(repository, commit, CommitLocation::Local, cx);
        }
        Action::Undo => repository
            .update(cx, |repository, cx| repository.undo_commit(commit, cx))
            .detach(),
        Action::Popup(popup, _) => state.show_popup(Popup::Commit(Box::new(popup(commit))), cx),
        Action::CheckoutParent => repository
            .update(cx, |repository, cx| {
                repository.checkout_commit(one_line(&commit), cx)
            })
            .detach(),
    }
    true
}

pub(crate) fn apply(name: &str, state: &mut AppState, cx: &mut Context<'_, AppState>) -> bool {
    let Some((repository_name, action)) = scene(name) else {
        return false;
    };
    crate::select_repository_named(state, repository_name, cx);
    let Some(repository) = state.selected_repository().cloned() else {
        return true;
    };
    let is_done = Rc::new(Cell::new(false));
    cx.observe(&repository, move |state, repository, cx| {
        if !is_done.get() && perform(action, state, &repository, cx) {
            is_done.set(true);
        }
    })
    .detach();
    true
}
