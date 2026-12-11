use crate::{DiffLine, DiffLineType};

pub const DEFAULT_DIFF_EXPANSION_STEP: usize = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DiffHunkExpansionType {
    None,
    Up,
    Down,
    Both,
    Short,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct DiffHunkHeader {
    pub old_start_line: usize,
    pub old_line_count: usize,
    pub new_start_line: usize,
    pub new_line_count: usize,
}

impl DiffHunkHeader {
    pub const fn new(
        old_start_line: usize,
        old_line_count: usize,
        new_start_line: usize,
        new_line_count: usize,
    ) -> Self {
        Self {
            old_start_line,
            old_line_count,
            new_start_line,
            new_line_count,
        }
    }

    pub fn to_diff_line_representation(&self) -> String {
        format!(
            "@@ -{},{} +{},{} @@",
            self.old_start_line, self.old_line_count, self.new_start_line, self.new_line_count
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct DiffHunk {
    pub header: DiffHunkHeader,
    pub lines: Vec<DiffLine>,
    pub unified_diff_start: usize,
    pub unified_diff_end: usize,
    pub expansion_type: DiffHunkExpansionType,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct RawDiff {
    pub header: String,
    pub contents: String,
    pub hunks: Vec<DiffHunk>,
    pub is_binary: bool,
    pub max_line_number: usize,
    pub has_hidden_bidi_characters: bool,
}

pub fn hunk_header_expansion_type(
    hunk_index: usize,
    header: &DiffHunkHeader,
    previous_hunk: Option<&DiffHunk>,
) -> DiffHunkExpansionType {
    if hunk_index == 0 {
        return if header.old_start_line > 1 && header.new_start_line > 1 {
            DiffHunkExpansionType::Up
        } else {
            DiffHunkExpansionType::None
        };
    }
    let is_short_gap = previous_hunk.is_some_and(|previous| {
        let previous_end = previous
            .header
            .old_start_line
            .saturating_add(previous.header.old_line_count);
        header.old_start_line.saturating_sub(previous_end) <= DEFAULT_DIFF_EXPANSION_STEP
    });
    if is_short_gap {
        DiffHunkExpansionType::Short
    } else {
        DiffHunkExpansionType::Both
    }
}

pub fn largest_line_number(hunks: &[DiffHunk]) -> usize {
    hunks
        .iter()
        .rev()
        .flat_map(|hunk| hunk.lines.iter().rev())
        .find(|line| line.line_type != DiffLineType::Hunk)
        .map_or(0, |line| {
            line.new_line_number
                .unwrap_or(0)
                .max(line.old_line_number.unwrap_or(0))
        })
}

#[cfg(test)]
mod tests {
    use super::{
        DiffHunk, DiffHunkExpansionType, DiffHunkHeader, hunk_header_expansion_type,
        largest_line_number,
    };
    use crate::{DiffLine, DiffLineType};

    fn hunk(header: DiffHunkHeader, lines: Vec<DiffLine>) -> DiffHunk {
        DiffHunk {
            header,
            lines,
            unified_diff_start: 0,
            unified_diff_end: 0,
            expansion_type: DiffHunkExpansionType::None,
        }
    }

    #[test]
    fn formats_a_hunk_header() {
        let header = DiffHunkHeader::new(18, 6, 18, 7);
        assert_eq!(header.to_diff_line_representation(), "@@ -18,6 +18,7 @@");
    }

    #[test]
    fn expands_the_first_hunk_up_only_when_content_precedes_it() {
        let top = DiffHunkHeader::new(1, 3, 1, 4);
        assert_eq!(
            hunk_header_expansion_type(0, &top, None),
            DiffHunkExpansionType::None
        );
        let lower = DiffHunkHeader::new(18, 6, 18, 7);
        assert_eq!(
            hunk_header_expansion_type(0, &lower, None),
            DiffHunkExpansionType::Up
        );
    }

    #[test]
    fn distinguishes_short_gaps_from_expandable_ones() {
        let previous = hunk(DiffHunkHeader::new(18, 6, 18, 7), Vec::new());
        let near = DiffHunkHeader::new(44, 3, 45, 3);
        assert_eq!(
            hunk_header_expansion_type(1, &near, Some(&previous)),
            DiffHunkExpansionType::Short
        );
        let far = DiffHunkHeader::new(45, 3, 46, 3);
        assert_eq!(
            hunk_header_expansion_type(1, &far, Some(&previous)),
            DiffHunkExpansionType::Both
        );
        assert_eq!(
            hunk_header_expansion_type(1, &far, None),
            DiffHunkExpansionType::Both
        );
    }

    #[test]
    fn finds_the_largest_line_number_of_the_last_line() {
        assert_eq!(largest_line_number(&[]), 0);
        let header = DiffHunkHeader::new(1, 2, 1, 2);
        let lines = vec![
            DiffLine::new(
                "@@ -1,2 +1,2 @@".to_owned(),
                DiffLineType::Hunk,
                Some(1),
                None,
                None,
            ),
            DiffLine::new(
                " a".to_owned(),
                DiffLineType::Context,
                Some(1),
                Some(1),
                Some(1),
            ),
            DiffLine::new(
                "-b".to_owned(),
                DiffLineType::Delete,
                Some(2),
                Some(2),
                None,
            ),
        ];
        assert_eq!(largest_line_number(&[hunk(header, lines.clone())]), 2);
        let header_only = hunk(header, lines.into_iter().take(1).collect());
        assert_eq!(largest_line_number(&[header_only]), 0);
    }
}
