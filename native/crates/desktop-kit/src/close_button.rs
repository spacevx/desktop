use gpui_kit::{
    App, ClickEvent, ElementId, InteractiveElement, ParentElement, SharedString, Styled, Window,
    base,
};

use crate::{
    icons::{icon, octicons},
    style::{KitStyled, RingOffset},
    tokens::{Tokens, form, layout},
};

const HOVER_GROUP: &str = "close-button";

pub(crate) fn close_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    tokens: &'static Tokens,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> base::Button {
    base::Button::new(id)
        .accessibility_label(label)
        .group(HOVER_GROUP)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(layout::CLOSE_BUTTON_SIZE)
        .focus_visible(|style| {
            style.focus_ring(
                tokens,
                RingOffset::Outside(form::CONTROL_FOCUS_RING_OFFSET),
                tokens.background_color,
            )
        })
        .on_click(on_click)
        .child(
            icon(octicons::X, layout::CLOSE_ICON_HEIGHT)
                .text_color(tokens.text_secondary_color)
                .group_hover(HOVER_GROUP, |style| style.text_color(tokens.text_color)),
        )
}
