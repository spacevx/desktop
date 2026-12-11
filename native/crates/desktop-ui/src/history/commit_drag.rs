mod branch_target;
mod element;
mod keyboard;
mod view;

use desktop_kit::{
    InsertionEdge, ListHandle, Theme, insertion_indicator, tokens::squash as metrics,
};
use desktop_state::{
    CommitDropTarget, DraggedCommits, InsertionSide, KeyboardInsertion, RepositoryState,
    RewriteAvailability, SelectionGesture, auto_scroll_delta,
};
use gpui_kit::{
    AnyElement, App, AppContext, Bounds, ClickEvent, CursorStyle, Div, DragMoveEvent, Entity,
    Global, InteractiveElement, IntoElement, ParentElement, Pixels, Stateful,
    StatefulInteractiveElement, Styled, Task, Window, div, px,
};

pub(crate) use self::branch_target::{
    hover_branch, open_branches_on_commit_drag, take_dropped_commits,
};
pub(super) use self::keyboard::{keyboard_layer, on_keyboard_key, start_keyboard_reorder};
use self::view::CommitDragView;

#[derive(Default)]
struct CommitDragState {
    is_dragging: bool,
    target: Option<CommitDropTarget>,
    keyboard: Option<KeyboardInsertion>,
    list_bounds: Option<Bounds<Pixels>>,
    scroll_delta: Option<Pixels>,
    scroll_task: Option<Task<()>>,
}

impl Global for CommitDragState {}

fn state(cx: &App) -> Option<&CommitDragState> {
    cx.try_global::<CommitDragState>()
}

fn state_mut(cx: &mut App) -> &mut CommitDragState {
    cx.default_global::<CommitDragState>()
}

pub(crate) fn is_dragging_commits(cx: &App) -> bool {
    cx.has_active_drag() && state(cx).is_some_and(|state| state.is_dragging)
}

pub(crate) fn drop_target(cx: &App) -> Option<CommitDropTarget> {
    state(cx)
        .filter(|_| is_dragging_commits(cx))
        .and_then(|state| state.target.clone())
}

fn dragged_target(cx: &App) -> Option<CommitDropTarget> {
    state(cx)
        .filter(|state| state.is_dragging)
        .and_then(|state| state.target.clone())
}

pub(crate) fn set_drop_target(target: Option<CommitDropTarget>, window: &mut Window, cx: &mut App) {
    let state = state_mut(cx);
    if state.target != target {
        state.target = target;
        window.refresh();
    }
}

pub(super) fn keyboard_insertion(cx: &App) -> Option<&KeyboardInsertion> {
    state(cx).and_then(|state| state.keyboard.as_ref())
}

pub(super) fn availability(repository: &RepositoryState) -> RewriteAvailability {
    RewriteAvailability {
        is_operation_in_progress: repository.multi_commit_operation().is_some(),
        is_history_mode: repository.compare().form.comparison().is_none(),
    }
}

fn zone_at(
    event: &DragMoveEvent<DraggedCommits>,
    row: usize,
    can_squash: bool,
) -> Option<CommitDropTarget> {
    let position = event.event.position;
    let bounds = event.bounds;
    if position.y - bounds.top() < metrics::INSERTION_ZONE_HEIGHT {
        return Some(CommitDropTarget::Insertion {
            row,
            side: InsertionSide::Above,
        });
    }
    if bounds.bottom() - position.y < metrics::INSERTION_ZONE_HEIGHT {
        return Some(CommitDropTarget::Insertion {
            row,
            side: InsertionSide::Below,
        });
    }
    can_squash.then_some(CommitDropTarget::Commit { row })
}

fn hover_row(
    repository: &Entity<RepositoryState>,
    row: usize,
    event: &DragMoveEvent<DraggedCommits>,
    window: &mut Window,
    cx: &mut App,
) {
    if !event.bounds.contains(&event.event.position) {
        return;
    }
    let state = repository.read(cx);
    let target_sha = state
        .history()
        .commit_at(row)
        .map(|commit| commit.sha.clone());
    let can_squash = availability(state).can_squash()
        && target_sha.is_some_and(|sha| event.drag(cx).can_squash_onto(&sha));
    let target = zone_at(event, row, can_squash);
    set_drop_target(target, window, cx);
}

fn start_drag(
    repository: &Entity<RepositoryState>,
    row: usize,
    cx: &mut App,
) -> Option<DraggedCommits> {
    let state = repository.read(cx);
    if !availability(state).can_reorder() || keyboard_insertion(cx).is_some() {
        return None;
    }
    DraggedCommits::of(state.history(), row)
}

pub(super) fn draggable_row(
    row: Stateful<Div>,
    repository: &Entity<RepositoryState>,
    index: usize,
    cx: &mut App,
) -> Stateful<Div> {
    let Some(payload) = start_drag(repository, index, cx) else {
        return row;
    };
    let hovered = repository.clone();
    row.on_drag(payload, |payload, offset, _window, cx| {
        let state = state_mut(cx);
        state.is_dragging = true;
        state.target = None;
        cx.new(|_| CommitDragView::new(payload.clone(), offset))
    })
    .on_drag_move::<DraggedCommits>(move |event, window, cx| {
        hover_row(&hovered, index, event, window, cx);
    })
}

pub(super) fn row_indicator(index: usize, cx: &App) -> Option<AnyElement> {
    let tokens = Theme::tokens(cx);
    let side = match (drop_target(cx), keyboard_insertion(cx)) {
        (Some(CommitDropTarget::Insertion { row, side }), _) if row == index => Some(side),
        (_, Some(keyboard)) => keyboard.side_for(index),
        _ => None,
    }?;
    let edge = match side {
        InsertionSide::Above => InsertionEdge::Top,
        InsertionSide::Below => InsertionEdge::Bottom,
    };
    Some(insertion_indicator(edge, tokens).into_any_element())
}

pub(super) fn is_in_multiple_selection(
    repository: &Entity<RepositoryState>,
    row: usize,
    cx: &App,
) -> bool {
    let rows = repository.read(cx).history().selected_rows();
    rows.len() > 1 && rows.contains(&row)
}

pub(super) fn plain_click(
    repository: &Entity<RepositoryState>,
    row: usize,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    let repository = repository.clone();
    move |event, _window, cx| {
        let modifiers = event.modifiers();
        if modifiers.shift || modifiers.control || !is_in_multiple_selection(&repository, row, cx) {
            return;
        }
        super::commit_list::click_row(&repository, row, SelectionGesture::Replace, cx);
    }
}

pub(super) fn is_keyboard_selected(index: usize, cx: &App) -> bool {
    keyboard_insertion(cx).is_some_and(|keyboard| keyboard.is_selected(index))
}

fn perform_drop(repository: &Entity<RepositoryState>, payload: &DraggedCommits, cx: &mut App) {
    let target = dragged_target(cx);
    let state = state_mut(cx);
    state.target = None;
    state.is_dragging = false;
    state.scroll_delta = None;
    let history = repository.read(cx).history();
    match target {
        Some(CommitDropTarget::Insertion { row, side }) => {
            let insertion = desktop_state::insertion_row(row, side);
            if let Some(plan) = payload.reorder_plan(insertion, history) {
                repository.update(cx, |repository, cx| repository.request_reorder(plan, cx));
            }
        }
        Some(CommitDropTarget::Commit { row }) => {
            if let Some(request) = payload.squash_request(row, history) {
                repository.update(cx, |repository, cx| repository.request_squash(request, cx));
            }
        }
        Some(CommitDropTarget::Branch { .. }) | None => {}
    }
}

fn track_auto_scroll(
    list: &ListHandle,
    event: &DragMoveEvent<DraggedCommits>,
    window: &mut Window,
    cx: &mut App,
) {
    let position = event.event.position;
    let bounds = event.bounds;
    let is_inside = bounds.contains(&position);
    if !is_inside {
        let state = state_mut(cx);
        if matches!(
            state.target,
            Some(CommitDropTarget::Insertion { .. } | CommitDropTarget::Commit { .. })
        ) {
            state.target = None;
            window.refresh();
        }
    }
    let delta = auto_scroll_delta(
        f32::from(position.y - bounds.top()),
        f32::from(bounds.bottom() - position.y),
        f32::from(metrics::AUTO_SCROLL_EDGE),
        metrics::AUTO_SCROLL_STEP,
    )
    .filter(|_| is_inside)
    .map(px);
    let state = state_mut(cx);
    state.scroll_delta = delta;
    if delta.is_some() && state.scroll_task.is_none() {
        let list = list.clone();
        let task = window.spawn(cx, async move |cx| {
            loop {
                cx.background_executor()
                    .timer(metrics::AUTO_SCROLL_INTERVAL)
                    .await;
                let is_scrolling = cx
                    .update(|window, cx| scroll_step(&list, window, cx))
                    .unwrap_or(false);
                if !is_scrolling {
                    break;
                }
            }
        });
        state_mut(cx).scroll_task = Some(task);
    }
}

fn scroll_step(list: &ListHandle, window: &mut Window, cx: &mut App) -> bool {
    let is_dragging = cx.has_active_drag();
    let state = state_mut(cx);
    let delta = state.scroll_delta.filter(|_| is_dragging);
    let Some(delta) = delta else {
        state.scroll_task = None;
        return false;
    };
    list.scroll_by(delta);
    window.refresh();
    true
}

pub(super) fn drop_area(
    body: AnyElement,
    repository: &Entity<RepositoryState>,
    list: &ListHandle,
) -> Stateful<Div> {
    let dropped = repository.clone();
    let scrolled = list.clone();
    div()
        .id("commit-drop-area")
        .relative()
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .on_drag_move::<DraggedCommits>(move |event, window, cx| {
            track_auto_scroll(&scrolled, event, window, cx);
        })
        .on_drop::<DraggedCommits>(move |payload, _window, cx| {
            perform_drop(&dropped, payload, cx);
        })
        .child(body)
        .child(keyboard::bounds_probe())
}

pub(crate) fn drag_overlay(cx: &App) -> Option<AnyElement> {
    if !is_dragging_commits(cx) {
        return None;
    }
    let tokens = Theme::tokens(cx);
    Some(
        div()
            .id("drag-overlay-background")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .bg(tokens.overlay_background_color)
            .cursor(CursorStyle::OperationNotAllowed)
            .into_any_element(),
    )
}
