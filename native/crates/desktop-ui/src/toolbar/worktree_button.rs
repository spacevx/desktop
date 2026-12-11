use desktop_kit::{icons::octicons, tokens::worktrees as metrics};
use desktop_models::WorktreeEntry;
use desktop_state::{
    Foldout, WorktreeDropdown, WorktreeDropdownVisibility, current_worktree, worktree_dropdown,
};
use gpui_kit::{
    AnyElement, App, InteractiveElement, IntoElement, MouseButton, ParentElement, Pixels,
    SharedString, Styled, div, px,
};

use super::{
    Toolbar,
    button::{Disclosure, IconMotion, ToolbarButton},
    toggle,
    worktree_menu::{self, MenuSource},
};

const DESCRIPTION: &str = "Current worktree";

fn worktree_button(title: String, disclosure: Disclosure) -> ToolbarButton {
    let tooltip = match disclosure {
        Disclosure::Open => None,
        Disclosure::Hidden | Disclosure::Closed => {
            Some(SharedString::from(format!("Current worktree is {title}")))
        }
    };
    ToolbarButton::new("worktree-toolbar-button", title)
        .description(DESCRIPTION)
        .icon(octicons::FILE_DIRECTORY, IconMotion::Still)
        .tooltip(tooltip)
        .disclosure(disclosure)
}

impl Toolbar {
    pub(super) fn is_worktree_button_shown(&self, cx: &App) -> bool {
        let Some(shown) = &self.repository else {
            return false;
        };
        let app_state = self.app_state.read(cx);
        if app_state.cloning().is_some() {
            return false;
        }
        let count = shown.state.read(cx).worktrees().len();
        let visibility = WorktreeDropdownVisibility::default();
        worktree_dropdown(count, app_state.foldout(), visibility) == WorktreeDropdown::Shown
    }

    pub(super) fn worktree_button_width(&self, cx: &App) -> Pixels {
        if self.is_worktree_button_shown(cx) {
            metrics::WORKTREE_BUTTON_WIDTH
        } else {
            px(0.0)
        }
    }

    pub(super) fn worktree_button(&self, cx: &App) -> Option<AnyElement> {
        if !self.is_worktree_button_shown(cx) {
            return None;
        }
        let state = self.repository.as_ref()?.state.read(cx);
        let repository = state.repository();
        let current = current_worktree(state.worktrees(), repository.path.as_path()).cloned();
        let title = current
            .as_ref()
            .map_or_else(|| repository.name(), WorktreeEntry::display_name);
        let button = worktree_button(title, self.disclosure(Foldout::Worktree))
            .track_focus(&self.focus.worktree_button)
            .on_click(|_event, _window, cx| toggle(Foldout::Worktree, cx));
        let frame = div()
            .id("worktree-toolbar-item")
            .flex()
            .flex_none()
            .w(metrics::WORKTREE_BUTTON_WIDTH)
            .h_full()
            .child(button)
            .on_mouse_down(MouseButton::Right, move |_event, window, cx| {
                if let Some(current) = &current {
                    worktree_menu::open(current, MenuSource::Button, window, cx);
                }
            });
        Some(frame.into_any_element())
    }
}
