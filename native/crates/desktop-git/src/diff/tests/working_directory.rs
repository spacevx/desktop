use desktop_models::{AppFileStatusDetail, Diff, LineEnding};

use super::support::{
    renamed_from, status, working_directory_change, working_directory_diff,
    working_directory_text_diff,
};
use crate::test_support::{empty_repository, fixture_repository};

#[test]
fn changes_for_text_are_not_set_as_images() {
    let repository = fixture_repository("repo-with-changes");
    let diff = working_directory_text_diff(&repository, "new-file.md", AppFileStatusDetail::New);

    assert_ne!(diff.hunks.len(), 0);
}

#[test]
fn counts_lines_for_new_file() {
    let repository = fixture_repository("repo-with-changes");
    let diff = working_directory_text_diff(&repository, "new-file.md", AppFileStatusDetail::New);

    let lines = &diff.hunks[0].lines;
    assert!(lines[0].text.contains("@@ -0,0 +1,33 @@"));
    assert!(lines[1].text.contains("+Lorem ipsum dolor sit amet,"));
    assert!(
        lines[2]
            .text
            .contains("+ullamcorper sit amet tellus eget, ")
    );
    assert!(
        lines[33]
            .text
            .contains("+ urna, ac porta justo leo sed magna.")
    );
    assert_eq!(diff.max_line_number, 33);
}

#[test]
fn counts_lines_for_modified_file() {
    let repository = fixture_repository("repo-with-changes");
    let diff = working_directory_text_diff(
        &repository,
        "modified-file.md",
        AppFileStatusDetail::Modified,
    );

    let first = &diff.hunks[0].lines;
    assert!(first[0].text.contains("@@ -4,10 +4,6 @@"));
    assert!(first[4].text.contains("-Aliquam leo ipsum"));
    assert!(first[5].text.contains("-nisl eget hendrerit"));
    assert!(first[6].text.contains("-eleifend mi."));
    assert!(first[7].text.contains('-'));

    let second = &diff.hunks[1].lines;
    assert!(second[0].text.contains("@@ -21,6 +17,10 @@"));
    assert!(second[4].text.contains("+Aliquam leo ipsum"));
    assert!(second[5].text.contains("+nisl eget hendrerit"));
    assert!(second[6].text.contains("+eleifend mi."));
    assert!(second[7].text.contains('+'));
}

#[test]
fn counts_lines_for_staged_file() {
    let repository = fixture_repository("repo-with-changes");
    let diff =
        working_directory_text_diff(&repository, "staged-file.md", AppFileStatusDetail::Modified);

    let first = &diff.hunks[0].lines;
    assert!(first[0].text.contains("@@ -2,7 +2,7 @@ "));
    assert!(first[4].text.contains(
        "-tortor placerat facilisis. Ut sed ex tortor. Duis consectetur at ex vel mattis."
    ));
    assert!(first[5].text.contains("+tortor placerat facilisis."));

    let second = &diff.hunks[1].lines;
    assert!(second[0].text.contains("@@ -17,9 +17,7 @@ "));
    assert!(second[4].text.contains("-vel sagittis nisl rutrum. "));
    assert!(
        second[5]
            .text
            .contains("-tempor a ligula. Proin pretium ipsum ")
    );
    assert!(
        second[6]
            .text
            .contains("-elementum neque id tellus gravida rhoncus.")
    );
    assert!(second[7].text.contains("+vel sagittis nisl rutrum."));
}

#[test]
fn displays_a_binary_diff_for_a_docx_file() {
    let repository = fixture_repository("diff-rendering-docx");
    let changed = repository.git(&["status", "--porcelain", "-z"]);
    assert_eq!(changed.stdout_text(), " M word-doc.docx\0");

    let file = working_directory_change("word-doc.docx", status(AppFileStatusDetail::Modified));
    assert_eq!(working_directory_diff(&repository, &file), Diff::Binary);
}

#[test]
fn is_empty_for_a_renamed_file() {
    let repository = empty_repository();
    repository.write("foo", "foo\n");
    repository.git(&["add", "foo"]);
    repository.git(&["commit", "-m", "Initial commit"]);
    repository.git(&["mv", "foo", "bar"]);

    let file = working_directory_change("bar", renamed_from("foo"));
    let Diff::Text(diff) = working_directory_diff(&repository, &file) else {
        panic!("expected a text diff");
    };
    assert_eq!(diff.hunks.len(), 0);
}

#[test]
fn only_shows_modifications_after_move_for_a_renamed_and_modified_file() {
    let repository = empty_repository();
    repository.write("foo", "foo\n");
    repository.git(&["add", "foo"]);
    repository.git(&["commit", "-m", "Initial commit"]);
    repository.git(&["mv", "foo", "bar"]);
    repository.write("bar", "bar\n");

    let file = working_directory_change("bar", renamed_from("foo"));
    let Diff::Text(diff) = working_directory_diff(&repository, &file) else {
        panic!("expected a text diff");
    };
    assert_eq!(diff.hunks.len(), 1);
    let lines = &diff.hunks[0].lines;
    assert_eq!(lines.len(), 3);
    assert_eq!(lines[1].text, "-foo");
    assert_eq!(lines[2].text, "+bar");
}

#[test]
fn handles_unborn_repository_with_mixed_state() {
    let repository = empty_repository();
    repository.write("foo", "WRITING THE FIRST LINE\n");
    repository.git(&["add", "foo"]);
    repository.write("foo", "WRITING OVER THE TOP\n");

    let diff = working_directory_text_diff(&repository, "foo", AppFileStatusDetail::New);
    assert_eq!(diff.hunks.len(), 1);
    let lines = &diff.hunks[0].lines;
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[1].text, "+WRITING OVER THE TOP");
}

fn lines_joined_with(line_ending: &str) -> String {
    [
        "WRITING MANY LINES ",
        " USING THIS LINE ENDING ",
        " TO SHOW THAT GIT",
        " WILL INSERT IT WITHOUT CHANGING THING ",
        " HA HA BUSINESS",
    ]
    .join(line_ending)
}

#[test]
fn displays_line_endings_change_from_lf_to_crlf() {
    let repository = empty_repository();
    repository.write("foo", &lines_joined_with("\r\n"));
    repository.git(&["add", "foo"]);
    repository.git(&["commit", "-m", "commit first file with LF"]);
    repository.git(&["config", "core.autocrlf", "true"]);
    repository.write("foo", &lines_joined_with("\n\n"));

    let diff = working_directory_text_diff(&repository, "foo", AppFileStatusDetail::Modified);
    let change = diff.line_endings_change.unwrap();
    assert_eq!(change.from, LineEnding::Lf);
    assert_eq!(change.to, LineEnding::CrLf);
}

#[test]
fn displays_unicode_characters() {
    let repository = empty_repository();
    let test_string = "here are some cool characters: • é  漢字";
    repository.write("foo", test_string);

    let diff = working_directory_text_diff(&repository, "foo", AppFileStatusDetail::Untracked);
    assert_eq!(diff.text, format!("@@ -0,0 +1 @@\n+{test_string}"));
    assert!(!diff.has_hidden_bidi_characters);
}

#[test]
fn flags_hidden_bidirectional_characters() {
    let repository = empty_repository();
    repository.write("foo", "access\u{202E}level\n");

    let diff = working_directory_text_diff(&repository, "foo", AppFileStatusDetail::Untracked);
    assert!(diff.has_hidden_bidi_characters);
}
