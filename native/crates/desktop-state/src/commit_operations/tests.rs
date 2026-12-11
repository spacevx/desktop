use desktop_git::{LogOptions, get_commit, get_commits};
use desktop_models::{Commit, CommitContext, CommitSha};
use futures_lite::future::block_on;

use super::{
    checkout_detached_commit, reset_to_commit, restored_commit_message, revert_commit_changes,
    undo_commit,
};
use crate::{
    CommitMessage, StateError, commit_changes, commit_requests::one_line, load_snapshot,
    test_support::TestRepository,
};

fn commit_at(test: &TestRepository, reference: &str) -> Commit {
    block_on(get_commit(&test.git, &test.repository, reference))
        .unwrap()
        .unwrap()
}

fn status(test: &TestRepository) -> String {
    test.run(&["status", "--porcelain", "--untracked-files=all"])
        .stdout_text()
        .into_owned()
}

fn head(test: &TestRepository) -> String {
    test.run(&["rev-parse", "HEAD"])
        .stdout_text()
        .trim()
        .to_owned()
}

fn two_commits() -> TestRepository {
    let test = TestRepository::empty();
    test.write("README.md", "hello\n");
    test.commit_all("initial");
    test.write("README.md", "hello world\n");
    test.write("notes.txt", "notes\n");
    test.run(&["add", "--all"]);
    test.run(&["commit", "-m", "Second commit", "-m", "With a body"]);
    test
}

#[test]
fn restores_the_summary_and_the_body() {
    let test = two_commits();
    let commit = commit_at(&test, "HEAD");
    assert_eq!(
        restored_commit_message(&commit),
        CommitMessage {
            summary: "Second commit".to_owned(),
            description: "With a body".to_owned(),
        }
    );
}

#[test]
fn undoing_a_commit_keeps_its_changes_unstaged() {
    let test = two_commits();
    let first = commit_at(&test, "HEAD~1");
    let second = commit_at(&test, "HEAD");

    block_on(undo_commit(&test.git, &test.repository, &second)).unwrap();

    assert_eq!(head(&test), first.sha.as_str());
    assert_eq!(status(&test), " M README.md\n?? notes.txt\n");
}

#[test]
fn undoing_the_first_commit_makes_the_branch_unborn() {
    let test = TestRepository::empty();
    test.write("README.md", "hello\n");
    test.write("gone.txt", "gone\n");
    test.commit_all("initial");
    std::fs::remove_file(test.path().join("gone.txt")).unwrap();
    let initial = commit_at(&test, "HEAD");

    block_on(undo_commit(&test.git, &test.repository, &initial)).unwrap();

    let commits = block_on(get_commits(
        &test.git,
        &test.repository,
        LogOptions::default(),
    ));
    assert!(commits.is_err() || commits.is_ok_and(|commits| commits.is_empty()));
    assert_eq!(status(&test), "?? README.md\n?? gone.txt\n");
}

#[test]
fn resetting_to_a_commit_keeps_the_later_changes_in_the_working_directory() {
    let test = two_commits();
    test.write("notes.txt", "more notes\n");
    test.commit_all("Third commit");
    let first = commit_at(&test, "HEAD~2");

    block_on(reset_to_commit(&test.git, &test.repository, &first)).unwrap();

    assert_eq!(head(&test), first.sha.as_str());
    assert_eq!(status(&test), " M README.md\n?? notes.txt\n");
}

#[test]
fn reverting_creates_a_new_commit() {
    let test = two_commits();
    let second = commit_at(&test, "HEAD");

    block_on(revert_commit_changes(
        &test.git,
        &test.repository,
        &second,
        None,
    ))
    .unwrap();

    let revert = commit_at(&test, "HEAD");
    assert_eq!(revert.summary, "Revert \"Second commit\"");
    assert_eq!(revert.parent_shas, [second.sha]);
    assert_eq!(status(&test), "");
}

#[test]
fn checking_out_a_commit_detaches_head() {
    let test = two_commits();
    let first = one_line(&commit_at(&test, "HEAD~1"));
    let (sender, receiver) = async_channel::unbounded();

    block_on(checkout_detached_commit(
        &test.git,
        &test.repository,
        &first,
        None,
        sender,
    ))
    .unwrap();

    assert_eq!(head(&test), first.sha.as_str());
    let symbolic = test.run(&["rev-parse", "--abbrev-ref", "HEAD"]);
    assert_eq!(symbolic.stdout_text().trim(), "HEAD");
    assert!(receiver.try_recv().is_ok());
    assert!(CommitSha::new(&head(&test)).is_ok());
}

#[test]
fn reports_why_an_undo_failed() {
    let test = two_commits();
    let mut second = commit_at(&test, "HEAD");
    second.parent_shas = vec![CommitSha::new("0000000000000000000000000000000000000001").unwrap()];

    let result = block_on(undo_commit(&test.git, &test.repository, &second));

    assert!(matches!(result, Err(StateError::Git(_))));
}

#[test]
fn amending_replaces_the_last_commit() {
    let test = two_commits();
    let first = commit_at(&test, "HEAD~1");
    test.write("README.md", "amended\n");
    let snapshot = block_on(load_snapshot(&test.git, &test.repository)).unwrap();
    let files = snapshot.status.unwrap().working_directory.files().to_vec();
    let context = CommitContext {
        summary: "Amended".to_owned(),
        description: None,
        is_amend: true,
        trailers: Vec::new(),
    };

    block_on(commit_changes(
        &test.git,
        &test.repository,
        &context,
        &files,
    ))
    .unwrap();

    let amended = commit_at(&test, "HEAD");
    assert_eq!(amended.summary, "Amended");
    assert_eq!(amended.parent_shas, [first.sha]);
    assert_eq!(status(&test), "");
}
