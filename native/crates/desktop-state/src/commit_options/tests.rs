use desktop_git::{CommitFlag, HookVerification, create_commit, format_commit_message};
use desktop_models::{CommitContext, Repository, RepositoryPath};
use desktop_storage::Database;
use futures_lite::future::block_on;

use super::{
    CommitOptions, EmptyCommit, PushAfterCommit, SignOff, commit_flags, load_push_after_commit,
    push_after_commit_key, push_preference::store_push_after_commit,
};
use crate::{Storage, test_support::TestRepository};

fn saved_repository(id: i64) -> Repository {
    Repository::new(RepositoryPath::new("C:/work").unwrap(), id)
}

fn context(summary: &str) -> CommitContext {
    CommitContext {
        summary: summary.to_owned(),
        ..CommitContext::default()
    }
}

#[test]
fn starts_with_the_default_options() {
    let options = CommitOptions::default();
    assert!(options.is_default());
    assert!(!options.is_skipping_hooks());
    assert!(!options.is_signing_off());
    assert!(!options.is_allowing_empty());
    assert!(!options.is_pushing_after_commit());
}

#[test]
fn toggles_each_option() {
    let options = CommitOptions::default();
    let toggled = options.with_hooks_toggled();
    assert!(toggled.is_skipping_hooks());
    assert!(!toggled.is_default());
    assert_eq!(toggled.with_hooks_toggled(), options);
    let signed = options.with_sign_off_toggled();
    assert_eq!(signed.sign_off, SignOff::Added);
    assert!(!signed.is_default());
    assert_eq!(signed.with_sign_off_toggled(), options);
    let empty = options.with_empty_commit_toggled();
    assert_eq!(empty.empty_commit, EmptyCommit::Allowed);
    assert!(!empty.is_default());
    assert_eq!(empty.with_empty_commit_toggled(), options);
    let pushing = options.with_push_after_commit(PushAfterCommit::Disabled.toggled());
    assert!(pushing.is_pushing_after_commit());
    assert!(!pushing.is_default());
}

#[test]
fn resets_only_the_empty_commit_option_after_a_commit() {
    let options = CommitOptions::default()
        .with_hooks_toggled()
        .with_sign_off_toggled()
        .with_empty_commit_toggled()
        .with_push_after_commit(PushAfterCommit::Enabled);
    let after = options.after_commit();
    assert!(after.is_skipping_hooks());
    assert!(after.is_signing_off());
    assert!(!after.is_allowing_empty());
    assert!(after.is_pushing_after_commit());
}

#[test]
fn maps_the_options_to_commit_flags() {
    let amend = CommitContext {
        is_amend: true,
        ..CommitContext::default()
    };
    let plain = CommitContext::default();
    assert_eq!(
        commit_flags(&plain, CommitOptions::default()),
        Vec::<CommitFlag>::new()
    );
    assert_eq!(
        commit_flags(
            &plain,
            CommitOptions {
                hooks: HookVerification::Skip,
                ..CommitOptions::default()
            }
        ),
        [CommitFlag::NoVerify]
    );
    let everything = CommitOptions::default()
        .with_hooks_toggled()
        .with_sign_off_toggled()
        .with_empty_commit_toggled()
        .with_push_after_commit(PushAfterCommit::Enabled);
    assert_eq!(
        commit_flags(&amend, everything),
        [
            CommitFlag::Amend,
            CommitFlag::NoVerify,
            CommitFlag::SignOff,
            CommitFlag::AllowEmpty
        ]
    );
}

#[test]
fn keys_the_push_preference_by_repository_id() {
    assert_eq!(
        push_after_commit_key(&saved_repository(7)).as_deref(),
        Some("automatic-commit-push-7")
    );
    assert_eq!(
        push_after_commit_key(&saved_repository(0)).as_deref(),
        Some("automatic-commit-push-0")
    );
    let unsaved = Repository::unsaved(RepositoryPath::new("C:/work").unwrap());
    assert_eq!(push_after_commit_key(&unsaved), None);
}

#[test]
fn stores_the_push_preference_per_repository() {
    let storage = Storage::new(Database::open_in_memory().unwrap());
    let first = saved_repository(1);
    let second = saved_repository(2);
    assert_eq!(
        load_push_after_commit(&storage, &first).unwrap(),
        PushAfterCommit::Disabled
    );
    store_push_after_commit(&storage, &first, PushAfterCommit::Enabled).unwrap();
    assert_eq!(
        load_push_after_commit(&storage, &first).unwrap(),
        PushAfterCommit::Enabled
    );
    assert_eq!(
        load_push_after_commit(&storage, &second).unwrap(),
        PushAfterCommit::Disabled
    );
    store_push_after_commit(&storage, &first, PushAfterCommit::Disabled).unwrap();
    assert_eq!(
        load_push_after_commit(&storage, &first).unwrap(),
        PushAfterCommit::Disabled
    );
}

#[test]
fn never_stores_the_push_preference_of_an_unsaved_repository() {
    let storage = Storage::new(Database::open_in_memory().unwrap());
    let unsaved = Repository::unsaved(RepositoryPath::new("C:/work").unwrap());
    store_push_after_commit(&storage, &unsaved, PushAfterCommit::Enabled).unwrap();
    assert_eq!(
        load_push_after_commit(&storage, &unsaved).unwrap(),
        PushAfterCommit::Disabled
    );
}

#[test]
fn creates_a_signed_off_empty_commit() {
    let test = TestRepository::empty();
    test.write("README.md", "hello\n");
    test.commit_all("Initial commit");
    let options = CommitOptions::default()
        .with_sign_off_toggled()
        .with_empty_commit_toggled();
    let context = context("Empty commit");
    let flags = commit_flags(&context, options);
    block_on(async {
        let message = format_commit_message(&test.git, &test.repository, &context)
            .await
            .unwrap();
        create_commit(&test.git, &test.repository, &message, &[], &flags)
            .await
            .unwrap();
    });
    let log = test.run(&["log", "-1", "--format=%B"]);
    let body = log.stdout_text();
    assert!(body.starts_with("Empty commit"));
    assert!(body.contains("Signed-off-by: Test Author <author@example.com>"));
    let revisions = test.run(&["rev-list", "--count", "HEAD"]);
    let count = revisions.stdout_text();
    assert_eq!(count.trim(), "2");
}

#[test]
fn refuses_an_empty_commit_without_the_option() {
    let test = TestRepository::empty();
    test.write("README.md", "hello\n");
    test.commit_all("Initial commit");
    let context = context("Empty commit");
    let flags = commit_flags(&context, CommitOptions::default());
    let result = block_on(async {
        let message = format_commit_message(&test.git, &test.repository, &context)
            .await
            .unwrap();
        create_commit(&test.git, &test.repository, &message, &[], &flags).await
    });
    assert!(result.is_err());
}
