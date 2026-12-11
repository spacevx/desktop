use std::iter;

const SEPARATOR: char = '\\';
const ELLIPSIS: char = '…';
const ELLIPSIS_AND_SEPARATOR: usize = 2;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PathText {
    pub directory: String,
    pub file: String,
    pub is_truncated: bool,
}

pub fn normalize_path(path: &str) -> String {
    path.replace('/', "\\")
}

fn truncated_mid(value: &[char], length: usize) -> Vec<char> {
    if value.len() <= length {
        return value.to_vec();
    }
    match length {
        0 => Vec::new(),
        1 => vec![ELLIPSIS],
        _ => {
            let leading = (length - 1) / 2;
            let trailing = length - 1 - leading;
            let tail_start = value.len().saturating_sub(trailing);
            value
                .iter()
                .take(leading)
                .chain(iter::once(&ELLIPSIS))
                .chain(value.iter().skip(tail_start))
                .copied()
                .collect()
        }
    }
}

fn truncated_path(path: &[char], length: usize) -> Vec<char> {
    if path.len() <= length || length <= 1 {
        return truncated_mid(path, length);
    }
    let Some(last_separator) = path.iter().rposition(|character| *character == SEPARATOR) else {
        return truncated_mid(path, length);
    };
    let file_name_length = path.len() - last_separator - 1;
    if file_name_length + ELLIPSIS_AND_SEPARATOR > length {
        return truncated_mid(path, length);
    }
    path.iter()
        .take(length - file_name_length - ELLIPSIS_AND_SEPARATOR)
        .chain(iter::once(&ELLIPSIS))
        .chain(path.iter().skip(last_separator))
        .copied()
        .collect()
}

pub fn truncate_mid(value: &str, length: usize) -> String {
    let characters: Vec<char> = value.chars().collect();
    truncated_mid(&characters, length).into_iter().collect()
}

pub fn truncate_path(path: &str, length: usize) -> String {
    let characters: Vec<char> = path.chars().collect();
    truncated_path(&characters, length).into_iter().collect()
}

fn without_trailing_separator(path: &[char]) -> &[char] {
    match path.split_last() {
        Some((last, rest)) if *last == SEPARATOR => rest,
        Some(_) | None => path,
    }
}

fn directory_length(path: &[char]) -> usize {
    path.iter()
        .rposition(|character| *character == SEPARATOR)
        .map_or(0, |separator| separator + 1)
}

fn truncated_directory_length(directory: &[char], truncated: &[char]) -> usize {
    let matching = directory
        .iter()
        .zip(truncated)
        .take_while(|(expected, shown)| expected == shown)
        .count();
    if matching >= directory.len() || truncated.get(matching) != Some(&ELLIPSIS) {
        return matching;
    }
    if truncated.get(matching + 1) == Some(&SEPARATOR) {
        matching + ELLIPSIS_AND_SEPARATOR
    } else {
        matching + 1
    }
}

fn split_at(characters: &[char], index: usize, is_truncated: bool) -> PathText {
    PathText {
        directory: characters.iter().take(index).collect(),
        file: characters.iter().skip(index).collect(),
        is_truncated,
    }
}

fn displayed(path: &[char], length: usize) -> PathText {
    let path = without_trailing_separator(path);
    let directory = directory_length(path);
    if length >= path.len() {
        return split_at(path, directory, false);
    }
    let truncated = truncated_path(path, length);
    let prefix: Vec<char> = path.iter().take(directory).copied().collect();
    split_at(
        &truncated,
        truncated_directory_length(&prefix, &truncated),
        true,
    )
}

pub fn path_text(normalized_path: &str, length: usize) -> PathText {
    let characters: Vec<char> = normalized_path.chars().collect();
    displayed(&characters, length)
}

pub fn fit_path_text(path: &str, available_width: f32, measure: impl Fn(&str) -> f32) -> PathText {
    let normalized = normalize_path(path);
    let characters: Vec<char> = normalized.chars().collect();
    if available_width <= 0.0 {
        return displayed(&characters, 0);
    }
    if measure(&normalized) <= available_width {
        return displayed(&characters, characters.len());
    }
    let mut longest_fit = 0;
    let mut shortest_overflow = characters.len();
    while shortest_overflow - longest_fit > 1 {
        let candidate = longest_fit + (shortest_overflow - longest_fit) / 2;
        let text: String = truncated_path(&characters, candidate).into_iter().collect();
        if measure(&text) <= available_width {
            longest_fit = candidate;
        } else {
            shortest_overflow = candidate;
        }
    }
    displayed(&characters, longest_fit)
}

#[cfg(test)]
mod tests {
    use super::{PathText, fit_path_text, normalize_path, path_text, truncate_mid, truncate_path};

    fn character_count(text: &str) -> f32 {
        u16::try_from(text.chars().count()).map_or(f32::MAX, f32::from)
    }

    #[test]
    fn keeps_short_values_untouched() {
        assert_eq!(truncate_mid("foo", 3), "foo");
        assert_eq!(truncate_mid("foo", 10), "foo");
        assert_eq!(truncate_path("foo\\bar", 7), "foo\\bar");
    }

    #[test]
    fn truncates_in_the_middle() {
        assert_eq!(truncate_mid("foo", 0), "");
        assert_eq!(truncate_mid("foo", 1), "…");
        assert_eq!(truncate_mid("foo bar", 6), "fo…bar");
        assert_eq!(truncate_mid("foo bar", 5), "fo…ar");
        assert_eq!(truncate_mid("foo bar", 3), "f…r");
        assert_eq!(truncate_mid("foo bar", 2), "…r");
    }

    #[test]
    fn keeps_the_file_name_when_truncating_a_path() {
        let path = "alfa\\bravo\\charlie\\delta.txt";
        assert_eq!(truncate_path(path, 0), "");
        assert_eq!(truncate_path(path, 1), "…");
        assert_eq!(truncate_path(path, 25), "alfa\\bravo\\cha…\\delta.txt");
        assert_eq!(truncate_path(path, 22), "alfa\\bravo\\…\\delta.txt");
        assert_eq!(truncate_path(path, 17), "alfa\\b…\\delta.txt");
        assert_eq!(truncate_path(path, 11), "…\\delta.txt");
        assert_eq!(truncate_path("foo\\foo bar", 9), "…\\foo bar");
    }

    #[test]
    fn falls_back_to_the_middle_when_the_file_name_does_not_fit() {
        let path = "alfa\\bravo\\charlie\\delta.txt";
        assert_eq!(truncate_path(path, 10), "alfa…a.txt");
        assert_eq!(truncate_path("foo\\foo bar", 6), "fo…bar");
        assert_eq!(truncate_path("foo bar", 5), "fo…ar");
    }

    #[test]
    fn splits_the_directory_from_the_file_name() {
        assert_eq!(
            path_text("src\\ui\\app.rs", 100),
            PathText {
                directory: "src\\ui\\".to_owned(),
                file: "app.rs".to_owned(),
                is_truncated: false,
            }
        );
        assert_eq!(path_text("README.md", 100).directory, "");
    }

    #[test]
    fn reads_a_submodule_directory_as_a_file_name() {
        let untracked = path_text("some\\submodule\\path\\", 100);
        assert_eq!(untracked.directory, "some\\submodule\\");
        assert_eq!(untracked.file, "path");
        assert_eq!(path_text("some\\submodule\\path", 100), untracked);
    }

    #[test]
    fn counts_the_ellipsis_and_its_separator_as_directory() {
        let text = path_text("alfa\\bravo\\charlie\\delta.txt", 20);
        assert_eq!(text.directory, "alfa\\brav…\\");
        assert_eq!(text.file, "delta.txt");
        assert!(text.is_truncated);

        let middle = path_text("alfa\\bravo\\charlie\\delta.txt", 10);
        assert_eq!(middle.directory, "alfa…");
        assert_eq!(middle.file, "a.txt");
    }

    #[test]
    fn shows_nothing_without_room() {
        let text = path_text("src\\app.rs", 0);
        assert_eq!(text.directory, "");
        assert_eq!(text.file, "");
        assert!(text.is_truncated);
    }

    #[test]
    fn normalizes_git_separators() {
        assert_eq!(normalize_path("src/ui/app.rs"), "src\\ui\\app.rs");
    }

    #[test]
    fn fits_the_longest_truncation_into_the_available_width() {
        let path = "alfa/bravo/charlie/delta.txt";
        let full = fit_path_text(path, 28.0, character_count);
        assert_eq!(full.directory, "alfa\\bravo\\charlie\\");
        assert!(!full.is_truncated);

        let narrow = fit_path_text(path, 20.5, character_count);
        assert_eq!(narrow.directory, "alfa\\brav…\\");
        assert_eq!(narrow.file, "delta.txt");
        assert!(narrow.is_truncated);

        let none = fit_path_text(path, 0.0, character_count);
        assert_eq!(none, path_text("alfa\\bravo\\charlie\\delta.txt", 0));
    }
}
