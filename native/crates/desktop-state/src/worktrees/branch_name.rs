const REPLACEMENT: char = '-';
const LOCK_SUFFIX: &str = ".lock";
const REFLOG_SEQUENCE: &str = "@{";
const INVALID_CHARACTERS: [char; 11] = ['~', '^', ':', '?', '*', '[', '\\', '|', '"', '<', '>'];
const DELETE: char = '\u{7f}';

fn is_invalid(character: char) -> bool {
    character <= ' ' || character == DELETE || INVALID_CHARACTERS.contains(&character)
}

fn invalid_run_length(rest: &str) -> usize {
    rest.chars()
        .take_while(|character| is_invalid(*character))
        .map(char::len_utf8)
        .sum()
}

fn dot_run_length(rest: &str) -> usize {
    rest.chars()
        .take_while(|character| *character == '.')
        .count()
}

fn replaced_length(rest: &str, is_start: bool) -> Option<usize> {
    let invalid = invalid_run_length(rest);
    if invalid > 0 {
        return Some(invalid);
    }
    if rest.starts_with(REFLOG_SEQUENCE) {
        return Some(REFLOG_SEQUENCE.len());
    }
    let dots = dot_run_length(rest);
    if dots > 1 {
        return Some(dots);
    }
    if dots == 1 && (is_start || rest.len() == 1) {
        return Some(1);
    }
    if rest == LOCK_SUFFIX {
        return Some(LOCK_SUFFIX.len());
    }
    (rest == "/").then_some(1)
}

pub fn sanitized_ref_name(name: &str) -> String {
    let mut sanitized = String::with_capacity(name.len());
    let mut index = 0;
    while let Some(rest) = name.get(index..) {
        let Some(character) = rest.chars().next() else {
            break;
        };
        if let Some(length) = replaced_length(rest, index == 0) {
            sanitized.push(REPLACEMENT);
            index += length;
        } else {
            sanitized.push(character);
            index += character.len_utf8();
        }
    }
    sanitized.trim_start_matches(['-', '+']).to_owned()
}

#[cfg(test)]
mod tests {
    use super::sanitized_ref_name;

    #[test]
    fn keeps_a_valid_name() {
        assert_eq!(sanitized_ref_name("feature/toolbar-2"), "feature/toolbar-2");
    }

    #[test]
    fn replaces_runs_of_invalid_characters() {
        assert_eq!(sanitized_ref_name("my new  branch"), "my-new-branch");
        assert_eq!(sanitized_ref_name("a~b^c:d?e*f[g\\h"), "a-b-c-d-e-f-g-h");
        assert_eq!(sanitized_ref_name("quote\"pipe|<x>"), "quote-pipe-x-");
    }

    #[test]
    fn replaces_forbidden_sequences() {
        assert_eq!(sanitized_ref_name("a..b"), "a-b");
        assert_eq!(sanitized_ref_name("a@{b"), "a-b");
        assert_eq!(sanitized_ref_name(".hidden"), "hidden");
        assert_eq!(sanitized_ref_name("ends."), "ends-");
        assert_eq!(sanitized_ref_name("branch.lock"), "branch-");
        assert_eq!(sanitized_ref_name("folder/"), "folder-");
    }

    #[test]
    fn strips_leading_dashes_and_pluses() {
        assert_eq!(sanitized_ref_name("--+x"), "x");
        assert_eq!(sanitized_ref_name("   "), "");
    }
}
