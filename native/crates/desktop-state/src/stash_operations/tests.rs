use desktop_git::get_stashes;
use desktop_models::{Branch, WorkingDirectoryFileChange};
use futures_lite::future::block_on;

use super::{
    CheckoutContext, CheckoutDecision, StrategicCheckout, UncommittedChangesStrategy,
    can_stash_all_changes, checkout_decision, checkout_with_strategy, load_branch_stash,
    stash_and_drop_previous_entry, untracked_files,
};
use crate::{RepositorySnapshot, Tip, load_snapshot, test_support::TestRepository};

fn snapshot(test: &TestRepository) -> RepositorySnapshot {
    block_on(load_snapshot(&test.git, &test.repository)).unwrap()
}

fn branch(test: &TestRepository, name: &str) -> Branch {
    snapshot(test)
        .branches
        .into_iter()
        .find(|branch| branch.name.as_str() == name)
        .unwrap()
}

fn files(test: &TestRepository) -> Vec<WorkingDirectoryFileChange> {
    snapshot(test)
        .status
        .unwrap()
        .working_directory
        .files()
        .to_vec()
}

fn with_feature_branch() -> TestRepository {
    let test = TestRepository::empty();
    test.write("README.md", "hello\n");
    test.commit_all("initial");
    test.run(&["branch", "feature"]);
    test
}

fn context(tip: &Tip, has_changes: bool, has_stash: bool) -> CheckoutContext<'_> {
    CheckoutContext {
        tip,
        has_changes,
        has_stash,
        explicit: None,
        default: UncommittedChangesStrategy::AskForConfirmation,
    }
}

fn stash_count(test: &TestRepository) -> usize {
    block_on(get_stashes(&test.git, &test.repository))
        .unwrap()
        .desktop_entries
        .len()
}

fn run_checkout(test: &TestRepository, target: &str, strategy: UncommittedChangesStrategy) {
    let current = snapshot(test);
    let changed = current.status.unwrap().working_directory.files().to_vec();
    let checkout = StrategicCheckout {
        branch: branch(test, target),
        strategy,
        tip: current.tip,
        has_changes: !changed.is_empty(),
        untracked: untracked_files(&changed),
        remote: None,
    };
    let (sender, _receiver) = async_channel::unbounded();
    block_on(checkout_with_strategy(
        &test.git,
        &test.repository,
        &checkout,
        sender,
    ))
    .unwrap();
}

#[test]
fn decides_what_to_do_before_switching_branches() {
    let test = with_feature_branch();
    let tip = snapshot(&test).tip;
    let main = branch(&test, "main");
    let feature = branch(&test, "feature");
    let ask = UncommittedChangesStrategy::AskForConfirmation;

    assert_eq!(
        checkout_decision(&main, context(&tip, true, false)),
        CheckoutDecision::AlreadyCheckedOut
    );
    assert_eq!(
        checkout_decision(&feature, context(&tip, false, true)),
        CheckoutDecision::Checkout(ask)
    );
    assert_eq!(
        checkout_decision(&feature, context(&tip, true, false)),
        CheckoutDecision::AskWhatToDoWithChanges
    );
    let stash_default = CheckoutContext {
        default: UncommittedChangesStrategy::StashOnCurrentBranch,
        ..context(&tip, true, true)
    };
    assert_eq!(
        checkout_decision(&feature, stash_default),
        CheckoutDecision::ConfirmOverwriteStash
    );
    let explicit = CheckoutContext {
        explicit: Some(UncommittedChangesStrategy::StashOnCurrentBranch),
        ..context(&tip, true, true)
    };
    assert_eq!(
        checkout_decision(&feature, explicit),
        CheckoutDecision::Checkout(UncommittedChangesStrategy::StashOnCurrentBranch)
    );
    let detached = Tip::Unknown;
    assert_eq!(
        checkout_decision(&feature, context(&detached, true, false)),
        CheckoutDecision::Checkout(UncommittedChangesStrategy::MoveToNewBranch)
    );
}

#[test]
fn stashing_replaces_the_previous_entry_of_the_branch() {
    let test = with_feature_branch();
    test.write("README.md", "first\n");
    assert!(
        block_on(stash_and_drop_previous_entry(
            &test.git,
            &test.repository,
            "main",
            &[]
        ))
        .unwrap()
    );
    test.write("README.md", "second\n");
    test.write("new.txt", "untracked\n");
    let untracked = untracked_files(&files(&test));
    assert_eq!(untracked.len(), 1);

    assert!(
        block_on(stash_and_drop_previous_entry(
            &test.git,
            &test.repository,
            "main",
            &untracked
        ))
        .unwrap()
    );

    assert_eq!(stash_count(&test), 1);
    assert_eq!(files(&test).len(), 0);
    let entry = block_on(load_branch_stash(
        &test.git,
        &test.repository,
        &snapshot(&test).tip,
    ))
    .unwrap()
    .unwrap();
    assert_eq!(entry.branch_name, "main");
    assert!(
        !block_on(stash_and_drop_previous_entry(
            &test.git,
            &test.repository,
            "main",
            &[]
        ))
        .unwrap()
    );
    assert_eq!(stash_count(&test), 1);
}

#[test]
fn leaving_changes_stashes_them_on_the_current_branch() {
    let test = with_feature_branch();
    test.write("README.md", "changed\n");

    run_checkout(
        &test,
        "feature",
        UncommittedChangesStrategy::StashOnCurrentBranch,
    );

    assert_eq!(snapshot(&test).tip, Tip::Valid(branch(&test, "feature")));
    assert_eq!(files(&test).len(), 0);
    assert_eq!(stash_count(&test), 1);
}

#[test]
fn bringing_changes_moves_them_through_a_temporary_stash() {
    let test = TestRepository::empty();
    test.write("README.md", "1\n2\n3\n4\n5\n6\n7\n8\n");
    test.commit_all("initial");
    test.run(&["checkout", "-b", "feature"]);
    test.write("README.md", "one\n2\n3\n4\n5\n6\n7\n8\n");
    test.commit_all("feature change");
    test.run(&["checkout", "main"]);
    test.write("README.md", "1\n2\n3\n4\n5\n6\n7\neight\n");

    run_checkout(
        &test,
        "feature",
        UncommittedChangesStrategy::MoveToNewBranch,
    );

    assert_eq!(snapshot(&test).tip, Tip::Valid(branch(&test, "feature")));
    assert_eq!(files(&test).len(), 1);
    assert_eq!(stash_count(&test), 0);
}

#[test]
fn only_changes_on_a_branch_without_conflicts_can_be_stashed() {
    let test = TestRepository::empty();
    test.write("README.md", "one\n");
    test.commit_all("first");
    let tip = snapshot(&test).tip;
    assert!(!can_stash_all_changes(&tip, &[]));
    test.write("README.md", "two\n");
    let changed = files(&test);
    assert!(can_stash_all_changes(&tip, &changed));
    assert!(!can_stash_all_changes(&Tip::Unknown, &changed));
}
