use desktop_kit::{
    TextBox,
    icons::{icon, octicons},
    tokens::{Tokens, branches as metrics},
};
use desktop_state::{RefNameNotice, ref_name_notice, sanitized_ref_name};
use gpui_kit::{
    App, AppContext, Context, Div, Entity, ParentElement, SharedString, Styled, Window,
    base::input::InputState, div,
};

use crate::dialogs::parts::{DescriptionKind, input_description, paragraph, reference, words};

const NAME_LABEL: &str = "Name";

pub(super) fn ref_name_input<T: 'static>(
    initial: &str,
    window: &mut Window,
    cx: &mut Context<'_, T>,
) -> Entity<InputState> {
    let initial = initial.to_owned();
    cx.new(|cx| InputState::new(window, cx).default_value(initial))
}

pub(super) fn sanitized_value(input: &Entity<InputState>, cx: &App) -> String {
    sanitized_ref_name(&input.read(cx).value())
}

fn feedback(notice: RefNameNotice, tokens: &Tokens) -> Option<Div> {
    let (kind, message) = match notice {
        RefNameNotice::Valid => return None,
        RefNameNotice::Sanitized(sanitized) => (
            DescriptionKind::Warning,
            paragraph(tokens)
                .children(words("Will be created as"))
                .child(reference(sanitized, tokens))
                .child("."),
        ),
        RefNameNotice::Invalid(proposed) => (
            DescriptionKind::Error,
            paragraph(tokens)
                .child(reference(proposed, tokens))
                .children(words("is not a valid name.")),
        ),
    };
    Some(input_description(kind, tokens, message).mt(tokens.spacing))
}

pub(super) fn ref_name_box(
    id: &'static str,
    input: &Entity<InputState>,
    tokens: &Tokens,
    cx: &App,
) -> Div {
    let notice = ref_name_notice(&input.read(cx).value());
    div()
        .flex()
        .flex_col()
        .w_full()
        .child(TextBox::new(id, input).label(NAME_LABEL))
        .children(feedback(notice, tokens))
}

pub(super) fn warning_row(message: Div, tokens: &Tokens) -> Div {
    div()
        .flex()
        .flex_row()
        .text_size(tokens.font_size_sm)
        .child(
            icon(octicons::ALERT, metrics::WARNING_ICON_HEIGHT)
                .flex_none()
                .mr(tokens.spacing_half)
                .text_color(tokens.dialog_warning_color),
        )
        .child(div().flex_1().min_w_0().child(message))
}

pub(super) fn error_row(message: impl Into<SharedString>, tokens: &Tokens) -> Div {
    input_description(DescriptionKind::Error, tokens, message.into())
}
