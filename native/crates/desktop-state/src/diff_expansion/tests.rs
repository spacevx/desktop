use desktop_git::{GitCommand, parse_diff};
use desktop_models::{
    AppFileStatusDetail, DiffLineType, DiffSelection, InitialSelection, TextDiff,
    WorkingDirectoryFileChange,
};
use futures_lite::future::block_on;

use super::{
    ExpansionDirection, expand_text_diff_hunk, expand_whole_text_diff, load_diff_file_contents,
    text_diff_with_bottom_dummy_hunk,
};
use crate::test_support::TestRepository;

struct Prepared {
    diff: TextDiff,
    new_lines: Vec<String>,
}

fn prepare(line_count: usize, changed: &[usize]) -> Prepared {
    let mut lines: Vec<String> = (0..line_count).map(|value| value.to_string()).collect();
    let original = lines.join("\n");
    for line in changed {
        lines.insert(*line, "added line".to_owned());
    }
    let test = TestRepository::empty();
    test.write("original", &original);
    test.write("changed", &lines.join("\n"));
    let command = GitCommand::new("test", test.path())
        .args(["diff", "--no-index", "-U3", "original", "changed"])
        .success_exit_codes(&[0, 1]);
    let output = block_on(test.git.run(command)).unwrap();
    let raw = parse_diff(&output.stdout_text()).unwrap();
    let diff = TextDiff {
        text: raw.contents,
        hunks: raw.hunks,
        line_endings_change: None,
        max_line_number: raw.max_line_number,
        has_hidden_bidi_characters: raw.has_hidden_bidi_characters,
    };
    let diff = text_diff_with_bottom_dummy_hunk(&diff, line_count, lines.len()).unwrap_or(diff);
    Prepared {
        diff,
        new_lines: lines,
    }
}

fn header(diff: &TextDiff, index: usize) -> (usize, usize, usize, usize) {
    let header = diff.hunks[index].header;
    (
        header.old_start_line,
        header.old_line_count,
        header.new_start_line,
        header.new_line_count,
    )
}

#[test]
fn adds_a_dummy_hunk_when_the_last_hunk_does_not_reach_the_bottom() {
    let prepared = prepare(100, &[30]);
    let last = prepared.diff.hunks.last().unwrap();
    assert_eq!(last.lines.len(), 1);
    assert_eq!(last.lines[0].line_type, DiffLineType::Hunk);
    assert_eq!(last.lines[0].text, "");
    assert_eq!(last.lines[0].new_line_number, None);
}

#[test]
fn adds_no_dummy_hunk_when_the_last_hunk_reaches_the_bottom() {
    let prepared = prepare(100, &[99]);
    assert_eq!(prepared.diff.hunks.last().unwrap().lines.len(), 6);
}

#[test]
fn expands_the_first_hunk_up() {
    let prepared = prepare(100, &[30]);
    let expanded = expand_text_diff_hunk(
        &prepared.diff,
        0,
        ExpansionDirection::Up,
        &prepared.new_lines,
    )
    .unwrap();
    assert_eq!(header(&expanded, 0), (8, 26, 8, 27));
    assert_eq!(expanded.hunks[0].lines[0].line_type, DiffLineType::Hunk);

    let prepared = prepare(100, &[15]);
    let expanded = expand_text_diff_hunk(
        &prepared.diff,
        0,
        ExpansionDirection::Up,
        &prepared.new_lines,
    )
    .unwrap();
    assert_eq!(header(&expanded, 0), (1, 18, 1, 19));
}

#[test]
fn expands_the_hunk_before_the_dummy_hunk_down() {
    let prepared = prepare(100, &[15]);
    let index = prepared.diff.hunks.len() - 2;
    let expanded = expand_text_diff_hunk(
        &prepared.diff,
        index,
        ExpansionDirection::Down,
        &prepared.new_lines,
    )
    .unwrap();
    assert_eq!(
        header(&expanded, expanded.hunks.len() - 2),
        (13, 26, 13, 27)
    );

    let prepared = prepare(100, &[90]);
    let index = prepared.diff.hunks.len() - 2;
    let expanded = expand_text_diff_hunk(
        &prepared.diff,
        index,
        ExpansionDirection::Down,
        &prepared.new_lines,
    )
    .unwrap();
    assert_eq!(
        header(&expanded, expanded.hunks.len() - 1),
        (88, 13, 88, 14)
    );
}

#[test]
fn merges_hunks_separated_by_a_short_gap() {
    let prepared = prepare(100, &[20, 10]);
    assert_eq!(prepared.diff.hunks.len(), 3);
    let expanded = expand_text_diff_hunk(
        &prepared.diff,
        0,
        ExpansionDirection::Down,
        &prepared.new_lines,
    )
    .unwrap();
    assert_eq!(expanded.hunks.len(), 2);
    assert_eq!(header(&expanded, 0), (8, 16, 8, 18));
    let first = &expanded.hunks[0];
    assert_eq!(
        first.unified_diff_end - first.unified_diff_start + 1,
        first.lines.len()
    );
}

#[test]
fn expands_the_whole_file_with_consecutive_line_numbers() {
    let prepared = prepare(35, &[20, 17, 8, 7, 6]);
    let expanded = expand_whole_text_diff(&prepared.diff, &prepared.new_lines).unwrap();
    assert_eq!(expanded.hunks.len(), 1);
    let lines = &expanded.hunks[0].lines;
    assert_eq!(lines.len(), 41);
    let (mut old, mut new) = (1, 1);
    for line in lines {
        match line.line_type {
            DiffLineType::Add => {
                assert_eq!(line.new_line_number, Some(new));
                new += 1;
            }
            DiffLineType::Delete => {
                assert_eq!(line.old_line_number, Some(old));
                old += 1;
            }
            DiffLineType::Context => {
                assert_eq!(
                    (line.old_line_number, line.new_line_number),
                    (Some(old), Some(new))
                );
                old += 1;
                new += 1;
            }
            DiffLineType::Hunk => {}
        }
    }
}

#[test]
fn keeps_the_original_numbers_of_changed_lines_after_an_expansion() {
    let prepared = prepare(100, &[30]);
    let original: Vec<Option<usize>> = prepared.diff.hunks[0]
        .lines
        .iter()
        .filter(|line| line.is_includeable_line())
        .map(|line| line.original_line_number)
        .collect();
    let expanded = expand_text_diff_hunk(
        &prepared.diff,
        0,
        ExpansionDirection::Up,
        &prepared.new_lines,
    )
    .unwrap();
    let after: Vec<Option<usize>> = expanded.hunks[0]
        .lines
        .iter()
        .filter(|line| line.is_includeable_line())
        .map(|line| line.original_line_number)
        .collect();
    assert_eq!(original, after);
}

#[test]
fn reads_the_committed_and_working_contents_of_a_file() {
    let test = TestRepository::empty();
    test.write("notes.txt", "one\r\ntwo\r\n");
    test.commit_all("initial");
    test.write("notes.txt", "one\ntwo\nthree\n");
    let file = WorkingDirectoryFileChange::new(
        "notes.txt".to_owned(),
        desktop_models::AppFileStatus::new(AppFileStatusDetail::Modified),
        DiffSelection::from_initial_selection(InitialSelection::All),
    );
    let contents = block_on(load_diff_file_contents(&test.git, &test.repository, &file));
    assert_eq!(contents.old_lines, ["one", "two", ""]);
    assert_eq!(contents.new_lines, ["one", "two", "three", ""]);
    assert!(contents.can_be_expanded);
}

#[test]
fn maps_expansion_buttons_to_a_hunk_and_a_direction() {
    use desktop_models::DiffHunkExpansionType;

    use super::expansion_request;

    assert_eq!(
        expansion_request(2, DiffHunkExpansionType::Down),
        Some((1, ExpansionDirection::Down))
    );
    assert_eq!(
        expansion_request(2, DiffHunkExpansionType::Short),
        Some((2, ExpansionDirection::Up))
    );
    assert_eq!(expansion_request(0, DiffHunkExpansionType::Down), None);
    assert_eq!(expansion_request(1, DiffHunkExpansionType::None), None);
}

#[test]
fn expands_and_collapses_the_whole_file() {
    use super::{DiffExpansion, DiffFileContents};

    let prepared = prepare(60, &[30]);
    let contents = DiffFileContents {
        old_lines: (0..60).map(|value| value.to_string()).collect(),
        new_lines: prepared.new_lines.clone(),
        can_be_expanded: true,
    };
    let expansion = DiffExpansion::new(&prepared.diff, &contents).unwrap();
    assert!(expansion.can_expand_whole_file());
    let whole = expansion.expand_whole_file().unwrap();
    assert!(whole.is_whole_file_expanded());
    assert_eq!(whole.text().hunks.len(), 1);
    let collapsed = whole.collapse().unwrap();
    assert_eq!(collapsed.text(), expansion.text());
    assert!(!collapsed.is_whole_file_expanded());
    let refused = DiffFileContents {
        can_be_expanded: false,
        ..contents
    };
    assert!(DiffExpansion::new(&prepared.diff, &refused).is_none());
}
