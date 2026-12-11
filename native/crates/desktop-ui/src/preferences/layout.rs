use desktop_kit::{
    CheckboxValue,
    tokens::{Tokens, preferences as metrics},
};
use gpui_kit::{Div, FontWeight, ParentElement, SharedString, Styled, div};

pub(super) const fn checkbox_value(is_on: bool) -> CheckboxValue {
    if is_on {
        CheckboxValue::On
    } else {
        CheckboxValue::Off
    }
}

pub(super) fn tab_content(tokens: &Tokens) -> Div {
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .min_h(metrics::TAB_HEIGHT)
        .p(tokens.spacing_double)
}

pub(super) fn heading(text: impl Into<SharedString>, tokens: &Tokens) -> Div {
    div()
        .mb(tokens.spacing)
        .text_size(tokens.font_size_md)
        .font_weight(FontWeight(f32::from(tokens.font_weight_semibold)))
        .child(text.into())
}

pub(super) fn section(tokens: &Tokens) -> Div {
    div()
        .flex()
        .flex_col()
        .items_start()
        .gap(tokens.spacing_half)
        .mb(tokens.spacing)
}

pub(super) fn description(tokens: &Tokens) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(tokens.spacing)
        .text_size(tokens.font_size_sm)
        .text_color(tokens.text_secondary_color)
}

pub(super) fn text(content: &'static str) -> Div {
    div().child(SharedString::new_static(content))
}
