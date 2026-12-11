use desktop_models::{CommitSha, Repository};

use crate::{Git, GitCommand, GitError, GitErrorKind};

const CONFLICTS_EXIT_CODE: i32 = 1;
const SEPARATOR: char = '\0';

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MergeTreeResult {
    Clean,
    Conflicts { conflicted_files: usize },
    Invalid,
}

fn result_of(stdout: &[u8]) -> MergeTreeResult {
    let separators = String::from_utf8_lossy(stdout).matches(SEPARATOR).count();
    match separators.saturating_sub(1) {
        0 => MergeTreeResult::Clean,
        conflicted_files => MergeTreeResult::Conflicts { conflicted_files },
    }
}

pub async fn determine_mergeability(
    git: &Git,
    repository: &Repository,
    ours: &CommitSha,
    theirs: &CommitSha,
) -> Result<MergeTreeResult, GitError> {
    let command = GitCommand::new("determineMergeability", &repository.path)
        .args([
            "merge-tree",
            "--write-tree",
            "--name-only",
            "--no-messages",
            "-z",
            ours.as_str(),
            theirs.as_str(),
        ])
        .success_exit_codes(&[0, CONFLICTS_EXIT_CODE])
        .expected_errors(&[GitErrorKind::CannotMergeUnrelatedHistories]);
    let output = git.run(command).await?;
    if output.error == Some(GitErrorKind::CannotMergeUnrelatedHistories) {
        return Ok(MergeTreeResult::Invalid);
    }
    Ok(result_of(&output.stdout))
}

#[cfg(test)]
mod tests {
    use desktop_models::CommitSha;

    use super::{MergeTreeResult, determine_mergeability, result_of};
    use crate::test_support::{TestRepository, block_on, empty_repository, git};

    fn sha(repository: &TestRepository, revision: &str) -> CommitSha {
        CommitSha::new(&repository.rev_parse(revision)).unwrap()
    }

    fn mergeability(repository: &TestRepository, ours: &str, theirs: &str) -> MergeTreeResult {
        let ours = sha(repository, ours);
        let theirs = sha(repository, theirs);
        block_on(determine_mergeability(
            &git(),
            &repository.repository,
            &ours,
            &theirs,
        ))
        .unwrap()
    }

    fn branched_repository() -> TestRepository {
        let repository = empty_repository();
        repository.make_commit(&[("foo", Some("base\n")), ("bar", Some("base\n"))], "base");
        repository.git(&["branch", "feature"]);
        repository
    }

    #[test]
    fn counts_the_separators_after_the_tree() {
        assert_eq!(result_of(b"abc\0"), MergeTreeResult::Clean);
        assert_eq!(result_of(b""), MergeTreeResult::Clean);
        assert_eq!(
            result_of(b"abc\0foo\0bar\0"),
            MergeTreeResult::Conflicts {
                conflicted_files: 2
            }
        );
    }

    #[test]
    fn finds_a_clean_merge() {
        let repository = branched_repository();
        repository.make_commit(&[("foo", Some("master\n"))], "master");
        repository.git(&["checkout", "feature"]);
        repository.make_commit(&[("bar", Some("feature\n"))], "feature");
        assert_eq!(
            mergeability(&repository, "master", "feature"),
            MergeTreeResult::Clean
        );
    }

    #[test]
    fn counts_the_conflicted_files() {
        let repository = branched_repository();
        repository.make_commit(
            &[("foo", Some("master\n")), ("bar", Some("master\n"))],
            "master",
        );
        repository.git(&["checkout", "feature"]);
        repository.make_commit(
            &[("foo", Some("feature\n")), ("bar", Some("feature\n"))],
            "feature",
        );
        assert_eq!(
            mergeability(&repository, "master", "feature"),
            MergeTreeResult::Conflicts {
                conflicted_files: 2
            }
        );
    }

    #[test]
    fn refuses_unrelated_histories() {
        let repository = empty_repository();
        repository.make_commit(&[("foo", Some("one\n"))], "first");
        repository.git(&["checkout", "--orphan", "unrelated"]);
        repository.make_commit(&[("foo", Some("two\n"))], "second");
        assert_eq!(
            mergeability(&repository, "master", "unrelated"),
            MergeTreeResult::Invalid
        );
    }
}
