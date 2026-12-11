use desktop_kit::Theme;
use gpui_kit::{App, Div, FontWeight, ParentElement, Styled, div};

pub(crate) fn section(title: &'static str, cx: &App) -> Div {
    let tokens = Theme::tokens(cx);
    div().flex().flex_col().gap(tokens.spacing).child(
        div()
            .text_size(tokens.font_size_md)
            .font_weight(FontWeight(f32::from(tokens.font_weight_semibold)))
            .child(title),
    )
}

pub(crate) fn row(cx: &App) -> Div {
    let tokens = Theme::tokens(cx);
    div().flex().flex_row().items_center().gap(tokens.spacing)
}
