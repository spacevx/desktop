use std::fs;

use desktop_models::{AppFileStatusDetail, DiffSelection, InitialSelection, TextDiff};

use super::{discard_changes_from_selection, parse_tree_entry};
use crate::{
    diff::tests::support::working_directory_text_diff,
    test_support::{TestRepository, block_on, fixture_repository, git},
};

const FILE_PATH: &str = "modified-file.md";

fn none() -> DiffSelection {
    DiffSelection::from_initial_selection(InitialSelection::None)
}

fn diff_of(repository: &TestRepository) -> TextDiff {
    working_directory_text_diff(repository, FILE_PATH, AppFileStatusDetail::Modified)
}

fn contents_of(repository: &TestRepository) -> String {
    fs::read_to_string(repository.path().join(FILE_PATH)).unwrap()
}

fn discard(repository: &TestRepository, diff: &TextDiff, selection: &DiffSelection) {
    block_on(discard_changes_from_selection(
        &git(),
        &repository.repository,
        FILE_PATH,
        diff,
        selection,
    ))
    .unwrap();
}

fn difference_after_discarding(repository: &TestRepository, selection: &DiffSelection) -> String {
    let previous_contents = contents_of(repository);
    discard(repository, &diff_of(repository), selection);
    difference(&previous_contents, &contents_of(repository))
}

fn difference(before: &str, after: &str) -> String {
    let before = before.replace("\r\n", "\n");
    let after = after.replace("\r\n", "\n");
    let old: Vec<&str> = before.lines().collect();
    let new: Vec<&str> = after.lines().collect();
    let prefix = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
    let suffix = old[prefix..]
        .iter()
        .rev()
        .zip(new[prefix..].iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    let removed = &old[prefix..old.len() - suffix];
    let added = &new[prefix..new.len() - suffix];
    let start = prefix + 1;
    let header = format!("@@ -{start},{} +{start},{} @@", removed.len(), added.len());
    let removed = removed.iter().map(|line| format!("-{line}"));
    let added = added.iter().map(|line| format!("+{line}"));
    std::iter::once(header)
        .chain(removed)
        .chain(added)
        .collect::<Vec<_>>()
        .join("\n")
}

fn interactive_range_selection(diff: &TextDiff, index: usize) -> DiffSelection {
    let hunk = diff
        .hunks
        .iter()
        .find(|hunk| (hunk.unified_diff_start..=hunk.unified_diff_end).contains(&index))
        .unwrap();
    let relative_index = index - hunk.unified_diff_start;
    let is_includeable = |relative: &usize| hunk.lines[*relative].is_includeable_line();
    let first = (0..=relative_index)
        .rev()
        .take_while(is_includeable)
        .last()
        .unwrap();
    let last = (relative_index..hunk.lines.len())
        .take_while(is_includeable)
        .last()
        .unwrap();
    none().with_range_selection(hunk.unified_diff_start + first, last - first + 1, true)
}

#[test]
fn does_not_change_the_file_when_an_empty_selection_is_passed() {
    let repository = fixture_repository("repo-with-changes");
    let previous_diff = diff_of(&repository);

    discard(&repository, &previous_diff, &none());

    assert_eq!(diff_of(&repository).text, previous_diff.text);
}

#[test]
fn discards_all_file_changes_when_a_full_selection_is_passed() {
    let repository = fixture_repository("repo-with-changes");
    let selection = DiffSelection::from_initial_selection(InitialSelection::All);

    discard(&repository, &diff_of(&repository), &selection);

    let diff = diff_of(&repository);
    assert_eq!(diff.text, "");
    assert_eq!(diff.hunks.len(), 0);
}

#[test]
fn re_adds_a_single_removed_line() {
    let repository = fixture_repository("repo-with-changes");
    let selection = none().with_line_selection(4, true);

    assert_eq!(
        difference_after_discarding(&repository, &selection),
        "@@ -7,0 +7,1 @@\n+Aliquam leo ipsum, laoreet sed libero at, mollis pulvinar arcu. Nullam porttitor"
    );
}

#[test]
fn re_adds_a_removed_hunk() {
    let repository = fixture_repository("repo-with-changes");
    let selection = interactive_range_selection(&diff_of(&repository), 4);

    assert_eq!(
        difference_after_discarding(&repository, &selection),
        "@@ -7,0 +7,4 @@
+Aliquam leo ipsum, laoreet sed libero at, mollis pulvinar arcu. Nullam porttitor
+nisl eget hendrerit vestibulum. Curabitur ornare id neque ac tristique. Cras in
+eleifend mi.
+"
    );
}

#[test]
fn removes_an_added_line() {
    let repository = fixture_repository("repo-with-changes");
    let selection = none().with_line_selection(16, true);

    assert_eq!(
        difference_after_discarding(&repository, &selection),
        "@@ -21,1 +21,0 @@\n-nisl eget hendrerit vestibulum. Curabitur ornare id neque ac tristique. Cras in"
    );
}

#[test]
fn removes_an_added_hunk() {
    let repository = fixture_repository("repo-with-changes");
    let selection = interactive_range_selection(&diff_of(&repository), 16);

    assert_eq!(
        difference_after_discarding(&repository, &selection),
        "@@ -20,4 +20,0 @@
-Aliquam leo ipsum, laoreet sed libero at, mollis pulvinar arcu. Nullam porttitor
-nisl eget hendrerit vestibulum. Curabitur ornare id neque ac tristique. Cras in
-eleifend mi.
-"
    );
}

#[test]
fn reads_the_mode_and_object_id_of_a_tree_entry() {
    let entry = parse_tree_entry("100644 blob 257cc5642cb1a054f08cc83f2d943e56fd3ebe99\tfoo\n");
    let entry = entry.unwrap();
    assert_eq!(entry.mode, "100644");
    assert_eq!(entry.object_id, "257cc5642cb1a054f08cc83f2d943e56fd3ebe99");

    assert!(parse_tree_entry("").is_none());
    assert!(parse_tree_entry("100644 blob").is_none());
}
