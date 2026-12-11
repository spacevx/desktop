use desktop_git::{Git, GitError, get_branches, get_commits_in_range, rev_range};
use desktop_models::{
    Branch, CommitOneLine, MultiCommitOperationProgress, ProgressStep, Repository,
};

use crate::{BranchButtonIcon, BranchButtonState, FoldoutAccess};

const REMOTE_REFS_PREFIX: &str = "refs/remotes/";
const REBASING_BRANCH: &str = "Rebasing branch";

pub async fn warn_about_remote_commits(
    git: &Git,
    repository: &Repository,
    target_branch: &Branch,
    oldest_commit_ref: Option<&str>,
) -> Result<bool, GitError> {
    let Some(upstream) = target_branch.upstream.as_ref() else {
        return Ok(false);
    };
    let prefix = format!("{REMOTE_REFS_PREFIX}{}", upstream.as_str());
    let matching = get_branches(git, repository, &[prefix.as_str()]).await?;
    if matching.is_empty() {
        return Ok(false);
    }
    let Some(oldest_commit_ref) = oldest_commit_ref else {
        return Ok(true);
    };
    let range = rev_range(oldest_commit_ref, upstream.as_str());
    let remote_commits = get_commits_in_range(git, repository, &range).await?;
    Ok(remote_commits.is_some_and(|commits| !commits.is_empty()))
}

pub fn initial_operation_progress(commits: &[CommitOneLine]) -> MultiCommitOperationProgress {
    MultiCommitOperationProgress {
        step: ProgressStep::default(),
        current_commit_summary: commits
            .first()
            .map_or_else(String::new, |commit| commit.summary.clone()),
        position: 1,
        total_commit_count: commits.len(),
    }
}

pub fn rebasing_branch_button(
    state: BranchButtonState,
    target_branch: Option<&str>,
) -> BranchButtonState {
    let Some(target_branch) = target_branch.filter(|_| state.progress.is_none()) else {
        return state;
    };
    BranchButtonState {
        title: target_branch.to_owned(),
        description: REBASING_BRANCH.to_owned(),
        tooltip: format!("Rebasing {target_branch}"),
        icon: BranchButtonIcon::Branch,
        foldout: FoldoutAccess::Blocked,
        progress: None,
    }
}

#[cfg(test)]
mod tests {
    use desktop_models::{Branch, BranchKind, BranchName, CommitOneLine, CommitSha};
    use futures_lite::future::block_on;

    use super::{initial_operation_progress, rebasing_branch_button, warn_about_remote_commits};
    use crate::{BranchButtonIcon, BranchButtonState, FoldoutAccess, test_support::TestRepository};

    fn branch(test: &TestRepository, name: &str, upstream: Option<&str>) -> Branch {
        let sha = test
            .run(&["rev-parse", name])
            .stdout_text()
            .trim()
            .to_owned();
        Branch {
            name: BranchName::new(name).unwrap(),
            upstream: upstream.map(|upstream| BranchName::new(upstream).unwrap()),
            tip: CommitSha::new(&sha).unwrap(),
            kind: BranchKind::Local,
            reference: format!("refs/heads/{name}"),
        }
    }

    fn published() -> TestRepository {
        let test = TestRepository::empty();
        test.write("README.md", "base\n");
        test.commit_all("base");
        test.run(&["branch", "feature"]);
        test.write("main.md", "main\n");
        test.commit_all("Main work");
        test.run(&["update-ref", "refs/remotes/origin/main", "main"]);
        test
    }

    #[test]
    fn warns_when_the_upstream_has_commits_beyond_the_rebase_point() {
        let test = published();
        let main = branch(&test, "main", Some("origin/main"));
        let feature_tip = branch(&test, "feature", None).tip;
        let warn = warn_about_remote_commits(
            &test.git,
            &test.repository,
            &main,
            Some(feature_tip.as_str()),
        );
        assert!(block_on(warn).unwrap());
        let main_tip = main.tip.clone();
        let quiet =
            warn_about_remote_commits(&test.git, &test.repository, &main, Some(main_tip.as_str()));
        assert!(!block_on(quiet).unwrap());
    }

    #[test]
    fn never_warns_without_a_tracked_remote_branch() {
        let test = published();
        let untracked = branch(&test, "feature", None);
        let warn = warn_about_remote_commits(&test.git, &test.repository, &untracked, None);
        assert!(!block_on(warn).unwrap());
        let missing = branch(&test, "feature", Some("origin/feature"));
        let warn = warn_about_remote_commits(&test.git, &test.repository, &missing, None);
        assert!(!block_on(warn).unwrap());
        let root = branch(&test, "main", Some("origin/main"));
        let warn = warn_about_remote_commits(&test.git, &test.repository, &root, None);
        assert!(block_on(warn).unwrap());
    }

    #[test]
    fn starts_the_progress_on_the_first_commit() {
        let commits = vec![CommitOneLine {
            sha: CommitSha::new("0123456789abcdef0123456789abcdef01234567").unwrap(),
            summary: "First".to_owned(),
        }];
        let progress = initial_operation_progress(&commits);
        assert_eq!(progress.position, 1);
        assert_eq!(progress.total_commit_count, 1);
        assert_eq!(progress.current_commit_summary, "First");
        assert!(progress.step.value.abs() < f64::EPSILON);
    }

    #[test]
    fn shows_the_rebased_branch_on_the_branch_button() {
        let detached = BranchButtonState {
            title: "On 0123456".to_owned(),
            description: "Detached HEAD".to_owned(),
            tooltip: "Currently on a detached HEAD".to_owned(),
            icon: BranchButtonIcon::Commit,
            foldout: FoldoutAccess::CanOpen,
            progress: None,
        };
        assert_eq!(rebasing_branch_button(detached.clone(), None), detached);
        let rebasing = rebasing_branch_button(detached.clone(), Some("feature"));
        assert_eq!(rebasing.title, "feature");
        assert_eq!(rebasing.description, "Rebasing branch");
        assert_eq!(rebasing.tooltip, "Rebasing feature");
        assert_eq!(rebasing.icon, BranchButtonIcon::Branch);
        assert_eq!(rebasing.foldout, FoldoutAccess::Blocked);
        let checking_out = BranchButtonState {
            progress: Some(0.5),
            ..detached
        };
        assert_eq!(
            rebasing_branch_button(checking_out.clone(), Some("feature")),
            checking_out
        );
    }
}
