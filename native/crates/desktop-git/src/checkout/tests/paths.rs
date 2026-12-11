use desktop_models::{
    AppFileStatus, AppFileStatusDetail, DiffSelection, InitialSelection, ManualConflictResolution,
    WorkingDirectoryFileChange,
};

use super::read;
use crate::{
    GitCommand, checkout_conflicted_file, checkout_paths,
    test_support::{TestRepository, block_on, empty_repository, git},
};

const PATHSPEC_MAGIC_FILE_NAME: &str = "[ab].txt";
const UNRELATED_FILE_NAME: &str = "a.txt";

fn repository_with_pathspec_magic_file() -> TestRepository {
    let repository = empty_repository();
    repository.write(PATHSPEC_MAGIC_FILE_NAME, "base content\n");
    repository.write(UNRELATED_FILE_NAME, "unrelated content\n");
    repository.commit_all("Initial commit");
    repository
}

fn conflicted_repository_with_pathspec_magic_file() -> TestRepository {
    let repository = repository_with_pathspec_magic_file();
    repository.git(&["branch", "other-branch"]);
    repository.write(PATHSPEC_MAGIC_FILE_NAME, "master content\n");
    repository.write(UNRELATED_FILE_NAME, "master unrelated\n");
    repository.commit_all("Update on master");
    repository.git(&["checkout", "other-branch"]);
    repository.write(PATHSPEC_MAGIC_FILE_NAME, "other content\n");
    repository.write(UNRELATED_FILE_NAME, "other unrelated\n");
    repository.commit_all("Update on other branch");
    let merge = GitCommand::new("test", repository.path())
        .args(["merge", "master"])
        .success_exit_codes(&[1]);
    block_on(git().run(merge)).unwrap();
    repository
}

#[test]
fn checks_out_only_the_requested_path_when_its_name_contains_pathspec_magic() {
    let repository = repository_with_pathspec_magic_file();
    repository.write(PATHSPEC_MAGIC_FILE_NAME, "modified special content\n");
    repository.write(UNRELATED_FILE_NAME, "modified unrelated content\n");

    block_on(checkout_paths(
        &git(),
        &repository.repository,
        &[PATHSPEC_MAGIC_FILE_NAME],
    ))
    .unwrap();

    assert_eq!(
        read(&repository, PATHSPEC_MAGIC_FILE_NAME),
        "base content\n"
    );
    assert_eq!(
        read(&repository, UNRELATED_FILE_NAME),
        "modified unrelated content\n"
    );
}

#[test]
fn checks_out_several_paths_at_head() {
    let repository = repository_with_pathspec_magic_file();
    repository.write(PATHSPEC_MAGIC_FILE_NAME, "modified special content\n");
    repository.write(UNRELATED_FILE_NAME, "modified unrelated content\n");
    let paths = [
        PATHSPEC_MAGIC_FILE_NAME.to_owned(),
        UNRELATED_FILE_NAME.to_owned(),
    ];

    block_on(checkout_paths(&git(), &repository.repository, &paths)).unwrap();

    assert_eq!(
        read(&repository, PATHSPEC_MAGIC_FILE_NAME),
        "base content\n"
    );
    assert_eq!(
        read(&repository, UNRELATED_FILE_NAME),
        "unrelated content\n"
    );
}

#[test]
fn checks_out_only_the_conflicted_path_when_its_name_contains_pathspec_magic() {
    let repository = conflicted_repository_with_pathspec_magic_file();
    let file = WorkingDirectoryFileChange::new(
        PATHSPEC_MAGIC_FILE_NAME.to_owned(),
        AppFileStatus::new(AppFileStatusDetail::Modified),
        DiffSelection::from_initial_selection(InitialSelection::All),
    );

    block_on(checkout_conflicted_file(
        &git(),
        &repository.repository,
        &file,
        ManualConflictResolution::Ours,
    ))
    .unwrap();

    assert_eq!(
        read(&repository, PATHSPEC_MAGIC_FILE_NAME),
        "other content\n"
    );
    assert!(read(&repository, UNRELATED_FILE_NAME).contains("<<<<<<< HEAD"));

    block_on(checkout_conflicted_file(
        &git(),
        &repository.repository,
        &file,
        ManualConflictResolution::Theirs,
    ))
    .unwrap();

    assert_eq!(
        read(&repository, PATHSPEC_MAGIC_FILE_NAME),
        "master content\n"
    );
    assert!(read(&repository, UNRELATED_FILE_NAME).contains("<<<<<<< HEAD"));
}
