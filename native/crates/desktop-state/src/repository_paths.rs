use std::{
    env,
    path::{Component, Path, PathBuf},
};

const REPLACEMENT: char = '-';
const UNSAFE_DIRECTORY_CHARACTERS: [char; 7] = ['<', '>', ':', '"', '|', '?', '*'];
const EMOJI_RANGES: [(char, char); 3] = [
    ('\u{1f300}', '\u{1f3ff}'),
    ('\u{1f400}', '\u{1f64f}'),
    ('\u{1f680}', '\u{1f6ff}'),
];
const PATH_SEPARATORS: [char; 2] = ['\\', '/'];
const QUOTE: char = '"';
const HOME_SHORTCUT: char = '~';
const HOME_VARIABLE: &str = "USERPROFILE";

fn is_emoji(character: char) -> bool {
    EMOJI_RANGES
        .iter()
        .any(|(first, last)| (*first..=*last).contains(&character))
}

fn is_repository_name_character(character: char) -> bool {
    character.is_ascii_alphanumeric() || matches!(character, '_' | '.' | '-')
}

pub fn sanitized_repository_name(name: &str) -> String {
    let mut sanitized = String::with_capacity(name.len());
    for character in name.chars() {
        if is_repository_name_character(character) {
            sanitized.push(character);
        } else if is_emoji(character) {
            sanitized.push(REPLACEMENT);
        } else {
            sanitized.extend(std::iter::repeat_n(REPLACEMENT, character.len_utf16()));
        }
    }
    sanitized
}

pub fn safe_directory_name(name: &str) -> String {
    let replaced: String = name
        .chars()
        .map(|character| {
            if UNSAFE_DIRECTORY_CHARACTERS.contains(&character) {
                REPLACEMENT
            } else {
                character
            }
        })
        .collect();
    replaced.trim_end().to_owned()
}

fn lexically_normalized(path: &Path) -> PathBuf {
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Prefix(_) | Component::RootDir | Component::Normal(_) => {
                normalized.push(component);
            }
            Component::CurDir => {}
            Component::ParentDir => {
                let is_below_root = matches!(
                    normalized.components().next_back(),
                    Some(Component::Normal(_))
                );
                if is_below_root {
                    normalized.pop();
                }
            }
        }
    }
    normalized
}

pub fn repository_full_path(base: &str, name: &str) -> Option<PathBuf> {
    if base.is_empty() || name.trim().is_empty() {
        return None;
    }
    let directory = safe_directory_name(name);
    let relative = directory.trim_start_matches(PATH_SEPARATORS);
    Some(lexically_normalized(&Path::new(base).join(relative)))
}

pub fn unquoted_path(path: &str) -> &str {
    path.strip_prefix(QUOTE)
        .and_then(|rest| rest.strip_suffix(QUOTE))
        .unwrap_or(path)
}

fn expanded_home(path: &str, home: Option<&Path>) -> PathBuf {
    let Some(home) = home else {
        return PathBuf::from(path);
    };
    match path.strip_prefix(HOME_SHORTCUT) {
        Some("") => home.to_path_buf(),
        Some(rest) if rest.starts_with(PATH_SEPARATORS) => {
            home.join(rest.trim_start_matches(PATH_SEPARATORS))
        }
        Some(_) | None => PathBuf::from(path),
    }
}

fn drive_root(directory: &Path) -> PathBuf {
    directory
        .components()
        .take_while(|component| matches!(component, Component::Prefix(_) | Component::RootDir))
        .collect()
}

fn resolved_from(path: &str, home: Option<&Path>, current_directory: &Path) -> PathBuf {
    let expanded = expanded_home(unquoted_path(path), home);
    if expanded.is_absolute() {
        return lexically_normalized(&expanded);
    }
    let relative: PathBuf = expanded
        .components()
        .filter(|component| !matches!(component, Component::RootDir))
        .collect();
    lexically_normalized(&drive_root(current_directory).join(relative))
}

pub fn resolved_path(path: &str) -> PathBuf {
    let home = env::var_os(HOME_VARIABLE).map(PathBuf::from);
    let current_directory = env::current_dir().unwrap_or_default();
    resolved_from(path, home.as_deref(), &current_directory)
}

#[cfg(test)]
mod tests;
