use std::fs;

use desktop_models::{
    DiffSelection, DiffSelectionType, InitialSelection, WorkingDirectoryFileChange,
};
use desktop_state::{AppState, CommitMessage, RepositoryState};
use gpui_kit::{App, Context};

const SELECTED_ROWS: [usize; 3] = [0, 1, 3];
const PARTIAL_ROW: usize = 1;
const EXCLUDED_ROW: usize = 4;
const UNSELECTED_LINE: usize = 1;
const DRAFT_SUMMARY: &str = "Polish the fixture";
const DRAFT_DESCRIPTION: &str =
    "Restored from the repository state.\nIt was never typed in this window.";
const SLOW_HOOK: &str =
    "#!/bin/sh\nend=$(( $(date +%s) + 4 ))\nwhile [ \"$(date +%s)\" -lt \"$end\" ]; do :; done\n";

fn preview(repository: &mut RepositoryState, cx: &mut Context<'_, RepositoryState>) {
    let files = repository.changes().working_directory().files().to_vec();
    let selected: Vec<String> = SELECTED_ROWS
        .iter()
        .filter_map(|row| files.get(*row))
        .map(WorkingDirectoryFileChange::id)
        .collect();
    if selected.len() < SELECTED_ROWS.len() {
        return;
    }
    repository.select_files(selected, cx);
    if let Some(file) = files.get(PARTIAL_ROW)
        && file.selection.selection_type() != DiffSelectionType::Partial
    {
        let selection = DiffSelection::from_initial_selection(InitialSelection::All)
            .with_line_selection(UNSELECTED_LINE, false);
        repository.set_file_selection(&file.id(), selection, cx);
    }
    if let Some(file) = files.get(EXCLUDED_ROW)
        && !file.is_excluded_from_commit()
    {
        repository.set_file_included(&file.id(), false, cx);
    }
}

pub(crate) fn preview_selection(state: &AppState, cx: &mut Context<'_, AppState>) {
    let Some(repository) = state.selected_repository().cloned() else {
        return;
    };
    cx.observe(&repository, |_, repository, cx| {
        repository.update(cx, preview);
    })
    .detach();
}

pub(crate) fn slow_commits(state: &AppState, cx: &App) {
    let Some(repository) = state.selected_repository() else {
        return;
    };
    let hooks = repository
        .read(cx)
        .repository()
        .path
        .join(".git")
        .join("hooks");
    let written =
        fs::create_dir_all(&hooks).and_then(|()| fs::write(hooks.join("pre-commit"), SLOW_HOOK));
    if let Err(error) = written {
        log::warn!("cannot slow commits down: {error}");
    }
}

pub(crate) fn restore_draft(state: &AppState, cx: &mut Context<'_, AppState>) {
    let Some(repository) = state.selected_repository().cloned() else {
        return;
    };
    let draft = CommitMessage {
        summary: DRAFT_SUMMARY.to_owned(),
        description: DRAFT_DESCRIPTION.to_owned(),
    };
    repository.update(cx, |repository, cx| {
        repository.set_commit_message(draft, cx);
    });
}
