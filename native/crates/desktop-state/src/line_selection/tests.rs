use desktop_models::{CommitContext, DiffSelection, DiffSelectionType, InitialSelection};
use futures_lite::future::block_on;

use super::{DiffRangeType, LineDrag, discard_label, group_range_type, is_line_shown_selected};
use crate::{
    ChangesState, HunkExpansion, PartialSelections, WhitespaceVisibility, build_diff_rows,
    commit_changes, load_changes_diff, load_snapshot, test_support::TestRepository,
};

const ORIGINAL: &str = "one\ntwo\nthree\nfour\nfive\nsix\nseven\neight\nnine\nten\n";
const CHANGED: &str = "one\nTWO\nthree\nfour\nfive\nsix\nseven\neight\nNINE\nten\n";

fn all() -> DiffSelection {
    DiffSelection::from_initial_selection(InitialSelection::All)
}

#[test]
fn a_drag_selects_or_clears_every_line_it_covers() {
    let selection = all().with_selectable_lines([2, 3, 4, 5].into_iter().collect());
    let drag = LineDrag::start(4, true).extended_to(2);
    assert!(drag.contains(3));
    assert!(!drag.contains(5));
    let cleared = drag.applied_to(&selection);
    assert!(!cleared.is_selected(2));
    assert!(!cleared.is_selected(4));
    assert!(cleared.is_selected(5));
    assert_eq!(cleared.selection_type(), DiffSelectionType::Partial);
    let restored = LineDrag::start(3, false)
        .extended_to(5)
        .applied_to(&cleared);
    assert!(restored.is_selected(3));
    assert!(!restored.is_selected(2));
}

#[test]
fn shows_the_pending_drag_over_the_stored_selection() {
    let selection = all().with_line_selection(7, false);
    let drag = LineDrag::start(6, true);
    assert!(!is_line_shown_selected(6, &selection, Some(&drag)));
    assert!(is_line_shown_selected(8, &selection, Some(&drag)));
    assert!(!is_line_shown_selected(7, &selection, None));
    let selecting = LineDrag::start(7, false);
    assert!(is_line_shown_selected(7, &selection, Some(&selecting)));
}

#[test]
fn names_the_discard_entry_after_the_kind_of_lines() {
    assert_eq!(
        discard_label(DiffRangeType::Additions, 1),
        "Discard added line…"
    );
    assert_eq!(
        discard_label(DiffRangeType::Deletions, 3),
        "Discard removed lines…"
    );
    assert_eq!(
        discard_label(DiffRangeType::Mixed, 2),
        "Discard modified lines…"
    );
}

fn changes(test: &TestRepository) -> ChangesState {
    let snapshot = block_on(load_snapshot(&test.git, &test.repository)).unwrap();
    let mut changes = ChangesState::default();
    changes.update_from_status(
        &snapshot.status.unwrap().working_directory,
        PartialSelections::Keep,
    );
    changes
}

#[test]
fn describes_a_group_from_its_rows() {
    let test = TestRepository::empty();
    test.write("numbers.txt", ORIGINAL);
    test.commit_all("initial");
    test.write("numbers.txt", CHANGED);
    let changes = changes(&test);
    let file = changes.selected_file().unwrap();
    let diff = block_on(load_changes_diff(
        &test.git,
        &test.repository,
        file,
        WhitespaceVisibility::Shown,
    ))
    .unwrap();
    let rows = build_diff_rows(diff.as_text().unwrap(), HunkExpansion::Disabled);
    let group = rows.iter().find_map(|row| row.group).unwrap();
    assert_eq!(
        group_range_type(&rows, group.first_line),
        Some(DiffRangeType::Mixed)
    );
    assert_eq!(group_range_type(&rows, 999), None);
}

#[test]
fn commits_only_the_lines_left_selected() {
    let test = TestRepository::empty();
    test.write("numbers.txt", ORIGINAL);
    test.commit_all("initial");
    test.write("numbers.txt", CHANGED);
    let mut changes = changes(&test);
    let file = changes.selected_file().unwrap().clone();
    let diff = block_on(load_changes_diff(
        &test.git,
        &test.repository,
        &file,
        WhitespaceVisibility::Shown,
    ))
    .unwrap();
    let rows = build_diff_rows(diff.as_text().unwrap(), HunkExpansion::Disabled);
    assert!(changes.apply_diff(&file.id(), diff));
    let last_group = rows.iter().rev().find_map(|row| row.group).unwrap();
    let selection = &changes.selected_file().unwrap().selection;
    let drag = LineDrag::start(last_group.first_line, true)
        .extended_to(last_group.first_line + last_group.line_count - 1);
    assert!(changes.set_file_selection(&file.id(), drag.applied_to(selection)));
    assert_eq!(
        changes.selected_file().unwrap().selection.selection_type(),
        DiffSelectionType::Partial
    );

    let context = CommitContext {
        summary: "Change two".to_owned(),
        description: None,
        is_amend: false,
        trailers: Vec::new(),
    };
    let files = changes.included_files();
    block_on(commit_changes(
        &test.git,
        &test.repository,
        &context,
        &files,
    ))
    .unwrap();

    let committed = test.run(&["show", "HEAD:numbers.txt"]);
    assert_eq!(
        committed.stdout_text(),
        "one\nTWO\nthree\nfour\nfive\nsix\nseven\neight\nnine\nten\n"
    );
    let remaining = test.run(&["diff", "--", "numbers.txt"]);
    let remaining = remaining.stdout_text();
    assert!(remaining.contains("-nine"));
    assert!(remaining.contains("+NINE"));
    assert!(!remaining.contains("TWO"));
}
