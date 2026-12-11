use desktop_state::{AppState, ChangesFilterVisibility, RepositoryState, Tip};
use gpui_kit::App;

pub(crate) use self::{branches::BranchPlacement, compare::ContributionTarget, stash::StashStatus};
use super::{definition::ItemDefinition, labels::IntegrationLabels};
use crate::actions::Command;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Rule {
    Always,
    Unported,
    WithoutPopup,
    RepositoryList,
    Repository,
    RemoveRepository,
    Push,
    Pull,
    Fetch,
    TextInput,
    DiscardAllChanges,
    StashAllChanges,
    ToggleStashedChanges,
    CreateBranch,
    RenameBranch,
    DeleteBranch,
    MergeIntoBranch,
    UpdateFromDefaultBranch,
    CompareToBranch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TipKind {
    Unknown,
    Unborn,
    Detached,
    Unpublished,
    Published,
}

impl TipKind {
    fn of(tip: &Tip) -> Self {
        match tip {
            Tip::Unknown => Self::Unknown,
            Tip::Unborn { .. } => Self::Unborn,
            Tip::Detached { .. } => Self::Detached,
            Tip::Valid(branch) if branch.upstream.is_some() => Self::Published,
            Tip::Valid(_) => Self::Unpublished,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RepositoryStatus {
    pub(crate) tip: TipKind,
    pub(crate) has_remote: bool,
    pub(crate) is_network_action_in_progress: bool,
    pub(crate) stash: StashStatus,
    pub(crate) branch: BranchPlacement,
}

impl RepositoryStatus {
    fn of(repository: &RepositoryState) -> Self {
        Self {
            tip: TipKind::of(repository.tip()),
            has_remote: repository.current_remote().is_some(),
            is_network_action_in_progress: repository.network_activity().is_some(),
            stash: StashStatus::of(repository),
            branch: BranchPlacement::of(repository),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Selection {
    #[default]
    Nothing,
    MissingRepository,
    Repository(RepositoryStatus),
}

impl Selection {
    fn of(state: &AppState, cx: &App) -> Self {
        if state.cloning().is_some() {
            return Self::Nothing;
        }
        let Some(repository) = state.selected_repository() else {
            return Self::Nothing;
        };
        let repository = repository.read(cx);
        if repository.is_missing() || repository.repository().is_missing {
            Self::MissingRepository
        } else {
            Self::Repository(RepositoryStatus::of(repository))
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct MenuContext {
    pub(crate) has_popup: bool,
    pub(crate) has_repositories: bool,
    pub(crate) selection: Selection,
    pub(crate) text_commands: Vec<Command>,
    pub(crate) changes_filter: ChangesFilterVisibility,
    pub(crate) contribution_target: ContributionTarget,
    pub(crate) integrations: IntegrationLabels,
}

impl MenuContext {
    pub(crate) fn read(text_commands: &[Command], cx: &App) -> Self {
        let state = AppState::global(cx).read(cx);
        Self {
            has_popup: state.current_popup().is_some(),
            has_repositories: !state.repositories().is_empty(),
            selection: Selection::of(state, cx),
            text_commands: text_commands.to_vec(),
            changes_filter: state.changes_filter_visibility(),
            contribution_target: ContributionTarget::read(state, cx),
            integrations: IntegrationLabels::read(cx),
        }
    }

    const fn repository(&self) -> Option<RepositoryStatus> {
        match self.selection {
            Selection::Repository(status) if !self.has_popup => Some(status),
            Selection::Repository(_) | Selection::Nothing | Selection::MissingRepository => None,
        }
    }

    pub(crate) const fn has_active_repository(&self) -> bool {
        self.repository().is_some()
    }

    fn network(&self, is_possible: impl FnOnce(RepositoryStatus) -> bool) -> bool {
        self.repository()
            .is_some_and(|status| !status.is_network_action_in_progress && is_possible(status))
    }

    pub(crate) fn allows(&self, rule: Rule, command: Command) -> bool {
        match rule {
            Rule::Always => true,
            Rule::Unported => false,
            Rule::WithoutPopup => !self.has_popup,
            Rule::RepositoryList => !self.has_popup && self.has_repositories,
            Rule::Repository => self.has_active_repository(),
            Rule::RemoveRepository => {
                !self.has_popup
                    && match self.selection {
                        Selection::Repository(_) | Selection::MissingRepository => true,
                        Selection::Nothing => false,
                    }
            }
            Rule::Push => self.network(|status| match status.tip {
                TipKind::Unknown | TipKind::Unpublished | TipKind::Published => true,
                TipKind::Unborn | TipKind::Detached => false,
            }),
            Rule::Pull => self.network(|status| status.tip == TipKind::Published),
            Rule::Fetch => self.network(|status| status.has_remote),
            Rule::TextInput => self.text_commands.contains(&command),
            Rule::DiscardAllChanges => self.stash(|stash| stash.has_changes),
            Rule::StashAllChanges => self.stash(|stash| stash.can_stash),
            Rule::ToggleStashedChanges => {
                self.stash(|stash| stash.presence != stash::StashPresence::Absent)
            }
            Rule::CreateBranch => self
                .repository()
                .is_some_and(|status| branches::can_create_branch(status.tip)),
            Rule::RenameBranch => self
                .repository()
                .is_some_and(|status| branches::can_rename_branch(status.tip, status.branch)),
            Rule::DeleteBranch => self
                .repository()
                .is_some_and(|status| branches::can_delete_branch(status.tip, status.branch)),
            Rule::MergeIntoBranch => self.repository().is_some_and(|status| {
                matches!(status.tip, TipKind::Unpublished | TipKind::Published)
            }),
            Rule::UpdateFromDefaultBranch => self.repository().is_some_and(|status| {
                compare::can_update_from(status.tip, &self.contribution_target)
            }),
            Rule::CompareToBranch => self
                .repository()
                .is_some_and(|status| compare::can_compare(status.tip)),
        }
    }

    fn stash(&self, is_possible: impl FnOnce(StashStatus) -> bool) -> bool {
        self.repository()
            .is_some_and(|status| is_possible(status.stash))
    }

    pub(crate) fn label(&self, item: &ItemDefinition) -> &'static str {
        self.repository().map_or(item.label, |status| {
            status.stash.label(item.command, item.label)
        })
    }
}

mod branches;
mod compare;
mod stash;
#[cfg(test)]
mod tests;
