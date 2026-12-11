use desktop_models::{CommitSha, Repository};

use crate::{Git, GitCommand, GitError, GitErrorKind, git_dir};

const MERGE_HEAD: &str = "MERGE_HEAD";
const SQUASH_MESSAGE: &str = "SQUASH_MSG";
const NO_COMMON_ANCESTOR_EXIT_CODE: i32 = 1;
const MISSING_REF_EXIT_CODE: i32 = 128;
const NOOP_MERGE_MESSAGE: &[u8] = b"Already up to date.\n";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MergeResult {
    Success,
    AlreadyUpToDate,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MergeMethod {
    MergeCommit,
    Squash,
}

impl MergeMethod {
    const fn argument(self) -> Option<&'static str> {
        match self {
            Self::MergeCommit => None,
            Self::Squash => Some("--squash"),
        }
    }
}

pub async fn merge(
    git: &Git,
    repository: &Repository,
    branch: &str,
    method: MergeMethod,
) -> Result<MergeResult, GitError> {
    let command = GitCommand::new("merge", &repository.path)
        .arg("merge")
        .args(method.argument())
        .args(["--", branch])
        .expected_errors(&[GitErrorKind::MergeConflicts]);
    let output = git.run(command).await?;
    if output.exit_code != 0 {
        return Ok(MergeResult::Failed);
    }
    if method == MergeMethod::Squash {
        let commit = GitCommand::new("createSquashMergeCommit", &repository.path)
            .args(["commit", "--no-edit"]);
        git.run(commit).await?;
    }
    if output.stdout == NOOP_MERGE_MESSAGE {
        Ok(MergeResult::AlreadyUpToDate)
    } else {
        Ok(MergeResult::Success)
    }
}

pub async fn abort_merge(git: &Git, repository: &Repository) -> Result<(), GitError> {
    let command = GitCommand::new("abortMerge", &repository.path).args(["merge", "--abort"]);
    git.run(command).await?;
    Ok(())
}

pub async fn get_merge_base(
    git: &Git,
    repository: &Repository,
    first_commitish: &str,
    second_commitish: &str,
) -> Result<Option<CommitSha>, GitError> {
    let command = GitCommand::new("merge-base", &repository.path)
        .args(["merge-base", "--", first_commitish, second_commitish])
        .success_exit_codes(&[0, NO_COMMON_ANCESTOR_EXIT_CODE, MISSING_REF_EXIT_CODE]);
    let output = git.run(command).await?;
    if output.exit_code != 0 {
        return Ok(None);
    }
    Ok(Some(CommitSha::new(output.stdout_text().trim())?))
}

pub async fn is_merge_head_set(repository: &Repository) -> bool {
    git_dir::contains(repository, MERGE_HEAD).await
}

pub async fn is_squash_msg_set(repository: &Repository) -> bool {
    git_dir::contains(repository, SQUASH_MESSAGE).await
}

#[cfg(test)]
mod merge_tests;

#[cfg(test)]
mod tests {
    use super::{get_merge_base, is_merge_head_set, is_squash_msg_set};
    use crate::test_support::{
        block_on, conflicted_repository, empty_repository, fixture_repository, git,
    };

    const COMMON_ANCESTOR: &str = "df0d73dc92ff496c6a61f10843d527b7461703f4";

    #[test]
    fn accepts_a_tracking_ref_with_leading_hyphens_in_either_position() {
        for remote_name in ["-remote", "--remote"] {
            let repository = fixture_repository("merge-base-test");
            let upstream = format!("{remote_name}/dev");
            repository.git(&["update-ref", &format!("refs/remotes/{upstream}"), "dev"]);

            let git = git();
            let forward = get_merge_base(&git, &repository.repository, "master", &upstream);
            assert_eq!(
                block_on(forward).unwrap().unwrap().as_str(),
                COMMON_ANCESTOR
            );
            let backward = get_merge_base(&git, &repository.repository, &upstream, "master");
            assert_eq!(
                block_on(backward).unwrap().unwrap().as_str(),
                COMMON_ANCESTOR
            );
        }
    }

    #[test]
    fn returns_the_common_ancestor_of_two_branches() {
        let repository = fixture_repository("merge-base-test");
        let first = repository.rev_parse("master");
        let second = repository.rev_parse("dev");
        let base = block_on(get_merge_base(
            &git(),
            &repository.repository,
            &first,
            &second,
        ));
        assert_eq!(base.unwrap().unwrap().as_str(), COMMON_ANCESTOR);
    }

    #[test]
    fn returns_none_when_the_branches_have_no_common_ancestor() {
        let repository = empty_repository();
        repository.git(&["commit", "--allow-empty", "-m", "first commit on master"]);
        repository.git(&["checkout", "--orphan", "gh-pages"]);
        repository.git(&["commit", "--allow-empty", "-m", "first commit on gh-pages"]);
        let first = repository.rev_parse("master");
        let second = repository.rev_parse("gh-pages");
        let base = block_on(get_merge_base(
            &git(),
            &repository.repository,
            &first,
            &second,
        ));
        assert_eq!(base.unwrap(), None);
    }

    #[test]
    fn returns_none_when_a_ref_cannot_be_found() {
        let repository = empty_repository();
        repository.git(&["commit", "--allow-empty", "-m", "first commit on master"]);
        let base = block_on(get_merge_base(
            &git(),
            &repository.repository,
            "master",
            "origin/some-unknown-branch",
        ));
        assert_eq!(base.unwrap(), None);
    }

    #[test]
    fn finds_the_merge_head_of_a_conflicted_merge() {
        let clean = empty_repository();
        assert!(!block_on(is_merge_head_set(&clean.repository)));

        let conflicted = conflicted_repository();
        assert!(block_on(is_merge_head_set(&conflicted.repository)));
        conflicted.git(&["merge", "--abort"]);
        assert!(!block_on(is_merge_head_set(&conflicted.repository)));
    }

    #[test]
    fn finds_the_message_of_a_squash_merge() {
        let repository = empty_repository();
        repository.write("foo", "base\n");
        repository.commit_all("base");
        repository.git(&["checkout", "-b", "other-branch"]);
        repository.write("bar", "other\n");
        repository.commit_all("other");
        repository.git(&["checkout", "master"]);
        assert!(!block_on(is_squash_msg_set(&repository.repository)));

        repository.git(&["merge", "--squash", "other-branch"]);
        assert!(block_on(is_squash_msg_set(&repository.repository)));
        assert!(!block_on(is_merge_head_set(&repository.repository)));
    }
}
