use std::{
    fs,
    sync::{Arc, Mutex},
};

use desktop_models::{BranchName, PushProgress, Remote};

use super::{ForcePush, PushOptions, PushProgressCallback, PushTarget, push};
use crate::{
    GitError, HookVerification,
    test_support::{
        TestRepository, block_on, empty_directory, empty_repository, git, make_commit,
        remote_named, setup_remote,
    },
};

const REMOTE_NAMES: [&str; 2] = ["origin", "renamed-remote"];

fn branch(name: &str) -> BranchName {
    BranchName::new(name).unwrap()
}

fn recorder() -> (Arc<Mutex<Vec<PushProgress>>>, PushProgressCallback) {
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    let callback: PushProgressCallback =
        Box::new(move |progress| sink.lock().unwrap().push(progress));
    (events, callback)
}

fn create_bare_upstream(source: &TestRepository) -> TestRepository {
    let bare = empty_directory();
    source.git(&["clone", "--bare", &source.path_text(), &bare.path_text()]);
    bare
}

fn repository_with_bare_origin() -> (TestRepository, TestRepository, Remote) {
    let repository = empty_repository();
    make_commit(&repository, &[("README.md", "initial")], "initial commit");
    let bare = create_bare_upstream(&repository);
    repository.git(&["remote", "add", "origin", &bare.path_text()]);
    let remote = remote_named("origin", &bare.path_text());
    (repository, bare, remote)
}

fn push_branch(
    repository: &TestRepository,
    remote: &Remote,
    names: (&str, Option<&str>),
    options: &PushOptions,
) -> Result<(), GitError> {
    let local_branch = branch(names.0);
    let remote_branch = names.1.map(branch);
    let target = PushTarget {
        remote,
        local_branch: &local_branch,
        remote_branch: remote_branch.as_ref(),
        tags: &[],
    };
    block_on(push(&git(), &repository.repository, &target, options, None))
}

#[test]
fn pushes_commits_to_a_local_remote() {
    let (repository, bare, remote) = repository_with_bare_origin();
    make_commit(
        &repository,
        &[("new-file.txt", "new content")],
        "add new file",
    );

    let names = ("master", Some("master"));
    push_branch(&repository, &remote, names, &PushOptions::default()).unwrap();

    assert!(bare.text(&["log", "--oneline"]).contains("add new file"));
}

#[test]
fn pushes_with_set_upstream_for_a_new_branch() {
    let (repository, bare, remote) = repository_with_bare_origin();
    repository.git(&["checkout", "-b", "new-branch"]);
    make_commit(
        &repository,
        &[("branch-file.txt", "branch content")],
        "branch commit",
    );

    let names = ("new-branch", None);
    push_branch(&repository, &remote, names, &PushOptions::default()).unwrap();

    assert_eq!(bare.sha_of("new-branch"), repository.tip());
    let upstream = repository.text(&[
        "rev-parse",
        "--abbrev-ref",
        "--symbolic-full-name",
        "@{upstream}",
    ]);
    assert_eq!(upstream, "origin/new-branch");
}

#[test]
fn pushes_with_force_with_lease() {
    let repository = empty_repository();
    make_commit(&repository, &[("README.md", "initial")], "initial commit");
    make_commit(
        &repository,
        &[("README.md", "before rewrite")],
        "commit before rewrite",
    );
    let bare = create_bare_upstream(&repository);
    repository.git(&["remote", "add", "origin", &bare.path_text()]);
    let remote = remote_named("origin", &bare.path_text());
    let names = ("master", Some("master"));
    push_branch(&repository, &remote, names, &PushOptions::default()).unwrap();

    repository.git(&["reset", "--hard", "HEAD~1"]);
    make_commit(
        &repository,
        &[("README.md", "rewritten history")],
        "rewritten commit",
    );

    assert!(push_branch(&repository, &remote, names, &PushOptions::default()).is_err());
    let options = PushOptions {
        force: ForcePush::WithLease,
        ..PushOptions::default()
    };
    push_branch(&repository, &remote, names, &options).unwrap();

    assert!(
        bare.text(&["log", "--oneline", "-1"])
            .contains("rewritten commit")
    );
}

#[test]
fn reports_progress_when_a_callback_is_provided() {
    let (repository, _bare, remote) = repository_with_bare_origin();
    make_commit(&repository, &[("file.txt", "content")], "new commit");
    let (events, callback) = recorder();
    let master = branch("master");
    let target = PushTarget {
        remote: &remote,
        local_branch: &master,
        remote_branch: Some(&master),
        tags: &[],
    };

    block_on(push(
        &git(),
        &repository.repository,
        &target,
        &PushOptions::default(),
        Some(callback),
    ))
    .unwrap();

    let events = events.lock().unwrap();
    let first = events.first().unwrap();
    assert_eq!(first.step.title.as_deref(), Some("Pushing to origin"));
    assert_eq!(first.step.description, None);
    assert!(first.step.value.abs() < f64::EPSILON);
    assert_eq!(first.remote, "origin");
    assert_eq!(first.branch, "master");
    assert!(events.len() > 1);
    assert!(
        events
            .iter()
            .skip(1)
            .all(|event| event.step.description.is_some() && event.branch == "master")
    );
}

fn pushes_a_branch_and_tags(remote_name: &str, is_reporting_progress: bool) {
    let fixture = setup_remote(remote_name);
    let repository = &fixture.repository;
    make_commit(repository, &[("new-file.txt", "new content")], "");
    repository.git(&["tag", "v1.0"]);
    let hooks = repository.path().join(".git").join("hooks");
    fs::create_dir_all(&hooks).unwrap();
    fs::write(hooks.join("pre-push"), "#!/bin/sh\nexit 1\n").unwrap();
    let (events, callback) = recorder();
    let master = branch("master");
    let published = branch("published");
    let tags = ["refs/tags/v1.0".to_owned()];
    let target = PushTarget {
        remote: &fixture.remote,
        local_branch: &master,
        remote_branch: Some(&published),
        tags: &tags,
    };
    let verified = block_on(push(
        &git(),
        &repository.repository,
        &target,
        &PushOptions::default(),
        None,
    ));
    assert!(verified.is_err());

    let options = PushOptions {
        hook_verification: HookVerification::Skip,
        ..PushOptions::default()
    };
    block_on(push(
        &git(),
        &repository.repository,
        &target,
        &options,
        is_reporting_progress.then_some(callback),
    ))
    .unwrap();

    let expected = repository.tip();
    assert_eq!(fixture.upstream.sha_of("refs/heads/published"), expected);
    assert_eq!(fixture.upstream.sha_of("refs/tags/v1.0"), expected);
    assert_eq!(events.lock().unwrap().is_empty(), !is_reporting_progress);
}

#[test]
fn pushes_a_branch_and_tags_without_progress() {
    for remote_name in REMOTE_NAMES {
        pushes_a_branch_and_tags(remote_name, false);
    }
}

#[test]
fn pushes_a_branch_and_tags_with_progress() {
    for remote_name in REMOTE_NAMES {
        pushes_a_branch_and_tags(remote_name, true);
    }
}
