use desktop_models::{
    DiffHunk, DiffHunkExpansionType, DiffHunkHeader, DiffLine, DiffLineType, TextDiff,
};

use super::{
    ChangeGroup, DiffRow, DiffRowKind, HunkExpansion, HunkHeaderRow, SplitRow, expand_tabs,
    line_number_digit_count, relative_changes, split_diff_rows,
};

fn build_diff_rows(diff: &TextDiff) -> Vec<DiffRow> {
    super::build_diff_rows(diff, HunkExpansion::Disabled)
}

fn line(text: &str, old: Option<usize>, new: Option<usize>) -> DiffLine {
    let line_type = match text.chars().next() {
        Some('+') => DiffLineType::Add,
        Some('-') => DiffLineType::Delete,
        Some('@') => DiffLineType::Hunk,
        _ => DiffLineType::Context,
    };
    DiffLine::new(text.to_owned(), line_type, Some(0), old, new)
}

fn hunk(start: usize, lines: Vec<DiffLine>) -> DiffHunk {
    let lines = lines
        .into_iter()
        .enumerate()
        .map(|(index, line)| DiffLine {
            original_line_number: Some(start + index),
            ..line
        })
        .collect::<Vec<_>>();
    DiffHunk {
        header: DiffHunkHeader::new(1, 1, 1, 1),
        unified_diff_end: start + lines.len() - 1,
        lines,
        unified_diff_start: start,
        expansion_type: DiffHunkExpansionType::None,
    }
}

fn diff(hunks: Vec<DiffHunk>) -> TextDiff {
    TextDiff {
        hunks,
        ..TextDiff::default()
    }
}

fn modified() -> TextDiff {
    diff(vec![
        hunk(
            0,
            vec![
                line("@@ -1,3 +1,3 @@", None, None),
                line(" fn main() {", Some(1), Some(1)),
                line("-    let name = \"world\";", Some(2), None),
                line("+    let name = \"there\";", None, Some(2)),
                line(" }", Some(3), Some(3)),
            ],
        ),
        hunk(
            5,
            vec![
                line("@@ -10,2 +10,4 @@ fn other()", None, None),
                line(" last", Some(10), Some(10)),
                line("+one", None, Some(11)),
                line("+two", None, Some(12)),
            ],
        ),
    ])
}

#[test]
fn builds_one_row_per_line() {
    let rows = build_diff_rows(&modified());
    let kinds: Vec<DiffRowKind> = rows.iter().map(|row| row.kind).collect();
    assert_eq!(
        kinds,
        [
            DiffRowKind::Hunk,
            DiffRowKind::Context,
            DiffRowKind::Deleted,
            DiffRowKind::Added,
            DiffRowKind::Context,
            DiffRowKind::Hunk,
            DiffRowKind::Context,
            DiffRowKind::Added,
            DiffRowKind::Added,
        ]
    );
    assert_eq!(rows[0].content.as_ref(), "@@ -1,3 +1,3 @@");
    assert_eq!(rows[1].content.as_ref(), "fn main() {");
    assert_eq!(
        (rows[1].old_line_number, rows[1].new_line_number),
        (Some(1), Some(1))
    );
    assert_eq!(rows[5].content.as_ref(), "@@ -10,2 +10,4 @@ fn other()");
    assert_eq!(rows[5].diff_line, None);
}

#[test]
fn numbers_changed_lines_by_their_position_in_the_unified_diff() {
    let rows = build_diff_rows(&modified());
    let lines: Vec<Option<usize>> = rows.iter().map(|row| row.diff_line).collect();
    assert_eq!(
        lines,
        [
            None,
            None,
            Some(2),
            Some(3),
            None,
            None,
            None,
            Some(7),
            Some(8)
        ]
    );
    assert_eq!(
        (rows[2].old_line_number, rows[2].new_line_number),
        (Some(2), None)
    );
    assert_eq!(
        (rows[3].old_line_number, rows[3].new_line_number),
        (None, Some(2))
    );
    assert_eq!(rows[3].old_line_label, None);
    assert_eq!(rows[3].new_line_label.as_deref(), Some("2"));
    assert_eq!(rows[6].old_line_label.as_deref(), Some("10"));
}

#[test]
fn groups_consecutive_changes() {
    let rows = build_diff_rows(&modified());
    let first = ChangeGroup {
        first_line: 2,
        line_count: 2,
        is_first_row: true,
    };
    assert_eq!(rows[2].group, Some(first));
    assert_eq!(
        rows[3].group,
        Some(ChangeGroup {
            is_first_row: false,
            ..first
        })
    );
    assert_eq!(rows[4].group, None);
    assert_eq!(
        rows[7].group,
        Some(ChangeGroup {
            first_line: 7,
            line_count: 2,
            is_first_row: true,
        })
    );
}

#[test]
fn puts_deleted_lines_before_added_lines_inside_a_group() {
    let rows = build_diff_rows(&diff(vec![hunk(
        0,
        vec![
            line("@@ -1,2 +1,2 @@", None, None),
            line("+new one", None, Some(1)),
            line("-old one", Some(1), None),
            line("-old two", Some(2), None),
        ],
    )]));
    let summary: Vec<(DiffRowKind, &str, Option<usize>)> = rows
        .iter()
        .skip(1)
        .map(|row| (row.kind, row.content.as_ref(), row.diff_line))
        .collect();
    assert_eq!(
        summary,
        [
            (DiffRowKind::Deleted, "old one", Some(2)),
            (DiffRowKind::Deleted, "old two", Some(3)),
            (DiffRowKind::Added, "new one", Some(1)),
        ]
    );
    assert!(rows[1].group.unwrap().is_first_row);
    assert!(rows.iter().all(|row| row.changed_range.is_none()));
}

#[test]
fn highlights_the_changed_part_of_paired_lines() {
    let rows = build_diff_rows(&modified());
    let changed = |index: usize| {
        let row = &rows[index];
        row.changed_range
            .clone()
            .and_then(|range| row.content.get(range).map(str::to_owned))
    };
    assert_eq!(changed(2).as_deref(), Some("world"));
    assert_eq!(changed(3).as_deref(), Some("there"));
    assert_eq!(changed(7), None);
}

#[test]
fn finds_the_ranges_that_differ_between_two_lines() {
    assert_eq!(relative_changes("abcdef", "abXYef"), (2..4, 2..4));
    assert_eq!(relative_changes("abc", "abcd"), (3..3, 3..4));
    assert_eq!(relative_changes("same", "same"), (4..4, 4..4));
    assert_eq!(relative_changes("", "new"), (0..0, 0..3));
    assert_eq!(relative_changes("aXa", "aa"), (1..2, 1..1));
}

#[test]
fn skips_the_inner_highlight_for_very_long_lines() {
    let long = "x".repeat(1024);
    let rows = build_diff_rows(&diff(vec![hunk(
        0,
        vec![
            line(&format!("-{long}"), Some(1), None),
            line("+short", None, Some(1)),
        ],
    )]));
    assert!(rows.iter().all(|row| row.changed_range.is_none()));
}

#[test]
fn expands_tabs_to_the_next_tab_stop() {
    assert_eq!(expand_tabs("\tx", None).0, "        x");
    assert_eq!(expand_tabs("ab\tx", None).0, "ab      x");
    assert_eq!(expand_tabs("12345678\tx", None).0, "12345678        x");
    let (text, range) = expand_tabs("\tété\tfin", Some(1..4));
    assert_eq!(text, "        été     fin");
    assert_eq!(range.and_then(|range| text.get(range)), Some("été"));
    assert_eq!(expand_tabs("abc", Some(1..1)).1, None);
    assert_eq!(expand_tabs("abc", Some(1..3)).1, Some(1..3));
}

#[test]
fn hides_the_carriage_return_of_windows_line_endings() {
    let rows = build_diff_rows(&diff(vec![hunk(
        0,
        vec![
            line(" kept\r", Some(1), Some(1)),
            line("-old\r", Some(2), None),
            line("+new\r", None, Some(2)),
        ],
    )]));
    let contents: Vec<&str> = rows.iter().map(|row| row.content.as_ref()).collect();
    assert_eq!(contents, ["kept", "old", "new"]);
    assert_eq!(rows[1].changed_range, Some(0..3));
}

#[test]
fn carries_the_missing_newline_marker_of_changed_lines() {
    let rows = build_diff_rows(&diff(vec![hunk(
        0,
        vec![
            line("-old", Some(1), None).with_no_trailing_newline(true),
            line("+new", None, Some(1)),
        ],
    )]));
    assert!(rows[0].has_no_trailing_newline);
    assert!(!rows[1].has_no_trailing_newline);
}

#[test]
fn builds_no_rows_without_hunks() {
    assert_eq!(build_diff_rows(&TextDiff::default()), Vec::new());
}

#[test]
fn counts_at_least_three_line_number_digits() {
    assert_eq!(line_number_digit_count(0), 3);
    assert_eq!(line_number_digit_count(7), 3);
    assert_eq!(line_number_digit_count(999), 3);
    assert_eq!(line_number_digit_count(1000), 4);
    assert_eq!(line_number_digit_count(123_456), 6);
}

#[test]
fn describes_the_expansion_of_hunk_headers_only_when_enabled() {
    let mut text = modified();
    text.hunks[1].expansion_type = DiffHunkExpansionType::Both;
    let enabled = super::build_diff_rows(&text, HunkExpansion::Enabled);
    assert_eq!(
        enabled[5].hunk,
        Some(HunkHeaderRow {
            hunk_index: 1,
            expansion: DiffHunkExpansionType::Both,
        })
    );
    assert_eq!(enabled[1].hunk, None);
    let disabled = build_diff_rows(&text);
    assert_eq!(
        disabled[5].hunk.map(|hunk| hunk.expansion),
        Some(DiffHunkExpansionType::None)
    );
}

#[test]
fn numbers_changed_lines_of_an_expanded_diff_in_the_original_diff() {
    let mut text = modified();
    text.hunks[1].lines[2].original_line_number = Some(42);
    let rows = build_diff_rows(&text);
    assert_eq!(rows[7].diff_line, Some(42));
}

#[test]
fn pairs_deleted_and_added_lines_side_by_side() {
    let rows = build_diff_rows(&diff(vec![hunk(
        0,
        vec![
            line("@@ -1,3 +1,4 @@", None, None),
            line(" same", Some(1), Some(1)),
            line("-old one", Some(2), None),
            line("-old two", Some(3), None),
            line("+new one", None, Some(2)),
            line("+new two", None, Some(3)),
            line("+new three", None, Some(4)),
            line(" tail", Some(4), Some(5)),
            line("-gone", Some(5), None),
        ],
    )]));
    let pair = |before, after| SplitRow { before, after };
    assert_eq!(
        split_diff_rows(&rows),
        [
            pair(Some(0), None),
            pair(Some(1), Some(1)),
            pair(Some(2), Some(4)),
            pair(Some(3), Some(5)),
            pair(None, Some(6)),
            pair(Some(7), Some(7)),
            pair(Some(8), None),
        ]
    );
}
