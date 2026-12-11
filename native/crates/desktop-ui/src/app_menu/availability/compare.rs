use std::borrow::Cow;

use desktop_state::{AppState, RepositoryState, update_from_label};
use gpui_kit::App;

use super::TipKind;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum ContributionTarget {
    #[default]
    Missing,
    Current(String),
    Other(String),
}

impl ContributionTarget {
    fn of(repository: &RepositoryState) -> Self {
        let Some(default_branch) = repository.default_branch() else {
            return Self::Missing;
        };
        let name = default_branch.name.as_str().to_owned();
        match repository.tip().branch() {
            Some(current) if current.name == default_branch.name => Self::Current(name),
            Some(_) | None => Self::Other(name),
        }
    }

    pub(super) fn read(state: &AppState, cx: &App) -> Self {
        state
            .selected_repository()
            .map_or(Self::Missing, |repository| Self::of(repository.read(cx)))
    }

    fn name(&self) -> Option<&str> {
        match self {
            Self::Missing => None,
            Self::Current(name) | Self::Other(name) => Some(name),
        }
    }

    pub(crate) fn label(&self) -> Cow<'static, str> {
        Cow::Owned(update_from_label(self.name()))
    }
}

pub(super) fn can_update_from(tip: TipKind, target: &ContributionTarget) -> bool {
    let is_on_branch = matches!(tip, TipKind::Unpublished | TipKind::Published);
    is_on_branch && matches!(target, ContributionTarget::Other(_))
}

pub(super) fn can_compare(tip: TipKind) -> bool {
    tip != TipKind::Detached
}

#[cfg(test)]
mod tests {
    use super::{ContributionTarget, can_compare, can_update_from};
    use crate::app_menu::availability::TipKind;

    #[test]
    fn updates_only_a_branch_other_than_the_default_one() {
        let other = ContributionTarget::Other("main".to_owned());
        let current = ContributionTarget::Current("main".to_owned());
        assert!(can_update_from(TipKind::Published, &other));
        assert!(can_update_from(TipKind::Unpublished, &other));
        assert!(!can_update_from(TipKind::Published, &current));
        assert!(!can_update_from(
            TipKind::Published,
            &ContributionTarget::Missing
        ));
        assert!(!can_update_from(TipKind::Detached, &other));
        assert!(!can_update_from(TipKind::Unborn, &other));
    }

    #[test]
    fn compares_anything_but_a_detached_head() {
        assert!(can_compare(TipKind::Published));
        assert!(can_compare(TipKind::Unborn));
        assert!(!can_compare(TipKind::Detached));
    }

    #[test]
    fn names_the_update_after_the_default_branch() {
        let other = ContributionTarget::Other("main".to_owned());
        assert_eq!(other.label(), "&Update from main");
        assert_eq!(
            ContributionTarget::Missing.label(),
            "&Update from default branch"
        );
    }
}
