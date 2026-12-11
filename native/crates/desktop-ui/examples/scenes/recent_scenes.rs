use std::{cell::Cell, rc::Rc};

use desktop_git::MergeMethod;
use desktop_state::{
    AppState, Foldout, Popup, RepositorySection, RepositoryState, Tip, WorktreePopup, one_line,
};
use gpui_kit::{Context, Entity};

const REPOSITORY: &str = "recent-fixture";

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

fn is_ready(repository: &RepositoryState) -> bool {
    matches!(repository.tip(), Tip::Valid(_)) && !repository.recent_branches().is_empty()
}

fn open_foldout(
    state: &mut AppState,
    repository: &Entity<RepositoryState>,
    cx: &mut Context<'_, AppState>,
) -> bool {
    if !is_ready(repository.read(cx)) {
        return false;
    }
    state.show_foldout(Foldout::Branch, cx);
    true
}

fn start_merge(
    _: &mut AppState,
    repository: &Entity<RepositoryState>,
    cx: &mut Context<'_, AppState>,
) -> bool {
    if !is_ready(repository.read(cx)) {
        return false;
    }
    repository.update(cx, |repository, cx| {
        repository.start_merge_operation(MergeMethod::MergeCommit, None, cx);
    });
    true
}

fn start_cherry_pick(
    _: &mut AppState,
    repository: &Entity<RepositoryState>,
    cx: &mut Context<'_, AppState>,
) -> bool {
    let state = repository.read(cx);
    let newest = state.history().commit_at(0).map(|commit| one_line(commit));
    let Some(newest) = newest.filter(|_| is_ready(state)) else {
        return false;
    };
    repository.update(cx, |repository, cx| {
        repository.start_cherry_pick_flow(vec![newest], cx);
    });
    true
}

fn show_compare_list(
    _: &mut AppState,
    repository: &Entity<RepositoryState>,
    cx: &mut Context<'_, AppState>,
) -> bool {
    if !is_ready(repository.read(cx)) {
        return false;
    }
    repository.update(cx, |repository, cx| {
        repository.select_section(RepositorySection::History, cx);
        repository.show_compare_branch_list(cx);
    });
    true
}

fn add_worktree(
    state: &mut AppState,
    repository: &Entity<RepositoryState>,
    cx: &mut Context<'_, AppState>,
) -> bool {
    if !is_ready(repository.read(cx)) {
        return false;
    }
    let popup = WorktreePopup::Add {
        initial_branch_name: None,
    };
    state.show_popup(Popup::Worktree(Box::new(popup)), cx);
    true
}

fn step_of(name: &str) -> Option<Step> {
    let step: Step = match name {
        "recent-foldout" => open_foldout,
        "recent-merge" => start_merge,
        "recent-cherry-pick" => start_cherry_pick,
        "recent-compare" => show_compare_list,
        "recent-autocomplete" => add_worktree,
        _ => return None,
    };
    Some(step)
}

pub(crate) fn apply(name: &str, state: &mut AppState, cx: &mut Context<'_, AppState>) -> bool {
    let Some(step) = step_of(name) else {
        return false;
    };
    crate::select_repository_named(state, REPOSITORY, cx);
    if let Some(repository) = state.selected_repository().cloned() {
        once_loaded(&repository, cx, step);
    }
    true
}
