use desktop_models::WorkingDirectoryFileChange;
use desktop_state::{
    FilteredFiles, RepositoryState, SelectionDirection, SelectionGesture, selection_after_click,
    selection_after_extension,
};
use gpui_kit::{App, Entity};

pub(super) fn selected_rows(repository: &RepositoryState) -> Vec<usize> {
    let changes = repository.changes();
    changes
        .selected_file_ids()
        .iter()
        .filter_map(|id| changes.working_directory().find_file_index_by_id(id))
        .collect()
}

fn select_rows(repository: &Entity<RepositoryState>, rows: &[usize], cx: &mut App) {
    repository.update(cx, |repository, cx| {
        let files = repository.changes().working_directory().files();
        let ids = rows
            .iter()
            .filter_map(|row| files.get(*row))
            .map(WorkingDirectoryFileChange::id)
            .collect();
        repository.select_files(ids, cx);
    });
}

pub(super) fn click_row(
    repository: &Entity<RepositoryState>,
    row: usize,
    gesture: SelectionGesture,
    cx: &mut App,
) {
    let rows = selection_after_click(&selected_rows(repository.read(cx)), row, gesture);
    select_rows(repository, &rows, cx);
}

pub(super) fn selected_visible_rows(
    repository: &RepositoryState,
    rows: &FilteredFiles,
) -> Vec<usize> {
    selected_rows(repository)
        .into_iter()
        .filter_map(|index| rows.row_of(index))
        .collect()
}

fn select_visible_rows(
    repository: &Entity<RepositoryState>,
    rows: &FilteredFiles,
    visible: &[usize],
    cx: &mut App,
) {
    let indices: Vec<usize> = visible
        .iter()
        .filter_map(|row| rows.file_index(*row))
        .collect();
    select_rows(repository, &indices, cx);
}

pub(super) fn click_visible_row(
    repository: &Entity<RepositoryState>,
    rows: &FilteredFiles,
    row: usize,
    gesture: SelectionGesture,
    cx: &mut App,
) {
    let current = selected_visible_rows(repository.read(cx), rows);
    let next = selection_after_click(&current, row, gesture);
    select_visible_rows(repository, rows, &next, cx);
}

pub(super) fn extend_selection(
    repository: &Entity<RepositoryState>,
    rows: &FilteredFiles,
    direction: SelectionDirection,
    cx: &mut App,
) -> Option<usize> {
    let current = selected_visible_rows(repository.read(cx), rows);
    let next = selection_after_extension(&current, direction, rows.len())?;
    select_visible_rows(repository, rows, &next, cx);
    next.last().copied()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Inclusion {
    Included,
    Excluded,
}

pub(super) fn set_selected_files(
    repository: &Entity<RepositoryState>,
    inclusion: Inclusion,
    cx: &mut App,
) {
    let is_included = inclusion == Inclusion::Included;
    repository.update(cx, |repository, cx| {
        if repository.is_committing() {
            return;
        }
        let ids = repository.changes().selected_file_ids().to_vec();
        for id in ids {
            repository.set_file_included(&id, is_included, cx);
        }
    });
}

pub(super) fn toggle_selected_files(repository: &Entity<RepositoryState>, cx: &mut App) {
    repository.update(cx, |repository, cx| {
        if repository.is_committing() {
            return;
        }
        let changes = repository.changes();
        let toggles: Vec<(String, bool)> = changes
            .selected_file_ids()
            .iter()
            .filter_map(|id| {
                let file = changes.working_directory().find_file_with_id(id)?;
                Some((id.clone(), file.is_excluded_from_commit()))
            })
            .collect();
        for (id, is_included) in toggles {
            repository.set_file_included(&id, is_included, cx);
        }
    });
}

pub(super) fn toggle_file(repository: &Entity<RepositoryState>, row: usize, cx: &mut App) {
    repository.update(cx, |repository, cx| {
        let files = repository.changes().working_directory().files();
        let Some(file) = files.get(row).filter(|_| !repository.is_committing()) else {
            return;
        };
        let (id, is_included) = (file.id(), !file.is_included_in_commit());
        repository.set_file_included(&id, is_included, cx);
    });
}
