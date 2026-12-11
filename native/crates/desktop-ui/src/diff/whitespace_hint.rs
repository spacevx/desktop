use desktop_kit::{
    OkCancelButtonGroup,
    style::KitStyled,
    tokens::{Tokens, diff as metrics, typography},
};
use gpui_kit::{
    Anchor, AnyElement, App, Div, FontWeight, InteractiveElement, IntoElement, ParentElement, Role,
    StatefulInteractiveElement, Styled, Window, anchored, deferred, div,
};

use super::row_events::{HintTarget, RowEvent};

const TITLE: &str = "Show whitespace changes?";
const MESSAGE: &str = "Selecting lines is disabled when hiding whitespace changes.";
const SHOW_TEXT: &str = "Yes";
const DISMISS_TEXT: &str = "No";
const HINT_PRIORITY: usize = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum HintSide {
    Start,
    End,
}

pub(super) fn popover_title(text: &'static str, tokens: &Tokens) -> Div {
    div()
        .mb(metrics::OPTIONS_SECTION_SPACING)
        .text_size(tokens.font_size_md)
        .font_weight(FontWeight::BOLD)
        .child(text)
}

pub(super) fn popover_card(tokens: &Tokens) -> Div {
    div()
        .bordered(tokens.base_border)
        .rounded(tokens.border_radius)
        .bg(tokens.background_color)
        .text_color(tokens.text_color)
        .text_size(tokens.font_size)
        .font_family(typography::SANS_SERIF_FAMILY)
        .shadow(vec![tokens.base_box_shadow.to_box_shadow()])
        .p(tokens.spacing_double)
}

fn card(
    hint: HintTarget,
    emit: impl Fn(RowEvent, &mut Window, &mut App) + Clone + 'static,
    tokens: &Tokens,
) -> AnyElement {
    let dismiss = emit.clone();
    let cancel = emit.clone();
    let buttons = OkCancelButtonGroup::new()
        .ok_text(SHOW_TEXT)
        .cancel_text(DISMISS_TEXT)
        .on_ok(move |_, window, cx| emit(RowEvent::ShowWhitespace, window, cx))
        .on_cancel(move |_, window, cx| {
            cancel(
                RowEvent::Hint {
                    hint,
                    is_open: false,
                },
                window,
                cx,
            );
        });
    popover_card(tokens)
        .id("whitespace-hint")
        .role(Role::Dialog)
        .aria_label(TITLE)
        .occlude()
        .w(metrics::WHITESPACE_HINT_WIDTH)
        .on_mouse_down_out(move |_, window, cx| {
            dismiss(
                RowEvent::Hint {
                    hint,
                    is_open: false,
                },
                window,
                cx,
            );
        })
        .child(popover_title(TITLE, tokens))
        .child(
            div()
                .mb(metrics::POPOVER_PARAGRAPH_MARGIN)
                .text_color(tokens.text_secondary_color)
                .child(MESSAGE),
        )
        .child(buttons)
        .into_any_element()
}

pub(super) fn whitespace_hint(
    hint: HintTarget,
    side: HintSide,
    emit: impl Fn(RowEvent, &mut Window, &mut App) + Clone + 'static,
    tokens: &Tokens,
) -> AnyElement {
    let anchor = div().absolute().top_full();
    let anchor = match side {
        HintSide::Start => anchor.left_0(),
        HintSide::End => anchor.right_0(),
    };
    let corner = match side {
        HintSide::Start => Anchor::TopLeft,
        HintSide::End => Anchor::TopRight,
    };
    anchor
        .child(
            deferred(
                anchored()
                    .anchor(corner)
                    .snap_to_window()
                    .child(card(hint, emit, tokens)),
            )
            .with_priority(HINT_PRIORITY),
        )
        .into_any_element()
}
