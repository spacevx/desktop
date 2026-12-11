mod changes;
mod contents;

use std::collections::BTreeSet;

use desktop_models::{
    DiffHunk, DiffHunkExpansionType, DiffHunkHeader, DiffLine, DiffLineType, TextDiff,
};

use super::{
    DiffSyntax, FileVersion, LineStyle, SyntaxSpan, TokenClass, VersionSyntax, highlight_version,
    line_filters, styled_ranges,
};
use crate::{DiffRowKind, HunkExpansion, build_diff_rows};

fn line(text: &str, old: Option<usize>, new: Option<usize>) -> DiffLine {
    let line_type = match text.chars().next() {
        Some('+') => DiffLineType::Add,
        Some('-') => DiffLineType::Delete,
        Some('@') => DiffLineType::Hunk,
        _ => DiffLineType::Context,
    };
    DiffLine::new(text.to_owned(), line_type, Some(0), old, new)
}

pub(super) fn text_diff(lines: Vec<DiffLine>) -> TextDiff {
    TextDiff {
        hunks: vec![DiffHunk {
            header: DiffHunkHeader::new(1, 1, 1, 1),
            unified_diff_end: lines.len() - 1,
            lines,
            unified_diff_start: 0,
            expansion_type: DiffHunkExpansionType::None,
        }],
        ..TextDiff::default()
    }
}

fn mixed() -> TextDiff {
    text_diff(vec![
        line("@@ -1,3 +1,3 @@", None, None),
        line(" fn main() {", Some(1), Some(1)),
        line("-    let a = 1;", Some(2), None),
        line("+    let a = 2;", None, Some(2)),
        line(" }", Some(3), Some(3)),
    ])
}

fn span(range: std::ops::Range<usize>, class: TokenClass) -> SyntaxSpan {
    SyntaxSpan { range, class }
}

fn version(lines: &[(usize, Vec<SyntaxSpan>)]) -> VersionSyntax {
    lines
        .iter()
        .map(|(number, spans)| (*number, spans.clone().into_boxed_slice()))
        .collect()
}

#[test]
fn reads_context_lines_from_the_old_version_when_lines_were_deleted() {
    let filters = line_filters(&mixed());
    assert_eq!(filters.old, BTreeSet::from([0, 1, 2]));
    assert_eq!(filters.new, BTreeSet::from([1]));
}

#[test]
fn reads_every_line_from_the_new_version_when_lines_were_only_added() {
    let diff = text_diff(vec![
        line("@@ -1,2 +1,3 @@", None, None),
        line(" one", Some(1), Some(1)),
        line("+two", None, Some(2)),
        line(" three", Some(2), Some(3)),
    ]);
    let filters = line_filters(&diff);
    assert!(filters.old.is_empty());
    assert_eq!(filters.new, BTreeSet::from([0, 1, 2]));
}

#[test]
fn finds_the_spans_of_each_row_in_the_version_it_shows() {
    let keyword = vec![span(0..2, TokenClass::Keyword)];
    let string = vec![span(4..7, TokenClass::String)];
    let syntax = DiffSyntax::new(
        version(&[(1, keyword.clone()), (2, string.clone())]),
        version(&[(2, keyword.clone()), (3, string.clone())]),
    );
    let rows = build_diff_rows(&mixed(), HunkExpansion::Disabled);
    let found: Vec<_> = rows.iter().map(|row| (row.kind, syntax.row(row))).collect();
    assert_eq!(found[0], (DiffRowKind::Hunk, None));
    assert_eq!(found[1], (DiffRowKind::Context, Some(keyword.as_slice())));
    assert_eq!(found[2], (DiffRowKind::Deleted, Some(string.as_slice())));
    assert_eq!(found[3], (DiffRowKind::Added, Some(keyword.as_slice())));
    assert_eq!(found[4], (DiffRowKind::Context, Some(string.as_slice())));
    assert_eq!(syntax.line(FileVersion::New, 1), None);
}

#[test]
fn keeps_the_syntax_outside_of_the_changed_range() {
    let content = "let name = \"world\";";
    let spans = [
        span(0..3, TokenClass::Keyword),
        span(11..18, TokenClass::String),
    ];
    let styled: Vec<_> = styled_ranges(content, &spans, Some(13..16)).collect();
    assert_eq!(
        styled,
        [
            (0..3, LineStyle::Syntax(TokenClass::Keyword)),
            (11..13, LineStyle::Syntax(TokenClass::String)),
            (13..16, LineStyle::Changed),
            (16..18, LineStyle::Syntax(TokenClass::String)),
        ]
    );
    let plain: Vec<_> = styled_ranges(content, &spans, None).collect();
    assert_eq!(plain.len(), 2);
}

#[test]
fn drops_ranges_that_do_not_fit_the_displayed_text() {
    let content = "é = 1";
    let spans = [
        span(0..1, TokenClass::Variable),
        span(4..9, TokenClass::Number),
        span(4..5, TokenClass::Number),
    ];
    let styled: Vec<_> = styled_ranges(content, &spans, Some(1..3)).collect();
    assert_eq!(styled, [(4..5, LineStyle::Syntax(TokenClass::Number))]);
}

#[test]
fn highlights_the_requested_lines_in_display_coordinates() {
    let source = "package main\n\nfunc main() {\n\tname := \"world\"\n}\n";
    let syntax = highlight_version("main.go", Some(source), &BTreeSet::from([3]));
    assert_eq!(syntax.keys().copied().collect::<Vec<_>>(), [4]);
    let spans = syntax.get(&4).unwrap();
    let displayed = "        name := \"world\"";
    let string = spans
        .iter()
        .find(|span| span.class == TokenClass::String)
        .unwrap();
    assert_eq!(displayed.get(string.range.clone()).unwrap(), "\"world\"");
}

#[test]
fn highlights_nothing_without_contents_or_a_known_language() {
    let lines = BTreeSet::from([0]);
    assert!(highlight_version("main.go", None, &lines).is_empty());
    assert!(highlight_version("notes.txt", Some("text"), &lines).is_empty());
}
