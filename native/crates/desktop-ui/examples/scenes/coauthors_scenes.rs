use std::{cell::Cell, rc::Rc, sync::Arc};

use desktop_state::{
    AppState, Author, CommitForm, CommitLocation, CommitMessage, DraggedCommits, KnownAuthor,
    RepositorySection, RepositoryState, UnknownAuthor,
};
use gpui_kit::{Context, Entity};

const FIXTURE: &str = "coauthors-fixture";
const SUMMARY: &str = "Explain the installer";

type Step = fn(&mut AppState, &Entity<RepositoryState>, &mut Context<'_, AppState>) -> bool;

fn when_ready(repository: &Entity<RepositoryState>, cx: &mut Context<'_, AppState>, step: Step) {
    let is_done = Rc::new(Cell::new(false));
    cx.observe(repository, move |state, repository, cx| {
        let loaded = repository.read(cx);
        let is_ready = loaded.has_loaded()
            && loaded.history().has_loaded()
            && !loaded.history().commit_shas().is_empty()
            && loaded.is_co_author_input_enabled();
        if is_done.get() || !is_ready {
            return;
        }
        if step(state, &repository, cx) {
            is_done.set(true);
        }
    })
    .detach();
}

fn sample_authors() -> Vec<Author> {
    vec![
        Author::Known(KnownAuthor {
            name: "Hubot".to_owned(),
            email: "hubot@users.noreply.github.com".to_owned(),
            username: Some("hubot".to_owned()),
        }),
        Author::Known(KnownAuthor {
            name: "Margaret Hamilton".to_owned(),
            email: "margaret@example.com".to_owned(),
            username: None,
        }),
        Author::Unknown(UnknownAuthor {
            username: "ghost".to_owned(),
        }),
    ]
}

fn chips(
    _: &mut AppState,
    repository: &Entity<RepositoryState>,
    cx: &mut Context<'_, AppState>,
) -> bool {
    repository.update(cx, |repository, cx| {
        repository.set_show_co_authors(true, cx);
        repository.set_co_authors(sample_authors(), cx);
        repository.set_commit_message(
            CommitMessage {
                summary: SUMMARY.to_owned(),
                description: String::new(),
            },
            cx,
        );
    });
    true
}

fn shown(
    _: &mut AppState,
    repository: &Entity<RepositoryState>,
    cx: &mut Context<'_, AppState>,
) -> bool {
    repository.update(cx, |repository, cx| {
        repository.set_show_co_authors(true, cx);
    });
    true
}

fn amend(
    state: &mut AppState,
    repository: &Entity<RepositoryState>,
    cx: &mut Context<'_, AppState>,
) -> bool {
    let Some(commit) = repository.read(cx).history().commit_at(0).cloned() else {
        return false;
    };
    state.request_amend_commit(
        repository,
        commit.as_ref().clone(),
        CommitLocation::Local,
        cx,
    );
    true
}

fn squash(
    _: &mut AppState,
    repository: &Entity<RepositoryState>,
    cx: &mut Context<'_, AppState>,
) -> bool {
    let state = repository.read(cx);
    let history = state.history();
    let Some(commits) = [0, 1]
        .iter()
        .map(|row| history.commit_at(*row).map(Arc::clone))
        .collect::<Option<Vec<_>>>()
    else {
        return false;
    };
    let Some(request) = (DraggedCommits { commits }).squash_request(2, history) else {
        return false;
    };
    repository.update(cx, |repository, cx| {
        repository.select_section(RepositorySection::History, cx);
        repository.request_squash(request, cx);
    });
    true
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Hooks {
    Run,
    Bypass,
}

fn commit_with(
    hooks: Hooks,
    repository: &Entity<RepositoryState>,
    cx: &mut Context<'_, AppState>,
) -> bool {
    if repository.read(cx).changes().included_files().is_empty() {
        return false;
    }
    repository.update(cx, |repository, cx| {
        if hooks == Hooks::Bypass {
            repository.toggle_skip_commit_hooks(cx);
        }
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
    });
    true
}

fn bypass(
    _: &mut AppState,
    repository: &Entity<RepositoryState>,
    cx: &mut Context<'_, AppState>,
) -> bool {
    commit_with(Hooks::Bypass, repository, cx)
}

fn run_hooks(
    _: &mut AppState,
    repository: &Entity<RepositoryState>,
    cx: &mut Context<'_, AppState>,
) -> bool {
    commit_with(Hooks::Run, repository, cx)
}

fn step_of(name: &str) -> Option<Step> {
    let step: Step = match name {
        "coauthors-chips" => chips,
        "coauthors-shown" => shown,
        "coauthors-amend" => amend,
        "coauthors-squash" => squash,
        "coauthors-bypass" => bypass,
        "coauthors-hooks-run" => run_hooks,
        _ => return None,
    };
    Some(step)
}

pub(crate) fn apply(name: &str, state: &mut AppState, cx: &mut Context<'_, AppState>) -> bool {
    let Some(step) = step_of(name) else {
        return false;
    };
    crate::select_repository_named(state, FIXTURE, cx);
    if let Some(repository) = state.selected_repository().cloned() {
        when_ready(&repository, cx, step);
    }
    true
}
