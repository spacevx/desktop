use desktop_kit::{
    ListHandle, Theme,
    tokens::{Tokens, history as layout, squash as metrics, typography},
};
use desktop_state::{DraggedCommits, KeyboardInsertion, KeyboardMotion, RepositoryState};
use gpui_kit::{
    AnyElement, App, Bounds, Div, Entity, FontWeight, InteractiveElement, IntoElement,
    KeyDownEvent, MouseButton, ParentElement, Pixels, Point, Styled, Window, anchored, canvas,
    deferred, div, point,
};

use super::{
    element::{DragElement, ElementMode, drag_element},
    keyboard_insertion, state_mut,
};

const ESCAPE_KEY: &str = "escape";
const ENTER_KEY: &str = "enter";
const HINT_TITLE: &str = "Reorder commits";
const HINT_ARROWS: &str = "↑ ↓";
const HINT_ENTER: &str = "⏎";

pub(in crate::history) fn start_keyboard_reorder(
    repository: &Entity<RepositoryState>,
    cx: &mut App,
) {
    let history = repository.read(cx).history();
    let mut rows = history.selected_rows();
    rows.sort_unstable();
    let Some(payload) = rows
        .first()
        .and_then(|row| DraggedCommits::of(history, *row))
    else {
        return;
    };
    let insertion = KeyboardInsertion::new(payload.commits, history.commit_shas(), &rows);
    state_mut(cx).keyboard = Some(insertion);
    cx.refresh_windows();
}

fn end_keyboard_reorder(window: &mut Window, cx: &mut App) {
    state_mut(cx).keyboard = None;
    window.refresh();
}

fn motion_of(key: &str) -> Option<KeyboardMotion> {
    match key {
        "up" => Some(KeyboardMotion::Up),
        "down" => Some(KeyboardMotion::Down),
        "home" => Some(KeyboardMotion::Home),
        "end" => Some(KeyboardMotion::End),
        _ => None,
    }
}

fn confirm(repository: &Entity<RepositoryState>, window: &mut Window, cx: &mut App) {
    let Some(keyboard) = state_mut(cx).keyboard.take() else {
        return;
    };
    window.refresh();
    let payload = DraggedCommits {
        commits: keyboard.commits,
    };
    let plan = payload.reorder_plan(keyboard.insertion, repository.read(cx).history());
    if let Some(plan) = plan {
        repository.update(cx, |repository, cx| repository.request_reorder(plan, cx));
    }
}

pub(in crate::history) fn on_keyboard_key(
    repository: Entity<RepositoryState>,
    list: ListHandle,
) -> impl Fn(&KeyDownEvent, &mut Window, &mut App) + 'static {
    move |event, window, cx| {
        if keyboard_insertion(cx).is_none() {
            return;
        }
        let key = event.keystroke.key.as_str();
        match key {
            ESCAPE_KEY => end_keyboard_reorder(window, cx),
            ENTER_KEY => confirm(&repository, window, cx),
            _ => {
                let Some(motion) = motion_of(key) else {
                    return;
                };
                let row_count = repository.read(cx).history().commit_shas().len();
                if let Some(keyboard) = &mut state_mut(cx).keyboard {
                    keyboard.move_insertion(motion, row_count);
                    list.reveal(keyboard.insertion.min(row_count.saturating_sub(1)));
                }
                window.refresh();
            }
        }
        cx.stop_propagation();
    }
}

pub(super) fn bounds_probe() -> impl IntoElement {
    canvas(
        |bounds, _window, cx| state_mut(cx).list_bounds = Some(bounds),
        |_, (), _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

fn cancelling(tokens: &Tokens, origin: Point<Pixels>, size: gpui_kit::Size<Pixels>) -> Div {
    div()
        .absolute()
        .left(origin.x)
        .top(origin.y)
        .w(size.width)
        .h(size.height)
        .bg(tokens.overlay_background_color)
        .on_mouse_down(MouseButton::Left, |_, window, cx| {
            end_keyboard_reorder(window, cx);
        })
}

fn overlays(list: Bounds<Pixels>, viewport: gpui_kit::Size<Pixels>, tokens: &Tokens) -> [Div; 4] {
    let zero = Pixels::ZERO;
    let height = list.size.height;
    [
        cancelling(
            tokens,
            point(zero, zero),
            gpui_kit::size(viewport.width, list.top()),
        ),
        cancelling(
            tokens,
            point(zero, list.top()),
            gpui_kit::size(list.left(), height),
        ),
        cancelling(
            tokens,
            point(list.right(), list.top()),
            gpui_kit::size(viewport.width - list.right(), height),
        ),
        cancelling(
            tokens,
            point(zero, list.bottom()),
            gpui_kit::size(viewport.width, viewport.height - list.bottom()),
        ),
    ]
}

fn element_top(list: Bounds<Pixels>, row: usize, scroll_offset: Pixels) -> Pixels {
    let index = u16::try_from(row).map_or(f32::from(u16::MAX), f32::from);
    let row_top = list.top() + scroll_offset + layout::COMMIT_ROW_HEIGHT * index;
    let lowest = list.bottom() - metrics::DRAG_ELEMENT_HEIGHT;
    row_top.min(lowest).max(list.top())
}

fn key_cap(text: &'static str) -> Div {
    div().font_family(typography::MONOSPACE_FAMILY).child(text)
}

fn hint(list: Bounds<Pixels>, viewport: gpui_kit::Size<Pixels>, tokens: &Tokens) -> Div {
    let padding = metrics::KEYBOARD_HINT_SCREEN_PADDING;
    let paragraph = || {
        div()
            .flex()
            .flex_row()
            .gap(tokens.spacing_third)
            .mt(tokens.spacing_half)
    };
    div()
        .absolute()
        .left(list.left() + padding)
        .w(list.size.width - padding - padding)
        .bottom(viewport.height - list.top() + padding)
        .p(tokens.spacing)
        .bg(tokens.background_color)
        .border(tokens.base_border.width)
        .border_color(tokens.base_border.color)
        .rounded(tokens.border_radius)
        .shadow(vec![tokens.base_box_shadow.to_box_shadow()])
        .child(div().font_weight(FontWeight::BOLD).child(HINT_TITLE))
        .child(
            paragraph()
                .child("Use")
                .child(key_cap(HINT_ARROWS))
                .child("to choose a new location."),
        )
        .child(
            paragraph()
                .child("Press")
                .child(key_cap(HINT_ENTER))
                .child("to confirm."),
        )
}

pub(in crate::history) fn keyboard_layer(
    list: &ListHandle,
    window: &Window,
    cx: &App,
) -> Option<AnyElement> {
    let keyboard = keyboard_insertion(cx)?;
    let bounds = super::state(cx)?.list_bounds?;
    let tokens = Theme::tokens(cx);
    let viewport = window.viewport_size();
    let commit = keyboard.commits.first()?;
    let element = drag_element(
        &DragElement {
            commit,
            count: keyboard.commits.len(),
            mode: ElementMode::Keyboard,
            tooltip: None,
        },
        tokens,
    );
    let layer = div()
        .relative()
        .w(viewport.width)
        .h(viewport.height)
        .text_color(tokens.text_color)
        .text_size(tokens.font_size)
        .children(overlays(bounds, viewport, tokens))
        .child(
            div()
                .absolute()
                .left(bounds.right() + metrics::KEYBOARD_ELEMENT_LEFT_OFFSET)
                .top(element_top(
                    bounds,
                    keyboard.insertion,
                    list.scroll_offset(),
                ))
                .child(element),
        )
        .child(hint(bounds, viewport, tokens));
    Some(
        deferred(
            anchored()
                .position(point(Pixels::ZERO, Pixels::ZERO))
                .child(layer),
        )
        .with_priority(1)
        .into_any_element(),
    )
}
