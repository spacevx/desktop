use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};

use desktop_models::{
    Branch, BranchKind, BranchName, ManualConflictResolution, MultiCommitOperationProgress,
    WorkingDirectoryFileChange,
};

use super::{
    RebaseResult, abort_rebase, continue_rebase, get_rebase_internal_state, get_rebase_snapshot,
    rebase,
};
use crate::{
    status::{UntrackedFiles, get_status},
    test_support::{TestRepository, block_on, empty_repository, git},
};

const BASE: &str = "base-branch";
const FEATURE: &str = "feature-branch";

fn branch(repository: &TestRepository, name: &str) -> Branch {
    Branch {
        name: BranchName::new(name).unwrap(),
        upstream: None,
        tip: repository.rev_parse(name).parse().unwrap(),
        kind: BranchKind::Local,
        reference: format!("refs/heads/{name}"),
    }
}

fn diverged(is_conflicting: bool) -> TestRepository {
    let repository = empty_repository();
    repository.make_commit(&[("README.md", Some("# Notes\n"))], "Start");
    repository.git(&["branch", BASE]);
    repository.git(&["checkout", "-b", FEATURE]);
    repository.make_commit(&[("feature.md", Some("one\n"))], "Feature one");
    let shared = if is_conflicting {
        "README.md"
    } else {
        "feature.md"
    };
    repository.make_commit(&[(shared, Some("feature two\n"))], "Feature two");
    repository.git(&["checkout", BASE]);
    let base_file = if is_conflicting {
        "README.md"
    } else {
        "base.md"
    };
    repository.make_commit(&[(base_file, Some("base\n"))], "Base work");
    repository.git(&["checkout", FEATURE]);
    repository
}

fn rebase_now(
    repository: &TestRepository,
    progress: Option<super::RebaseProgressCallback>,
) -> RebaseResult {
    let base = branch(repository, BASE);
    let target = branch(repository, FEATURE);
    block_on(rebase(
        &git(),
        &repository.repository,
        &base,
        &target,
        progress,
    ))
    .unwrap()
}

fn working_files(repository: &TestRepository) -> Vec<WorkingDirectoryFileChange> {
    block_on(get_status(
        &git(),
        &repository.repository,
        UntrackedFiles::All,
    ))
    .unwrap()
    .unwrap()
    .working_directory
    .files()
    .to_vec()
}

#[test]
fn applies_the_commits_on_top_of_the_base_and_reports_progress() {
    let repository = diverged(false);
    let reported: Arc<Mutex<Vec<MultiCommitOperationProgress>>> = Arc::default();
    let sink = Arc::clone(&reported);
    let callback = Box::new(move |progress| sink.lock().unwrap().push(progress));
    assert_eq!(
        rebase_now(&repository, Some(callback)),
        RebaseResult::CompletedWithoutError
    );
    let reported = reported.lock().unwrap();
    let positions: Vec<_> = reported.iter().map(|progress| progress.position).collect();
    assert_eq!(positions, [1, 2]);
    assert_eq!(reported[1].current_commit_summary, "Feature two");
    assert_eq!(
        repository.rev_parse(&format!("{FEATURE}~2")),
        repository.rev_parse(BASE)
    );
}

#[test]
fn reports_a_branch_that_is_already_up_to_date() {
    let repository = diverged(false);
    repository.git(&["rebase", BASE]);
    assert_eq!(rebase_now(&repository, None), RebaseResult::AlreadyUpToDate);
}

#[test]
fn stops_on_conflicts_and_aborts_back_to_the_original_tip() {
    let repository = diverged(true);
    let original = repository.rev_parse(FEATURE);
    assert_eq!(
        rebase_now(&repository, None),
        RebaseResult::ConflictsEncountered
    );
    assert!(block_on(get_rebase_internal_state(&repository.repository)).is_some());
    let snapshot = block_on(get_rebase_snapshot(&git(), &repository.repository))
        .unwrap()
        .unwrap();
    assert_eq!(snapshot.commits.len(), 2);
    assert_eq!(snapshot.progress.position, 2);
    assert_eq!(snapshot.progress.total_commit_count, 2);
    assert_eq!(snapshot.progress.current_commit_summary, "Feature two");

    block_on(abort_rebase(&git(), &repository.repository)).unwrap();
    assert!(block_on(get_rebase_internal_state(&repository.repository)).is_none());
    assert_eq!(repository.rev_parse("HEAD"), original);
}

#[test]
fn continues_after_the_conflicts_are_resolved() {
    let repository = diverged(true);
    rebase_now(&repository, None);
    let files = working_files(&repository);
    let resolutions = BTreeMap::from([("README.md".to_owned(), ManualConflictResolution::Theirs)]);
    let result = block_on(continue_rebase(
        &git(),
        &repository.repository,
        &files,
        &resolutions,
        None,
    ))
    .unwrap();
    assert_eq!(result, RebaseResult::CompletedWithoutError);
    assert!(block_on(get_rebase_internal_state(&repository.repository)).is_none());
    assert_eq!(
        repository.rev_parse(&format!("{FEATURE}~2")),
        repository.rev_parse(BASE)
    );
}

#[test]
fn skips_a_commit_that_no_longer_changes_anything() {
    let repository = diverged(true);
    rebase_now(&repository, None);
    let files = working_files(&repository);
    let resolutions = BTreeMap::from([("README.md".to_owned(), ManualConflictResolution::Ours)]);
    let result = block_on(continue_rebase(
        &git(),
        &repository.repository,
        &files,
        &resolutions,
        None,
    ))
    .unwrap();
    assert_eq!(result, RebaseResult::CompletedWithoutError);
    assert_eq!(
        repository.rev_parse(&format!("{FEATURE}~1")),
        repository.rev_parse(BASE)
    );
}
