use std::{cell::Cell, rc::Rc};

use desktop_git::MergeMethod;
use desktop_models::{
    AppFileStatus, AppFileStatusDetail, Branch, ConflictedFileStatus, DiffSelection,
    InitialSelection, ManualConflictResolution, UnmergedEntry, UnmergedEntrySummary,
    WorkingDirectoryFileChange,
};
use desktop_state::{
    AppState, Banner, OperationPopup, OperationStep, Popup, RepositoryState, RetryAction, Tip,
};
use gpui_kit::{Context, Entity};

const MERGE_REPOSITORY: &str = "merge-fixture";
const CONFLICTED_REPOSITORY: &str = "merge-conflicted";
const MANUAL_FILE: &str = "docs/guide.md";
const CONFLICTED_PATHS: [&str; 3] = ["config.toml", MANUAL_FILE, "src/main.rs"];

type Step = fn(&mut AppState, &Entity<RepositoryState>, &mut Context<'_, AppState>) -> bool;

fn once_loaded(repository: &Entity<RepositoryState>, cx: &mut Context<'_, AppState>, step: Step) {
    let is_done = Rc::new(Cell::new(false));
    cx.observe(repository, move |state, repository, cx| {
        if !is_done.get() && step(state, &repository, cx) {
            is_done.set(true);
        }
    })
    .detach();
}

fn branch_named(repository: &RepositoryState, name: &str) -> Option<Branch> {
    let is_ready = matches!(repository.tip(), Tip::Valid(_));
    repository
        .branches()
        .iter()
        .find(|branch| is_ready && branch.name.as_str() == name)
        .cloned()
}

fn choose(
    repository: &Entity<RepositoryState>,
    name: &str,
    method: MergeMethod,
    cx: &mut Context<'_, AppState>,
) -> bool {
    let Some(branch) = branch_named(repository.read(cx), name) else {
        return false;
    };
    repository.update(cx, |repository, cx| {
        repository.start_merge_operation(method, Some(branch), cx);
    });
    true
}

fn choose_clean(
    _: &mut AppState,
    repository: &Entity<RepositoryState>,
    cx: &mut Context<'_, AppState>,
) -> bool {
    choose(repository, "feature/clean", MergeMethod::MergeCommit, cx)
}

fn choose_conflicts(
    _: &mut AppState,
    repository: &Entity<RepositoryState>,
    cx: &mut Context<'_, AppState>,
) -> bool {
    choose(repository, "feature/conflict", MergeMethod::MergeCommit, cx)
}

fn choose_up_to_date(
    _: &mut AppState,
    repository: &Entity<RepositoryState>,
    cx: &mut Context<'_, AppState>,
) -> bool {
    choose(repository, "already-merged", MergeMethod::MergeCommit, cx)
}

fn choose_unrelated(
    _: &mut AppState,
    repository: &Entity<RepositoryState>,
    cx: &mut Context<'_, AppState>,
) -> bool {
    choose(repository, "unrelated", MergeMethod::Squash, cx)
}

fn is_showing_conflicts(repository: &RepositoryState) -> bool {
    repository
        .multi_commit_operation()
        .is_some_and(|operation| match &operation.step {
            OperationStep::ShowConflicts(step) => step.their_branch.is_some(),
            OperationStep::ChooseBranch(_)
            | OperationStep::CreateBranch(_)
            | OperationStep::WarnForcePush
            | OperationStep::ShowProgress
            | OperationStep::HideConflicts(_)
            | OperationStep::ConfirmAbort(_) => false,
        })
}

fn resolve_manual_file(
    _: &mut AppState,
    repository: &Entity<RepositoryState>,
    cx: &mut Context<'_, AppState>,
) -> bool {
    if !is_showing_conflicts(repository.read(cx)) {
        return false;
    }
    repository.update(cx, |repository, cx| {
        repository.set_manual_resolution(MANUAL_FILE, Some(ManualConflictResolution::Theirs), cx);
    });
    true
}

fn hide_conflicts(
    _: &mut AppState,
    repository: &Entity<RepositoryState>,
    cx: &mut Context<'_, AppState>,
) -> bool {
    if !is_showing_conflicts(repository.read(cx)) {
        return false;
    }
    repository.update(cx, RepositoryState::hide_conflicts);
    true
}

fn confirm_abort(
    state: &mut AppState,
    repository: &Entity<RepositoryState>,
    cx: &mut Context<'_, AppState>,
) -> bool {
    if !resolve_manual_file(state, repository, cx) {
        return false;
    }
    repository.update(cx, RepositoryState::request_abort);
    true
}

fn continue_with_ours(
    _: &mut AppState,
    repository: &Entity<RepositoryState>,
    cx: &mut Context<'_, AppState>,
) -> bool {
    if !is_showing_conflicts(repository.read(cx)) {
        return false;
    }
    repository.update(cx, |repository, cx| {
        for path in CONFLICTED_PATHS {
            repository.set_manual_resolution(path, Some(ManualConflictResolution::Ours), cx);
        }
        repository.continue_operation(cx);
    });
    true
}

fn conflicted_file(path: &str) -> WorkingDirectoryFileChange {
    let status = ConflictedFileStatus::WithMarkers {
        entry: UnmergedEntry::new(UnmergedEntrySummary::BothModified, None),
        conflict_marker_count: 6,
    };
    WorkingDirectoryFileChange::new(
        path.to_owned(),
        AppFileStatus::new(AppFileStatusDetail::Conflicted(status)),
        DiffSelection::from_initial_selection(InitialSelection::All),
    )
}

fn popup(name: &str) -> Option<Popup> {
    let operation = match name {
        "merge-commit-warning" => OperationPopup::CommitConflictsWarning {
            files: vec![
                conflicted_file("config.toml"),
                conflicted_file("src/main.rs"),
            ],
        },
        _ => return None,
    };
    Some(Popup::Operation(Box::new(operation)))
}

fn local_changes(
    state: &mut AppState,
    repository: &Entity<RepositoryState>,
    cx: &mut Context<'_, AppState>,
) -> bool {
    let Some(branch) = branch_named(repository.read(cx), "feature/clean") else {
        return false;
    };
    let retry = RetryAction::Merge {
        their_branch: Box::new(branch),
        method: MergeMethod::MergeCommit,
    };
    let files = vec!["config.toml".to_owned(), "src/main.rs".to_owned()];
    let operation = OperationPopup::LocalChangesOverwritten { retry, files };
    state.show_popup(Popup::Operation(Box::new(operation)), cx);
    true
}

fn conflicts_banner(
    state: &mut AppState,
    repository: &Entity<RepositoryState>,
    cx: &mut Context<'_, AppState>,
) -> bool {
    if !repository.read(cx).has_loaded() {
        return false;
    }
    let banner = Banner::MergeConflictsFound {
        our_branch: "main".to_owned(),
    };
    state.set_banner(banner, cx);
    true
}

fn banner(name: &str) -> Option<Banner> {
    match name {
        "merge-banner-success" => Some(Banner::SuccessfulMerge {
            our_branch: "main".to_owned(),
            their_branch: Some("feature/clean".to_owned()),
        }),
        "merge-banner-up-to-date" => Some(Banner::BranchAlreadyUpToDate {
            our_branch: "main".to_owned(),
            their_branch: Some("already-merged".to_owned()),
        }),
        _ => None,
    }
}

fn step_of(name: &str) -> Option<(&'static str, Option<Step>)> {
    let step: Option<Step> = match name {
        "merge-choose-clean" => Some(choose_clean),
        "merge-choose-conflicts" => Some(choose_conflicts),
        "merge-choose-up-to-date" => Some(choose_up_to_date),
        "merge-choose-unrelated" => Some(choose_unrelated),
        "merge-local-changes" => Some(local_changes),
        "merge-banner-conflicts" => Some(conflicts_banner),
        "merge-banner-success" | "merge-banner-up-to-date" | "merge-commit-warning" => None,
        "merge-conflicts" => return Some((CONFLICTED_REPOSITORY, None)),
        "merge-conflicts-resolved" => {
            return Some((CONFLICTED_REPOSITORY, Some(resolve_manual_file)));
        }
        "merge-changes" => return Some((CONFLICTED_REPOSITORY, Some(hide_conflicts))),
        "merge-abort" => return Some((CONFLICTED_REPOSITORY, Some(confirm_abort))),
        "merge-continue" => return Some((CONFLICTED_REPOSITORY, Some(continue_with_ours))),
        _ => return None,
    };
    Some((MERGE_REPOSITORY, step))
}

pub(crate) fn apply(name: &str, state: &mut AppState, cx: &mut Context<'_, AppState>) -> bool {
    let Some((repository_name, step)) = step_of(name) else {
        return false;
    };
    crate::select_repository_named(state, repository_name, cx);
    if let Some(banner) = banner(name) {
        state.set_banner(banner, cx);
    }
    if let Some(popup) = popup(name) {
        state.show_popup(popup, cx);
    }
    let repository = state.selected_repository().cloned();
    if let Some((repository, step)) = repository.zip(step) {
        once_loaded(&repository, cx, step);
    }
    true
}
