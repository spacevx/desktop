use std::ops::Range;

use crate::PathText;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PathHighlights {
    pub directory: Vec<Range<usize>>,
    pub file: Vec<Range<usize>>,
}

fn matched_characters(path: &str, ranges: &[Range<usize>]) -> Vec<usize> {
    path.char_indices()
        .enumerate()
        .filter(|(_, (offset, _))| ranges.iter().any(|range| range.contains(offset)))
        .map(|(index, _)| index)
        .collect()
}

fn byte_ranges(text: &str, characters: impl Iterator<Item = usize>) -> Vec<Range<usize>> {
    let offsets: Vec<Range<usize>> = text
        .char_indices()
        .map(|(offset, character)| offset..offset + character.len_utf8())
        .collect();
    let mut ranges: Vec<Range<usize>> = Vec::new();
    for range in characters.filter_map(|index| offsets.get(index)) {
        match ranges.last_mut() {
            Some(last) if last.end == range.start => last.end = range.end,
            Some(_) | None => ranges.push(range.clone()),
        }
    }
    ranges
}

pub fn path_highlights(path: &str, shown: &PathText, ranges: &[Range<usize>]) -> PathHighlights {
    if ranges.is_empty() {
        return PathHighlights::default();
    }
    let matched = matched_characters(path, ranges);
    let directory_length = shown.directory.chars().count();
    let hidden_prefix = path
        .chars()
        .count()
        .saturating_sub(shown.file.chars().count());
    let directory = matched
        .iter()
        .copied()
        .filter(|index| *index < directory_length);
    let file = matched
        .iter()
        .filter_map(|index| index.checked_sub(hidden_prefix));
    PathHighlights {
        directory: byte_ranges(&shown.directory, directory),
        file: byte_ranges(&shown.file, file),
    }
}

#[cfg(test)]
mod tests {
    use std::ops::Range;

    use super::{PathHighlights, path_highlights};
    use crate::{PathText, path_text};

    #[test]
    fn highlights_nothing_without_matches() {
        let shown = path_text("src\\main.rs", 100);
        assert_eq!(
            path_highlights("src/main.rs", &shown, &[]),
            PathHighlights::default()
        );
    }

    #[test]
    fn splits_matches_between_the_directory_and_the_file_name() {
        let shown = path_text("src\\main.rs", 100);
        let highlights = path_highlights("src/main.rs", &shown, &[0..1, 4..8]);
        assert_eq!(highlights.directory, vec![0..1]);
        assert_eq!(highlights.file, vec![0..4]);
    }

    #[test]
    fn keeps_file_matches_on_a_truncated_directory() {
        let path = "crates/desktop/src/lib.rs";
        let shown = path_text(&path.replace('/', "\\"), 12);
        assert_eq!(shown.file, "lib.rs");
        let highlights = path_highlights(path, &shown, &[Range { start: 19, end: 22 }]);
        assert_eq!(highlights.file, vec![0..3]);
        assert_eq!(highlights.directory, Vec::<Range<usize>>::new());
    }

    #[test]
    fn counts_characters_rather_than_bytes() {
        let shown = PathText {
            directory: "café\\".to_owned(),
            file: "menu.md".to_owned(),
            is_truncated: false,
        };
        let highlights = path_highlights("café/menu.md", &shown, &[3..5, 6..7]);
        assert_eq!(highlights.directory, vec![3..5]);
        assert_eq!(highlights.file, vec![0..1]);
    }
}
