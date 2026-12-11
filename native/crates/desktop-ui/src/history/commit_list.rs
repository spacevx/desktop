use std::rc::Rc;

use desktop_kit::{List, ListHandle, tokens::history as layout};
use desktop_state::{
    RepositoryState, SelectionDirection, SelectionGesture, attribution, avatar_users,
    selection_after_click, selection_after_extension, summary_text,
};
use gpui_kit::{App, Entity, KeyDownEvent, SharedString, Window};

use super::commit_row::{RowSource, commit_row};

const LIST_LABEL: &str = "Commits";
const UP_KEY: &str = "up";
const DOWN_KEY: &str = "down";
const CLOSE_TO_BOTTOM_THRESHOLD: usize = 10;

fn select_rows(repository: &Entity<RepositoryState>, rows: &[usize], cx: &mut App) {
    repository.update(cx, |repository, cx| repository.select_commit_rows(rows, cx));
}

pub(super) fn click_row(
    repository: &Entity<RepositoryState>,
    row: usize,
    gesture: SelectionGesture,
    cx: &mut App,
) {
    let selected = repository.read(cx).history().selected_rows();
    let rows = selection_after_click(&selected, row, gesture);
    select_rows(repository, &rows, cx);
}

fn extend_selection(
    repository: &Entity<RepositoryState>,
    direction: SelectionDirection,
    cx: &mut App,
) -> Option<usize> {
    let history = repository.read(cx).history();
    let row_count = history.commit_shas().len();
    let rows = selection_after_extension(&history.selected_rows(), direction, row_count)?;
    select_rows(repository, &rows, cx);
    rows.last().copied()
}

pub(super) fn extend_on_key(
    repository: Entity<RepositoryState>,
    handle: ListHandle,
) -> impl Fn(&KeyDownEvent, &mut Window, &mut App) + 'static {
    move |event, _window, cx| {
        let modifiers = event.keystroke.modifiers;
        if !modifiers.shift || modifiers.control || modifiers.alt || modifiers.platform {
            return;
        }
        let direction = match event.keystroke.key.as_str() {
            UP_KEY => SelectionDirection::Up,
            DOWN_KEY => SelectionDirection::Down,
            _ => return,
        };
        if let Some(row) = extend_selection(&repository, direction, cx) {
            handle.reveal(row);
        }
        cx.stop_propagation();
    }
}

fn row_label(repository: &RepositoryState, row: usize) -> SharedString {
    let Some(commit) = repository.history().commit_at(row) else {
        return SharedString::default();
    };
    let authors = attribution(&avatar_users(commit));
    format!("{} {authors}", summary_text(commit)).into()
}

const fn is_close_to_bottom(row: usize, row_count: usize) -> bool {
    row.saturating_add(CLOSE_TO_BOTTOM_THRESHOLD) >= row_count
}

fn load_more_near(
    repository: &Entity<RepositoryState>,
    row: usize,
    row_count: usize,
    cx: &mut App,
) {
    if !is_close_to_bottom(row, row_count) {
        return;
    }
    let repository = repository.clone();
    cx.defer(move |cx| {
        repository.update(cx, RepositoryState::load_next_commit_batch);
    });
}

pub(super) fn commit_list(
    repository: &Entity<RepositoryState>,
    handle: &ListHandle,
    cx: &App,
) -> List {
    let state = repository.read(cx);
    let history = state.history();
    let row_count = history.commit_shas().len();
    let labels: Rc<[SharedString]> = (0..row_count).map(|row| row_label(state, row)).collect();
    let source = RowSource {
        repository: repository.clone(),
        list: handle.clone(),
        has_remotes: state.current_remote().is_some(),
    };
    let paging = repository.clone();
    let selected = repository.clone();
    List::new(
        "commit-list",
        handle,
        layout::COMMIT_ROW_HEIGHT,
        move |context, window, cx| {
            load_more_near(&paging, context.index, row_count, cx);
            commit_row(&source, context, window, cx)
        },
    )
    .row_count(row_count)
    .selected_row(history.selected_rows().last().copied())
    .accessibility_label(LIST_LABEL)
    .row_label(move |row| labels.get(row).cloned().unwrap_or_default())
    .on_selected_row_changed(move |row, _window, cx| {
        click_row(&selected, row, SelectionGesture::Replace, cx);
    })
}

#[cfg(test)]
mod tests {
    use super::is_close_to_bottom;

    #[test]
    fn loads_more_within_ten_rows_of_the_end() {
        assert!(!is_close_to_bottom(10, 100));
        assert!(!is_close_to_bottom(89, 100));
        assert!(is_close_to_bottom(90, 100));
        assert!(is_close_to_bottom(0, 5));
    }
}
