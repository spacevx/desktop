use std::rc::Rc;

use gpui_kit::{
    AnyElement, Div, FocusHandle, FontWeight, IntoElement, ParentElement, SharedString, Styled,
    Window, div, prelude::FluentBuilder,
};

use crate::{
    close_button::close_button,
    tokens::{Tokens, layout},
};

pub(super) type DialogAction = Rc<dyn Fn(&mut Window, &mut gpui_kit::App)>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HeaderSeparator {
    #[default]
    Border,
    None,
}

pub(super) struct HeaderTitle {
    pub(super) text: SharedString,
    pub(super) content: Option<AnyElement>,
    pub(super) separator: HeaderSeparator,
    pub(super) close_focus: Option<FocusHandle>,
}

pub(super) fn header(
    title: HeaderTitle,
    on_close: Option<DialogAction>,
    tokens: &'static Tokens,
) -> Div {
    let content = title
        .content
        .unwrap_or_else(|| title.text.into_any_element());
    div()
        .flex()
        .flex_none()
        .items_center()
        .h(layout::DIALOG_HEADER_HEIGHT)
        .p(tokens.spacing_double)
        .when(title.separator == HeaderSeparator::Border, |header| {
            header
                .border_b(tokens.base_border.width)
                .border_color(tokens.base_border.color)
        })
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(tokens.font_size_md)
                .font_weight(FontWeight(f32::from(tokens.font_weight_semibold)))
                .child(content),
        )
        .when_some(on_close, |header, on_close| {
            header.child(
                div().flex().flex_none().mr(-tokens.spacing).child(
                    close_button(
                        "dialog-close",
                        "Close",
                        tokens,
                        move |_event, window, cx| on_close(window, cx),
                    )
                    .when_some(title.close_focus, |button, focus| {
                        button.track_focus(&focus)
                    }),
                ),
            )
        })
}
