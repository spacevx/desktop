use desktop_kit::{
    icons::{IconSymbol, custom, octicons},
    tokens::toolbar as metrics,
};
use desktop_state::{BranchButtonIcon, BranchButtonState, FoldoutAccess};
use gpui_kit::SharedString;

pub(crate) use crate::history::open_branches_on_commit_drag;

use super::button::{Disclosure, IconMotion, ToolbarButton, TooltipRule};

const fn icon_of(icon: BranchButtonIcon) -> (IconSymbol, IconMotion) {
    match icon {
        BranchButtonIcon::Branch => (octicons::GIT_BRANCH, IconMotion::Still),
        BranchButtonIcon::Commit => (octicons::GIT_COMMIT, IconMotion::Still),
        BranchButtonIcon::Sync => (custom::SYNC_CLOCKWISE, IconMotion::Spinning),
    }
}

pub(crate) const fn branch_disclosure(state: &BranchButtonState, is_open: bool) -> Disclosure {
    match (state.foldout, is_open) {
        (FoldoutAccess::Blocked, _) => Disclosure::Hidden,
        (FoldoutAccess::CanOpen, true) => Disclosure::Open,
        (FoldoutAccess::CanOpen, false) => Disclosure::Closed,
    }
}

pub(crate) fn branch_button(state: BranchButtonState, disclosure: Disclosure) -> ToolbarButton {
    let (symbol, motion) = icon_of(state.icon);
    let tooltip = match disclosure {
        Disclosure::Open => None,
        Disclosure::Hidden | Disclosure::Closed => Some(SharedString::from(state.tooltip)),
    };
    ToolbarButton::new("branch-toolbar-button", state.title)
        .description(state.description)
        .icon(symbol, motion)
        .tooltip(tooltip)
        .tooltip_rule(TooltipRule::WhenTitleOverflows {
            button_width: metrics::BRANCH_BUTTON_WIDTH,
        })
        .progress(state.progress)
        .disclosure(disclosure)
}
