use std::time::Duration;

use desktop_state::{AppState, RepositoryState};
use gpui_kit::{
    Context, Entity, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels,
    PlatformInput, Point, point, px,
};

const START_DELAY: Duration = Duration::from_millis(2500);
const MOVE_INTERVAL: Duration = Duration::from_millis(40);
const MOVE_STEPS: u16 = 12;
const ROW_X: f32 = 100.0;
const FIRST_ROW_CENTER: f32 = 166.0;
const ROW_HEIGHT: f32 = 50.0;
const INSERTION_OFFSET: f32 = 20.0;

fn row_center(row: u16) -> Point<Pixels> {
    point(
        px(ROW_X),
        px(FIRST_ROW_CENTER + ROW_HEIGHT * f32::from(row)),
    )
}

fn dispatch(input: PlatformInput, cx: &mut gpui_kit::AsyncApp) {
    cx.update(|cx| {
        let Some(window) = cx.windows().first().copied() else {
            return;
        };
        window
            .update(cx, |_, window, cx| {
                window.dispatch_event(input, cx);
            })
            .ok();
    });
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Release {
    Hold,
    Drop,
}

fn press_and_move(
    start: Point<Pixels>,
    target: Point<Pixels>,
    release: Release,
    cx: &mut Context<'_, AppState>,
) {
    cx.spawn(async move |_, cx| {
        cx.background_executor().timer(START_DELAY).await;
        let down = MouseDownEvent {
            button: MouseButton::Left,
            position: start,
            modifiers: Modifiers::none(),
            click_count: 1,
            first_mouse: false,
        };
        dispatch(PlatformInput::MouseDown(down), cx);
        for step in 1..=MOVE_STEPS {
            cx.background_executor().timer(MOVE_INTERVAL).await;
            let fraction = f32::from(step) / f32::from(MOVE_STEPS);
            let position = start + (target - start) * fraction;
            let moved = MouseMoveEvent {
                position,
                pressed_button: Some(MouseButton::Left),
                modifiers: Modifiers::none(),
            };
            dispatch(PlatformInput::MouseMove(moved), cx);
        }
        if release == Release::Drop {
            let up = MouseUpEvent {
                button: MouseButton::Left,
                position: target,
                modifiers: Modifiers::none(),
                click_count: 1,
            };
            dispatch(PlatformInput::MouseUp(up), cx);
        }
    })
    .detach();
}

pub(super) fn drag_onto_commit(
    _: &mut AppState,
    _: &Entity<RepositoryState>,
    cx: &mut Context<'_, AppState>,
) -> bool {
    press_and_move(row_center(0), row_center(2), Release::Hold, cx);
    true
}

pub(super) fn drag_between_commits(
    _: &mut AppState,
    _: &Entity<RepositoryState>,
    cx: &mut Context<'_, AppState>,
) -> bool {
    press_and_move(row_center(0), above(3), Release::Hold, cx);
    true
}

pub(super) fn drop_between_commits(
    _: &mut AppState,
    _: &Entity<RepositoryState>,
    cx: &mut Context<'_, AppState>,
) -> bool {
    press_and_move(row_center(2), above(0), Release::Drop, cx);
    true
}

pub(super) fn drop_onto_commit(
    _: &mut AppState,
    _: &Entity<RepositoryState>,
    cx: &mut Context<'_, AppState>,
) -> bool {
    press_and_move(row_center(0), row_center(2), Release::Drop, cx);
    true
}

fn above(row: u16) -> Point<Pixels> {
    row_center(row) - point(Pixels::ZERO, px(INSERTION_OFFSET))
}
