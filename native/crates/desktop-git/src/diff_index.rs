use std::collections::HashMap;

use desktop_models::Repository;

use crate::{Git, GitCommand, GitError};

pub const NULL_TREE_SHA: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";

const OPERATION_NAME: &str = "getIndexChanges";
const UNBORN_HEAD_EXIT_CODE: i32 = 128;
const ARGUMENTS: [&str; 5] = [
    "diff-index",
    "--cached",
    "--name-status",
    "--no-renames",
    "-z",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IndexStatus {
    Unknown,
    Added,
    Copied,
    Deleted,
    Modified,
    Renamed,
    TypeChanged,
    Unmerged,
}

impl IndexStatus {
    pub fn parse(status: &str) -> Result<Self, GitError> {
        match status.chars().next() {
            Some('A') => Ok(Self::Added),
            Some('C') => Ok(Self::Copied),
            Some('D') => Ok(Self::Deleted),
            Some('M') => Ok(Self::Modified),
            Some('R') => Ok(Self::Renamed),
            Some('T') => Ok(Self::TypeChanged),
            Some('U') => Ok(Self::Unmerged),
            Some('X') => Ok(Self::Unknown),
            Some(_) | None => Err(GitError::unexpected(
                OPERATION_NAME,
                format!("Unknown index status: {status}"),
            )),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NoRenameIndexStatus {
    Added,
    Deleted,
    Modified,
    TypeChanged,
    Unmerged,
    Unknown,
}

impl NoRenameIndexStatus {
    pub fn parse(status: &str) -> Result<Self, GitError> {
        match IndexStatus::parse(status)? {
            IndexStatus::Added => Ok(Self::Added),
            IndexStatus::Deleted => Ok(Self::Deleted),
            IndexStatus::Modified => Ok(Self::Modified),
            IndexStatus::TypeChanged => Ok(Self::TypeChanged),
            IndexStatus::Unmerged => Ok(Self::Unmerged),
            IndexStatus::Unknown => Ok(Self::Unknown),
            parsed @ (IndexStatus::Copied | IndexStatus::Renamed) => Err(GitError::unexpected(
                OPERATION_NAME,
                format!("Invalid index status for no-rename index status: {parsed:?}"),
            )),
        }
    }
}

impl From<NoRenameIndexStatus> for IndexStatus {
    fn from(status: NoRenameIndexStatus) -> Self {
        match status {
            NoRenameIndexStatus::Added => Self::Added,
            NoRenameIndexStatus::Deleted => Self::Deleted,
            NoRenameIndexStatus::Modified => Self::Modified,
            NoRenameIndexStatus::TypeChanged => Self::TypeChanged,
            NoRenameIndexStatus::Unmerged => Self::Unmerged,
            NoRenameIndexStatus::Unknown => Self::Unknown,
        }
    }
}

fn parse_index_changes(stdout: &str) -> Result<HashMap<String, NoRenameIndexStatus>, GitError> {
    let mut pieces: Vec<&str> = stdout.split('\0').collect();
    pieces.pop();
    let mut changes = HashMap::new();
    for entry in pieces.chunks(2) {
        let status = entry.first().copied().unwrap_or_default();
        let path = entry.get(1).copied().unwrap_or_default();
        changes.insert(path.to_owned(), NoRenameIndexStatus::parse(status)?);
    }
    Ok(changes)
}

pub async fn get_index_changes(
    git: &Git,
    repository: &Repository,
) -> Result<HashMap<String, NoRenameIndexStatus>, GitError> {
    let command = GitCommand::new(OPERATION_NAME, &repository.path)
        .args(ARGUMENTS)
        .args(["HEAD", "--"])
        .success_exit_codes(&[0, UNBORN_HEAD_EXIT_CODE]);
    let mut output = git.run(command).await?;
    if output.exit_code == UNBORN_HEAD_EXIT_CODE {
        let command = GitCommand::new(OPERATION_NAME, &repository.path)
            .args(ARGUMENTS)
            .arg(NULL_TREE_SHA);
        output = git.run(command).await?;
    }
    parse_index_changes(&output.stdout_text())
}

#[cfg(test)]
mod tests {
    use super::{IndexStatus, NoRenameIndexStatus, get_index_changes, parse_index_changes};
    use crate::test_support::{block_on, empty_repository, git};

    #[test]
    fn parses_every_index_status_code() {
        assert_eq!(IndexStatus::parse("A").unwrap(), IndexStatus::Added);
        assert_eq!(IndexStatus::parse("C75").unwrap(), IndexStatus::Copied);
        assert_eq!(IndexStatus::parse("R100").unwrap(), IndexStatus::Renamed);
        assert_eq!(IndexStatus::parse("T").unwrap(), IndexStatus::TypeChanged);
        assert_eq!(IndexStatus::parse("U").unwrap(), IndexStatus::Unmerged);
        assert_eq!(IndexStatus::parse("X").unwrap(), IndexStatus::Unknown);
        assert!(IndexStatus::parse("Z").is_err());
        assert!(IndexStatus::parse("").is_err());
        assert!(NoRenameIndexStatus::parse("R100").is_err());
        assert_eq!(
            IndexStatus::from(NoRenameIndexStatus::parse("D").unwrap()),
            IndexStatus::Deleted
        );
    }

    #[test]
    fn pairs_statuses_with_paths() {
        let changes = parse_index_changes("M\0a.md\0D\0folder/b.md\0").unwrap();
        assert_eq!(changes.len(), 2);
        assert_eq!(changes.get("a.md"), Some(&NoRenameIndexStatus::Modified));
        assert_eq!(
            changes.get("folder/b.md"),
            Some(&NoRenameIndexStatus::Deleted)
        );
        assert!(parse_index_changes("").unwrap().is_empty());
    }

    #[test]
    fn diffs_the_index_against_the_null_tree_when_head_is_unborn() {
        let repository = empty_repository();
        repository.write("staged.md", "staged\n");
        repository.write("untracked.md", "untracked\n");
        repository.git(&["add", "staged.md"]);
        let changes = block_on(get_index_changes(&git(), &repository.repository)).unwrap();
        assert_eq!(changes.len(), 1);
        assert_eq!(changes.get("staged.md"), Some(&NoRenameIndexStatus::Added));
    }

    #[test]
    fn lists_staged_changes_without_rename_detection() {
        let repository = empty_repository();
        repository.write("modified.md", "one\n");
        repository.write("deleted.md", "two\n");
        repository.write("moved.md", "three\n");
        repository.commit_all("initial");
        repository.write("modified.md", "one more\n");
        repository.write("unstaged.md", "unstaged\n");
        repository.git(&["add", "modified.md"]);
        repository.git(&["rm", "deleted.md"]);
        repository.git(&["mv", "moved.md", "renamed.md"]);
        let changes = block_on(get_index_changes(&git(), &repository.repository)).unwrap();
        assert_eq!(changes.len(), 4);
        assert_eq!(
            changes.get("modified.md"),
            Some(&NoRenameIndexStatus::Modified)
        );
        assert_eq!(
            changes.get("deleted.md"),
            Some(&NoRenameIndexStatus::Deleted)
        );
        assert_eq!(changes.get("moved.md"), Some(&NoRenameIndexStatus::Deleted));
        assert_eq!(changes.get("renamed.md"), Some(&NoRenameIndexStatus::Added));
    }
}
