use std::sync::{Arc, Mutex};

use desktop_models::{CommitOneLine, CommitSha, MultiCommitOperationProgress};

use super::{CherryPickProgressCallback, CherryPickResult, cherry_pick};
use crate::{
    get_commits_in_range, rev_range_inclusive,
    test_support::{TestRepository, block_on, empty_repository, git},
};

pub(super) const FEATURE_BRANCH: &str = "this-is-a-feature";
pub(super) const TARGET_BRANCH: &str = "target-branch";
const THING: &str = "# HELLO WORLD! \nTHINGS GO HERE\n";

pub(super) fn repository_with_feature() -> TestRepository {
    let repository = empty_repository();
    repository.make_commit(&[("README.md", Some("# HELLO WORLD! \n"))], "First!");
    repository.git(&["branch", FEATURE_BRANCH, "HEAD"]);
    repository.git(&["branch", TARGET_BRANCH, "HEAD"]);
    repository.git(&["checkout", FEATURE_BRANCH]);
    repository.make_commit(&[("THING.md", Some(THING))], "Cherry-picked Feature!");
    repository.git(&["checkout", TARGET_BRANCH]);
    repository
}

pub(super) fn one_line(repository: &TestRepository, revision: &str) -> CommitOneLine {
    let summary = repository.git(&["log", "-1", "--format=%s", revision]);
    CommitOneLine {
        sha: CommitSha::new(&repository.rev_parse(revision)).unwrap(),
        summary: summary.stdout_text().trim_end().to_owned(),
    }
}

pub(super) fn summaries(repository: &TestRepository, revision: &str) -> Vec<String> {
    repository
        .git(&["log", "--format=%s", revision])
        .stdout_text()
        .lines()
        .map(str::to_owned)
        .collect()
}

pub(super) fn add_three_feature_commits(repository: &TestRepository) {
    repository.git(&["checkout", FEATURE_BRANCH]);
    for (path, summary) in [
        ("THING_TWO.md", "Cherry-picked Feature! Number Two"),
        ("THING_THREE.md", "Cherry-picked Feature! Number Three"),
        ("THING_FOUR.md", "Cherry-picked Feature! Number Four"),
    ] {
        repository.make_commit(&[(path, Some(THING))], summary);
    }
    repository.git(&["checkout", TARGET_BRANCH]);
}

pub(super) fn feature_range(repository: &TestRepository, first: &str) -> Vec<CommitOneLine> {
    let tip = repository.rev_parse(FEATURE_BRANCH);
    let range = rev_range_inclusive(first, &tip);
    block_on(get_commits_in_range(&git(), &repository.repository, &range))
        .unwrap()
        .unwrap()
}

pub(super) type Recorded = Arc<Mutex<Vec<MultiCommitOperationProgress>>>;

pub(super) fn recorder() -> (Recorded, CherryPickProgressCallback) {
    let recorded = Recorded::default();
    let sink = Arc::clone(&recorded);
    let callback: CherryPickProgressCallback = Box::new(move |progress| {
        sink.lock().unwrap().push(progress);
    });
    (recorded, callback)
}

fn pick(repository: &TestRepository, commits: &[CommitOneLine]) -> CherryPickResult {
    block_on(cherry_pick(&git(), &repository.repository, commits, None)).unwrap()
}

#[test]
fn picks_one_commit_without_conflicts() {
    let repository = repository_with_feature();
    let feature = one_line(&repository, FEATURE_BRANCH);
    assert_eq!(
        pick(&repository, &[feature]),
        CherryPickResult::CompletedWithoutError
    );
    assert_eq!(
        summaries(&repository, TARGET_BRANCH),
        ["Cherry-picked Feature!", "First!"]
    );
}

#[test]
fn picks_a_commit_with_an_empty_message() {
    let repository = repository_with_feature();
    repository.git(&["checkout", FEATURE_BRANCH]);
    repository.write("EMPTY_MESSAGE.md", THING);
    repository.git(&["add", "EMPTY_MESSAGE.md"]);
    repository.git(&["commit", "--allow-empty-message", "-m", ""]);
    repository.git(&["checkout", TARGET_BRANCH]);
    let feature = one_line(&repository, FEATURE_BRANCH);
    assert_eq!(feature.summary, "");
    assert_eq!(
        pick(&repository, &[feature]),
        CherryPickResult::CompletedWithoutError
    );
    assert_eq!(summaries(&repository, TARGET_BRANCH), ["", "First!"]);
}

#[test]
fn picks_a_redundant_commit_again() {
    let repository = repository_with_feature();
    let feature = one_line(&repository, FEATURE_BRANCH);
    assert_eq!(
        pick(&repository, std::slice::from_ref(&feature)),
        CherryPickResult::CompletedWithoutError
    );
    assert_eq!(
        pick(&repository, &[feature]),
        CherryPickResult::CompletedWithoutError
    );
    assert_eq!(summaries(&repository, TARGET_BRANCH).len(), 3);
}

#[test]
fn keeps_empty_commits_alone_and_inside_a_range() {
    let repository = repository_with_feature();
    let first = repository.rev_parse(FEATURE_BRANCH);
    repository.git(&["checkout", FEATURE_BRANCH]);
    repository.git(&["commit", "--allow-empty", "-m", "Empty Commit"]);
    repository.make_commit(
        &[("THING_TWO.md", Some(THING))],
        "Cherry-picked Feature! Number Two",
    );
    repository.git(&["checkout", TARGET_BRANCH]);
    let commits = feature_range(&repository, &first);
    assert_eq!(commits.len(), 3);
    assert_eq!(
        pick(&repository, &commits),
        CherryPickResult::CompletedWithoutError
    );
    assert_eq!(summaries(&repository, TARGET_BRANCH).len(), 4);
}

#[test]
fn picks_several_commits_in_order() {
    let repository = repository_with_feature();
    let first = repository.rev_parse(FEATURE_BRANCH);
    add_three_feature_commits(&repository);
    let commits = feature_range(&repository, &first);
    assert_eq!(
        pick(&repository, &commits),
        CherryPickResult::CompletedWithoutError
    );
    let picked = summaries(&repository, TARGET_BRANCH);
    assert_eq!(picked.len(), 5);
    assert_eq!(picked[1], "Cherry-picked Feature! Number Three");
    assert_eq!(picked[2], "Cherry-picked Feature! Number Two");
}

#[test]
fn cannot_start_without_commits() {
    let repository = repository_with_feature();
    assert_eq!(pick(&repository, &[]), CherryPickResult::UnableToStart);
}

#[test]
fn fails_when_an_untracked_file_would_be_overwritten() {
    let repository = repository_with_feature();
    repository.write("THING.md", "local\n");
    let feature = one_line(&repository, FEATURE_BRANCH);
    let result = block_on(cherry_pick(
        &git(),
        &repository.repository,
        &[feature],
        None,
    ));
    assert!(result.is_err());
}

#[test]
fn picks_a_merge_commit_with_its_first_parent() {
    let repository = repository_with_feature();
    repository.git(&["checkout", "master"]);
    repository.git(&["checkout", "-b", "branch-to-merge"]);
    repository.make_commit(&[("merging.md", Some(THING))], "Commit To Merge");
    repository.git(&["checkout", FEATURE_BRANCH]);
    repository.git(&["merge", "--no-ff", "--no-edit", "branch-to-merge"]);
    repository.git(&["checkout", TARGET_BRANCH]);
    let merge = one_line(&repository, FEATURE_BRANCH);
    assert!(merge.summary.starts_with("Merge"));
    assert_eq!(
        pick(&repository, &[merge]),
        CherryPickResult::CompletedWithoutError
    );
}

#[test]
fn reports_progress_for_a_single_commit() {
    let repository = repository_with_feature();
    let feature = one_line(&repository, FEATURE_BRANCH);
    let (recorded, callback) = recorder();
    let result = block_on(cherry_pick(
        &git(),
        &repository.repository,
        std::slice::from_ref(&feature),
        Some(callback),
    ));
    assert_eq!(result.unwrap(), CherryPickResult::CompletedWithoutError);
    let recorded = recorded.lock().unwrap();
    assert_eq!(recorded.len(), 1);
    assert_eq!(recorded[0].current_commit_summary, feature.summary);
    assert_eq!(recorded[0].position, 1);
    assert_eq!(recorded[0].total_commit_count, 1);
    assert!((recorded[0].step.value - 1.0).abs() < f64::EPSILON);
}

#[test]
fn reports_progress_for_several_commits() {
    let repository = repository_with_feature();
    let first = repository.rev_parse(FEATURE_BRANCH);
    add_three_feature_commits(&repository);
    let commits = feature_range(&repository, &first);
    let (recorded, callback) = recorder();
    let result = block_on(cherry_pick(
        &git(),
        &repository.repository,
        &commits,
        Some(callback),
    ));
    assert_eq!(result.unwrap(), CherryPickResult::CompletedWithoutError);
    assert_eq!(recorded.lock().unwrap().len(), 4);
}
