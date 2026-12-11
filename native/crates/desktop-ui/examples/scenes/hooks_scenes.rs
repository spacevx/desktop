use std::{sync::Arc, time::Duration};

use desktop_git::{Git, HookInterception};
use desktop_state::{AppState, CommitForm, CommitMessage, RepositoryState};
use gpui_kit::{App, Context, Entity};

const SCENE_PREFIX: &str = "hooks-";
const PASSING_REPOSITORY: &str = "hooks-fixture";
const FAILING_REPOSITORY: &str = "hooks-failing";
const SUMMARY: &str = "Describe the hooks";
const POLL_INTERVAL: Duration = Duration::from_millis(100);
const MAXIMUM_POLLS: usize = 100;

#[derive(Clone, Copy)]
enum FollowUp {
    None,
    ShowProgress,
}

pub(crate) fn scene_git(git: &Git, scene: &str) -> Git {
    if !scene.starts_with(SCENE_PREFIX) {
        return git.clone();
    }
    if let Some(interception) = HookInterception::locate() {
        git.clone().with_hook_interception(Arc::new(interception))
    } else {
        log::warn!("build desktop-process-proxy to intercept the hooks");
        git.clone()
    }
}

fn select(state: &mut AppState, name: &str, cx: &mut Context<'_, AppState>) {
    let found = state
        .repositories()
        .iter()
        .find(|repository| repository.name() == name)
        .map(|repository| repository.id);
    if let Some(id) = found {
        state.select_repository(id, cx);
    }
}

fn commit(repository: &Entity<RepositoryState>, follow_up: FollowUp, cx: &mut App) {
    repository.update(cx, |repository, cx| {
        repository.set_commit_message(
            CommitMessage {
                summary: SUMMARY.to_owned(),
                description: String::new(),
            },
            cx,
        );
        if let Some(context) = CommitForm::of(repository).context() {
            repository.commit(context, cx);
        }
        match follow_up {
            FollowUp::None => {}
            FollowUp::ShowProgress => repository.show_commit_progress(cx),
        }
    });
}

fn commit_when_loaded(
    repository: Entity<RepositoryState>,
    follow_up: FollowUp,
    cx: &mut Context<'_, AppState>,
) {
    cx.spawn(async move |_, cx| {
        for _ in 0..MAXIMUM_POLLS {
            cx.background_executor().timer(POLL_INTERVAL).await;
            let is_ready = cx.update(|cx| {
                let state = repository.read(cx);
                state.has_loaded() && !state.changes().included_files().is_empty()
            });
            if is_ready {
                cx.update(|cx| commit(&repository, follow_up, cx));
                return;
            }
        }
    })
    .detach();
}

pub(crate) fn apply(name: &str, state: &mut AppState, cx: &mut Context<'_, AppState>) -> bool {
    let (repository_name, follow_up) = match name {
        "hooks-progress" => (PASSING_REPOSITORY, FollowUp::None),
        "hooks-output" => (PASSING_REPOSITORY, FollowUp::ShowProgress),
        "hooks-failed" => (FAILING_REPOSITORY, FollowUp::None),
        _ => return false,
    };
    select(state, repository_name, cx);
    if let Some(repository) = state.selected_repository().cloned() {
        commit_when_loaded(repository, follow_up, cx);
    }
    true
}
