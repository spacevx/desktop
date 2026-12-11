use std::{collections::BTreeSet, sync::Arc};

use desktop_models::{
    AppFileStatus, AppFileStatusDetail, Diff, DiffHunk, DiffHunkHeader, DiffLine, DiffLineType,
    DiffSelection, DiffSelectionType, InitialSelection, TextDiff, WorkingDirectoryFileChange,
    WorkingDirectoryStatus,
};

use super::{ChangesState, PartialSelections};

fn file(
    path: &str,
    detail: AppFileStatusDetail,
    selection: DiffSelection,
) -> WorkingDirectoryFileChange {
    WorkingDirectoryFileChange::new(path.to_owned(), AppFileStatus::new(detail), selection)
}

fn all_selected() -> DiffSelection {
    DiffSelection::from_initial_selection(InitialSelection::All)
}

fn none_selected() -> DiffSelection {
    DiffSelection::from_initial_selection(InitialSelection::None)
}

fn files() -> Vec<WorkingDirectoryFileChange> {
    vec![
        file("README.md", AppFileStatusDetail::Modified, all_selected()),
        file(
            "app/package.json",
            AppFileStatusDetail::Modified,
            none_selected(),
        ),
    ]
}

fn partially_selected_file() -> WorkingDirectoryFileChange {
    let selection = none_selected()
        .with_selectable_lines(BTreeSet::from([1, 2, 3, 4, 5, 6]))
        .with_line_selection(1, true)
        .with_line_selection(2, true)
        .with_line_selection(3, true);
    file("app/index.ts", AppFileStatusDetail::New, selection)
}

fn state_with(files: Vec<WorkingDirectoryFileChange>, selected: &[String]) -> ChangesState {
    ChangesState {
        working_directory: WorkingDirectoryStatus::from_files(files),
        selected_file_ids: selected.to_vec(),
        ..ChangesState::default()
    }
}

fn status_of(files: Vec<WorkingDirectoryFileChange>) -> WorkingDirectoryStatus {
    WorkingDirectoryStatus::from_files(files)
}

fn selection_type_after(partial_selections: PartialSelections) -> DiffSelectionType {
    let partial = partially_selected_file();
    let mut all_files = files();
    all_files.push(partial.clone());
    let mut state = state_with(all_files.clone(), &[]);

    state.update_from_status(&status_of(all_files), partial_selections);

    let updated = state.working_directory().find_file_with_id(&partial.id());
    updated.unwrap().selection.selection_type()
}

#[test]
fn clears_a_partial_selection_when_asked() {
    assert_eq!(
        selection_type_after(PartialSelections::Clear),
        DiffSelectionType::None
    );
}

#[test]
fn preserves_a_partial_selection_by_default() {
    assert_eq!(
        selection_type_after(PartialSelections::Keep),
        DiffSelectionType::Partial
    );
}

#[test]
fn selects_the_first_file_when_nothing_was_selected() {
    let mut state = ChangesState::default();

    state.update_from_status(&status_of(files()), PartialSelections::Keep);

    let second = files().remove(1);
    assert_eq!(state.selected_file_ids(), [second.id()]);
    assert_eq!(state.selected_file().unwrap().path, "app/package.json");
}

#[test]
fn remembers_the_previous_selection_when_the_file_is_still_changed() {
    let first = files().remove(0).id();
    let mut state = state_with(Vec::new(), std::slice::from_ref(&first));

    state.update_from_status(&status_of(files()), PartialSelections::Keep);

    assert_eq!(state.selected_file_ids(), [first]);
}

#[test]
fn clears_the_selection_when_no_file_is_changed() {
    let first = files().remove(0).id();
    let mut state = state_with(files(), &[first]);

    state.update_from_status(&status_of(Vec::new()), PartialSelections::Keep);

    assert_eq!(state.selected_file_ids().len(), 0);
}

#[test]
fn clears_the_diff_when_the_selected_file_is_gone() {
    let mut state = state_with(files(), &["id-from-file-not-in-status".to_owned()]);
    state.diff = Some(Arc::new(Diff::Binary));

    state.update_from_status(&status_of(files()), PartialSelections::Keep);

    assert_eq!(state.diff(), None);
}

#[test]
fn keeps_the_diff_when_the_selected_file_is_still_changed() {
    let first = files().remove(0).id();
    let mut state = state_with(files(), &[first]);
    let diff = Arc::new(Diff::Binary);
    state.diff = Some(Arc::clone(&diff));

    state.update_from_status(&status_of(files()), PartialSelections::Keep);

    assert!(Arc::ptr_eq(state.diff().unwrap(), &diff));
}

#[test]
fn sorts_files_without_regard_to_case() {
    let mut state = ChangesState::default();
    let unsorted = vec![
        file("b.txt", AppFileStatusDetail::Modified, all_selected()),
        file("A.txt", AppFileStatusDetail::Modified, all_selected()),
        file("c.txt", AppFileStatusDetail::Modified, all_selected()),
    ];

    state.update_from_status(&status_of(unsorted), PartialSelections::Keep);

    let paths: Vec<_> = state
        .working_directory()
        .files()
        .iter()
        .map(|file| file.path.as_str())
        .collect();
    assert_eq!(paths, ["A.txt", "b.txt", "c.txt"]);
}

#[test]
fn includes_and_excludes_one_file() {
    let first = files().remove(0).id();
    let mut state = state_with(files(), &[]);

    assert!(state.set_file_included(&first, false));
    assert_eq!(state.included_files().len(), 0);

    assert!(state.set_file_included(&first, true));
    assert_eq!(state.included_files().len(), 1);
    assert!(!state.set_file_included("missing", true));
}

#[test]
fn includes_and_excludes_every_file() {
    let mut state = state_with(files(), &[]);

    state.set_all_included(true);
    assert_eq!(state.included_files().len(), 2);

    state.set_all_included(false);
    assert_eq!(state.included_files().len(), 0);
}

fn text_diff() -> Diff {
    let line = |text: &str, line_type| DiffLine::new(text.to_owned(), line_type, None, None, None);
    let hunk = DiffHunk {
        header: DiffHunkHeader {
            old_start_line: 1,
            old_line_count: 2,
            new_start_line: 1,
            new_line_count: 2,
        },
        lines: vec![
            line("@@ -1,2 +1,2 @@", DiffLineType::Hunk),
            line(" context", DiffLineType::Context),
            line("-old", DiffLineType::Delete),
            line("+new", DiffLineType::Add),
        ],
        unified_diff_start: 0,
        unified_diff_end: 3,
        expansion_type: desktop_models::DiffHunkExpansionType::None,
    };
    Diff::Text(TextDiff {
        hunks: vec![hunk],
        ..TextDiff::default()
    })
}

#[test]
fn applies_a_diff_to_the_selected_file_only() {
    let first = files().remove(0).id();
    let second = files().remove(1).id();
    let mut state = state_with(files(), std::slice::from_ref(&first));

    assert!(!state.apply_diff(&second, text_diff()));
    assert_eq!(state.diff(), None);

    assert!(state.apply_diff(&first, text_diff()));
    let selection = &state.selected_file().unwrap().selection;
    assert!(selection.is_selectable(2));
    assert!(selection.is_selectable(3));
    assert!(!selection.is_selectable(1));
    assert_eq!(selection.selection_type(), DiffSelectionType::All);
}

#[test]
fn selecting_files_clears_the_diff() {
    let first = files().remove(0).id();
    let second = files().remove(1).id();
    let mut state = state_with(files(), std::slice::from_ref(&first));
    state.apply_diff(&first, text_diff());

    state.select_files(vec![second.clone()]);

    assert_eq!(state.selected_file_ids(), [second]);
    assert_eq!(state.diff(), None);
}
