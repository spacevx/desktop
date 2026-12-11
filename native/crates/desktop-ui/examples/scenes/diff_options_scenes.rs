use std::time::Duration;

use desktop_models::Diff;
use desktop_state::{AppState, DiffLayout, DiffOptions, RepositoryState, WhitespaceVisibility};
use gpui_kit::{App, Context, Entity};

const REPOSITORY: &str = "diff-options";
const POINT: &str = "Modified+src/point.rs";
const EXPANDABLE: &str = "Modified+src/expand.rs";
const SPACING: &str = "Modified+spacing.txt";
const POLL_INTERVAL: Duration = Duration::from_millis(100);
const POLL_ATTEMPTS: usize = 50;
const EXCLUDED_LINES: usize = 2;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Selection {
    Full,
    Partial,
}

struct Scene {
    name: &'static str,
    file: &'static str,
    layout: DiffLayout,
    whitespace: WhitespaceVisibility,
    selection: Selection,
}

const fn scene(
    name: &'static str,
    file: &'static str,
    layout: DiffLayout,
    selection: Selection,
) -> Scene {
    Scene {
        name,
        file,
        layout,
        whitespace: WhitespaceVisibility::Shown,
        selection,
    }
}

const SCENES: &[Scene] = &[
    scene(
        "diff-options-unified",
        POINT,
        DiffLayout::Unified,
        Selection::Full,
    ),
    scene(
        "diff-options-split",
        POINT,
        DiffLayout::SideBySide,
        Selection::Full,
    ),
    scene(
        "diff-options-partial",
        POINT,
        DiffLayout::Unified,
        Selection::Partial,
    ),
    scene(
        "diff-options-split-partial",
        POINT,
        DiffLayout::SideBySide,
        Selection::Partial,
    ),
    scene(
        "diff-options-expand",
        EXPANDABLE,
        DiffLayout::Unified,
        Selection::Full,
    ),
    scene(
        "diff-options-expand-split",
        EXPANDABLE,
        DiffLayout::SideBySide,
        Selection::Full,
    ),
    Scene {
        whitespace: WhitespaceVisibility::Hidden,
        ..scene(
            "diff-options-whitespace",
            SPACING,
            DiffLayout::Unified,
            Selection::Full,
        )
    },
];

fn excluded_lines(diff: &Diff) -> Vec<usize> {
    let Some(text) = diff.as_text() else {
        return Vec::new();
    };
    let changed: Vec<usize> = text
        .hunks
        .iter()
        .flat_map(|hunk| hunk.lines.iter())
        .filter(|line| line.is_includeable_line())
        .filter_map(|line| line.original_line_number)
        .collect();
    changed
        .iter()
        .take(EXCLUDED_LINES)
        .chain(changed.last())
        .copied()
        .collect()
}

fn exclude_some_lines(repository: &Entity<RepositoryState>, cx: &mut App) -> bool {
    let state = repository.read(cx);
    let changes = state.changes();
    let (Some(file), Some(diff)) = (changes.selected_file(), changes.diff()) else {
        return false;
    };
    let id = file.id();
    let selection = excluded_lines(diff)
        .into_iter()
        .fold(file.selection.clone(), |selection, line| {
            selection.with_line_selection(line, false)
        });
    repository.update(cx, |repository, cx| {
        repository.set_file_selection(&id, selection, cx);
    });
    true
}

fn exclude_when_loaded(repository: Entity<RepositoryState>, cx: &mut App) {
    cx.spawn(async move |cx| {
        for _ in 0..POLL_ATTEMPTS {
            cx.background_executor().timer(POLL_INTERVAL).await;
            if cx.update(|cx| exclude_some_lines(&repository, cx)) {
                return;
            }
        }
    })
    .detach();
}

pub(crate) fn apply(name: &str, state: &mut AppState, cx: &mut Context<'_, AppState>) -> bool {
    let Some(scene) = SCENES.iter().find(|scene| scene.name == name) else {
        return false;
    };
    DiffOptions::set_layout(scene.layout, cx);
    DiffOptions::set_whitespace(scene.whitespace, cx);
    crate::select_repository_named(state, REPOSITORY, cx);
    let Some(repository) = state.selected_repository().cloned() else {
        return true;
    };
    repository.update(cx, |repository, cx| {
        repository.select_files(vec![scene.file.to_owned()], cx);
    });
    if scene.selection == Selection::Partial {
        exclude_when_loaded(repository, cx);
    }
    true
}
