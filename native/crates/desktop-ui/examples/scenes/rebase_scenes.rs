use std::{cell::Cell, rc::Rc};

use desktop_models::{
    Branch, ManualConflictResolution, MultiCommitOperationProgress, ProgressStep,
};
use desktop_state::{
    AppState, Banner, ForcePushBranchState, ForcePushWarning, OperationDetail, OperationPopup,
    OperationStep, Popup, RebasePreview, RepositoryState, Services, Tip, load_rebase_preview,
};
use gpui_kit::{Context, Entity};

const REBASE_REPOSITORY: &str = "rebase-fixture";
const CONFLICTED_REPOSITORY: &str = "rebase-conflicted";
const BASE_BRANCH: &str = "upstream-work";
const CONFLICTED_PATH: &str = "config.toml";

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

fn current_branch(repository: &RepositoryState) -> Option<Branch> {
    match repository.tip() {
        Tip::Valid(branch) => Some(branch.clone()),
        Tip::Unborn { .. } | Tip::Detached { .. } | Tip::Unknown => None,
    }
}

fn choose(
    repository: &Entity<RepositoryState>,
    name: &str,
    cx: &mut Context<'_, AppState>,
) -> bool {
    let Some(branch) = branch_named(repository.read(cx), name) else {
        return false;
    };
    repository.update(cx, |repository, cx| {
        repository.start_rebase_operation(Some(branch), cx);
    });
    true
}

fn choose_clean(
    _: &mut AppState,
    repository: &Entity<RepositoryState>,
    cx: &mut Context<'_, AppState>,
) -> bool {
    choose(repository, BASE_BRANCH, cx)
}

fn choose_up_to_date(
    _: &mut AppState,
    repository: &Entity<RepositoryState>,
    cx: &mut Context<'_, AppState>,
) -> bool {
    choose(repository, "already-based", cx)
}

fn choose_fast_forward(
    _: &mut AppState,
    repository: &Entity<RepositoryState>,
    cx: &mut Context<'_, AppState>,
) -> bool {
    choose(repository, "ahead-of-main", cx)
}

fn choose_unrelated(
    _: &mut AppState,
    repository: &Entity<RepositoryState>,
    cx: &mut Context<'_, AppState>,
) -> bool {
    choose(repository, "unrelated", cx)
}

fn start(
    repository: &Entity<RepositoryState>,
    base: &str,
    warning: ForcePushWarning,
    cx: &mut Context<'_, AppState>,
) -> bool {
    let state = repository.read(cx);
    let (Some(base), Some(target)) = (branch_named(state, base), current_branch(state)) else {
        return false;
    };
    let git = Services::get(cx).git;
    let path = state.repository().clone();
    let repository = repository.clone();
    cx.spawn(async move |_, cx| {
        let preview = load_rebase_preview(&git, &path, &base, &target).await;
        let commits = match preview {
            RebasePreview::Clean { commits_ahead, .. } => commits_ahead,
            RebasePreview::Loading | RebasePreview::Invalid => Vec::new(),
        };
        repository.update(cx, |repository, cx| {
            repository.start_rebase(base, commits, warning, cx);
        });
    })
    .detach();
    true
}

fn operation_popup() -> Popup {
    Popup::Operation(Box::new(OperationPopup::MultiCommitOperation))
}

fn warn_force_push(
    state: &mut AppState,
    repository: &Entity<RepositoryState>,
    cx: &mut Context<'_, AppState>,
) -> bool {
    let is_started = start(
        repository,
        BASE_BRANCH,
        ForcePushWarning::WhenRewritingRemoteCommits,
        cx,
    );
    if is_started {
        state.show_popup(operation_popup(), cx);
    }
    is_started
}

fn run_onto(
    base: &str,
    state: &mut AppState,
    repository: &Entity<RepositoryState>,
    cx: &mut Context<'_, AppState>,
) -> bool {
    let is_started = start(repository, base, ForcePushWarning::Skipped, cx);
    if is_started {
        state.show_popup(operation_popup(), cx);
    }
    is_started
}

fn run_rebase(
    state: &mut AppState,
    repository: &Entity<RepositoryState>,
    cx: &mut Context<'_, AppState>,
) -> bool {
    run_onto(BASE_BRANCH, state, repository, cx)
}

fn run_into_conflicts(
    state: &mut AppState,
    repository: &Entity<RepositoryState>,
    cx: &mut Context<'_, AppState>,
) -> bool {
    run_onto("conflicting-work", state, repository, cx)
}

fn confirm_force_push(
    state: &mut AppState,
    repository: &Entity<RepositoryState>,
    cx: &mut Context<'_, AppState>,
) -> bool {
    let is_recommended =
        repository.read(cx).force_push_branch_state() == ForcePushBranchState::Recommended;
    if is_recommended {
        state.confirm_or_force_push(repository, cx);
    }
    is_recommended
}

fn progress(
    state: &mut AppState,
    repository: &Entity<RepositoryState>,
    cx: &mut Context<'_, AppState>,
) -> bool {
    let read = repository.read(cx);
    let (Some(base), Some(target)) = (branch_named(read, BASE_BRANCH), current_branch(read)) else {
        return false;
    };
    let detail = OperationDetail::Rebase {
        source_branch: Some(base.clone()),
        commits: Vec::new(),
        current_tip: Some(base.tip),
    };
    let progress = MultiCommitOperationProgress {
        step: ProgressStep {
            value: 0.5,
            title: None,
            description: None,
        },
        current_commit_summary: "Describe the rebase support".to_owned(),
        position: 1,
        total_commit_count: 2,
    };
    repository.update(cx, |repository, cx| {
        repository.initialize_operation(detail, Some(target), cx);
        repository.set_operation_progress(progress, cx);
    });
    state.show_popup(operation_popup(), cx);
    true
}

fn is_showing_conflicts(repository: &RepositoryState) -> bool {
    repository
        .multi_commit_operation()
        .is_some_and(|operation| match &operation.step {
            OperationStep::ShowConflicts(_) => true,
            OperationStep::ChooseBranch(_)
            | OperationStep::CreateBranch(_)
            | OperationStep::WarnForcePush
            | OperationStep::ShowProgress
            | OperationStep::HideConflicts(_)
            | OperationStep::ConfirmAbort(_) => false,
        })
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
    _: &mut AppState,
    repository: &Entity<RepositoryState>,
    cx: &mut Context<'_, AppState>,
) -> bool {
    if !is_showing_conflicts(repository.read(cx)) {
        return false;
    }
    repository.update(cx, |repository, cx| {
        repository.set_manual_resolution(
            CONFLICTED_PATH,
            Some(ManualConflictResolution::Theirs),
            cx,
        );
        repository.request_abort(cx);
    });
    true
}

fn continue_with_theirs(
    _: &mut AppState,
    repository: &Entity<RepositoryState>,
    cx: &mut Context<'_, AppState>,
) -> bool {
    if !is_showing_conflicts(repository.read(cx)) {
        return false;
    }
    repository.update(cx, |repository, cx| {
        repository.set_manual_resolution(
            CONFLICTED_PATH,
            Some(ManualConflictResolution::Theirs),
            cx,
        );
        repository.continue_operation(cx);
    });
    true
}

fn banner(name: &str) -> Option<Banner> {
    match name {
        "rebase-banner-success" => Some(Banner::SuccessfulRebase {
            target_branch: "main".to_owned(),
            base_branch: Some(BASE_BRANCH.to_owned()),
        }),
        _ => None,
    }
}

fn step_of(name: &str) -> Option<(&'static str, Option<Step>)> {
    let step: Option<Step> = match name {
        "rebase-choose-clean" | "rebase-choose-loading" => Some(choose_clean),
        "rebase-choose-up-to-date" => Some(choose_up_to_date),
        "rebase-choose-fast-forward" => Some(choose_fast_forward),
        "rebase-choose-unrelated" => Some(choose_unrelated),
        "rebase-progress" => Some(progress),
        "rebase-warn-force-push" => Some(warn_force_push),
        "rebase-force-push" => Some(run_rebase),
        "rebase-start-conflicts" => Some(run_into_conflicts),
        "rebase-confirm-force-push" => Some(confirm_force_push),
        "rebase-fixture" | "rebase-banner-success" => None,
        "rebase-conflicts" => return Some((CONFLICTED_REPOSITORY, None)),
        "rebase-banner-conflicts" => {
            return Some((CONFLICTED_REPOSITORY, Some(hide_conflicts)));
        }
        "rebase-abort" => return Some((CONFLICTED_REPOSITORY, Some(confirm_abort))),
        "rebase-continue" => return Some((CONFLICTED_REPOSITORY, Some(continue_with_theirs))),
        _ => return None,
    };
    Some((REBASE_REPOSITORY, step))
}

fn chained(name: &str) -> Option<Step> {
    match name {
        "rebase-confirm-force-push" => Some(run_rebase),
        _ => None,
    }
}

pub(crate) fn apply(name: &str, state: &mut AppState, cx: &mut Context<'_, AppState>) -> bool {
    let Some((repository_name, step)) = step_of(name) else {
        return false;
    };
    crate::select_repository_named(state, repository_name, cx);
    if let Some(banner) = banner(name) {
        state.set_banner(banner, cx);
    }
    let repository = state.selected_repository().cloned();
    if let Some(repository) = repository {
        if let Some(first) = chained(name) {
            once_loaded(&repository, cx, first);
        }
        if let Some(step) = step {
            once_loaded(&repository, cx, step);
        }
    }
    true
}
