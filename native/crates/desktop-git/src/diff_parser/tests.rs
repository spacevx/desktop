use desktop_models::{DiffLine, DiffLineType};

use super::{is_hidden_bidi_character, parse_diff};

const CHANGED_FILES: &str = r"diff --git a/app/src/lib/diff-parser.ts b/app/src/lib/diff-parser.ts
index e1d4871..3bd3ee0 100644
--- a/app/src/lib/diff-parser.ts
+++ b/app/src/lib/diff-parser.ts
@@ -18,6 +18,7 @@ export function parseRawDiff(lines: ReadonlyArray<string>): Diff {

     let numberOfUnifiedDiffLines = 0

+
     while (prefixFound) {

       // trim any preceding text
@@ -71,12 +72,9 @@ export function parseRawDiff(lines: ReadonlyArray<string>): Diff {
         diffSections.push(new DiffSection(range, diffLines, startDiffSection, endDiffSection))
       } else {
         const diffBody = diffTextBuffer
-
         let startDiffSection: number = 0
         let endDiffSection: number = 0
-
         const diffLines = diffBody.split('\n')
-
         if (diffSections.length === 0) {
           startDiffSection = 0
           endDiffSection = diffLines.length
@@ -84,10 +82,8 @@ export function parseRawDiff(lines: ReadonlyArray<string>): Diff {
           startDiffSection = numberOfUnifiedDiffLines
           endDiffSection = startDiffSection + diffLines.length
         }
-
         diffSections.push(new DiffSection(range, diffLines, startDiffSection, endDiffSection))
       }
     }
-
     return new Diff(diffSections)
 }
    ";

const NEW_FILE: &str = "diff --git a/testste b/testste
new file mode 100644
index 0000000..f13588b
--- /dev/null
+++ b/testste
@@ -0,0 +1 @@
+asdfasdf
";

const FILE_CONTAINING_HUNK_MARKERS: &str = "diff --git a/test.txt b/test.txt
index 24219cc..bf711a5 100644
--- a/test.txt
+++ b/test.txt
@@ -1 +1 @@
-foo @@
+@@ foo
";

const NEW_FILE_WITHOUT_TRAILING_NEWLINE: &str = "diff --git a/test2.txt b/test2.txt
new file mode 100644
index 0000000..faf7da1
--- /dev/null
+++ b/test2.txt
@@ -0,0 +1 @@
+asdasdasd
\\ No newline at end of file
";

const ADDED_TRAILING_NEWLINE: &str = "diff --git a/test2.txt b/test2.txt
index 1910281..257cc56 100644
--- a/test2.txt
+++ b/test2.txt
@@ -1 +1 @@
-foo
\\ No newline at end of file
+foo
";

const NO_TRAILING_NEWLINE_ON_EITHER_SIDE: &str = "diff --git a/test b/test
index 1910281..ba0e162 100644
--- a/test
+++ b/test
@@ -1 +1 @@
-foo
\\ No newline at end of file
+bar
\\ No newline at end of file
";

const BINARY_FILE: &str = "diff --git a/IMG_2306.CR2 b/IMG_2306.CR2
new file mode 100644
index 0000000..4bf3a64
Binary files /dev/null and b/IMG_2306.CR2 differ
";

const EMPTY_FILE: &str = "new file mode 100644
index 0000000..e69de29
";

const OMITTED_OLD_LINE_COUNT: &str = "diff --git a/testste b/testste
new file mode 100644
index 0000000..f13588b
--- /dev/null
+++ b/testste
@@ -1 +0,0 @@
-asdfasdf
";

fn reinstate_spaces_at_the_start_of_blank_lines(text: &str) -> String {
    text.replace("\n\n", "\n \n")
}

fn assert_line(
    line: &DiffLine,
    text: &str,
    line_type: DiffLineType,
    line_numbers: (Option<usize>, Option<usize>),
) {
    assert_eq!(line.text, text);
    assert_eq!(line.line_type, line_type);
    assert_eq!((line.old_line_number, line.new_line_number), line_numbers);
}

#[test]
fn parses_changed_files() {
    let diff = parse_diff(&reinstate_spaces_at_the_start_of_blank_lines(CHANGED_FILES)).unwrap();
    assert_eq!(diff.hunks.len(), 3);

    let hunk = &diff.hunks[0];
    assert_eq!((hunk.unified_diff_start, hunk.unified_diff_end), (0, 7));
    let lines = &hunk.lines;
    assert_eq!(lines.len(), 8);
    assert_line(
        &lines[0],
        "@@ -18,6 +18,7 @@ export function parseRawDiff(lines: ReadonlyArray<string>): Diff {",
        DiffLineType::Hunk,
        (None, None),
    );
    assert_line(&lines[1], " ", DiffLineType::Context, (Some(18), Some(18)));
    assert_line(
        &lines[2],
        "     let numberOfUnifiedDiffLines = 0",
        DiffLineType::Context,
        (Some(19), Some(19)),
    );
    assert_line(&lines[3], " ", DiffLineType::Context, (Some(20), Some(20)));
    assert_line(&lines[4], "+", DiffLineType::Add, (None, Some(21)));
    assert_line(
        &lines[5],
        "     while (prefixFound) {",
        DiffLineType::Context,
        (Some(21), Some(22)),
    );

    let hunk = &diff.hunks[1];
    assert_eq!((hunk.unified_diff_start, hunk.unified_diff_end), (8, 20));
    assert_eq!(hunk.lines.len(), 13);
}

#[test]
fn parses_new_files() {
    let diff = parse_diff(NEW_FILE).unwrap();
    assert_eq!(diff.hunks.len(), 1);

    let hunk = &diff.hunks[0];
    assert_eq!((hunk.unified_diff_start, hunk.unified_diff_end), (0, 1));
    let lines = &hunk.lines;
    assert_eq!(lines.len(), 2);
    assert_line(&lines[0], "@@ -0,0 +1 @@", DiffLineType::Hunk, (None, None));
    assert_line(&lines[1], "+asdfasdf", DiffLineType::Add, (None, Some(1)));
}

#[test]
fn parses_files_containing_hunk_markers() {
    let diff = parse_diff(FILE_CONTAINING_HUNK_MARKERS).unwrap();
    assert_eq!(diff.hunks.len(), 1);

    let hunk = &diff.hunks[0];
    assert_eq!((hunk.unified_diff_start, hunk.unified_diff_end), (0, 2));
    let lines = &hunk.lines;
    assert_eq!(lines.len(), 3);
    assert_line(&lines[0], "@@ -1 +1 @@", DiffLineType::Hunk, (None, None));
    assert_line(&lines[1], "-foo @@", DiffLineType::Delete, (Some(1), None));
    assert_line(&lines[2], "+@@ foo", DiffLineType::Add, (None, Some(1)));
}

#[test]
fn parses_new_files_without_a_newline_at_end_of_file() {
    let diff = parse_diff(NEW_FILE_WITHOUT_TRAILING_NEWLINE).unwrap();
    assert_eq!(diff.hunks.len(), 1);

    let hunk = &diff.hunks[0];
    assert_eq!((hunk.unified_diff_start, hunk.unified_diff_end), (0, 1));
    let lines = &hunk.lines;
    assert_eq!(lines.len(), 2);
    assert_line(&lines[0], "@@ -0,0 +1 @@", DiffLineType::Hunk, (None, None));
    assert!(!lines[0].has_no_trailing_newline);
    assert_line(&lines[1], "+asdasdasd", DiffLineType::Add, (None, Some(1)));
    assert!(lines[1].has_no_trailing_newline);
    assert_eq!(diff.contents, "@@ -0,0 +1 @@\n+asdasdasd");
}

#[test]
fn parses_diffs_that_add_a_newline_to_end_of_file() {
    let diff = parse_diff(ADDED_TRAILING_NEWLINE).unwrap();
    assert_eq!(diff.hunks.len(), 1);

    let hunk = &diff.hunks[0];
    assert_eq!((hunk.unified_diff_start, hunk.unified_diff_end), (0, 2));
    let lines = &hunk.lines;
    assert_eq!(lines.len(), 3);
    assert_line(&lines[0], "@@ -1 +1 @@", DiffLineType::Hunk, (None, None));
    assert!(!lines[0].has_no_trailing_newline);
    assert_line(&lines[1], "-foo", DiffLineType::Delete, (Some(1), None));
    assert_eq!(lines[1].original_line_number, Some(1));
    assert!(lines[1].has_no_trailing_newline);
    assert_line(&lines[2], "+foo", DiffLineType::Add, (None, Some(1)));
    assert_eq!(lines[2].original_line_number, Some(2));
    assert!(!lines[2].has_no_trailing_newline);
}

#[test]
fn parses_diffs_where_neither_file_version_has_a_trailing_newline() {
    let diff = parse_diff(NO_TRAILING_NEWLINE_ON_EITHER_SIDE).unwrap();
    assert_eq!(diff.hunks.len(), 1);

    let hunk = &diff.hunks[0];
    assert_eq!((hunk.unified_diff_start, hunk.unified_diff_end), (0, 2));
    let lines = &hunk.lines;
    assert_eq!(lines.len(), 3);
    assert_line(&lines[0], "@@ -1 +1 @@", DiffLineType::Hunk, (None, None));
    assert!(!lines[0].has_no_trailing_newline);
    assert_line(&lines[1], "-foo", DiffLineType::Delete, (Some(1), None));
    assert_eq!(lines[1].original_line_number, Some(1));
    assert!(lines[1].has_no_trailing_newline);
    assert_line(&lines[2], "+bar", DiffLineType::Add, (None, Some(1)));
    assert_eq!(lines[2].original_line_number, Some(2));
    assert!(lines[2].has_no_trailing_newline);
}

#[test]
fn parses_binary_diffs() {
    let diff = parse_diff(BINARY_FILE).unwrap();
    assert_eq!(diff.hunks.len(), 0);
    assert!(diff.is_binary);
}

#[test]
fn parses_diff_of_empty_file() {
    let diff = parse_diff(EMPTY_FILE).unwrap();
    assert_eq!(diff.hunks.len(), 0);
    assert!(!diff.is_binary);
    assert_eq!(diff.header, EMPTY_FILE.trim_end());
    assert_eq!(parse_diff("").unwrap().header, "");
}

#[test]
fn parses_hunk_headers_with_omitted_line_counts_from_new_file() {
    let diff = parse_diff(NEW_FILE).unwrap();
    assert_eq!(diff.hunks.len(), 1);

    let header = diff.hunks[0].header;
    assert_eq!((header.old_start_line, header.old_line_count), (0, 0));
    assert_eq!((header.new_start_line, header.new_line_count), (1, 1));
}

#[test]
fn parses_hunk_headers_with_omitted_line_counts_from_old_file() {
    let diff = parse_diff(OMITTED_OLD_LINE_COUNT).unwrap();
    assert_eq!(diff.hunks.len(), 1);

    let header = diff.hunks[0].header;
    assert_eq!((header.old_start_line, header.old_line_count), (1, 1));
    assert_eq!((header.new_start_line, header.new_line_count), (0, 0));
}

#[test]
fn rejects_malformed_hunks() {
    let header = "--- a/file\n+++ b/file\n";
    for body in ["", "not a hunk\n", "@@ -1 +1 @@\n", "@@ -1, +1 @@\n-a\n"] {
        assert!(parse_diff(&format!("{header}{body}")).is_err(), "{body:?}");
    }
    assert!(parse_diff(&format!("{header}@@ -1 +1 @@\n-a\n\\ short\n")).is_err());
}

#[test]
fn detects_hidden_bidirectional_characters() {
    let diff = parse_diff(&NEW_FILE.replace("asdfasdf", "a\u{202E}b")).unwrap();
    assert!(diff.has_hidden_bidi_characters);
    assert!(!parse_diff(NEW_FILE).unwrap().has_hidden_bidi_characters);
    assert!(is_hidden_bidi_character('\u{2066}'));
    assert!(!is_hidden_bidi_character('a'));
}
