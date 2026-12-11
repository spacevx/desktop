use desktop_kit::{
    icons::{custom, icon},
    tokens::{Tokens, diff as metrics},
};
use desktop_state::{DiffRow, DiffRowKind, SyntaxSpan};
use gpui_kit::{Div, ParentElement, Styled, div, prelude::FluentBuilder};

use super::{
    row_style::{CellKind, content_colors},
    syntax::{LineColors, highlighted_text},
};

const CONTEXT_PREFIX: &str = "\u{a0}\u{a0}\u{a0}\u{a0}\u{a0}";
const ADDED_PREFIX: &str = "\u{a0}\u{a0}+\u{a0}\u{a0}";
const DELETED_PREFIX: &str = "\u{a0}\u{a0}-\u{a0}\u{a0}";
const NO_NEWLINE_MESSAGE: &str = "\u{a0}No newline at end of file";

fn no_newline_indicator(tokens: &Tokens) -> Div {
    div()
        .flex()
        .flex_row()
        .flex_none()
        .items_center()
        .ml(metrics::NO_NEWLINE_MARGIN)
        .italic()
        .text_color(tokens.diff_alt_text_color)
        .child(
            icon(custom::NO_NEWLINE, metrics::NO_NEWLINE_ICON_HEIGHT)
                .text_color(tokens.error_color),
        )
        .child(NO_NEWLINE_MESSAGE)
}

pub(super) fn line_text(row: &DiffRow, syntax: Option<&[SyntaxSpan]>, tokens: &Tokens) -> Div {
    let colors = content_colors(CellKind::of(row.kind), tokens);
    let prefix = match row.kind {
        DiffRowKind::Hunk | DiffRowKind::Context => CONTEXT_PREFIX,
        DiffRowKind::Added => ADDED_PREFIX,
        DiffRowKind::Deleted => DELETED_PREFIX,
    };
    let line_colors = LineColors {
        text: colors.text,
        changed_background: colors.inner,
    };
    let text = highlighted_text(
        &row.content,
        syntax,
        row.changed_range.clone(),
        line_colors,
        tokens,
    );
    div()
        .flex()
        .flex_row()
        .flex_1()
        .min_w_0()
        .bg(colors.background)
        .text_color(colors.text)
        .child(div().flex_none().whitespace_nowrap().child(prefix))
        .child(div().min_w_0().child(text))
        .when(row.has_no_trailing_newline, |content| {
            content.child(no_newline_indicator(tokens))
        })
}

pub(super) fn empty_text(tokens: &Tokens) -> Div {
    let colors = content_colors(CellKind::Empty, tokens);
    div().flex_1().min_w_0().bg(colors.background)
}
