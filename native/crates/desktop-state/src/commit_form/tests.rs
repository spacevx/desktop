use desktop_models::{
    AppFileStatus, AppFileStatusDetail, CommitSha, DiffSelection, InitialSelection,
    WorkingDirectoryFileChange,
};

use super::{CommitBlocker, CommitForm, CommitMode, commit_branch_name};
use crate::{CommitMessage, EmptyCommit, Tip};

fn change(path: &str, detail: AppFileStatusDetail) -> WorkingDirectoryFileChange {
    WorkingDirectoryFileChange::new(
        path.to_owned(),
        AppFileStatus::new(detail),
        DiffSelection::from_initial_selection(InitialSelection::All),
    )
}

fn message(summary: &str, description: &str) -> CommitMessage {
    CommitMessage {
        summary: summary.to_owned(),
        description: description.to_owned(),
    }
}

fn two_files() -> Vec<WorkingDirectoryFileChange> {
    vec![
        change("README.md", AppFileStatusDetail::Modified),
        change("src/main.rs", AppFileStatusDetail::Modified),
    ]
}

#[test]
fn requires_a_summary_for_several_files() {
    let form = CommitForm::new(&message("", ""), &two_files(), Some("main"), false);
    assert_eq!(form.placeholder(), "Summary (required)");
    assert!(!form.can_commit());
    assert_eq!(form.context(), None);
    assert_eq!(form.blocker(), Some(CommitBlocker::MissingSummary));
    assert_eq!(
        CommitBlocker::MissingSummary.message(),
        "A commit summary is required to commit"
    );
}

#[test]
fn suggests_a_summary_for_a_single_file() {
    let placeholder = |path: &str, detail| {
        let files = [change(path, detail)];
        CommitForm::new(&message("", ""), &files, None, false)
            .placeholder()
            .to_owned()
    };
    assert_eq!(
        placeholder("docs/guide.md", AppFileStatusDetail::Deleted),
        "Delete guide.md"
    );
    assert_eq!(
        placeholder("notes/todo.txt", AppFileStatusDetail::Untracked),
        "Create todo.txt"
    );
    assert_eq!(placeholder("a.rs", AppFileStatusDetail::New), "Create a.rs");
    assert_eq!(
        placeholder("src/main.rs", AppFileStatusDetail::Modified),
        "Update main.rs"
    );
    let renamed = AppFileStatusDetail::Renamed {
        old_path: "old.txt".to_owned(),
        includes_modifications: false,
    };
    assert_eq!(placeholder("new.txt", renamed), "Update new.txt");
}

#[test]
fn commits_a_single_file_with_the_suggested_summary() {
    let files = [
        change("README.md", AppFileStatusDetail::Modified),
        change("src/main.rs", AppFileStatusDetail::Modified).with_include_all(false),
    ];
    let form = CommitForm::new(&message("", "Details"), &files, Some("main"), false);
    assert!(form.can_commit());
    let context = form.context().unwrap();
    assert_eq!(context.summary, "Update README.md");
    assert_eq!(context.description.as_deref(), Some("Details"));
    assert!(!context.is_amend);
    assert_eq!(context.trailers, []);
    assert_eq!(form.blocker(), None);
}

#[test]
fn commits_the_typed_summary() {
    let form = CommitForm::new(&message("Fix it", ""), &two_files(), Some("main"), false);
    let context = form.context().unwrap();
    assert_eq!(context.summary, "Fix it");
    assert_eq!(context.description, None);
}

#[test]
fn rejects_a_blank_summary() {
    let form = CommitForm::new(&message("   ", ""), &two_files(), Some("main"), false);
    assert!(!form.can_commit());
    let single = [change("README.md", AppFileStatusDetail::Modified)];
    let form = CommitForm::new(&message("   ", ""), &single, Some("main"), false);
    assert!(!form.can_commit());
}

#[test]
fn requires_an_included_file() {
    let files: Vec<_> = two_files()
        .iter()
        .map(|file| file.with_include_all(false))
        .collect();
    let form = CommitForm::new(&message("Fix it", ""), &files, Some("main"), false);
    assert!(!form.can_commit());
    assert_eq!(form.blocker(), Some(CommitBlocker::NoIncludedFile));
    assert_eq!(
        CommitBlocker::NoIncludedFile.message(),
        "Select one or more files to commit"
    );
    let empty = CommitForm::new(&message("Fix it", ""), &[], Some("main"), false);
    assert!(!empty.can_commit());
    assert_eq!(empty.blocker(), None);
}

#[test]
fn stays_disabled_while_committing() {
    let form = CommitForm::new(&message("Fix it", ""), &two_files(), Some("main"), true);
    assert!(form.is_committing());
    assert!(!form.can_commit());
    assert_eq!(form.blocker(), Some(CommitBlocker::Committing));
    assert_eq!(CommitBlocker::Committing.message(), "Committing changes…");
    assert_eq!(form.button_label().text(), "Committing 2 files to main");
}

#[test]
fn labels_the_button_with_the_file_count_and_branch() {
    let label = |files: &[WorkingDirectoryFileChange], branch| {
        CommitForm::new(&message("", ""), files, branch, false).button_label()
    };
    let several = label(&two_files(), Some("main"));
    assert_eq!(several.action, "Commit 2 files to ");
    assert_eq!(several.branch.as_deref(), Some("main"));
    let single = [change("README.md", AppFileStatusDetail::Modified)];
    assert_eq!(label(&single, Some("main")).text(), "Commit 1 file to main");
    assert_eq!(label(&[], Some("main")).text(), "Commit to main");
    assert_eq!(label(&two_files(), None).text(), "Commit");
}

#[test]
fn amends_the_last_commit_without_any_included_file() {
    let form = CommitForm::new(&message("Fix it", "More"), &[], Some("main"), false)
        .with_mode(CommitMode::Amend);
    assert!(form.can_commit());
    assert_eq!(form.blocker(), None);
    assert_eq!(form.button_label().text(), "Amend last commit");
    assert_eq!(form.button_label().branch, None);
    let context = form.context().unwrap();
    assert!(context.is_amend);
    assert_eq!(context.summary, "Fix it");
    let committing = CommitForm::new(&message("Fix it", ""), &two_files(), Some("main"), true)
        .with_mode(CommitMode::Amend);
    assert_eq!(committing.button_label().text(), "Amending last commit");
    let blank =
        CommitForm::new(&message("", ""), &[], Some("main"), false).with_mode(CommitMode::Amend);
    assert!(!blank.can_commit());
    assert_eq!(blank.blocker(), Some(CommitBlocker::MissingSummary));
}

#[test]
fn hints_at_long_summaries() {
    let long = "x".repeat(51);
    let form = CommitForm::new(&message(&long, ""), &two_files(), None, false);
    assert!(form.is_summary_too_long());
    let ideal = "x".repeat(50);
    let form = CommitForm::new(&message(&ideal, ""), &two_files(), None, false);
    assert!(!form.is_summary_too_long());
}

#[test]
fn names_the_branch_that_receives_the_commit() {
    let unborn = Tip::Unborn {
        reference: "main".to_owned(),
    };
    assert_eq!(commit_branch_name(&unborn), Some("main"));
    let sha = CommitSha::new("0123456789abcdef0123456789abcdef01234567").unwrap();
    assert_eq!(commit_branch_name(&Tip::Detached { sha }), None);
    assert_eq!(commit_branch_name(&Tip::Unknown), None);
}

#[test]
fn commits_without_any_included_file_when_empty_commits_are_allowed() {
    let excluded: Vec<WorkingDirectoryFileChange> = two_files()
        .into_iter()
        .map(|file| file.with_include_all(false))
        .collect();
    let refused = CommitForm::new(&message("Empty", ""), &excluded, Some("main"), false);
    assert!(!refused.can_commit());
    assert_eq!(refused.blocker(), Some(CommitBlocker::NoIncludedFile));
    let allowed = refused.with_empty_commit(EmptyCommit::Allowed);
    assert!(allowed.can_commit());
    assert_eq!(allowed.blocker(), None);
    assert_eq!(allowed.button_label().text(), "Commit to main");
    assert_eq!(allowed.context().unwrap().summary, "Empty");
    let clean = CommitForm::new(&message("Empty", ""), &[], Some("main"), false);
    assert!(!clean.can_commit());
    assert!(clean.with_empty_commit(EmptyCommit::Allowed).can_commit());
    let blank = CommitForm::new(&message("", ""), &[], Some("main"), false)
        .with_empty_commit(EmptyCommit::Allowed);
    assert!(!blank.can_commit());
    assert_eq!(blank.blocker(), Some(CommitBlocker::MissingSummary));
}
