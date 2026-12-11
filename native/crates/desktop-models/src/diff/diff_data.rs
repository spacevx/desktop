use std::path::PathBuf;

use crate::{CommitSha, DiffHunk, Image, SubmoduleStatus};

pub const MAXIMUM_DIFF_STRING_SIZE: usize = 268_435_441;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DiffType {
    Text,
    Image,
    Binary,
    Submodule,
    LargeText,
    Unrenderable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LineEnding {
    Cr,
    Lf,
    CrLf,
}

impl LineEnding {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Cr => "CR",
            Self::Lf => "LF",
            Self::CrLf => "CRLF",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct LineEndingsChange {
    pub from: LineEnding,
    pub to: LineEnding,
}

pub fn parse_line_ending_text(text: &str) -> Option<LineEnding> {
    match text.trim() {
        "CR" => Some(LineEnding::Cr),
        "LF" => Some(LineEnding::Lf),
        "CRLF" => Some(LineEnding::CrLf),
        _ => None,
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct TextDiff {
    pub text: String,
    pub hunks: Vec<DiffHunk>,
    pub line_endings_change: Option<LineEndingsChange>,
    pub max_line_number: usize,
    pub has_hidden_bidi_characters: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct ImageDiff {
    pub previous: Option<Image>,
    pub current: Option<Image>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct SubmoduleDiff {
    pub full_path: PathBuf,
    pub path: String,
    pub url: Option<String>,
    pub status: SubmoduleStatus,
    pub old_sha: Option<CommitSha>,
    pub new_sha: Option<CommitSha>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Diff {
    Text(TextDiff),
    Image(ImageDiff),
    Binary,
    Submodule(SubmoduleDiff),
    LargeText(TextDiff),
    Unrenderable,
}

impl Diff {
    pub const fn kind(&self) -> DiffType {
        match self {
            Self::Text(_) => DiffType::Text,
            Self::Image(_) => DiffType::Image,
            Self::Binary => DiffType::Binary,
            Self::Submodule(_) => DiffType::Submodule,
            Self::LargeText(_) => DiffType::LargeText,
            Self::Unrenderable => DiffType::Unrenderable,
        }
    }

    pub const fn as_text(&self) -> Option<&TextDiff> {
        match self {
            Self::Text(diff) | Self::LargeText(diff) => Some(diff),
            Self::Image(_) | Self::Binary | Self::Submodule(_) | Self::Unrenderable => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Diff, DiffType, LineEnding, TextDiff, parse_line_ending_text};

    #[test]
    fn parses_line_ending_names() {
        assert_eq!(parse_line_ending_text(" CRLF "), Some(LineEnding::CrLf));
        assert_eq!(parse_line_ending_text("LF"), Some(LineEnding::Lf));
        assert_eq!(parse_line_ending_text("CR\n"), Some(LineEnding::Cr));
        assert_eq!(parse_line_ending_text("crlf"), None);
        assert_eq!(LineEnding::CrLf.label(), "CRLF");
    }

    #[test]
    fn reports_the_kind_of_a_diff() {
        assert_eq!(Diff::Binary.kind(), DiffType::Binary);
        assert_eq!(Diff::Unrenderable.kind(), DiffType::Unrenderable);
        let large = Diff::LargeText(TextDiff::default());
        assert_eq!(large.kind(), DiffType::LargeText);
        assert!(large.as_text().is_some());
        assert!(Diff::Binary.as_text().is_none());
    }
}
