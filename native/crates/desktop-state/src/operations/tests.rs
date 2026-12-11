use desktop_models::{CommitContext, Remote, RemoteName};
use futures_lite::future::block_on;

use super::{
    NetworkOperation, NetworkRequest, commit_changes, load_working_directory_diff,
    run_network_operation, switch_branch,
};
use crate::{
    ChangesState, PartialSelections, StateError, load_snapshot, test_support::TestRepository,
};

fn context(summary: &str) -> CommitContext {
    CommitContext {
        summary: summary.to_owned(),
        description: None,
        is_amend: false,
        trailers: Vec::new(),
    }
}

fn changes(test: &TestRepository) -> ChangesState {
    let snapshot = block_on(load_snapshot(&test.git, &test.repository)).unwrap();
    let mut changes = ChangesState::default();
    let status = snapshot.status.unwrap();
    changes.update_from_status(&status.working_directory, PartialSelections::Keep);
    changes
}

fn with_remote() -> (TestRepository, TestRepository, Remote) {
    let upstream = TestRepository::empty();
    upstream.write("README.md", "hello\n");
    upstream.commit_all("initial");
    upstream.run(&["config", "receive.denyCurrentBranch", "ignore"]);
    let test = TestRepository::empty();
    let url = upstream.path().to_string_lossy().into_owned();
    test.run(&["remote", "add", "origin", &url]);
    test.run(&["fetch", "origin"]);
    test.run(&["checkout", "-b", "main", "--track", "origin/main"]);
    let remote = Remote {
        name: RemoteName::new("origin").unwrap(),
        url,
    };
    (upstream, test, remote)
}

fn run(
    test: &TestRepository,
    operation: NetworkOperation,
    remote: &Remote,
) -> Result<(), StateError> {
    let snapshot = block_on(load_snapshot(&test.git, &test.repository)).unwrap();
    let request = NetworkRequest {
        operation,
        remote: remote.clone(),
        tip: snapshot.tip,
        hooks: desktop_git::HookCallbacks::default(),
        tags: Vec::new(),
        force: desktop_git::ForcePush::Never,
    };
    let (sender, _receiver) = async_channel::unbounded();
    block_on(run_network_operation(
        &test.git,
        &test.repository,
        &request,
        sender,
    ))
}

#[test]
fn commits_the_included_files_only() {
    let test = TestRepository::empty();
    test.write("kept.txt", "kept\n");
    test.write("left.txt", "left\n");
    let mut changes = changes(&test);
    let left = changes
        .working_directory()
        .files()
        .iter()
        .find(|file| file.path == "left.txt");
    let left = left.unwrap().id();
    changes.set_file_included(&left, false);

    let files = changes.included_files();
    block_on(commit_changes(
        &test.git,
        &test.repository,
        &context("Add kept"),
        &files,
    ))
    .unwrap();

    assert_eq!(
        test.run(&["log", "-1", "--format=%s"]).stdout_text().trim(),
        "Add kept"
    );
    let committed = test.run(&["show", "--name-only", "--format="]);
    assert_eq!(committed.stdout_text().trim(), "kept.txt");
    let remaining = self::changes(&test);
    assert_eq!(remaining.selected_file().unwrap().path, "left.txt");
}

#[test]
fn loads_the_diff_of_a_changed_file() {
    let test = TestRepository::empty();
    test.write("README.md", "hello\n");
    test.commit_all("initial");
    test.write("README.md", "goodbye\n");
    let changes = changes(&test);
    let file = changes.selected_file().unwrap();

    let diff = block_on(load_working_directory_diff(
        &test.git,
        &test.repository,
        file,
    ))
    .unwrap();

    let contents = &diff.as_text().unwrap().text;
    assert!(contents.contains("-hello"));
    assert!(contents.contains("+goodbye"));
}

#[test]
fn pushes_then_pulls_through_the_tracked_remote() {
    let (upstream, test, remote) = with_remote();
    test.write("local.txt", "local\n");
    test.commit_all("local change");

    run(&test, NetworkOperation::Push, &remote).unwrap();
    assert_eq!(
        upstream
            .run(&["log", "-1", "--format=%s", "main"])
            .stdout_text()
            .trim(),
        "local change"
    );

    upstream.run(&["reset", "--hard", "main"]);
    upstream.write("remote.txt", "remote\n");
    upstream.commit_all("remote change");
    run(&test, NetworkOperation::Fetch, &remote).unwrap();
    let snapshot = block_on(load_snapshot(&test.git, &test.repository)).unwrap();
    assert_eq!(
        snapshot.status.unwrap().branch_ahead_behind.unwrap().behind,
        1
    );

    run(&test, NetworkOperation::Pull, &remote).unwrap();
    assert_eq!(
        test.run(&["log", "-1", "--format=%s"]).stdout_text().trim(),
        "remote change"
    );
}

#[test]
fn refuses_to_pull_without_a_tracking_branch() {
    let (_upstream, test, remote) = with_remote();
    test.run(&["checkout", "-b", "topic"]);

    let error = run(&test, NetworkOperation::Pull, &remote).unwrap_err();

    assert_eq!(
        error.to_string(),
        "The current branch does not track a remote branch."
    );
}

#[test]
fn switches_to_another_branch() {
    let test = TestRepository::empty();
    test.write("README.md", "hello\n");
    test.commit_all("initial");
    test.run(&["branch", "topic"]);
    let snapshot = block_on(load_snapshot(&test.git, &test.repository)).unwrap();
    let topic = snapshot
        .branches
        .iter()
        .find(|branch| branch.name.as_str() == "topic");
    let (sender, _receiver) = async_channel::unbounded();

    block_on(switch_branch(
        &test.git,
        &test.repository,
        topic.unwrap(),
        None,
        sender,
    ))
    .unwrap();

    assert_eq!(
        test.run(&["symbolic-ref", "--short", "HEAD"])
            .stdout_text()
            .trim(),
        "topic"
    );
}

#[test]
fn clones_a_repository_from_a_local_path() {
    let upstream = TestRepository::empty();
    upstream.write("README.md", "hello\n");
    upstream.commit_all("initial");
    let destination = tempfile::tempdir().unwrap();
    let target = destination.path().join("clone");
    let url = upstream.path().to_string_lossy().into_owned();
    let (sender, _receiver) = async_channel::unbounded();

    block_on(super::clone_repository(
        &upstream.git,
        &url,
        &target,
        &desktop_models::CloneOptions::default(),
        sender,
    ))
    .unwrap();

    assert!(target.join("README.md").is_file());
}
