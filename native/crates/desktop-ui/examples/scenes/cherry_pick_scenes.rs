use std::{cell::Cell, rc::Rc};

use desktop_models::{
    Branch, CommitOneLine, CommitSha, MultiCommitOperationProgress, ProgressStep,
};
use desktop_state::{
    AppState, Banner, CherryPickBanner, CherryPickRequest, CherryPickRetry, CherryPickTargetOrigin,
    CherryPickUndo, OperationPopup, OperationStep, Popup, RepositoryState, RetryAction, Tip,
    one_line,
};
use gpui_kit::{Context, Entity};

const REPOSITORY: &str = "cherry-pick-fixture";
const CONFLICTED_REPOSITORY: &str = "cherry-pick-conflicted";
const TARGET_BRANCH: &str = "release";
const SAMPLE_SHA: &str = "0123456789abcdef0123456789abcdef01234567";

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

fn newest_commits(repository: &RepositoryState) -> Option<Vec<CommitOneLine>> {
    if !matches!(repository.tip(), Tip::Valid(_)) {
        return None;
    }
    let history = repository.history();
    let newest = history.commit_at(0)?;
    let previous = history.commit_at(1)?;
    Some(vec![one_line(previous), one_line(newest)])
}

fn branch_named(repository: &RepositoryState, name: &str) -> Option<Branch> {
    repository
        .branches()
        .iter()
        .find(|branch| branch.name.as_str() == name)
        .cloned()
}

fn start_flow(
    _: &mut AppState,
    repository: &Entity<RepositoryState>,
    cx: &mut Context<'_, AppState>,
) -> bool {
    let Some(commits) = newest_commits(repository.read(cx)) else {
        return false;
    };
    repository.update(cx, |repository, cx| {
        repository.start_cherry_pick_flow(commits, cx);
    });
    true
}

fn create_branch(
    state: &mut AppState,
    repository: &Entity<RepositoryState>,
    cx: &mut Context<'_, AppState>,
) -> bool {
    if !start_flow(state, repository, cx) {
        return false;
    }
    repository.update(cx, |repository, cx| {
        repository.show_cherry_pick_create_branch("fix/start-up".to_owned(), cx);
    });
    true
}

fn progress(
    state: &mut AppState,
    repository: &Entity<RepositoryState>,
    cx: &mut Context<'_, AppState>,
) -> bool {
    if !start_flow(state, repository, cx) {
        return false;
    }
    let progress = MultiCommitOperationProgress {
        step: ProgressStep {
            value: 0.5,
            ..ProgressStep::default()
        },
        current_commit_summary: "Fix the crash on start-up".to_owned(),
        position: 1,
        total_commit_count: 2,
    };
    repository.update(cx, |repository, cx| {
        repository.set_operation_progress(progress, cx);
        repository.set_operation_step(OperationStep::ShowProgress, cx);
    });
    true
}

fn local_changes(
    state: &mut AppState,
    repository: &Entity<RepositoryState>,
    cx: &mut Context<'_, AppState>,
) -> bool {
    let current = repository.read(cx);
    let (Some(commits), Some(target_branch)) = (
        newest_commits(current),
        branch_named(current, TARGET_BRANCH),
    ) else {
        return false;
    };
    let request = CherryPickRequest {
        commits,
        source_branch: current.tip().branch().cloned(),
    };
    let retry = CherryPickRetry::OntoBranch {
        target_branch,
        request,
    };
    let files = vec!["CHANGELOG.md".to_owned(), "src/start.rs".to_owned()];
    let operation = OperationPopup::LocalChangesOverwritten {
        retry: RetryAction::CherryPick(Box::new(retry)),
        files,
    };
    state.show_popup(Popup::Operation(Box::new(operation)), cx);
    true
}

fn banner(name: &str) -> Option<Banner> {
    let banner = match name {
        "cherry_pick-banner-success" => CherryPickBanner::Successful {
            target_branch_name: TARGET_BRANCH.to_owned(),
            count: 2,
            undo: CommitSha::new(SAMPLE_SHA).ok().map(|undo_sha| {
                Box::new(CherryPickUndo {
                    undo_sha,
                    branch_name: TARGET_BRANCH.to_owned(),
                    target_origin: CherryPickTargetOrigin::Existing,
                    source_branch: None,
                    count: 2,
                })
            }),
        },
        "cherry_pick-banner-undone" => CherryPickBanner::Undone {
            target_branch_name: TARGET_BRANCH.to_owned(),
            count: 2,
        },
        "cherry_pick-banner-conflicts" => CherryPickBanner::ConflictsFound {
            target_branch_name: TARGET_BRANCH.to_owned(),
        },
        _ => return None,
    };
    Some(Banner::CherryPick(banner))
}

fn step_of(name: &str) -> Option<(&'static str, Option<Step>)> {
    let step: Option<Step> = match name {
        "cherry_pick-choose" => Some(start_flow),
        "cherry_pick-create-branch" => Some(create_branch),
        "cherry_pick-progress" => Some(progress),
        "cherry_pick-local-changes" => Some(local_changes),
        "cherry_pick-banner-success"
        | "cherry_pick-banner-undone"
        | "cherry_pick-banner-conflicts" => None,
        "cherry_pick-conflicts" => return Some((CONFLICTED_REPOSITORY, None)),
        _ => return None,
    };
    Some((REPOSITORY, step))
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
    if let Some((repository, step)) = repository.zip(step) {
        once_loaded(&repository, cx, step);
    }
    true
}
