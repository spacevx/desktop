use desktop_models::{Branch, BranchKind, BranchName, CommitOneLine, CommitSha};

use super::{
    all_branches, assert_progress_covers_the_checkout, branch_at, branch_named, checkout,
    checkout_with, head, output_of, read, recording_options,
};
use crate::{
    BranchTracking, CheckoutOptions, GitErrorKind, checkout_branch, checkout_commit, create_branch,
    test_support::{TestRepository, block_on, clone_of, empty_repository, fixture_repository, git},
};

#[test]
fn fails_when_invalid_characters_are_used_for_the_branch_name() {
    let repository = empty_repository();
    let branch = Branch {
        name: BranchName::new("..").unwrap(),
        upstream: None,
        tip: CommitSha::new("0000000000000000000000000000000000000000").unwrap(),
        kind: BranchKind::Local,
        reference: String::new(),
    };

    let error = checkout(&repository, &branch).unwrap_err();

    assert!(error.to_string().contains("fatal: invalid reference: ..\n"));
}

#[test]
fn checks_out_a_valid_branch_name_in_an_existing_repository() {
    let repository = fixture_repository("repo-with-many-refs");
    let branch = branch_at(&repository, "refs/heads/commit-with-no-body");

    checkout(&repository, &branch).unwrap();

    assert_eq!(head(&repository), "refs/heads/commit-with-no-body");
    assert_eq!(
        output_of(&repository, &["rev-parse", "HEAD"]),
        branch.tip.as_str()
    );
}

fn clone_with_fetched_remote_branch() -> (TestRepository, TestRepository, Branch) {
    let source = empty_repository();
    source.write("tracked.txt", "base\n");
    source.commit_all("commit");
    let repository = clone_of(&source);
    source.git(&["checkout", "-b", "topic"]);
    source.write("tracked.txt", "remote branch\n");
    source.commit_all("commit");
    repository.git(&["fetch", "origin"]);
    let branch = branch_at(&repository, "refs/remotes/origin/topic");
    assert_eq!(branch.kind, BranchKind::Remote);
    (source, repository, branch)
}

fn assert_remote_checkout_and_tracking(repository: &TestRepository, branch: &Branch) {
    assert_eq!(head(repository), "refs/heads/topic");
    assert_eq!(
        output_of(repository, &["rev-parse", "HEAD"]),
        branch.tip.as_str()
    );
    let upstream = ["rev-parse", "--symbolic-full-name", "@{upstream}"];
    assert_eq!(output_of(repository, &upstream), branch.reference);
    assert_eq!(read(repository, "tracked.txt"), "remote branch\n");
}

#[test]
fn preserves_remote_checkout_and_tracking_without_progress() {
    let (_source, repository, branch) = clone_with_fetched_remote_branch();

    checkout(&repository, &branch).unwrap();

    assert_remote_checkout_and_tracking(&repository, &branch);
}

#[test]
fn preserves_remote_checkout_and_tracking_with_progress() {
    let (_source, repository, branch) = clone_with_fetched_remote_branch();
    let (options, events) = recording_options();

    checkout_with(&repository, &branch, options).unwrap();

    let events: Vec<_> = events.iter().collect();
    let title = "Checking out branch origin/topic";
    assert_progress_covers_the_checkout(&events, title, "origin/topic");
    assert_eq!(
        events[0].step.description.as_deref(),
        Some("Switching to branch")
    );
    assert_remote_checkout_and_tracking(&repository, &branch);
}

#[test]
fn returns_a_future_that_can_move_to_a_background_thread() {
    fn assert_send<T: Send>(_value: &T) {}
    let (_source, repository, branch) = clone_with_fetched_remote_branch();
    let git = git();
    let (options, _events) = recording_options();
    let future = checkout_branch(&git, &repository.repository, &branch, options);
    assert_send(&future);
    block_on(future).unwrap();
    assert_remote_checkout_and_tracking(&repository, &branch);
}

#[test]
fn keeps_uncommitted_changes_when_switching_to_a_local_branch() {
    let source = empty_repository();
    source.write("tracked.txt", "committed\n");
    source.commit_all("commit");
    source.git(&["branch", "topic"]);
    let repository = clone_of(&source);
    repository.git(&["checkout", "-b", "topic", "refs/remotes/origin/topic", "--"]);
    let branch = branch_at(&repository, "refs/heads/master");
    repository.write("tracked.txt", "uncommitted\n");

    checkout(&repository, &branch).unwrap();

    assert_eq!(read(&repository, "tracked.txt"), "uncommitted\n");
    assert_eq!(head(&repository), "refs/heads/master");
}

#[test]
fn checks_out_a_branch_when_it_exists_on_multiple_remotes() {
    let repository = fixture_repository("checkout-test-cases");
    let first_remote_branch = branch_named(&repository, "first-remote/first");
    let branches = all_branches(&repository);
    assert!(
        branches
            .iter()
            .any(|branch| branch.name.as_str() == "second-remote/first")
    );

    checkout(&repository, &first_remote_branch).unwrap();

    assert_eq!(head(&repository), "refs/heads/first");
    let local = branch_at(&repository, "refs/heads/first");
    assert_eq!(local.name.as_str(), "first");
    assert_eq!(local.kind, BranchKind::Local);
    assert_eq!(
        local.upstream_remote_name().unwrap().as_str(),
        "first-remote"
    );
}

#[test]
fn fails_when_an_existing_branch_matches_the_remote_branch() {
    let repository = fixture_repository("checkout-test-cases");
    let remote_branch = branch_named(&repository, "first-remote/first");
    block_on(create_branch(
        &git(),
        &repository.repository,
        &BranchName::new("first").unwrap(),
        None,
        BranchTracking::Default,
    ))
    .unwrap();

    let error = checkout(&repository, &remote_branch).unwrap_err();

    assert!(error.is_kind(GitErrorKind::BranchAlreadyExists));
    assert!(
        error
            .to_string()
            .contains("A branch with that name already exists.")
    );
}

#[test]
fn checks_out_a_commit_and_detaches_head() {
    let repository = fixture_repository("test-repo");
    let sha = output_of(&repository, &["rev-parse", "HEAD^"]);
    let commit = CommitOneLine {
        sha: CommitSha::new(&sha).unwrap(),
        summary: "parent".to_owned(),
    };
    let (options, events) = recording_options();

    block_on(checkout_commit(
        &git(),
        &repository.repository,
        &commit,
        options,
    ))
    .unwrap();

    assert_eq!(output_of(&repository, &["rev-parse", "HEAD"]), sha);
    let detached = ["rev-parse", "--abbrev-ref", "HEAD"];
    assert_eq!(output_of(&repository, &detached), "HEAD");
    let events: Vec<_> = events.iter().collect();
    assert_progress_covers_the_checkout(&events, "Checking out commit", commit.sha.short());
    assert_eq!(
        events[0].step.description.as_deref(),
        Some("Checking out commit")
    );

    let tip = CommitOneLine {
        sha: CommitSha::new(&output_of(&repository, &["rev-parse", "master"])).unwrap(),
        summary: "tip".to_owned(),
    };
    let options = CheckoutOptions::default();
    block_on(checkout_commit(
        &git(),
        &repository.repository,
        &tip,
        options,
    ))
    .unwrap();
    assert_eq!(
        output_of(&repository, &["rev-parse", "HEAD"]),
        tip.sha.as_str()
    );
}

fn clone_with_a_local_branch_named(name: &str) -> (TestRepository, TestRepository, Branch) {
    let source = empty_repository();
    source.write("tracked.txt", "committed\n");
    source.commit_all("commit");
    let reference = format!("refs/heads/{name}");
    source.git(&["update-ref", &reference, "HEAD"]);
    source.git(&["symbolic-ref", "HEAD", &reference]);

    let repository = clone_of(&source);
    let branch = branch_named(&repository, name);
    repository.git(&[
        "checkout",
        "-b",
        "master",
        "refs/remotes/origin/master",
        "--",
    ]);
    repository.write("tracked.txt", "uncommitted\n");
    (source, repository, branch)
}

fn assert_checked_out_literally(repository: &TestRepository, branch: &Branch) {
    assert_eq!(read(repository, "tracked.txt"), "uncommitted\n");
    assert_eq!(head(repository), branch.reference);
    assert_eq!(
        output_of(repository, &["rev-parse", "HEAD"]),
        branch.tip.as_str()
    );
}

#[test]
fn checks_out_local_branches_named_like_options_literally() {
    for name in ["--force", "--orphan=unexpected", "--detach"] {
        let (_source, repository, branch) = clone_with_a_local_branch_named(name);

        checkout(&repository, &branch).unwrap();

        assert_checked_out_literally(&repository, &branch);
    }
}

#[test]
fn checks_out_local_branches_named_like_options_literally_with_progress() {
    for name in ["--force", "--orphan=unexpected", "--detach"] {
        let (_source, repository, branch) = clone_with_a_local_branch_named(name);
        let (options, events) = recording_options();

        checkout_with(&repository, &branch, options).unwrap();

        assert_checked_out_literally(&repository, &branch);
        assert!(events.try_iter().count() > 0);
    }
}
