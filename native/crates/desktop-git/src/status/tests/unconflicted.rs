use desktop_models::{
    AheadBehind, AppFileStatus, AppFileStatusDetail, AppFileStatusKind, SubmoduleStatus,
};

use super::{files_of, status_of};
use crate::{
    GitCommand,
    status::{UntrackedFiles, get_status, get_status_or_reject},
    test_support::{
        TestRepository, block_on, empty_directory, empty_repository, fixture_repository, git,
    },
};

#[test]
fn parses_changed_files() {
    let repository = fixture_repository("test-repo");
    repository.write("README.md", "Hi world\n");

    let files = files_of(&repository);
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].path, "README.md");
    assert_eq!(files[0].kind(), AppFileStatusKind::Modified);
}

#[test]
fn returns_no_files_when_there_are_no_changes() {
    let repository = fixture_repository("test-repo");
    assert_eq!(files_of(&repository).len(), 0);
}

#[test]
fn reflects_renames() {
    let repository = empty_repository();
    repository.write("foo", "foo\n");
    repository.git(&["add", "foo"]);
    repository.git(&["commit", "-m", "Initial commit"]);
    repository.git(&["mv", "foo", "bar"]);

    let files = files_of(&repository);
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].path, "bar");
    assert_eq!(
        files[0].status,
        AppFileStatus::new(AppFileStatusDetail::Renamed {
            old_path: "foo".to_owned(),
            includes_modifications: false,
        })
    );
}

#[test]
fn reflects_copies() {
    let repository = fixture_repository("copy-detection-status");
    repository.git(&["config", "status.renames", "copies"]);
    repository.git(&["add", "."]);

    let files = files_of(&repository);
    assert_eq!(files.len(), 2);
    assert_eq!(files[0].kind(), AppFileStatusKind::Modified);
    assert_eq!(files[0].path, "CONTRIBUTING.md");
    assert_eq!(files[1].path, "docs/OVERVIEW.md");
    assert_eq!(
        files[1].status,
        AppFileStatus::new(AppFileStatusDetail::Copied {
            old_path: "CONTRIBUTING.md".to_owned(),
            includes_modifications: false,
        })
    );
}

#[test]
fn returns_none_for_a_directory_without_a_git_directory() {
    let directory = empty_directory();
    let status = block_on(get_status(
        &git(),
        &directory.repository,
        UntrackedFiles::All,
    ));
    assert_eq!(status.unwrap(), None);
}

#[test]
fn rejects_a_directory_without_a_git_directory_when_asked_to() {
    let directory = empty_directory();
    let status = block_on(get_status_or_reject(
        &git(),
        &directory.repository,
        UntrackedFiles::All,
    ));
    assert!(status.is_err());

    let repository = fixture_repository("test-repo");
    let status = block_on(get_status_or_reject(
        &git(),
        &repository.repository,
        UntrackedFiles::All,
    ));
    assert_eq!(status.unwrap().working_directory.files().len(), 0);
}

#[test]
fn lists_every_untracked_file_only_when_asked_to() {
    let repository = fixture_repository("test-repo");
    repository.write("README.md", "Hi world\n");
    repository.write("new-directory/first.md", "first\n");
    repository.write("new-directory/second.md", "second\n");

    let paths = |untracked_files| -> Vec<String> {
        let status = block_on(get_status(&git(), &repository.repository, untracked_files));
        let status = status.unwrap().unwrap();
        let files = status.working_directory.files();
        files.iter().map(|file| file.path.clone()).collect()
    };
    assert_eq!(
        paths(UntrackedFiles::All),
        [
            "README.md",
            "new-directory/first.md",
            "new-directory/second.md"
        ]
    );
    assert_eq!(
        paths(UntrackedFiles::Configured),
        ["README.md", "new-directory/"]
    );
}

#[test]
fn reads_the_branch_its_tip_and_its_upstream() {
    let repository = empty_repository();
    let unborn = status_of(&repository);
    assert_eq!(unborn.current_branch.as_deref(), Some("master"));
    assert_eq!(unborn.current_tip, None);
    assert_eq!(unborn.current_upstream_branch, None);
    assert_eq!(unborn.branch_ahead_behind, None);

    repository.git(&["commit", "--allow-empty", "-m", "first"]);
    repository.git(&["update-ref", "refs/remotes/origin/master", "HEAD"]);
    repository.git(&[
        "config",
        "remote.origin.url",
        "https://example.com/repository",
    ]);
    repository.git(&[
        "config",
        "remote.origin.fetch",
        "+refs/heads/*:refs/remotes/origin/*",
    ]);
    repository.git(&["config", "branch.master.remote", "origin"]);
    repository.git(&["config", "branch.master.merge", "refs/heads/master"]);
    repository.git(&["commit", "--allow-empty", "-m", "second"]);

    let status = status_of(&repository);
    assert_eq!(status.current_branch.as_deref(), Some("master"));
    assert_eq!(
        status.current_tip.unwrap().as_str(),
        repository.rev_parse("HEAD")
    );
    assert_eq!(
        status.current_upstream_branch.as_deref(),
        Some("origin/master")
    );
    assert_eq!(
        status.branch_ahead_behind,
        Some(AheadBehind {
            ahead: 1,
            behind: 0
        })
    );

    repository.git(&["checkout", "--detach"]);
    assert_eq!(status_of(&repository).current_branch, None);
}

fn assert_submodule_changes(repository: &TestRepository, expected: SubmoduleStatus) {
    let files = files_of(repository);
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].path, "foo/submodule");
    assert_eq!(files[0].kind(), AppFileStatusKind::Modified);
    assert_eq!(files[0].status.submodule_status, Some(expected));
}

#[test]
fn returns_the_submodule_status() {
    let repository = fixture_repository("submodule-basic-setup");
    let submodule_path = repository.path().join("foo").join("submodule");
    let run_in_submodule = |arguments: &[&str]| {
        block_on(git().run(GitCommand::new("test", &submodule_path).args(arguments))).unwrap()
    };

    repository.write("foo/submodule/README.md", "hello world\n");
    assert_submodule_changes(
        &repository,
        SubmoduleStatus {
            has_commit_changed: false,
            has_modified_changes: true,
            has_untracked_changes: false,
        },
    );

    repository.write("foo/submodule/test", "test\n");
    assert_submodule_changes(
        &repository,
        SubmoduleStatus {
            has_commit_changed: false,
            has_modified_changes: true,
            has_untracked_changes: true,
        },
    );

    run_in_submodule(&["add", "."]);
    run_in_submodule(&["commit", "-m", "changes"]);
    assert_submodule_changes(
        &repository,
        SubmoduleStatus {
            has_commit_changed: true,
            has_modified_changes: false,
            has_untracked_changes: false,
        },
    );
}
