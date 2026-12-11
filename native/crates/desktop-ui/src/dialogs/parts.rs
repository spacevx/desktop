use std::path::PathBuf;

use desktop_kit::{
    Availability,
    icons::{icon, octicons},
    tokens::{Tokens, dialogs as metrics, typography},
};
use gpui_kit::{
    App, Div, IntoElement, ParentElement, PathPromptOptions, SharedString, Styled, div,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DescriptionKind {
    Warning,
    Error,
}

pub(crate) const fn enabled_when(is_enabled: bool) -> Availability {
    if is_enabled {
        Availability::Enabled
    } else {
        Availability::Disabled
    }
}

pub(crate) fn row(tokens: &Tokens) -> Div {
    div().flex().flex_row().items_end().gap(tokens.spacing)
}

pub(crate) fn paragraph(tokens: &Tokens) -> Div {
    div()
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap_x(tokens.spacing_third)
}

pub(crate) fn words(text: &'static str) -> impl Iterator<Item = SharedString> {
    text.split_whitespace().map(SharedString::new_static)
}

pub(crate) fn reference(text: impl Into<SharedString>, tokens: &Tokens) -> Div {
    div()
        .min_w_0()
        .px(tokens.path_segment_padding)
        .rounded(tokens.border_radius)
        .bg(tokens.path_segment_background)
        .font_family(typography::MONOSPACE_FAMILY)
        .child(text.into())
}

pub(crate) fn input_description(
    kind: DescriptionKind,
    tokens: &Tokens,
    content: impl IntoElement,
) -> Div {
    let (symbol, icon_color, text_color) = match kind {
        DescriptionKind::Warning => (
            octicons::ALERT,
            tokens.input_warning_text_color,
            tokens.text_secondary_color,
        ),
        DescriptionKind::Error => (
            octicons::STOP,
            tokens.input_error_text_color,
            tokens.input_error_text_color,
        ),
    };
    div()
        .flex()
        .flex_row()
        .text_size(tokens.font_size_sm)
        .text_color(text_color)
        .child(
            icon(symbol, metrics::DESCRIPTION_ICON_HEIGHT)
                .mr(tokens.spacing_half)
                .text_color(icon_color),
        )
        .child(div().flex().flex_col().flex_1().min_w_0().child(content))
}

pub(crate) fn dialog_error(message: impl Into<SharedString>, tokens: &Tokens) -> Div {
    dialog_error_content(message.into(), tokens)
}

pub(crate) fn dialog_error_content(content: impl IntoElement, tokens: &Tokens) -> Div {
    div()
        .flex()
        .flex_row()
        .items_center()
        .p(tokens.spacing)
        .text_color(tokens.form_error_text_color)
        .bg(tokens.form_error_background)
        .border_t(metrics::BANNER_BORDER_WIDTH)
        .border_b(metrics::BANNER_BORDER_WIDTH)
        .border_color(tokens.form_error_border_color)
        .child(
            icon(octicons::STOP, metrics::BANNER_ICON_HEIGHT)
                .mr(tokens.spacing)
                .text_color(tokens.form_error_text_color),
        )
        .child(div().flex_1().min_w_0().child(content))
}

pub(crate) fn choose_directory(cx: &App) -> impl Future<Output = Option<PathBuf>> + use<> {
    let chosen = cx.prompt_for_paths(PathPromptOptions {
        files: false,
        directories: true,
        multiple: false,
        prompt: None,
    });
    async move { chosen.await.ok()?.ok()??.into_iter().next() }
}
