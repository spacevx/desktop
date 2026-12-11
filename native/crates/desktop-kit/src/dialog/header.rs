use std::rc::Rc;

use gpui_kit::{
    Div, FontWeight, ParentElement, SharedString, Styled, Window, div, prelude::FluentBuilder,
};

use crate::{
    close_button::close_button,
    tokens::{Tokens, layout},
};

pub(super) type DialogAction = Rc<dyn Fn(&mut Window, &mut gpui_kit::App)>;

pub(super) fn header(
    title: SharedString,
    on_close: Option<DialogAction>,
    tokens: &'static Tokens,
) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .h(layout::DIALOG_HEADER_HEIGHT)
        .p(tokens.spacing_double)
        .border_b(tokens.base_border.width)
        .border_color(tokens.base_border.color)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(tokens.font_size_md)
                .font_weight(FontWeight(f32::from(tokens.font_weight_semibold)))
                .child(title),
        )
        .when_some(on_close, |header, on_close| {
            header.child(
                div()
                    .flex()
                    .flex_none()
                    .mr(-tokens.spacing)
                    .child(close_button(
                        "dialog-close",
                        "Close",
                        tokens,
                        move |_event, window, cx| on_close(window, cx),
                    )),
            )
        })
}
