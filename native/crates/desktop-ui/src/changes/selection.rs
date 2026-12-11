use desktop_models::{IncludeAllState, WorkingDirectoryFileChange};
use desktop_state::{
    RepositoryState, SelectionDirection, SelectionGesture, selection_after_click,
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

pub(super) fn extend_selection(
    repository: &Entity<RepositoryState>,
    direction: SelectionDirection,
    cx: &mut App,
) -> Option<usize> {
    let state = repository.read(cx);
    let row_count = state.changes().working_directory().files().len();
    let rows = selection_after_extension(&selected_rows(state), direction, row_count)?;
    select_rows(repository, &rows, cx);
    rows.last().copied()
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

pub(super) fn toggle_all_files(repository: &Entity<RepositoryState>, cx: &mut App) {
    repository.update(cx, |repository, cx| {
        let working_directory = repository.changes().working_directory();
        if repository.is_committing() || working_directory.files().is_empty() {
            return;
        }
        let is_included = match working_directory.include_all() {
            IncludeAllState::All => false,
            IncludeAllState::Partial | IncludeAllState::None => true,
        };
        repository.set_all_included(is_included, cx);
    });
}
