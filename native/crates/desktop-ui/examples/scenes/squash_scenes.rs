mod pointer;

use std::{cell::Cell, rc::Rc, sync::Arc};

use desktop_models::{CommitContext, CommitSha, MultiCommitOperationProgress, ProgressStep};
use desktop_state::{
    AppState, Banner, DraggedCommits, ForcePushCheck, OperationDetail, OperationPopup, Popup,
    RepositorySection, RepositoryState, RewriteBanner, RewriteKind, SquashPlan, UndoPoint,
};
use gpui_kit::{Context, Entity};

const FIXTURE: &str = "squash-fixture";
const PUSHED: &str = "squash-pushed";
const CONFLICT: &str = "squash-conflict";

type Step = fn(&mut AppState, &Entity<RepositoryState>, &mut Context<'_, AppState>) -> bool;

fn when_loaded(repository: &Entity<RepositoryState>, cx: &mut Context<'_, AppState>, step: Step) {
    let is_done = Rc::new(Cell::new(false));
    cx.observe(repository, move |state, repository, cx| {
        let history = repository.read(cx).history();
        if is_done.get() || !history.has_loaded() || history.commit_shas().is_empty() {
            return;
        }
        if step(state, &repository, cx) {
            is_done.set(true);
        }
    })
    .detach();
}

fn dragged(repository: &RepositoryState, rows: &[usize]) -> Option<DraggedCommits> {
    let history = repository.history();
    let commits = rows
        .iter()
        .map(|row| history.commit_at(*row).map(Arc::clone))
        .collect::<Option<Vec<_>>>()?;
    Some(DraggedCommits { commits })
}

fn squash_plan(repository: &RepositoryState, rows: &[usize], onto: usize) -> Option<SquashPlan> {
    let request = dragged(repository, rows)?.squash_request(onto, repository.history())?;
    let context = CommitContext {
        summary: request.summary.clone(),
        description: Some(request.description.clone()),
        ..CommitContext::default()
    };
    Some(request.plan(context))
}

fn message(
    _: &mut AppState,
    repository: &Entity<RepositoryState>,
    cx: &mut Context<'_, AppState>,
) -> bool {
    let state = repository.read(cx);
    let Some(request) = dragged(state, &[0, 1]).and_then(|d| d.squash_request(2, state.history()))
    else {
        return false;
    };
    repository.update(cx, |repository, cx| repository.request_squash(request, cx));
    true
}

fn squash_rows(
    repository: &Entity<RepositoryState>,
    rows: &[usize],
    onto: usize,
    cx: &mut Context<'_, AppState>,
) -> bool {
    let Some(plan) = squash_plan(repository.read(cx), rows, onto) else {
        return false;
    };
    repository.update(cx, |repository, cx| {
        repository.squash(plan, ForcePushCheck::Ask, cx);
    });
    true
}

fn squash_top(
    _: &mut AppState,
    repository: &Entity<RepositoryState>,
    cx: &mut Context<'_, AppState>,
) -> bool {
    squash_rows(repository, &[0, 1], 2, cx)
}

fn squash_conflict(
    _: &mut AppState,
    repository: &Entity<RepositoryState>,
    cx: &mut Context<'_, AppState>,
) -> bool {
    squash_rows(repository, &[2], 0, cx)
}

fn reorder_rows(
    repository: &Entity<RepositoryState>,
    rows: &[usize],
    insertion: usize,
    cx: &mut Context<'_, AppState>,
) -> bool {
    let state = repository.read(cx);
    let Some(plan) = dragged(state, rows).and_then(|d| d.reorder_plan(insertion, state.history()))
    else {
        return false;
    };
    repository.update(cx, |repository, cx| repository.request_reorder(plan, cx));
    true
}

fn reorder_conflict(
    _: &mut AppState,
    repository: &Entity<RepositoryState>,
    cx: &mut Context<'_, AppState>,
) -> bool {
    reorder_rows(repository, &[0], 3, cx)
}

fn reorder_top(
    _: &mut AppState,
    repository: &Entity<RepositoryState>,
    cx: &mut Context<'_, AppState>,
) -> bool {
    reorder_rows(repository, &[2], 0, cx)
}

fn progress(
    state: &mut AppState,
    repository: &Entity<RepositoryState>,
    cx: &mut Context<'_, AppState>,
) -> bool {
    let Some(plan) = squash_plan(repository.read(cx), &[0, 1], 2) else {
        return false;
    };
    let summary = plan.squash_onto.summary.clone();
    repository.update(cx, |repository, cx| {
        let branch = repository.tip().branch().cloned();
        let detail = OperationDetail::Squash {
            plan: Box::new(plan),
            current_tip: branch.as_ref().map(|branch| branch.tip.clone()),
        };
        repository.initialize_operation(detail, branch, cx);
        let progress = MultiCommitOperationProgress {
            step: ProgressStep {
                value: 0.67,
                ..ProgressStep::default()
            },
            current_commit_summary: summary,
            position: 2,
            total_commit_count: 3,
        };
        repository.set_operation_progress(progress, cx);
    });
    let popup = Popup::Operation(Box::new(OperationPopup::MultiCommitOperation));
    state.show_popup(popup, cx);
    true
}

fn undo_after_squash(
    state: &mut AppState,
    repository: &Entity<RepositoryState>,
    cx: &mut Context<'_, AppState>,
) -> bool {
    let Some(Banner::CommitsRewritten(banner)) = state.banner() else {
        return false;
    };
    let Some(undo) = banner.undo().cloned() else {
        return false;
    };
    repository.update(cx, |repository, cx| repository.undo_rewrite(&undo, cx));
    true
}

fn undo(
    state: &mut AppState,
    repository: &Entity<RepositoryState>,
    cx: &mut Context<'_, AppState>,
) -> bool {
    if !squash_top(state, repository, cx) {
        return false;
    }
    let follow: Step = undo_after_squash;
    when_loaded(repository, cx, follow);
    true
}

fn banner(name: &str) -> Option<Banner> {
    let sha = CommitSha::new("7cd6640e5b6ca8dbfd0b33d0281ebe702127079c").ok()?;
    let undo = |kind| UndoPoint {
        kind,
        sha: sha.clone(),
        branch_name: "main".to_owned(),
        count: 3,
    };
    let banner = match name {
        "squash-banner-squash" => RewriteBanner::Successful(undo(RewriteKind::Squash)),
        "squash-banner-reorder" => RewriteBanner::Successful(undo(RewriteKind::Reorder)),
        "squash-banner-undone" => RewriteBanner::Undone {
            kind: RewriteKind::Squash,
            count: 3,
        },
        _ => return None,
    };
    Some(Banner::CommitsRewritten(banner))
}

fn step_of(name: &str) -> Option<(&'static str, Option<Step>)> {
    let scene: (&'static str, Option<Step>) = match name {
        "squash-history"
        | "squash-banner-squash"
        | "squash-banner-reorder"
        | "squash-banner-undone" => (FIXTURE, None),
        "squash-message" => (FIXTURE, Some(message)),
        "squash-progress" => (FIXTURE, Some(progress)),
        "squash-done" => (FIXTURE, Some(squash_top)),
        "squash-reorder-done" => (FIXTURE, Some(reorder_top)),
        "squash-undo" => (FIXTURE, Some(undo)),
        "squash-drag" => (FIXTURE, Some(pointer::drag_onto_commit)),
        "squash-drag-insertion" => (FIXTURE, Some(pointer::drag_between_commits)),
        "squash-drop-reorder" => (FIXTURE, Some(pointer::drop_between_commits)),
        "squash-drop-squash" => (FIXTURE, Some(pointer::drop_onto_commit)),
        "squash-warn-force-push" => (PUSHED, Some(squash_top)),
        "squash-conflicts" => (CONFLICT, Some(squash_conflict)),
        "squash-reorder-conflicts" => (CONFLICT, Some(reorder_conflict)),
        _ => return None,
    };
    Some(scene)
}

pub(crate) fn apply(name: &str, state: &mut AppState, cx: &mut Context<'_, AppState>) -> bool {
    let Some((repository_name, step)) = step_of(name) else {
        return false;
    };
    crate::select_repository_named(state, repository_name, cx);
    if let Some(banner) = banner(name) {
        state.set_banner(banner, cx);
    }
    let Some(repository) = state.selected_repository().cloned() else {
        return true;
    };
    repository.update(cx, |repository, cx| {
        repository.select_section(RepositorySection::History, cx);
    });
    if let Some(step) = step {
        when_loaded(&repository, cx, step);
    }
    true
}
