use desktop_state::RepositoryState;

use crate::actions::Command;

const SHOW_STASHED_CHANGES_LABEL: &str = "Sho&w stashed changes";
const HIDE_STASHED_CHANGES_LABEL: &str = "H&ide stashed changes";
const STASH_ALL_CHANGES_LABEL: &str = "&Stash all changes";
const CONFIRM_STASH_ALL_CHANGES_LABEL: &str = "&Stash all changes…";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum StashPresence {
    #[default]
    Absent,
    Hidden,
    Shown,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct StashStatus {
    pub(crate) has_changes: bool,
    pub(crate) can_stash: bool,
    pub(crate) presence: StashPresence,
}

impl StashStatus {
    pub(crate) fn of(repository: &RepositoryState) -> Self {
        let stash = repository.stash();
        let presence = match (stash.entry(), stash.is_shown()) {
            (None, _) => StashPresence::Absent,
            (Some(_), false) => StashPresence::Hidden,
            (Some(_), true) => StashPresence::Shown,
        };
        Self {
            has_changes: !repository.changes().working_directory().files().is_empty(),
            can_stash: repository.can_stash_all_changes(),
            presence,
        }
    }

    pub(crate) fn label(self, command: Command, default: &'static str) -> &'static str {
        if command == Command::ToggleStashedChanges {
            match self.presence {
                StashPresence::Shown => HIDE_STASHED_CHANGES_LABEL,
                StashPresence::Absent | StashPresence::Hidden => SHOW_STASHED_CHANGES_LABEL,
            }
        } else if command == Command::StashAllChanges {
            match self.presence {
                StashPresence::Absent => STASH_ALL_CHANGES_LABEL,
                StashPresence::Hidden | StashPresence::Shown => CONFIRM_STASH_ALL_CHANGES_LABEL,
            }
        } else {
            default
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{StashPresence, StashStatus};
    use crate::actions::Command;

    #[test]
    fn labels_follow_the_stash_like_desktop() {
        let absent = StashStatus::default();
        let shown = StashStatus {
            presence: StashPresence::Shown,
            ..absent
        };
        assert_eq!(
            absent.label(Command::ToggleStashedChanges, "x"),
            "Sho&w stashed changes"
        );
        assert_eq!(
            shown.label(Command::ToggleStashedChanges, "x"),
            "H&ide stashed changes"
        );
        assert_eq!(
            absent.label(Command::StashAllChanges, "x"),
            "&Stash all changes"
        );
        assert_eq!(
            shown.label(Command::StashAllChanges, "x"),
            "&Stash all changes…"
        );
        assert_eq!(shown.label(Command::Quit, "&Quit"), "&Quit");
    }
}
