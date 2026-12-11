use desktop_kit::{
    TooltipDirection, TooltipExt,
    icons::{icon, octicons},
    tokens::{
        Tokens,
        hooks::{COMMIT_PROGRESS_BUTTON_WIDTH, COMMIT_PROGRESS_ICON_HEIGHT},
    },
};
use gpui_kit::{
    App, ClickEvent, InteractiveElement, IntoElement, ParentElement, Role, SharedString,
    StatefulInteractiveElement, Styled, Window, div,
};

const SHOW_PROGRESS_LABEL: &str = "Show commit progress";

fn description(text: SharedString, tokens: &Tokens) -> impl IntoElement {
    let border = tokens.base_border.width;
    div()
        .flex_1()
        .min_w_0()
        .truncate()
        .py(tokens.spacing_half)
        .px(tokens.spacing)
        .border_t(border)
        .border_b(border)
        .border_l(border)
        .border_color(tokens.secondary_button_border_color)
        .rounded_l(tokens.button_border_radius)
        .child(text)
}

fn show_button(
    on_show: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    tokens: &Tokens,
) -> impl IntoElement {
    div()
        .id("show-commit-progress")
        .role(Role::Button)
        .aria_label(SHOW_PROGRESS_LABEL)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .self_stretch()
        .w(COMMIT_PROGRESS_BUTTON_WIDTH)
        .px(tokens.spacing_half)
        .bg(tokens.secondary_button_background)
        .text_color(tokens.secondary_button_text_color)
        .border(tokens.base_border.width)
        .border_color(tokens.secondary_button_border_color)
        .rounded_r(tokens.button_border_radius)
        .hover(|style| style.bg(tokens.secondary_button_hover_background))
        .on_click(on_show)
        .child(
            icon(octicons::TERMINAL, COMMIT_PROGRESS_ICON_HEIGHT)
                .text_color(tokens.secondary_button_text_color),
        )
        .with_tooltip(SHOW_PROGRESS_LABEL, TooltipDirection::North)
}

pub(super) fn commit_progress(
    text: SharedString,
    on_show: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    tokens: &'static Tokens,
) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .mt(tokens.spacing_half)
        .child(description(text, tokens))
        .child(show_button(on_show, tokens))
}
