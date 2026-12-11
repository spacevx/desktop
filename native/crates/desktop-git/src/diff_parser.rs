mod cursor;

use desktop_models::{
    DiffHunk, DiffHunkHeader, DiffLine, DiffLineType, RawDiff, hunk_header_expansion_type,
    largest_line_number,
};

use crate::GitError;

use cursor::LineCursor;

const PARSER_NAME: &str = "parseDiff";
const BINARY_PREFIX: &str = "Binary files ";
const BINARY_SUFFIX: &str = "differ";
const NEW_FILE_MARKER: &str = "+++";
const NO_NEWLINE_MARKER: &str = "\n\\ No newline at end of file";
const MINIMUM_NO_NEWLINE_MARKER_LENGTH: usize = 12;
const DEFAULT_LINE_COUNT: usize = 1;
const HUNK_HEADER_ORIGINAL_LINE_NUMBER: usize = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HeaderKind {
    Text,
    Binary,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LinePrefix {
    Add,
    Delete,
    Context,
    NoNewline,
}

impl LinePrefix {
    const fn from_byte(byte: u8) -> Option<Self> {
        match byte {
            b'+' => Some(Self::Add),
            b'-' => Some(Self::Delete),
            b' ' => Some(Self::Context),
            b'\\' => Some(Self::NoNewline),
            _ => None,
        }
    }
}

struct LineCounters {
    diff: usize,
    old: usize,
    new: usize,
}

impl LineCounters {
    fn line(&mut self, text: &str, prefix: LinePrefix) -> Option<DiffLine> {
        let (line_type, has_old, has_new) = match prefix {
            LinePrefix::Add => (DiffLineType::Add, false, true),
            LinePrefix::Delete => (DiffLineType::Delete, true, false),
            LinePrefix::Context => (DiffLineType::Context, true, true),
            LinePrefix::NoNewline => return None,
        };
        self.diff += 1;
        let old_line_number = has_old.then_some(self.old);
        let new_line_number = has_new.then_some(self.new);
        self.old += usize::from(has_old);
        self.new += usize::from(has_new);
        Some(DiffLine::new(
            text.to_owned(),
            line_type,
            Some(self.diff),
            old_line_number,
            new_line_number,
        ))
    }
}

fn malformed(detail: impl Into<String>) -> GitError {
    GitError::unexpected(PARSER_NAME, detail)
}

pub fn is_hidden_bidi_character(character: char) -> bool {
    matches!(character, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
}

fn parse_diff_header(cursor: &mut LineCursor<'_>) -> Option<HeaderKind> {
    while cursor.advance() {
        let line = cursor.line();
        if line.starts_with(BINARY_PREFIX) && line.ends_with(BINARY_SUFFIX) {
            return Some(HeaderKind::Binary);
        }
        if line.starts_with(NEW_FILE_MARKER) {
            return Some(HeaderKind::Text);
        }
    }
    None
}

fn split_digits(text: &str) -> Option<(&str, &str)> {
    let end = text
        .find(|character: char| !character.is_ascii_digit())
        .unwrap_or(text.len());
    text.split_at_checked(end)
        .filter(|(digits, _)| !digits.is_empty())
}

fn split_range(text: &str) -> Option<(&str, Option<&str>, &str)> {
    let (start, rest) = split_digits(text)?;
    let count = rest.strip_prefix(',').and_then(split_digits);
    Some(count.map_or((start, None, rest), |(count, rest)| {
        (start, Some(count), rest)
    }))
}

fn number_from_group(text: &str, group: usize) -> Result<usize, GitError> {
    text.parse().map_err(|_| {
        malformed(format!(
            "Could not parse capture group {group} into number: {text}"
        ))
    })
}

fn parse_hunk_header(line: &str) -> Result<DiffHunkHeader, GitError> {
    let invalid = || malformed("Invalid hunk header format");
    let rest = line.strip_prefix("@@ -").ok_or_else(invalid)?;
    let (old_start, old_count, rest) = split_range(rest).ok_or_else(invalid)?;
    let rest = rest.strip_prefix(" +").ok_or_else(invalid)?;
    let (new_start, new_count, rest) = split_range(rest).ok_or_else(invalid)?;
    if !rest.starts_with(" @@") {
        return Err(invalid());
    }
    let count = |text: Option<&str>, group| {
        text.map_or(Ok(DEFAULT_LINE_COUNT), |text| {
            number_from_group(text, group)
        })
    };
    Ok(DiffHunkHeader::new(
        number_from_group(old_start, 1)?,
        count(old_count, 2)?,
        number_from_group(new_start, 3)?,
        count(new_count, 4)?,
    ))
}

fn mark_no_trailing_newline(lines: &mut Vec<DiffLine>, marker: &str) -> Result<(), GitError> {
    if marker.encode_utf16().count() < MINIMUM_NO_NEWLINE_MARKER_LENGTH {
        return Err(malformed(
            "Expected \"no newline at end of file\" marker to be at least 12 bytes long",
        ));
    }
    if let Some(previous) = lines.pop() {
        lines.push(previous.with_no_trailing_newline(true));
    }
    Ok(())
}

fn parse_hunk(
    cursor: &mut LineCursor<'_>,
    lines_consumed: usize,
    hunk_index: usize,
    previous_hunk: Option<&DiffHunk>,
) -> Result<DiffHunk, GitError> {
    let header_line = cursor
        .read_line()
        .ok_or_else(|| malformed("Expected hunk header but reached end of diff"))?;
    let header = parse_hunk_header(header_line)?;
    let mut lines = vec![DiffLine::new(
        header_line.to_owned(),
        DiffLineType::Hunk,
        Some(HUNK_HEADER_ORIGINAL_LINE_NUMBER),
        None,
        None,
    )];
    let mut counters = LineCounters {
        diff: lines_consumed,
        old: header.old_start_line,
        new: header.new_start_line,
    };
    while let Some(prefix) = cursor.peek().and_then(LinePrefix::from_byte) {
        let text = cursor
            .read_line()
            .ok_or_else(|| malformed("Expected unified diff line but reached end of diff"))?;
        match counters.line(text, prefix) {
            Some(line) => lines.push(line),
            None => mark_no_trailing_newline(&mut lines, text)?,
        }
    }
    if lines.len() == 1 {
        return Err(malformed("Malformed diff, empty hunk"));
    }
    Ok(DiffHunk {
        header,
        unified_diff_start: lines_consumed,
        unified_diff_end: lines_consumed + lines.len() - 1,
        expansion_type: hunk_header_expansion_type(hunk_index, &header, previous_hunk),
        lines,
    })
}

fn parse_hunks(cursor: &mut LineCursor<'_>) -> Result<Vec<DiffHunk>, GitError> {
    let mut hunks: Vec<DiffHunk> = Vec::new();
    let mut lines_consumed = 0;
    loop {
        let hunk = parse_hunk(cursor, lines_consumed, hunks.len(), hunks.last())?;
        lines_consumed += hunk.lines.len();
        hunks.push(hunk);
        if cursor.peek().is_none() {
            return Ok(hunks);
        }
    }
}

pub fn parse_diff(text: &str) -> Result<RawDiff, GitError> {
    let mut cursor = LineCursor::new(text);
    let header_kind = parse_diff_header(&mut cursor);
    let header_end = cursor.line_end();
    let header = text
        .get(..header_end.unwrap_or(0))
        .unwrap_or_default()
        .to_owned();
    let is_binary = header_kind == Some(HeaderKind::Binary);
    if header_kind != Some(HeaderKind::Text) {
        return Ok(RawDiff {
            header,
            is_binary,
            ..RawDiff::default()
        });
    }
    let hunks = parse_hunks(&mut cursor)?;
    let contents_start = header_end.map_or(0, |end| end + 1);
    let contents = text
        .get(contents_start..cursor.line_end().unwrap_or(0))
        .unwrap_or_default()
        .replace(NO_NEWLINE_MARKER, "");
    Ok(RawDiff {
        header,
        contents,
        max_line_number: largest_line_number(&hunks),
        hunks,
        is_binary,
        has_hidden_bidi_characters: text.chars().any(is_hidden_bidi_character),
    })
}

#[cfg(test)]
mod tests;
