use desktop_models::{AppFileStatusKind, RebaseInternalState, StatusResult};

use super::get_rebase_internal_state;
use crate::{
    status::{UntrackedFiles, get_status},
    test_support::{TestRepository, block_on, empty_repository, git},
};

const BASE_BRANCH: &str = "base-branch";
const FEATURE_BRANCH: &str = "this-is-a-feature";
const REBASE_CONFLICT_EXIT_CODE: i32 = 1;

fn repository_with_diverging_branches() -> TestRepository {
    let repository = empty_repository();
    repository.make_commit(&[("README.md", Some("# HELLO WORLD! \n"))], "First!");
    repository.make_commit(
        &[
            ("THING.md", Some("# HELLO WORLD! \nTHINGS GO HERE\n")),
            ("OTHER.md", Some("# HELLO WORLD! \nTHINGS GO HERE\n")),
            ("THIRD.md", Some("nothing goes here")),
        ],
        "Second!",
    );
    repository.git(&["branch", BASE_BRANCH, "HEAD"]);
    repository.git(&["branch", FEATURE_BRANCH, "HEAD"]);

    repository.git(&["checkout", BASE_BRANCH]);
    repository.make_commit(
        &[
            (
                "THING.md",
                Some("# HELLO WORLD! \nTHINGS GO HERE\nBASE BRANCH UNDERWAY\n"),
            ),
            (
                "OTHER.md",
                Some("# HELLO WORLD! \nTHINGS GO HERE\nALSO BASE BRANCH UNDERWAY\n"),
            ),
        ],
        "Base Branch!",
    );

    repository.git(&["checkout", FEATURE_BRANCH]);
    repository.make_commit(
        &[
            (
                "THING.md",
                Some("# HELLO WORLD! \nTHINGS GO HERE\nFEATURE BRANCH UNDERWAY\n"),
            ),
            (
                "OTHER.md",
                Some("# HELLO WORLD! \nTHINGS GO HERE\nALSO FEATURE BRANCH UNDERWAY\n"),
            ),
        ],
        "Feature Branch!",
    );

    repository.git(&["checkout", "master"]);
    repository
}

fn start_conflicting_rebase(repository: &TestRepository) {
    repository.git_allowing(
        &[
            "-c",
            "rebase.backend=merge",
            "rebase",
            "--",
            BASE_BRANCH,
            FEATURE_BRANCH,
        ],
        &[REBASE_CONFLICT_EXIT_CODE],
    );
}

fn status_of(repository: &TestRepository) -> StatusResult {
    block_on(get_status(
        &git(),
        &repository.repository,
        UntrackedFiles::All,
    ))
    .unwrap()
    .unwrap()
}

fn conflicted_file_count(status: &StatusResult) -> usize {
    status
        .working_directory
        .files()
        .iter()
        .filter(|file| file.kind() == AppFileStatusKind::Conflicted)
        .count()
}

#[test]
fn returns_none_when_no_rebase_is_in_progress() {
    let repository = empty_repository();
    repository.make_commit(&[("file.txt", Some("initial"))], "initial commit");
    assert_eq!(
        block_on(get_rebase_internal_state(&repository.repository)),
        None
    );
}

#[test]
fn status_detects_the_rebase_head_of_a_conflicted_rebase() {
    let repository = repository_with_diverging_branches();
    let original_branch_tip = repository.rev_parse(FEATURE_BRANCH);
    let base_branch_tip = repository.rev_parse(BASE_BRANCH);
    start_conflicting_rebase(&repository);

    let expected = RebaseInternalState {
        target_branch: FEATURE_BRANCH.to_owned(),
        base_branch_tip: base_branch_tip.parse().unwrap(),
        original_branch_tip: original_branch_tip.parse().unwrap(),
    };
    assert_eq!(
        block_on(get_rebase_internal_state(&repository.repository)),
        Some(expected.clone())
    );

    let status = status_of(&repository);
    assert_eq!(status.rebase_internal_state, Some(expected));
    assert_eq!(conflicted_file_count(&status), 2);
    assert_eq!(status.current_branch, None);
    assert!(status.has_conflicted_files);
}

#[test]
fn no_longer_finds_the_rebase_head_after_aborting() {
    let repository = repository_with_diverging_branches();
    start_conflicting_rebase(&repository);
    repository.git(&["rebase", "--abort"]);

    assert_eq!(
        block_on(get_rebase_internal_state(&repository.repository)),
        None
    );
    let status = status_of(&repository);
    assert_eq!(status.rebase_internal_state, None);
    assert_eq!(status.working_directory.files().len(), 0);
    assert_eq!(status.current_branch.as_deref(), Some(FEATURE_BRANCH));
}

#[test]
fn still_finds_the_rebase_head_when_continuing_without_resolving_conflicts() {
    let repository = repository_with_diverging_branches();
    let original_branch_tip = repository.rev_parse(FEATURE_BRANCH);
    let base_branch_tip = repository.rev_parse(BASE_BRANCH);
    start_conflicting_rebase(&repository);
    repository.git_allowing(&["rebase", "--continue"], &[1]);

    let status = status_of(&repository);
    assert_eq!(
        status.rebase_internal_state,
        Some(RebaseInternalState {
            target_branch: FEATURE_BRANCH.to_owned(),
            base_branch_tip: base_branch_tip.parse().unwrap(),
            original_branch_tip: original_branch_tip.parse().unwrap(),
        })
    );
    assert_eq!(conflicted_file_count(&status), 2);
}

#[test]
fn returns_none_when_the_rebase_state_cannot_be_read() {
    let repository = repository_with_diverging_branches();
    start_conflicting_rebase(&repository);
    std::fs::remove_file(repository.path().join(".git/rebase-merge/onto")).unwrap();
    assert_eq!(
        block_on(get_rebase_internal_state(&repository.repository)),
        None
    );
}

#[test]
fn keeps_the_head_name_of_a_detached_rebase_as_written() {
    let repository = repository_with_diverging_branches();
    repository.git(&["checkout", "--detach", FEATURE_BRANCH]);
    repository.git_allowing(
        &["-c", "rebase.backend=merge", "rebase", "--", BASE_BRANCH],
        &[REBASE_CONFLICT_EXIT_CODE],
    );
    let state = block_on(get_rebase_internal_state(&repository.repository)).unwrap();
    assert_eq!(state.target_branch, "detached HEAD\n");
}
