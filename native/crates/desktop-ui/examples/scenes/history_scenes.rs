use std::{cell::Cell, rc::Rc};

use desktop_state::{AppState, RepositorySection, RepositoryState};
use gpui_kit::{Context, Entity};

const SAMPLES: &str = "history-samples";
const UNBORN: &str = "history-unborn";

struct HistoryScene {
    name: &'static str,
    repository: &'static str,
    rows: &'static [usize],
}

const SCENES: &[HistoryScene] = &[
    HistoryScene {
        name: "history-commit",
        repository: SAMPLES,
        rows: &[],
    },
    HistoryScene {
        name: "history-long",
        repository: SAMPLES,
        rows: &[],
    },
    HistoryScene {
        name: "history-plain",
        repository: SAMPLES,
        rows: &[6],
    },
    HistoryScene {
        name: "history-range",
        repository: SAMPLES,
        rows: &[2, 3, 4],
    },
    HistoryScene {
        name: "history-scattered",
        repository: SAMPLES,
        rows: &[1, 3, 5],
    },
    HistoryScene {
        name: "history-unborn",
        repository: UNBORN,
        rows: &[],
    },
];

fn select_when_loaded(
    repository: &Entity<RepositoryState>,
    rows: &'static [usize],
    cx: &mut Context<'_, AppState>,
) {
    let is_done = Rc::new(Cell::new(false));
    cx.observe(repository, move |_, repository, cx| {
        if is_done.get() || !repository.read(cx).history().has_loaded() {
            return;
        }
        is_done.set(true);
        repository.update(cx, |repository, cx| repository.select_commit_rows(rows, cx));
    })
    .detach();
}

pub(crate) fn apply(name: &str, state: &mut AppState, cx: &mut Context<'_, AppState>) -> bool {
    let Some(scene) = SCENES.iter().find(|scene| scene.name == name) else {
        return false;
    };
    crate::select_repository_named(state, scene.repository, cx);
    let Some(repository) = state.selected_repository().cloned() else {
        return true;
    };
    repository.update(cx, |repository, cx| {
        repository.select_section(RepositorySection::History, cx);
    });
    if !scene.rows.is_empty() {
        select_when_loaded(&repository, scene.rows, cx);
    }
    true
}
