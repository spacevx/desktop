use std::{collections::HashMap, path::Path, sync::LazyLock};

use regex::Regex;

use crate::{Git, GitCommand, GitError};

const WHITESPACE_ERRORS_EXIT_CODE: i32 = 2;
const CONFLICT_MARKER_LINE: &str =
    r"(?m)(?:^|[\r\u{2028}\u{2029}])([^\n\r\u{2028}\u{2029}]+):[0-9]+: leftover conflict marker";

static CONFLICT_MARKER_MATCHER: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(CONFLICT_MARKER_LINE).ok());

fn count_conflict_markers(output: &str) -> HashMap<String, usize> {
    let mut files = HashMap::new();
    let Some(matcher) = CONFLICT_MARKER_MATCHER.as_ref() else {
        return files;
    };
    for captures in matcher.captures_iter(output) {
        if let Some(path) = captures.get(1) {
            *files.entry(path.as_str().to_owned()).or_insert(0) += 1;
        }
    }
    files
}

pub async fn get_files_with_conflict_markers(
    git: &Git,
    repository_path: &Path,
) -> Result<HashMap<String, usize>, GitError> {
    let command = GitCommand::new("getFilesWithConflictMarkers", repository_path)
        .args(["diff", "--check"])
        .success_exit_codes(&[0, WHITESPACE_ERRORS_EXIT_CODE]);
    let output = git.run(command).await?;
    Ok(count_conflict_markers(&output.stdout_text()))
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::{count_conflict_markers, get_files_with_conflict_markers};
    use crate::test_support::{
        block_on, conflicted_repository, conflicted_repository_with_multiple_files,
        empty_repository, git,
    };

    fn counts(expected: &[(&str, usize)]) -> HashMap<String, usize> {
        expected
            .iter()
            .map(|(path, count)| ((*path).to_owned(), *count))
            .collect()
    }

    #[test]
    fn finds_one_conflicted_file() {
        let repository = conflicted_repository();
        let files = block_on(get_files_with_conflict_markers(&git(), repository.path()));
        assert_eq!(files.unwrap(), counts(&[("foo", 3)]));
    }

    #[test]
    fn finds_multiple_conflicted_files() {
        let repository = conflicted_repository_with_multiple_files();
        let files = block_on(get_files_with_conflict_markers(&git(), repository.path()));
        assert_eq!(
            files.unwrap(),
            counts(&[("baz", 3), ("cat", 3), ("foo", 3)])
        );
    }

    #[test]
    fn finds_no_conflicted_files() {
        let repository = empty_repository();
        let files = block_on(get_files_with_conflict_markers(&git(), repository.path()));
        assert_eq!(files.unwrap().len(), 0);
    }

    #[test]
    fn counts_only_lines_reporting_a_leftover_marker() {
        let output = "foo:1: leftover conflict marker\n+<<<<<<< HEAD\nfoo:3: trailing whitespace.\n+b1 \ndir/a file:10: leftover conflict marker\nfoo:5: leftover conflict marker\n";
        assert_eq!(
            count_conflict_markers(output),
            counts(&[("foo", 2), ("dir/a file", 1)])
        );
    }
}
