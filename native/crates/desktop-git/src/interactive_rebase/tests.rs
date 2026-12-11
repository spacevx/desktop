use std::collections::BTreeMap;

use desktop_models::Commit;

use super::{
    InteractiveRebaseResult, abort_interactive_rebase, continue_interactive_rebase, is_up_to_date,
};
use crate::{
    LogOptions, ReorderRequest, UntrackedFiles, get_commits, get_status, reorder,
    test_support::{TestRepository, block_on, empty_repository, git},
};

fn conflicting_history() -> TestRepository {
    let repository = empty_repository();
    repository.make_commit(&[("file.md", Some("one\n"))], "First");
    repository.make_commit(&[("file.md", Some("two\n"))], "Second");
    repository.make_commit(&[("file.md", Some("three\n"))], "Third");
    repository
}

fn log(repository: &TestRepository) -> Vec<Commit> {
    block_on(get_commits(
        &git(),
        &repository.repository,
        LogOptions::default(),
    ))
    .unwrap()
}

fn start_conflicted_reorder(repository: &TestRepository) -> Vec<Commit> {
    let commits = log(repository);
    let request = ReorderRequest {
        to_move: &commits[0..1],
        before_commit: Some(&commits[1]),
        last_retained_commit_ref: Some(commits[2].sha.as_str()),
    };
    let result = block_on(reorder(&git(), &repository.repository, request, None)).unwrap();
    assert_eq!(result, InteractiveRebaseResult::ConflictsEncountered);
    commits
}

#[test]
fn recognizes_the_up_to_date_message() {
    assert!(is_up_to_date("Current branch main is up to date.\n"));
    assert!(!is_up_to_date("Current branch is up to date."));
    assert!(!is_up_to_date(
        "Successfully rebased and updated refs/heads/main."
    ));
}

#[test]
fn aborting_restores_the_original_tip() {
    let repository = conflicting_history();
    let commits = start_conflicted_reorder(&repository);
    block_on(abort_interactive_rebase(&git(), &repository.repository)).unwrap();
    assert_eq!(repository.head(), commits[0].sha.as_str());
    assert!(!repository.path().join(".git").join("REBASE_HEAD").exists());
}

#[test]
fn continuing_after_resolving_completes_the_rebase() {
    let repository = conflicting_history();
    start_conflicted_reorder(&repository);
    let git = git();
    for attempt in 0..5 {
        repository.write("file.md", &format!("resolved {attempt}\n"));
        let status = block_on(get_status(
            &git,
            &repository.repository,
            UntrackedFiles::All,
        ))
        .unwrap()
        .unwrap();
        let files = status.working_directory.files().to_vec();
        let result = block_on(continue_interactive_rebase(
            &git,
            &repository.repository,
            &files,
            &BTreeMap::new(),
            None,
        ))
        .unwrap();
        if result != InteractiveRebaseResult::ConflictsEncountered {
            assert_eq!(result, InteractiveRebaseResult::CompletedWithoutError);
            break;
        }
    }
    assert!(!repository.path().join(".git").join("rebase-merge").exists());
    assert_eq!(log(&repository).len(), 3);
}
