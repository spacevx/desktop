use std::{collections::HashSet, sync::LazyLock};

use desktop_models::Repository;
use futures_lite::future;
use regex::Regex;

use crate::{Git, GitCommand, GitError, LogFormat, status_parser::StatusEntry};

const BINARY_LIST: &str = r"-\t-\t(?:\x00[^\n\r\u{2028}\u{2029}]+\x00)?([^\x00]*)";
const PATH_SEPARATOR: &str = "\0";
const MERGE_ATTRIBUTE: &str = "merge";
const BINARY_MERGE_DRIVER: &str = "binary";
const ATTRIBUTE_FORMAT: LogFormat<3> = LogFormat::new(["", "", ""]);

static BINARY_LIST_MATCHER: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(BINARY_LIST).ok());

pub async fn get_binary_paths(
    git: &Git,
    repository: &Repository,
    reference: &str,
    conflicted_files_in_index: &[StatusEntry],
) -> Result<Vec<String>, GitError> {
    let (detected_binary_files, conflicted_files_using_binary_merge_driver) = future::try_zip(
        get_detected_binary_files(git, repository, reference),
        get_files_using_binary_merge_driver(git, repository, conflicted_files_in_index),
    )
    .await?;
    let mut seen = HashSet::new();
    Ok(detected_binary_files
        .into_iter()
        .chain(conflicted_files_using_binary_merge_driver)
        .filter(|path| seen.insert(path.clone()))
        .collect())
}

fn parse_binary_list(output: &str) -> Vec<String> {
    let Some(matcher) = BINARY_LIST_MATCHER.as_ref() else {
        return Vec::new();
    };
    matcher
        .captures_iter(output)
        .filter_map(|captures| captures.get(1))
        .map(|path| path.as_str().to_owned())
        .collect()
}

async fn get_detected_binary_files(
    git: &Git,
    repository: &Repository,
    reference: &str,
) -> Result<Vec<String>, GitError> {
    let command = GitCommand::new("getBinaryPaths", &repository.path).args([
        "diff",
        "--numstat",
        "-z",
        reference,
    ]);
    let output = git.run(command).await?;
    Ok(parse_binary_list(&output.stdout_text()))
}

async fn get_files_using_binary_merge_driver(
    git: &Git,
    repository: &Repository,
    files: &[StatusEntry],
) -> Result<Vec<String>, GitError> {
    let paths: Vec<&str> = files.iter().map(|file| file.path.as_str()).collect();
    let command = GitCommand::new("getConflictedFilesUsingBinaryMergeDriver", &repository.path)
        .args(["check-attr", "--stdin", "-z", MERGE_ATTRIBUTE])
        .stdin(paths.join(PATH_SEPARATOR));
    let output = git.run(command).await?;
    Ok(ATTRIBUTE_FORMAT
        .parse(&output.stdout_text())
        .into_iter()
        .filter(|[_, attribute, value]| {
            *attribute == MERGE_ATTRIBUTE && *value == BINARY_MERGE_DRIVER
        })
        .map(|[path, _, _]| path.to_owned())
        .collect())
}

#[cfg(test)]
mod tests {
    use super::{get_binary_paths, parse_binary_list};
    use crate::{
        status_parser::StatusEntry,
        test_support::{block_on, empty_repository, fixture_repository, git},
    };

    const MERGE_CONFLICT_EXIT_CODE: i32 = 1;

    #[test]
    fn fails_in_an_empty_repository_since_head_does_not_exist() {
        let repository = empty_repository();
        let paths = block_on(get_binary_paths(
            &git(),
            &repository.repository,
            "HEAD",
            &[],
        ));
        assert!(paths.is_err());
    }

    #[test]
    fn includes_plain_text_files_using_the_binary_merge_driver() {
        let repository = empty_repository();
        repository.write("foo.bin", "foo\n");
        repository.write(".gitattributes", "*.bin merge=binary\n");
        repository.git(&["add", "."]);
        repository.git(&["commit", "-m", "initial"]);
        repository.git(&["checkout", "-b", "branch-a"]);
        repository.write("foo.bin", "bar\n");
        repository.git(&["commit", "-a", "-m", "second"]);
        repository.git(&["checkout", "-"]);
        repository.write("foo.bin", "foozball\n");
        repository.git(&["commit", "-a", "-m", "third"]);
        repository.git_allowing(&["merge", "branch-a"], &[MERGE_CONFLICT_EXIT_CODE]);

        let conflicted = [StatusEntry {
            path: "foo.bin".to_owned(),
            status_code: "UU".to_owned(),
            submodule_status_code: "????".to_owned(),
            old_path: None,
            rename_or_copy_score: None,
        }];
        let paths = block_on(get_binary_paths(
            &git(),
            &repository.repository,
            "MERGE_HEAD",
            &conflicted,
        ));
        assert_eq!(paths.unwrap(), ["foo.bin"]);
    }

    #[test]
    fn returns_nothing_in_a_repository_with_text_only_files() {
        let repository = fixture_repository("repo-with-changes");
        let paths = block_on(get_binary_paths(
            &git(),
            &repository.repository,
            "HEAD",
            &[],
        ));
        assert_eq!(paths.unwrap().len(), 0);
    }

    #[test]
    fn returns_all_changed_image_files() {
        let repository = fixture_repository("repo-with-image-changes");
        let paths = block_on(get_binary_paths(
            &git(),
            &repository.repository,
            "HEAD",
            &[],
        ));
        assert_eq!(
            paths.unwrap(),
            [
                "modified-image.jpg",
                "new-animated-image.gif",
                "new-image.png"
            ]
        );
    }

    #[test]
    fn returns_all_conflicted_image_files() {
        let repository = fixture_repository("detect-conflict-in-binary-file");
        repository.git(&["checkout", "make-a-change"]);
        repository.git_allowing(&["merge", "master"], &[MERGE_CONFLICT_EXIT_CODE]);

        let paths = block_on(get_binary_paths(
            &git(),
            &repository.repository,
            "MERGE_HEAD",
            &[],
        ));
        assert_eq!(paths.unwrap(), ["my-cool-image.png"]);
    }

    #[test]
    fn reads_binary_entries_from_a_numstat_listing() {
        let output = "1\t2\ttext.md\0-\t-\timage.png\x003\t0\tother.md\0-\t-\tdir/photo.jpg\0";
        assert_eq!(parse_binary_list(output), ["image.png", "dir/photo.jpg"]);
    }
}
