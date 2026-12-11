use std::collections::BTreeMap;

use desktop_models::{ManualConflictResolution, WorkingDirectoryFileChange};

use super::{
    CherryPickResult, abort_cherry_pick, cherry_pick, continue_cherry_pick,
    get_cherry_pick_snapshot, is_cherry_pick_head_found,
    tests::{
        FEATURE_BRANCH, TARGET_BRANCH, add_three_feature_commits, feature_range, one_line,
        recorder, repository_with_feature, summaries,
    },
};
use crate::{
    status::{UntrackedFiles, get_status},
    test_support::{TestRepository, block_on, git},
};

const RESOLVED: &str = "# HELLO WORLD! \nTHINGS GO HERE\nFEATURE BRANCH UNDERWAY\n";

type Resolutions = BTreeMap<String, ManualConflictResolution>;

fn conflicted_pick() -> TestRepository {
    let repository = repository_with_feature();
    repository.make_commit(
        &[(
            "THING.md",
            Some("# HELLO WORLD! \n CREATING CONFLICT! FUN TIMES!\n"),
        )],
        "Conflicting Commit!",
    );
    let feature = one_line(&repository, FEATURE_BRANCH);
    let result = block_on(cherry_pick(
        &git(),
        &repository.repository,
        &[feature],
        None,
    ));
    assert_eq!(result.unwrap(), CherryPickResult::ConflictsEncountered);
    repository
}

fn files(repository: &TestRepository) -> Vec<WorkingDirectoryFileChange> {
    let status = block_on(get_status(
        &git(),
        &repository.repository,
        UntrackedFiles::All,
    ));
    status.unwrap().unwrap().working_directory.files().to_vec()
}

fn resume(
    repository: &TestRepository,
    files: &[WorkingDirectoryFileChange],
    resolutions: &Resolutions,
) -> CherryPickResult {
    block_on(continue_cherry_pick(
        &git(),
        &repository.repository,
        files,
        resolutions,
        None,
    ))
    .unwrap()
}

fn resolve_all(
    files: &[WorkingDirectoryFileChange],
    resolution: ManualConflictResolution,
) -> Resolutions {
    files
        .iter()
        .filter(|file| file.status.conflict().is_some())
        .map(|file| (file.path.clone(), resolution))
        .collect()
}

#[test]
fn detects_conflicts_and_the_cherry_pick_head() {
    let repository = conflicted_pick();
    assert!(block_on(is_cherry_pick_head_found(&repository.repository)));
    let conflicted = files(&repository)
        .into_iter()
        .filter(|file| file.status.conflict().is_some())
        .count();
    assert_eq!(conflicted, 1);
}

#[test]
fn continues_after_overwriting_the_conflicted_file() {
    let repository = conflicted_pick();
    let before = files(&repository);
    repository.write("THING.md", RESOLVED);
    assert_eq!(
        resume(&repository, &before, &Resolutions::new()),
        CherryPickResult::CompletedWithoutError
    );
    assert!(!block_on(is_cherry_pick_head_found(&repository.repository)));
}

#[test]
fn continues_after_resolving_manually() {
    for resolution in [
        ManualConflictResolution::Theirs,
        ManualConflictResolution::Ours,
    ] {
        let repository = conflicted_pick();
        let files = files(&repository);
        let resolutions = resolve_all(&files, resolution);
        assert_eq!(
            resume(&repository, &files, &resolutions),
            CherryPickResult::CompletedWithoutError
        );
        assert_eq!(summaries(&repository, TARGET_BRANCH).len(), 3);
    }
}

#[test]
fn detects_outstanding_files_that_are_not_staged() {
    let repository = conflicted_pick();
    assert_eq!(
        resume(&repository, &[], &Resolutions::new()),
        CherryPickResult::OutstandingFilesNotStaged
    );
    let conflicted = files(&repository)
        .into_iter()
        .filter(|file| file.status.conflict().is_some())
        .count();
    assert_eq!(conflicted, 1);
}

#[test]
fn leaves_untracked_files_out_of_the_commit() {
    let repository = conflicted_pick();
    repository.write("THING.md", RESOLVED);
    repository.write("UNTRACKED_FILE.md", "# UNTRACKED\n");
    let before = files(&repository);
    assert_eq!(before.len(), 2);
    assert_eq!(
        resume(&repository, &before, &Resolutions::new()),
        CherryPickResult::CompletedWithoutError
    );
    let after = files(&repository);
    assert_eq!(after.len(), 1);
    assert_eq!(after[0].path, "UNTRACKED_FILE.md");
}

#[test]
fn aborts_after_a_conflict() {
    let repository = conflicted_pick();
    assert_eq!(files(&repository).len(), 1);
    block_on(abort_cherry_pick(&git(), &repository.repository)).unwrap();
    assert_eq!(files(&repository).len(), 0);
    assert!(!block_on(is_cherry_pick_head_found(&repository.repository)));
}

#[test]
fn snapshots_a_single_conflicted_commit() {
    let repository = conflicted_pick();
    let snapshot = block_on(get_cherry_pick_snapshot(&git(), &repository.repository))
        .unwrap()
        .unwrap();
    assert_eq!(snapshot.commits.len(), 1);
    assert_eq!(snapshot.progress.position, 1);
    assert_eq!(snapshot.cherry_picked_count, 0);
    assert_eq!(
        snapshot.progress.current_commit_summary,
        "Cherry-picked Feature!"
    );
}

#[test]
fn has_no_snapshot_without_a_cherry_pick() {
    let repository = repository_with_feature();
    let snapshot = block_on(get_cherry_pick_snapshot(&git(), &repository.repository));
    assert_eq!(snapshot.unwrap(), None);
}

fn recorded_summaries(
    recorded: &std::sync::Mutex<Vec<desktop_models::MultiCommitOperationProgress>>,
) -> Vec<String> {
    recorded
        .lock()
        .unwrap()
        .iter()
        .map(|progress| progress.current_commit_summary.clone())
        .collect()
}

fn assert_snapshot_after_two_picks(repository: &TestRepository, undo_sha: String) {
    let snapshot = block_on(get_cherry_pick_snapshot(&git(), &repository.repository))
        .unwrap()
        .unwrap();
    assert_eq!(snapshot.progress.position, 3);
    assert_eq!(snapshot.commits.len(), 4);
    assert_eq!(snapshot.cherry_picked_count, 2);
    assert_eq!(
        snapshot.target_branch_undo_sha.map(|sha| sha.to_string()),
        Some(undo_sha)
    );
}

#[test]
fn reports_progress_across_a_conflict() {
    let repository = repository_with_feature();
    let first = repository.rev_parse(FEATURE_BRANCH);
    add_three_feature_commits(&repository);
    repository.make_commit(
        &[(
            "THING_THREE.md",
            Some("# Conflict with feature branch here"),
        )],
        "Conflicting with 2nd commit on feature branch",
    );
    let undo_sha = repository.rev_parse(TARGET_BRANCH);
    let commits = feature_range(&repository, &first);
    let (recorded, callback) = recorder();
    let result = block_on(cherry_pick(
        &git(),
        &repository.repository,
        &commits,
        Some(callback),
    ));
    assert_eq!(result.unwrap(), CherryPickResult::ConflictsEncountered);
    assert_eq!(recorded.lock().unwrap().len(), 2);

    assert_snapshot_after_two_picks(&repository, undo_sha);
    let before = files(&repository);
    repository.write("THING_THREE.md", "# Resolve conflicts!");
    let continued = block_on(continue_cherry_pick(
        &git(),
        &repository.repository,
        &before,
        &Resolutions::new(),
        Some(Box::new({
            let recorded = std::sync::Arc::clone(&recorded);
            move |progress| recorded.lock().unwrap().push(progress)
        })),
    ));
    assert_eq!(continued.unwrap(), CherryPickResult::CompletedWithoutError);
    assert_eq!(
        recorded_summaries(&recorded),
        [
            "Cherry-picked Feature!",
            "Cherry-picked Feature! Number Two",
            "Cherry-picked Feature! Number Three",
            "Cherry-picked Feature! Number Four",
        ]
    );
}
