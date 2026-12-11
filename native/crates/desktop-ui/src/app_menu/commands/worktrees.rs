use desktop_state::{Foldout, Popup, WorktreePopup};
use gpui_kit::App;

use super::{on, show_popup, toggle_foldout};
use crate::actions::{NewWorktree, ShowWorktreesList};

fn show_add_worktree(cx: &mut App) {
    let popup = WorktreePopup::Add {
        initial_branch_name: None,
    };
    show_popup(Popup::Worktree(Box::new(popup)), cx);
}

pub(super) fn register(cx: &mut App) {
    on::<ShowWorktreesList>(cx, |cx| toggle_foldout(Foldout::Worktree, cx));
    on::<NewWorktree>(cx, show_add_worktree);
}
