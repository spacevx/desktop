use desktop_git::{CherryPickResult, get_branches, is_cherry_pick_head_found};
use desktop_models::{Branch, CommitOneLine, CommitSha};
use futures_lite::future::block_on;

use super::{
    CherryPickOutcome, CherryPickRun, CherryPickUndoOutcome, CherryPickUndoRequest,
    abort_cherry_pick_and_return, checkout_and_cherry_pick, clear_cherry_picking_head,
    undo_cherry_pick,
};
use crate::{CherryPickTargetOrigin, CherryPickUndo, test_support::TestRepository};

fn text(test: &TestRepository, arguments: &[&str]) -> String {
    test.run(arguments).stdout_text().trim().to_owned()
}

fn branch_named(test: &TestRepository, name: &str) -> Branch {
    block_on(get_branches(&test.git, &test.repository, &[]))
        .unwrap()
        .into_iter()
        .find(|branch| branch.name.as_str() == name)
        .unwrap()
}

fn repository_with_feature(conflicting: bool) -> TestRepository {
    let test = TestRepository::empty();
    test.write("README.md", "hello\n");
    test.commit_all("First!");
    test.run(&["branch", "target"]);
    test.run(&["checkout", "-b", "feature"]);
    test.write("THING.md", "feature\n");
    test.commit_all("Feature!");
    if conflicting {
        test.run(&["checkout", "target"]);
        test.write("THING.md", "target\n");
        test.commit_all("Conflicting!");
        test.run(&["checkout", "feature"]);
    }
    test
}

fn feature_commit(test: &TestRepository) -> CommitOneLine {
    CommitOneLine {
        sha: CommitSha::new(&text(test, &["rev-parse", "feature"])).unwrap(),
        summary: "Feature!".to_owned(),
    }
}

fn pick(test: &TestRepository) -> (CherryPickOutcome, usize) {
    let run = CherryPickRun {
        target_branch: branch_named(test, "target"),
        commits: vec![feature_commit(test)],
        current_remote: None,
    };
    let (sender, receiver) = async_channel::unbounded();
    let outcome = block_on(checkout_and_cherry_pick(
        &test.git,
        &test.repository,
        run,
        sender,
    ));
    (outcome, receiver.len())
}

#[test]
fn checks_out_the_target_then_picks() {
    let test = repository_with_feature(false);
    let (outcome, progress_count) = pick(&test);
    let CherryPickOutcome::Picked {
        target_branch_name,
        result,
    } = outcome
    else {
        panic!("the checkout failed");
    };
    assert_eq!(progress_count, 1);
    assert_eq!(target_branch_name, "target");
    assert_eq!(result.unwrap(), CherryPickResult::CompletedWithoutError);
    assert_eq!(text(&test, &["log", "-1", "--format=%s"]), "Feature!");
}

#[test]
fn aborts_and_returns_to_the_source_branch() {
    let test = repository_with_feature(true);
    let source = branch_named(&test, "feature");
    let (CherryPickOutcome::Picked { result, .. }, _) = pick(&test) else {
        panic!("the checkout failed");
    };
    assert_eq!(result.unwrap(), CherryPickResult::ConflictsEncountered);
    block_on(abort_cherry_pick_and_return(
        &test.git,
        &test.repository,
        Some(&source),
        None,
    ))
    .unwrap();
    assert!(!block_on(is_cherry_pick_head_found(&test.repository)));
    assert_eq!(text(&test, &["branch", "--show-current"]), "feature");
}

#[test]
fn clears_the_head_only_when_a_cherry_pick_is_stopped() {
    let test = repository_with_feature(false);
    block_on(clear_cherry_picking_head(
        &test.git,
        &test.repository,
        None,
        None,
    ))
    .unwrap();
    let test = repository_with_feature(true);
    let _ = pick(&test);
    block_on(clear_cherry_picking_head(
        &test.git,
        &test.repository,
        None,
        None,
    ))
    .unwrap();
    assert!(!block_on(is_cherry_pick_head_found(&test.repository)));
}

fn undo_request(test: &TestRepository, origin: CherryPickTargetOrigin) -> CherryPickUndoRequest {
    let target = branch_named(test, "target");
    CherryPickUndoRequest {
        undo: CherryPickUndo {
            undo_sha: CommitSha::new(&text(test, &["rev-parse", "target~1"])).unwrap(),
            branch_name: "target".to_owned(),
            target_origin: origin,
            source_branch: Some(branch_named(test, "feature")),
            count: 1,
        },
        target_branch: target,
        checkout_after_delete: Some(branch_named(test, "feature")),
        current_remote: None,
        remotes: Vec::new(),
    }
}

#[test]
fn undoes_by_resetting_the_target_branch() {
    let test = repository_with_feature(false);
    let _ = pick(&test);
    let before = text(&test, &["rev-parse", "target~1"]);
    let request = undo_request(&test, CherryPickTargetOrigin::Existing);
    let outcome = block_on(undo_cherry_pick(&test.git, &test.repository, request));
    assert_eq!(outcome.unwrap(), CherryPickUndoOutcome::CommitsRemoved);
    assert_eq!(text(&test, &["rev-parse", "target"]), before);
    assert_eq!(text(&test, &["branch", "--show-current"]), "feature");
}

#[test]
fn undoes_by_deleting_a_created_branch() {
    let test = repository_with_feature(false);
    let _ = pick(&test);
    let request = undo_request(&test, CherryPickTargetOrigin::Created);
    let outcome = block_on(undo_cherry_pick(&test.git, &test.repository, request));
    assert_eq!(outcome.unwrap(), CherryPickUndoOutcome::BranchDeleted);
    assert_eq!(text(&test, &["branch", "--list", "target"]), "");
    assert_eq!(text(&test, &["branch", "--show-current"]), "feature");
}

#[test]
fn refuses_to_pick_over_local_changes() {
    let test = repository_with_feature(false);
    test.write("scratch.txt", "not committed\n");
    let (outcome, _) = pick(&test);
    let CherryPickOutcome::LocalChanges(paths) = outcome else {
        panic!("the local changes were not reported");
    };
    assert_eq!(paths, ["scratch.txt"]);
    assert_eq!(text(&test, &["branch", "--show-current"]), "feature");
}
