use std::{cell::Cell, rc::Rc};

use desktop_models::Branch;
use desktop_state::{AppState, ComparisonMode, RepositorySection, RepositoryState, Tip};
use gpui_kit::{Context, Entity};

const COMPARE_REPOSITORY: &str = "compare-fixture";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Scene {
    Start,
    List,
    Filter(&'static str),
    Compare(&'static str, ComparisonMode),
}

fn scene_of(name: &str) -> Option<Scene> {
    let scene = match name {
        "compare-start" => Scene::Start,
        "compare-list" => Scene::List,
        "compare-filter" => Scene::Filter("feat"),
        "compare-filter-none" => Scene::Filter("zzz"),
        "compare-behind" | "compare-clean" => Scene::Compare("main", ComparisonMode::Behind),
        "compare-ahead" => Scene::Compare("main", ComparisonMode::Ahead),
        "compare-conflicts" => Scene::Compare("feature/high-contrast", ComparisonMode::Behind),
        "compare-empty" => Scene::Compare("up-to-date", ComparisonMode::Behind),
        "compare-empty-ahead" => Scene::Compare("feature/dark-mode-next", ComparisonMode::Ahead),
        _ => return None,
    };
    Some(scene)
}

fn branch_named(repository: &RepositoryState, name: &str) -> Option<Branch> {
    let is_ready = matches!(repository.tip(), Tip::Valid(_));
    repository
        .branches()
        .iter()
        .find(|branch| is_ready && branch.name.as_str() == name)
        .cloned()
}

fn run(scene: Scene, repository: &Entity<RepositoryState>, cx: &mut Context<'_, AppState>) -> bool {
    let state = repository.read(cx);
    if !matches!(state.tip(), Tip::Valid(_)) {
        return false;
    }
    match scene {
        Scene::Start => repository.update(cx, |repository, cx| {
            repository.select_section(RepositorySection::History, cx);
        }),
        Scene::List => repository.update(cx, RepositoryState::show_compare_branch_list),
        Scene::Filter(text) => repository.update(cx, |repository, cx| {
            repository.show_compare_branch_list(cx);
            repository.set_compare_filter_text(text, cx);
        }),
        Scene::Compare(name, mode) => {
            let Some(branch) = branch_named(state, name) else {
                return false;
            };
            repository.update(cx, |repository, cx| {
                repository.select_section(RepositorySection::History, cx);
                repository.set_compare_filter_text(name, cx);
                repository.compare_to_branch(branch, mode, cx);
            });
        }
    }
    true
}

pub(crate) fn apply(name: &str, state: &mut AppState, cx: &mut Context<'_, AppState>) -> bool {
    let Some(scene) = scene_of(name) else {
        return false;
    };
    crate::select_repository_named(state, COMPARE_REPOSITORY, cx);
    let Some(repository) = state.selected_repository().cloned() else {
        return true;
    };
    let is_done = Rc::new(Cell::new(false));
    cx.observe(&repository, move |_, repository, cx| {
        if !is_done.get() && run(scene, &repository, cx) {
            is_done.set(true);
        }
    })
    .detach();
    true
}
