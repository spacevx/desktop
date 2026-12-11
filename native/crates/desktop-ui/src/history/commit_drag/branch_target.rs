use desktop_models::CommitOneLine;
use desktop_state::{AppState, CommitDropTarget, DraggedCommits, Foldout};
use gpui_kit::{
    AnyElement, App, DragMoveEvent, InteractiveElement, IntoElement, ParentElement, Styled, Window,
    div,
};

use super::{dragged_target, set_drop_target, state_mut};

fn is_over(event: &DragMoveEvent<DraggedCommits>) -> bool {
    event.bounds.contains(&event.event.position)
}

pub(crate) fn hover_branch(
    name: &str,
    event: &DragMoveEvent<DraggedCommits>,
    window: &mut Window,
    cx: &mut App,
) {
    let target = CommitDropTarget::Branch {
        name: name.to_owned(),
    };
    if is_over(event) {
        set_drop_target(Some(target), window, cx);
    } else if dragged_target(cx).as_ref() == Some(&target) {
        set_drop_target(None, window, cx);
    }
}

pub(crate) fn take_dropped_commits(payload: &DraggedCommits, cx: &mut App) -> Vec<CommitOneLine> {
    let state = state_mut(cx);
    state.target = None;
    state.is_dragging = false;
    state.scroll_delta = None;
    payload
        .commits
        .iter()
        .map(|commit| CommitOneLine {
            sha: commit.sha.clone(),
            summary: commit.summary.clone(),
        })
        .collect()
}

fn show_branches_when_over(
    event: &DragMoveEvent<DraggedCommits>,
    window: &mut Window,
    cx: &mut App,
) {
    if is_over(event) {
        AppState::global(cx).update(cx, |state, cx| state.show_foldout(Foldout::Branch, cx));
        window.refresh();
    }
}

pub(crate) fn open_branches_on_commit_drag(button: AnyElement) -> AnyElement {
    div()
        .flex()
        .flex_none()
        .h_full()
        .on_drag_move::<DraggedCommits>(show_branches_when_over)
        .child(button)
        .into_any_element()
}
