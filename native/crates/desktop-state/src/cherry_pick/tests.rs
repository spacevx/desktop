use std::time::Duration;

use desktop_models::{Branch, BranchKind, BranchName, CommitOneLine, CommitSha};

use super::{
    CherryPickBanner, can_cherry_pick_onto, cherry_pick_button_text, cherry_pick_undone_message,
    initial_cherry_pick_progress, progress_position, progress_title, same_branch_tooltip,
    successful_cherry_pick_message, target_branch_dialog_title,
};
use crate::{BannerDismissal, MessagePart};

const SHA: &str = "0123456789abcdef0123456789abcdef01234567";

fn branch(name: &str) -> Branch {
    Branch {
        name: BranchName::new(name).unwrap(),
        upstream: None,
        tip: CommitSha::new(SHA).unwrap(),
        kind: BranchKind::Local,
        reference: format!("refs/heads/{name}"),
    }
}

fn commit(summary: &str) -> CommitOneLine {
    CommitOneLine {
        sha: CommitSha::new(SHA).unwrap(),
        summary: summary.to_owned(),
    }
}

fn plain(parts: &[MessagePart]) -> String {
    parts
        .iter()
        .map(|part| match part {
            MessagePart::Text(text) | MessagePart::Strong(text) => text.as_str(),
        })
        .collect()
}

#[test]
fn pluralizes_the_dialog_title_and_button() {
    assert_eq!(
        target_branch_dialog_title(1),
        "Cherry-pick 1 commit to a branch"
    );
    assert_eq!(
        target_branch_dialog_title(3),
        "Cherry-pick 3 commits to a branch"
    );
    assert_eq!(
        plain(&cherry_pick_button_text(1, None)),
        "Cherry-pick 1 commit"
    );
    assert_eq!(
        cherry_pick_button_text(2, Some("main")),
        [
            MessagePart::Text("Cherry-pick 2 commits to ".to_owned()),
            MessagePart::Strong("main".to_owned()),
            MessagePart::Text("…".to_owned()),
        ]
    );
}

#[test]
fn refuses_to_pick_onto_the_current_branch() {
    let current = branch("feature");
    let main = branch("main");
    assert!(!can_cherry_pick_onto(None, &current, false));
    assert!(!can_cherry_pick_onto(Some(&current), &current, false));
    assert!(can_cherry_pick_onto(Some(&main), &current, false));
    assert!(can_cherry_pick_onto(None, &current, true));
    assert!(same_branch_tooltip(Some(&current), &current).is_some());
    assert_eq!(same_branch_tooltip(Some(&main), &current), None);
    assert_eq!(same_branch_tooltip(None, &current), None);
}

#[test]
fn words_the_banners_like_desktop() {
    assert_eq!(
        plain(&successful_cherry_pick_message(1, "main")),
        "Successfully copied 1 commit to main."
    );
    assert_eq!(
        plain(&successful_cherry_pick_message(2, "main")),
        "Successfully copied 2 commits to main."
    );
    assert_eq!(
        plain(&cherry_pick_undone_message(2, "main")),
        "Cherry-pick undone. Successfully removed the 2 copied commits from main."
    );
}

#[test]
fn dismisses_the_banners_like_desktop() {
    let successful = CherryPickBanner::Successful {
        target_branch_name: "main".to_owned(),
        count: 1,
        undo: None,
    };
    assert_eq!(
        successful.dismissal(),
        BannerDismissal::Dismissable {
            timeout: Some(Duration::from_secs(15))
        }
    );
    let undone = CherryPickBanner::Undone {
        target_branch_name: "main".to_owned(),
        count: 1,
    };
    assert_eq!(
        undone.dismissal(),
        BannerDismissal::Dismissable {
            timeout: Some(Duration::from_secs(5))
        }
    );
    let conflicts = CherryPickBanner::ConflictsFound {
        target_branch_name: "main".to_owned(),
    };
    assert_eq!(conflicts.dismissal(), BannerDismissal::OnlyByAction);
    assert_eq!(conflicts.element_id(), "cherry-pick-conflicts-banner");
}

#[test]
fn starts_the_progress_on_the_first_commit() {
    let progress = initial_cherry_pick_progress(&[commit("first"), commit("last")]);
    assert_eq!(progress.position, 1);
    assert_eq!(progress.total_commit_count, 2);
    assert_eq!(progress.current_commit_summary, "last");
    assert!(progress.step.value.abs() < f64::EPSILON);
    assert_eq!(progress_title("Cherry-pick"), "Cherry-pick in progress");
    assert_eq!(progress_position(&progress), "Commit 1 of 2");
}
