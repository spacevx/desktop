use desktop_kit::OkAction;
use desktop_state::{CommitPopup, Confirmation, ForcePushOperation, WorkingDirectory};

const UNDO_WARNING: &str = "You have changes in progress. Undoing the commit might result in some of these changes being lost. Do you want to continue anyway?";
const UNDO_MERGE_CHANGES: &str = "You have changes in progress. Undoing the merge commit might result in some of these changes being lost.";
const UNDO_MERGE_WARNING: &str = "Undoing a merge commit will apply the changes from the merge into your working directory, and committing again will create an entirely new commit. This means you will lose the merge commit and, as a result, commits from the merged branch could disappear from this branch.";
const CONTINUE_ANYWAY: &str = "Do you want to continue anyway?";
const RESET_WARNING: &str = "You have changes in progress. Resetting to a previous commit might result in some of these changes being lost. Do you want to continue anyway?";
const CHECKOUT_WARNING: &str = "Checking out a commit will create a detached HEAD, and you will no longer be on any branch. Are you sure you want to checkout this commit?";
const AMEND_QUESTION: &str = "Are you sure you want to amend?";
const AMEND_FORCE_PUSH: &str = "At the end of the amend flow, GitHub Desktop will enable you to force push the branch to update the upstream branch. Force pushing will alter the history on the remote and potentially cause problems for others collaborating on this branch.";
const CONTINUE: &str = "Continue";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct CommitDialogText {
    pub(super) id: &'static str,
    pub(super) title: &'static str,
    pub(super) paragraphs: Vec<&'static str>,
    pub(super) confirmation: Option<Confirmation>,
    pub(super) ok_text: &'static str,
    pub(super) action: OkAction,
}

fn undo_text(is_merge_commit: bool, working_directory: WorkingDirectory) -> CommitDialogText {
    let (paragraphs, confirmation) = match (is_merge_commit, working_directory) {
        (false, _) => (vec![UNDO_WARNING], Some(Confirmation::UndoCommit)),
        (true, WorkingDirectory::Clean) => (vec![UNDO_MERGE_WARNING, CONTINUE_ANYWAY], None),
        (true, WorkingDirectory::HasChanges) => (
            vec![UNDO_MERGE_CHANGES, UNDO_MERGE_WARNING, CONTINUE_ANYWAY],
            None,
        ),
    };
    CommitDialogText {
        id: "warn-local-changes-before-undo",
        title: "Undo commit",
        paragraphs,
        confirmation,
        ok_text: CONTINUE,
        action: OkAction::Destructive,
    }
}

fn force_push_text(operation: &ForcePushOperation) -> CommitDialogText {
    let (title, question, explanation, ok_text) = match operation {
        ForcePushOperation::Amend(_) => (
            "Amend will require force push",
            AMEND_QUESTION,
            AMEND_FORCE_PUSH,
            "Begin amend",
        ),
    };
    CommitDialogText {
        id: "warn-force-push",
        title,
        paragraphs: vec![question, explanation],
        confirmation: Some(Confirmation::ForcePush),
        ok_text,
        action: OkAction::Regular,
    }
}

pub(super) fn dialog_text(popup: &CommitPopup) -> CommitDialogText {
    match popup {
        CommitPopup::WarnLocalChangesBeforeUndo {
            commit,
            working_directory,
        } => undo_text(commit.is_merge_commit(), *working_directory),
        CommitPopup::WarningBeforeReset { .. } => CommitDialogText {
            id: "warning-before-reset",
            title: "Reset to commit",
            paragraphs: vec![RESET_WARNING],
            confirmation: None,
            ok_text: CONTINUE,
            action: OkAction::Destructive,
        },
        CommitPopup::ConfirmCheckoutCommit { .. } => CommitDialogText {
            id: "checkout-commit",
            title: "Checkout commit?",
            paragraphs: vec![CHECKOUT_WARNING],
            confirmation: Some(Confirmation::CheckoutCommit),
            ok_text: "Checkout",
            action: OkAction::Destructive,
        },
        CommitPopup::WarnForcePush(operation) => force_push_text(operation),
    }
}

#[cfg(test)]
mod tests {
    use desktop_kit::OkAction;
    use desktop_models::{Commit, CommitData, CommitIdentity, CommitOneLine, CommitSha};
    use desktop_state::{CommitPopup, Confirmation, ForcePushOperation, WorkingDirectory};

    use super::dialog_text;

    const SHA: &str = "7cd6640e5b6ca8dbfd0b33d0281ebe702127079c";

    fn commit(parent_count: usize) -> Box<Commit> {
        let identity = CommitIdentity::parse("Mona <mona@example.com> 1475670580 +0000").unwrap();
        Box::new(Commit::from(CommitData {
            sha: CommitSha::new(SHA).unwrap(),
            short_sha: "7cd6640".to_owned(),
            summary: "Fix".to_owned(),
            body: String::new(),
            author: identity.clone(),
            committer: identity,
            parent_shas: vec![CommitSha::new(SHA).unwrap(); parent_count],
            trailers: Vec::new(),
            tags: Vec::new(),
        }))
    }

    fn undo(parent_count: usize, working_directory: WorkingDirectory) -> CommitPopup {
        CommitPopup::WarnLocalChangesBeforeUndo {
            commit: commit(parent_count),
            working_directory,
        }
    }

    #[test]
    fn offers_to_stop_warning_before_an_ordinary_undo() {
        let text = dialog_text(&undo(1, WorkingDirectory::HasChanges));
        assert_eq!(text.title, "Undo commit");
        assert_eq!(text.ok_text, "Continue");
        assert_eq!(text.action, OkAction::Destructive);
        assert_eq!(text.confirmation, Some(Confirmation::UndoCommit));
        assert_eq!(text.paragraphs.len(), 1);
    }

    #[test]
    fn always_explains_the_undo_of_a_merge_commit() {
        let clean = dialog_text(&undo(2, WorkingDirectory::Clean));
        assert_eq!(clean.confirmation, None);
        assert_eq!(clean.paragraphs.len(), 2);
        assert_eq!(
            clean.paragraphs.last(),
            Some(&"Do you want to continue anyway?")
        );
        let changed = dialog_text(&undo(2, WorkingDirectory::HasChanges));
        assert_eq!(changed.paragraphs.len(), 3);
        assert!(changed.paragraphs[0].starts_with("You have changes in progress."));
    }

    #[test]
    fn names_the_reset_checkout_and_force_push_dialogs() {
        let reset = dialog_text(&CommitPopup::WarningBeforeReset { commit: commit(1) });
        assert_eq!(
            (reset.title, reset.ok_text),
            ("Reset to commit", "Continue")
        );
        assert_eq!(reset.confirmation, None);
        let checkout = dialog_text(&CommitPopup::ConfirmCheckoutCommit {
            commit: CommitOneLine {
                sha: CommitSha::new(SHA).unwrap(),
                summary: "Fix".to_owned(),
            },
        });
        assert_eq!(
            (checkout.title, checkout.ok_text),
            ("Checkout commit?", "Checkout")
        );
        assert_eq!(checkout.confirmation, Some(Confirmation::CheckoutCommit));
        let amend = dialog_text(&CommitPopup::WarnForcePush(ForcePushOperation::Amend(
            commit(1),
        )));
        assert_eq!(amend.title, "Amend will require force push");
        assert_eq!(amend.ok_text, "Begin amend");
        assert_eq!(amend.action, OkAction::Regular);
        assert_eq!(amend.paragraphs[0], "Are you sure you want to amend?");
    }
}
