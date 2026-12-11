use desktop_models::{
    AppFileStatus, AppFileStatusDetail, ConflictedFileStatus, Diff, DiffHunk,
    DiffHunkExpansionType, DiffHunkHeader, DiffSelection, ImageDiff, InitialSelection, TextDiff,
    UnmergedEntry, UnmergedEntrySummary, WorkingDirectoryFileChange, WorkingDirectoryStatus,
};

use super::{
    ChangesContent, DiffBody, DiffPresentation, DisplayPath, EmptyDiffMessage, LargeDiffs,
    status_label,
};
use crate::{ChangesState, PartialSelections};

fn file(path: &str, detail: AppFileStatusDetail) -> WorkingDirectoryFileChange {
    WorkingDirectoryFileChange::new(
        path.to_owned(),
        AppFileStatus::new(detail),
        DiffSelection::from_initial_selection(InitialSelection::All),
    )
}

fn changes(files: Vec<WorkingDirectoryFileChange>) -> ChangesState {
    let mut state = ChangesState::default();
    state.update_from_status(
        &WorkingDirectoryStatus::from_files(files),
        PartialSelections::Keep,
    );
    state
}

fn renamed(includes_modifications: bool) -> AppFileStatusDetail {
    AppFileStatusDetail::Renamed {
        old_path: "old.txt".to_owned(),
        includes_modifications,
    }
}

fn conflict_entry() -> UnmergedEntry {
    UnmergedEntry::new(UnmergedEntrySummary::BothModified, None)
}

fn with_hunks() -> TextDiff {
    TextDiff {
        hunks: vec![DiffHunk {
            header: DiffHunkHeader::new(1, 1, 1, 1),
            lines: Vec::new(),
            unified_diff_start: 0,
            unified_diff_end: 0,
            expansion_type: DiffHunkExpansionType::None,
        }],
        ..TextDiff::default()
    }
}

#[test]
fn shows_the_blank_slate_without_changed_files() {
    assert_eq!(
        ChangesContent::of(&ChangesState::default()),
        ChangesContent::NoChanges
    );
}

#[test]
fn shows_the_file_selected_by_default() {
    let state = changes(vec![file("a.txt", AppFileStatusDetail::Modified)]);
    assert_eq!(ChangesContent::of(&state), ChangesContent::SingleFile);
}

#[test]
fn counts_a_multiple_selection() {
    let files = vec![
        file("a.txt", AppFileStatusDetail::Modified),
        file("b.txt", AppFileStatusDetail::New),
    ];
    let ids: Vec<String> = files.iter().map(WorkingDirectoryFileChange::id).collect();
    let mut state = changes(files);
    state.select_files(ids);
    assert_eq!(
        ChangesContent::of(&state),
        ChangesContent::MultipleSelection { count: 2 }
    );
}

#[test]
fn shows_nothing_when_the_selection_is_empty_or_unknown() {
    let mut state = changes(vec![file("a.txt", AppFileStatusDetail::Modified)]);
    state.select_files(Vec::new());
    assert_eq!(ChangesContent::of(&state), ChangesContent::Nothing);
    state.select_files(vec!["Modified+missing.txt".to_owned()]);
    assert_eq!(ChangesContent::of(&state), ChangesContent::Nothing);
}

#[test]
fn explains_a_text_diff_without_hunks() {
    let empty = Diff::Text(TextDiff::default());
    let message = |detail| {
        let file = file("a.txt", detail);
        let DiffPresentation::Empty(message) =
            DiffPresentation::of(&file, &empty, LargeDiffs::Collapsed)
        else {
            panic!("expected a message");
        };
        message
    };
    assert_eq!(
        message(AppFileStatusDetail::New),
        EmptyDiffMessage::EmptyFile
    );
    assert_eq!(
        message(AppFileStatusDetail::Untracked),
        EmptyDiffMessage::EmptyFile
    );
    assert_eq!(message(renamed(true)), EmptyDiffMessage::RenamedWithChanges);
    assert_eq!(
        message(renamed(false)),
        EmptyDiffMessage::RenamedWithoutChanges
    );
    assert_eq!(
        message(AppFileStatusDetail::Conflicted(
            ConflictedFileStatus::Manual {
                entry: conflict_entry()
            }
        )),
        EmptyDiffMessage::ManualConflict
    );
    assert_eq!(
        message(AppFileStatusDetail::Modified),
        EmptyDiffMessage::NoContentChanges
    );
    assert_eq!(
        EmptyDiffMessage::NoContentChanges.text(),
        "No content changes found"
    );
    assert_eq!(EmptyDiffMessage::EmptyFile.text(), "The file is empty");
}

#[test]
fn picks_the_view_of_each_diff_kind() {
    let file = file("a.txt", AppFileStatusDetail::Modified);
    let of = |diff: &Diff, large_diffs| match DiffPresentation::of(&file, diff, large_diffs) {
        DiffPresentation::Text(text) => format!("text with {} hunk", text.hunks.len()),
        other @ (DiffPresentation::Empty(_)
        | DiffPresentation::Binary
        | DiffPresentation::TooLarge
        | DiffPresentation::Unrenderable
        | DiffPresentation::Image(_)
        | DiffPresentation::Submodule(_)) => format!("{other:?}"),
    };
    let collapsed = LargeDiffs::Collapsed;
    assert_eq!(of(&Diff::Text(with_hunks()), collapsed), "text with 1 hunk");
    assert_eq!(of(&Diff::LargeText(with_hunks()), collapsed), "TooLarge");
    assert_eq!(
        of(&Diff::LargeText(with_hunks()), LargeDiffs::Shown),
        "text with 1 hunk"
    );
    assert_eq!(of(&Diff::Binary, collapsed), "Binary");
    assert_eq!(of(&Diff::Unrenderable, LargeDiffs::Shown), "Unrenderable");
    assert_eq!(
        of(&Diff::Image(ImageDiff::default()), collapsed),
        "Image(ImageDiff { previous: None, current: None })"
    );
}

#[test]
fn prepares_the_rows_of_a_text_diff() {
    let file = file("a.txt", AppFileStatusDetail::Modified);
    let diff = Diff::Text(TextDiff {
        max_line_number: 1200,
        has_hidden_bidi_characters: true,
        ..with_hunks()
    });
    let DiffBody::Text(text) = DiffBody::prepare(&file, &diff, LargeDiffs::Collapsed) else {
        panic!("expected rows");
    };
    assert_eq!(text.rows.len(), 0);
    assert_eq!(text.line_number_digits, 4);
    assert!(text.has_hidden_bidi_characters);
    assert_eq!(text.line_endings_change, None);
    assert_eq!(
        DiffBody::prepare(&file, &Diff::Binary, LargeDiffs::Collapsed),
        DiffBody::Binary
    );
    assert_eq!(
        DiffBody::prepare(&file, &Diff::LargeText(with_hunks()), LargeDiffs::Collapsed),
        DiffBody::TooLarge
    );
}

#[test]
fn splits_a_path_for_display_with_windows_separators() {
    let nested = DisplayPath::new("src/ui/diff.rs");
    assert_eq!(nested.directory.as_deref(), Some(r"src\ui"));
    assert_eq!(nested.file_name, "diff.rs");
    assert_eq!(nested.full(), r"src\ui\diff.rs");
    let top = DisplayPath::new("README.md");
    assert_eq!(top.directory, None);
    assert_eq!(top.full(), "README.md");
    assert_eq!(DisplayPath::new("docs/").full(), "docs");
}

#[test]
fn labels_a_status_like_the_changes_list() {
    let label = |detail| status_label(&AppFileStatus::new(detail));
    assert_eq!(label(AppFileStatusDetail::Untracked), "New");
    assert_eq!(label(AppFileStatusDetail::New), "New");
    assert_eq!(label(AppFileStatusDetail::Deleted), "Deleted");
    assert_eq!(label(renamed(false)), "Renamed");
    let with_markers = |conflict_marker_count| {
        AppFileStatusDetail::Conflicted(ConflictedFileStatus::WithMarkers {
            entry: conflict_entry(),
            conflict_marker_count,
        })
    };
    assert_eq!(label(with_markers(0)), "Resolved");
    assert_eq!(label(with_markers(3)), "Conflicted");
}
