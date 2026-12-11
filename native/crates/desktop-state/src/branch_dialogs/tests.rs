use std::collections::BTreeMap;

use desktop_git::BranchTracking;
use desktop_models::{Branch, BranchKind, BranchName, CommitSha, StartPoint};

use super::{
    BranchBase, TagNameProblem, branch_base, branch_creation, branch_to_checkout_after_delete,
    can_create_branch, existing_branch_error, exists_on_remote, initial_start_point,
    tag_name_problem,
};
use crate::{TargetCommit, Tip};

const SHA: &str = "7cd6640e5b6ca8dbfd0b33d0281ebe702127079c";

fn sha() -> CommitSha {
    CommitSha::new(SHA).unwrap()
}

fn local(name: &str) -> Branch {
    Branch {
        name: BranchName::new(name).unwrap(),
        upstream: None,
        tip: sha(),
        kind: BranchKind::Local,
        reference: format!("refs/heads/{name}"),
    }
}

fn remote(name: &str) -> Branch {
    Branch {
        name: BranchName::new(name).unwrap(),
        upstream: None,
        tip: sha(),
        kind: BranchKind::Remote,
        reference: format!("refs/remotes/{name}"),
    }
}

fn target() -> TargetCommit {
    TargetCommit {
        sha: sha(),
        summary: "Fix the toolbar".to_owned(),
    }
}

#[test]
fn bases_a_branch_on_the_target_commit_first() {
    let base = branch_base(&Tip::Valid(local("main")), None, Some(&target()));
    assert_eq!(
        base,
        Some(BranchBase::TargetCommit {
            summary: "Fix the toolbar".to_owned(),
            short_sha: "7cd6640".to_owned(),
        })
    );
}

#[test]
fn offers_a_choice_only_away_from_the_default_branch() {
    let main = local("main");
    let feature = Tip::Valid(local("feature"));
    assert_eq!(
        branch_base(&feature, Some(&main), None),
        Some(BranchBase::Choice {
            default_name: "main".to_owned(),
            current_name: "feature".to_owned(),
        })
    );
    assert_eq!(
        branch_base(&Tip::Valid(main.clone()), Some(&main), None),
        Some(BranchBase::Current {
            name: "main".to_owned(),
            is_default: true,
        })
    );
    assert_eq!(
        branch_base(&feature, None, None),
        Some(BranchBase::Current {
            name: "feature".to_owned(),
            is_default: false,
        })
    );
}

#[test]
fn describes_detached_unborn_and_unknown_tips() {
    let detached = Tip::Detached { sha: sha() };
    assert_eq!(
        branch_base(&detached, None, None),
        Some(BranchBase::Detached {
            short_sha: "7cd6640".to_owned()
        })
    );
    let unborn = Tip::Unborn {
        reference: "main".to_owned(),
    };
    assert_eq!(branch_base(&unborn, None, None), Some(BranchBase::Unborn));
    assert_eq!(branch_base(&Tip::Unknown, None, None), None);
}

#[test]
fn starts_from_the_default_branch_when_there_is_one() {
    let main = local("main");
    let valid = Tip::Valid(local("feature"));
    assert_eq!(
        initial_start_point(&valid, Some(&main)),
        StartPoint::DefaultBranch
    );
    assert_eq!(initial_start_point(&valid, None), StartPoint::CurrentBranch);
    assert_eq!(
        initial_start_point(&Tip::Detached { sha: sha() }, Some(&main)),
        StartPoint::Head
    );
}

#[test]
fn builds_the_start_point_of_the_new_branch() {
    let main = local("main");
    let from_default =
        branch_creation("new", StartPoint::DefaultBranch, None, Some(&main)).unwrap();
    assert_eq!(from_default.start_point.as_deref(), Some("main"));
    assert_eq!(from_default.tracking, BranchTracking::Default);
    let from_current =
        branch_creation("new", StartPoint::CurrentBranch, None, Some(&main)).unwrap();
    assert_eq!(from_current.start_point, None);
    let from_commit = branch_creation(
        "new",
        StartPoint::DefaultBranch,
        Some(&target()),
        Some(&main),
    )
    .unwrap();
    assert_eq!(from_commit.start_point.as_deref(), Some(SHA));
    let error = branch_creation("new", StartPoint::DefaultBranch, None, None).unwrap_err();
    assert_eq!(error.to_string(), "Could not determine the default branch.");
}

#[test]
fn reports_existing_branches_and_remote_namesakes() {
    let branches = [local("main"), remote("origin/feature")];
    assert_eq!(
        existing_branch_error("main", &branches).as_deref(),
        Some("A branch named main already exists.")
    );
    assert_eq!(existing_branch_error("feature", &branches), None);
    assert!(exists_on_remote("feature", &branches));
    assert!(!exists_on_remote("main", &branches));
}

#[test]
fn refuses_empty_or_blank_names() {
    assert!(can_create_branch("feature", None));
    assert!(!can_create_branch("", None));
    assert!(!can_create_branch("   ", None));
    assert!(!can_create_branch("main", Some("exists")));
}

#[test]
fn checks_out_the_default_branch_before_deleting_the_current_one() {
    let main = local("main");
    let feature = local("feature");
    let on_feature = Tip::Valid(feature.clone());
    assert_eq!(
        branch_to_checkout_after_delete(&feature, &on_feature, Some(&main), &[]).unwrap(),
        Some(main.clone())
    );
    assert_eq!(
        branch_to_checkout_after_delete(&local("other"), &on_feature, Some(&main), &[]).unwrap(),
        None
    );
    let recent = [feature.clone(), local("older")];
    assert_eq!(
        branch_to_checkout_after_delete(&feature, &on_feature, None, &recent).unwrap(),
        Some(local("older"))
    );
    let error = branch_to_checkout_after_delete(&feature, &on_feature, None, &[]).unwrap_err();
    assert_eq!(
        error.to_string(),
        "It's not possible to delete the only existing branch in a repository."
    );
}

#[test]
fn validates_tag_names() {
    let mut tags = BTreeMap::new();
    tags.insert("v1".to_owned(), sha());
    assert_eq!(tag_name_problem("v2", Some(&tags)), None);
    assert_eq!(
        tag_name_problem("v1", Some(&tags)),
        Some(TagNameProblem::AlreadyExists("v1".to_owned()))
    );
    assert_eq!(tag_name_problem("v1", None), None);
    let long = "a".repeat(246);
    assert_eq!(tag_name_problem(&long, None), Some(TagNameProblem::TooLong));
    assert_eq!(tag_name_problem(&"a".repeat(245), None), None);
}
