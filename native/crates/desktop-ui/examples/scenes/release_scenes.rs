use std::{cell::Cell, rc::Rc};

use desktop_state::{AppState, CommitForm, CommitMessage, RepositorySection, RepositoryState};
use gpui_kit::{Context, Entity};

const PUSHING_FIXTURE: &str = "release-fixture";
const CLEAN_FIXTURE: &str = "release-clean-fixture";
const SUMMARY: &str = "Build the installer";
const EMPTY_SUMMARY: &str = "Trigger the release build";

type Step = fn(&Entity<RepositoryState>, &mut Context<'_, AppState>);

fn when_loaded(repository: &Entity<RepositoryState>, cx: &mut Context<'_, AppState>, step: Step) {
    let is_done = Rc::new(Cell::new(false));
    cx.observe(repository, move |_, repository, cx| {
        if is_done.get() || !repository.read(cx).has_loaded() {
            return;
        }
        is_done.set(true);
        step(&repository, cx);
    })
    .detach();
}

fn write_summary(
    repository: &mut RepositoryState,
    summary: &str,
    cx: &mut Context<'_, RepositoryState>,
) {
    repository.set_commit_message(
        CommitMessage {
            summary: summary.to_owned(),
            description: String::new(),
        },
        cx,
    );
}

fn allow_empty(repository: &Entity<RepositoryState>, cx: &mut Context<'_, AppState>) {
    repository.update(cx, |repository, cx| {
        repository.toggle_allow_empty_commit(cx);
        write_summary(repository, EMPTY_SUMMARY, cx);
    });
}

fn commit_empty(repository: &Entity<RepositoryState>, cx: &mut Context<'_, AppState>) {
    repository.update(cx, |repository, cx| {
        repository.toggle_allow_empty_commit(cx);
        repository.toggle_sign_off(cx);
        write_summary(repository, EMPTY_SUMMARY, cx);
        if let Some(context) = CommitForm::of(repository).context() {
            repository.commit(context, cx);
        }
        repository.select_section(RepositorySection::History, cx);
    });
}

fn push_after_commit(repository: &Entity<RepositoryState>, cx: &mut Context<'_, AppState>) {
    repository.update(cx, |repository, cx| {
        repository.toggle_push_after_commit(cx);
        repository.toggle_sign_off(cx);
        write_summary(repository, SUMMARY, cx);
        if let Some(context) = CommitForm::of(repository).context() {
            repository.commit(context, cx);
        }
        repository.select_section(RepositorySection::History, cx);
    });
}

fn options_set(repository: &Entity<RepositoryState>, cx: &mut Context<'_, AppState>) {
    repository.update(cx, |repository, cx| {
        repository.toggle_push_after_commit(cx);
        repository.toggle_sign_off(cx);
        write_summary(repository, SUMMARY, cx);
    });
}

fn scene_of(name: &str) -> Option<(&'static str, Step)> {
    let scene: (&'static str, Step) = match name {
        "release-allow-empty" => (CLEAN_FIXTURE, allow_empty),
        "release-empty-commit" => (CLEAN_FIXTURE, commit_empty),
        "release-options" => (PUSHING_FIXTURE, options_set),
        "release-push" => (PUSHING_FIXTURE, push_after_commit),
        _ => return None,
    };
    Some(scene)
}

pub(crate) fn apply(name: &str, state: &mut AppState, cx: &mut Context<'_, AppState>) -> bool {
    let Some((fixture, step)) = scene_of(name) else {
        return false;
    };
    crate::select_repository_named(state, fixture, cx);
    if let Some(repository) = state.selected_repository().cloned() {
        when_loaded(&repository, cx, step);
    }
    true
}
