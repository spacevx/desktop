use desktop_models::{
    AppFileStatus, AppFileStatusDetail, DiffSelection, InitialSelection, TextDiff,
    WorkingDirectoryFileChange,
};

use super::{format_patch, format_patch_to_discard_changes};
use crate::{
    ChangedFile, DiffContext, GitError, convert_diff,
    diff::tests::support::{expect_text, working_directory_text_diff},
    diff_parser::parse_diff,
    test_support::{
        TestRepository, block_on, empty_directory, file_change, fixture_repository, git,
    },
};

const MODIFIED_FILE: &str = "modified-file.md";
const EXPECTED_PATCH_WITH_ONLY_THE_ADDITION: &str = "\
--- a/modified-file.md
+++ b/modified-file.md
@@ -1,33 +1,34 @@
 Lorem ipsum dolor sit amet, consectetur adipiscing elit. Cras mi urna,
 ullamcorper sit amet tellus eget, congue ornare leo. Donec dapibus sem quis sem
 commodo, id ultricies ligula varius. Vestibulum ante ipsum primis in faucibus
 orci luctus et ultrices posuere cubilia Curae; Maecenas efficitur lacus ac
 tortor placerat facilisis. Ut sed ex tortor. Duis consectetur at ex vel mattis.
\x20
 Aliquam leo ipsum, laoreet sed libero at, mollis pulvinar arcu. Nullam porttitor
 nisl eget hendrerit vestibulum. Curabitur ornare id neque ac tristique. Cras in
 eleifend mi.
\x20
 Donec sit amet posuere nibh, sed laoreet nisl. Pellentesque a consectetur
 turpis. Curabitur varius ex nisi, vitae vestibulum augue cursus sit amet. Morbi
 non vestibulum velit. Integer consectetur lacus vitae erat pellentesque
 tincidunt. Nullam id nunc rhoncus, ultrices orci bibendum, blandit orci. Morbi
 vitae accumsan metus, et cursus diam. Sed mi augue, sollicitudin imperdiet
 semper ac, scelerisque vitae nulla. Nam cursus est massa, et tincidunt lectus
 consequat vel. Nunc commodo elementum metus, vel pellentesque est efficitur sit
 amet. Aliquam rhoncus, diam vel pulvinar eleifend, massa tellus lobortis elit,
 quis cursus justo tellus vel magna. Quisque placerat nunc non nibh porttitor,
 vel sagittis nisl rutrum. Proin enim augue, condimentum sit amet suscipit id,
 tempor a ligula. Proin pretium ipsum vel nulla sollicitudin mollis. Morbi
 elementum neque id tellus gravida rhoncus.
\x20
 Ut fringilla, orci id consequat sodales, tellus tellus interdum risus, eleifend
 vestibulum velit nunc sit amet nulla. Ut tristique, diam ut rhoncus commodo,
 libero tellus maximus ex, vel rutrum mauris purus vel enim. Donec accumsan nulla
  id purus lacinia venenatis. Phasellus convallis ex et vulputate aliquet. Ut
  porttitor diam magna, vel porttitor tortor ornare et. Suspendisse eleifend
  sagittis tempus. Pellentesque mollis dolor id lectus lobortis vulputate. Etiam
  eu lacus sit amet mauris ornare dictum. Integer erat nisi, semper ut augue
  vitae, cursus pulvinar lorem. Suspendisse potenti. Mauris eleifend elit ac
  sodales posuere. Cras ultrices, ex in porta volutpat, libero sapien blandit
  urna, ac porta justo leo sed magna.
+line 1
";

fn all() -> DiffSelection {
    DiffSelection::from_initial_selection(InitialSelection::All)
}

fn none() -> DiffSelection {
    DiffSelection::from_initial_selection(InitialSelection::None)
}

fn parse_text_diff(diff: &str) -> TextDiff {
    let raw_diff = parse_diff(diff).unwrap();
    let repository = empty_directory();
    let status = AppFileStatus::new(AppFileStatusDetail::Modified);
    let output = block_on(convert_diff(
        &git(),
        &repository.repository,
        ChangedFile::new("file.txt", &status),
        raw_diff,
        &DiffContext::new("HEAD", "HEAD"),
    ))
    .unwrap();
    expect_text(output)
}

fn modified_file_diff(repository: &TestRepository) -> TextDiff {
    working_directory_text_diff(repository, MODIFIED_FILE, AppFileStatusDetail::Modified)
}

fn modified_file(selection: DiffSelection) -> WorkingDirectoryFileChange {
    file_change(MODIFIED_FILE, AppFileStatusDetail::Modified).with_selection(selection)
}

fn file_md(detail: AppFileStatusDetail, selection: DiffSelection) -> WorkingDirectoryFileChange {
    file_change("file.md", detail).with_selection(selection)
}

fn patch_without_hunk(unselected_hunk: usize) -> String {
    let repository = fixture_repository("repo-with-changes");
    let diff = modified_file_diff(&repository);
    let hunk = &diff.hunks[unselected_hunk];
    let selection = all().with_range_selection(
        hunk.unified_diff_start,
        hunk.unified_diff_end - hunk.unified_diff_start,
        false,
    );

    let patch = format_patch(&modified_file(selection), &diff).unwrap();

    assert!(patch.contains("--- a/modified-file.md\n"));
    assert!(patch.contains("+++ b/modified-file.md\n"));
    patch
}

#[test]
fn creates_right_patch_when_first_hunk_is_selected() {
    assert!(patch_without_hunk(1).contains("@@ -4,10 +4,6 @@"));
}

#[test]
fn creates_right_patch_when_second_hunk_is_selected() {
    assert!(patch_without_hunk(0).contains("@@ -21,6 +17,10 @@"));
}

#[test]
fn creates_right_patch_when_first_and_third_hunk_is_selected() {
    assert!(patch_without_hunk(1).contains("@@ -31,3 +31,8 @@"));
}

#[test]
fn creates_the_right_patch_when_an_addition_is_selected_but_preceding_deletions_are_not() {
    let repository = fixture_repository("repo-with-changes");
    repository.write(MODIFIED_FILE, "line 1\n");
    let diff = modified_file_diff(&repository);
    let hunk = &diff.hunks[0];
    let selection = hunk.lines.iter().zip(hunk.unified_diff_start..).fold(
        all(),
        |selection, (line, absolute_index)| {
            selection.with_line_selection(absolute_index, line.text == "+line 1")
        },
    );

    let patch = format_patch(&modified_file(selection), &diff).unwrap();

    assert_eq!(patch, EXPECTED_PATCH_WITH_ONLY_THE_ADDITION);
}

#[test]
fn does_not_include_unselected_added_lines_as_context() {
    let diff = parse_text_diff(
        "--- a/file.md\n+++ b/file.md\n@@ -10,2 +10,4 @@\n context\n+added line 1\n+added line 2\n context",
    );
    let file = file_md(
        AppFileStatusDetail::Modified,
        none().with_line_selection(3, true),
    );

    let patch = format_patch(&file, &diff).unwrap();

    assert_eq!(
        patch,
        "--- a/file.md\n+++ b/file.md\n@@ -10,2 +10,3 @@\n context\n+added line 2\n context\n"
    );
}

#[test]
fn rewrites_hunk_header_when_necessary() {
    let diff = parse_text_diff(
        "--- /dev/null\n+++ b/file.md\n@@ -0,2 +1,2 @@\n+added line 1\n+added line 2",
    );
    let file = file_md(
        AppFileStatusDetail::New,
        none().with_line_selection(2, true),
    );

    let patch = format_patch(&file, &diff).unwrap();

    assert!(patch.contains("@@ -0,0 +1 @@"));
    assert!(patch.contains("+added line 2"));
}

#[test]
fn includes_empty_context_lines() {
    let diff = parse_text_diff("--- a/file.md\n+++ b/file.md\n@@ -1 +1,2 @@\n \n+added line 2");
    let file = file_md(
        AppFileStatusDetail::Modified,
        none().with_line_selection(2, true),
    );

    let patch = format_patch(&file, &diff).unwrap();

    assert!(patch.contains("@@ -1 +1,2 @@"));
    assert!(patch.contains(' '));
    assert!(patch.contains("+added line 2"));
}

const NO_NEWLINE_DIFF: &str = "--- a/file.md\n+++ b/file.md\n@@ -23,5 +24,5 @@ and more stuff\n \n \n \n-\n-and fun stuff? I dnno\n\\ No newline at end of file\n+and fun stuff? I dnno\n+it could be,";

#[test]
fn creates_the_right_patch_when_a_no_newline_marker_is_involved() {
    let diff = parse_text_diff(NO_NEWLINE_DIFF);
    let file = file_md(
        AppFileStatusDetail::Modified,
        none().with_line_selection(7, true),
    );

    let patch = format_patch(&file, &diff).unwrap();

    assert!(patch.contains("\\ No newline at end of file"));
    assert!(patch.contains("+it could be"));
    assert_eq!(
        patch,
        "--- a/file.md\n+++ b/file.md\n@@ -23,5 +24,6 @@\n \n \n \n \n and fun stuff? I dnno\n\\ No newline at end of file\n+it could be,\n"
    );
}

#[test]
fn rejects_a_selection_without_any_change() {
    let diff = parse_text_diff(NO_NEWLINE_DIFF);
    let file = file_md(AppFileStatusDetail::Modified, none());

    let error = format_patch(&file, &diff).unwrap_err();

    assert!(matches!(
        &error,
        GitError::UnexpectedOutput {
            name: "formatPatch",
            detail,
        } if detail == "Could not generate a patch, no changes"
    ));
}

#[test]
fn drops_unselected_lines_of_a_new_file() {
    let diff = parse_text_diff(
        "--- /dev/null\n+++ b/file.md\n@@ -0,0 +1,3 @@\n+added line 1\n+added line 2\n+added line 3",
    );
    let selection = none().with_line_selection(2, true);

    for detail in [AppFileStatusDetail::New, AppFileStatusDetail::Untracked] {
        let patch = format_patch(&file_md(detail, selection.clone()), &diff).unwrap();

        assert_eq!(
            patch,
            "--- /dev/null\n+++ b/file.md\n@@ -0,0 +1 @@\n+added line 2\n"
        );
    }
}

#[test]
fn reverses_the_selected_lines_to_discard_them() {
    let diff = parse_text_diff(
        "--- a/file.md\n+++ b/file.md\n@@ -10,4 +10,4 @@\n context\n-removed line 1\n-removed line 2\n+added line 1\n+added line 2\n context",
    );
    let selection = none()
        .with_line_selection(2, true)
        .with_line_selection(5, true);

    let patch = format_patch_to_discard_changes("file.md", &diff, &selection);

    assert_eq!(
        patch.as_deref(),
        Some(
            "--- a/file.md\n+++ b/file.md\n@@ -10,4 +10,4 @@\n context\n+removed line 1\n added line 1\n-added line 2\n context\n"
        )
    );
    assert_eq!(
        format_patch_to_discard_changes("file.md", &diff, &none()),
        None
    );
}
