use desktop_kit::{
    icons::{custom, icon},
    tokens::{Tokens, diff as metrics, typography},
};
use desktop_models::{DiffSelection, DiffSelectionType};
use desktop_state::{DiffRow, DiffRowKind, SyntaxSpan};
use gpui_kit::{
    AnyElement, Div, IntoElement, ParentElement, Pixels, Rgba, SharedString, Styled, div,
    prelude::FluentBuilder,
};

use super::syntax::{LineColors, highlighted_text};

const CONTEXT_PREFIX: &str = "\u{a0}\u{a0}\u{a0}\u{a0}\u{a0}";
const ADDED_PREFIX: &str = "\u{a0}\u{a0}+\u{a0}\u{a0}";
const DELETED_PREFIX: &str = "\u{a0}\u{a0}-\u{a0}\u{a0}";
const NO_NEWLINE_MESSAGE: &str = "\u{a0}No newline at end of file";
const NUMBER_COLUMN_COUNT: f32 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RowPosition {
    Inner,
    Last,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct ShownRow<'a> {
    pub(super) row: &'a DiffRow,
    pub(super) syntax: Option<&'a [SyntaxSpan]>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct RowSelection {
    is_line_selected: bool,
    group: DiffSelectionType,
}

impl RowSelection {
    pub(super) fn of(row: &DiffRow, selection: &DiffSelection) -> Self {
        Self {
            is_line_selected: row
                .diff_line
                .is_some_and(|line| selection.is_selected(line)),
            group: row.group.map_or(DiffSelectionType::None, |group| {
                selection.is_range_selected(group.first_line, group.line_count)
            }),
        }
    }
}

struct GutterColors {
    background: Rgba,
    border: Rgba,
    text: Rgba,
}

struct ContentColors {
    background: Rgba,
    text: Rgba,
    inner: Rgba,
}

fn gutter_colors(kind: DiffRowKind, selection: RowSelection, tokens: &Tokens) -> GutterColors {
    if selection.is_line_selected {
        return GutterColors {
            background: tokens.diff_selected_background_color,
            border: tokens.diff_selected_border_color,
            text: tokens.diff_selected_text_color,
        };
    }
    let (background, border) = match kind {
        DiffRowKind::Hunk => (
            tokens.diff_hunk_gutter_background_color,
            tokens.diff_hunk_gutter_background_color,
        ),
        DiffRowKind::Context => (
            tokens.diff_gutter_background_color,
            tokens.diff_border_color,
        ),
        DiffRowKind::Added => (
            tokens.diff_add_gutter_background_color,
            tokens.diff_add_border_color,
        ),
        DiffRowKind::Deleted => (
            tokens.diff_delete_gutter_background_color,
            tokens.diff_delete_border_color,
        ),
    };
    GutterColors {
        background,
        border,
        text: tokens.diff_line_number_color,
    }
}

const fn content_colors(kind: DiffRowKind, tokens: &Tokens) -> ContentColors {
    match kind {
        DiffRowKind::Hunk => ContentColors {
            background: tokens.diff_hunk_background_color,
            text: tokens.diff_hunk_text_color,
            inner: tokens.diff_hunk_background_color,
        },
        DiffRowKind::Context => ContentColors {
            background: tokens.background_color,
            text: tokens.diff_text_color,
            inner: tokens.background_color,
        },
        DiffRowKind::Added => ContentColors {
            background: tokens.diff_add_background_color,
            text: tokens.diff_add_text_color,
            inner: tokens.diff_add_inner_background_color,
        },
        DiffRowKind::Deleted => ContentColors {
            background: tokens.diff_delete_background_color,
            text: tokens.diff_delete_text_color,
            inner: tokens.diff_delete_inner_background_color,
        },
    }
}

pub(super) fn line_number_column_width(digits: u8) -> Pixels {
    metrics::LINE_NUMBER_DIGIT_WIDTH * f32::from(digits) + metrics::LINE_NUMBER_EXTRA_WIDTH
}

fn line_gutter_width(digits: u8) -> Pixels {
    line_number_column_width(digits) * NUMBER_COLUMN_COUNT + metrics::LINE_NUMBER_CHECK_WIDTH
}

fn hunk_handle(row: &DiffRow, selection: RowSelection, tokens: &Tokens) -> Div {
    let strip = div()
        .flex()
        .flex_none()
        .justify_center()
        .w(metrics::HUNK_HANDLE_WIDTH);
    let Some(group) = row.group else {
        return strip.bg(tokens.diff_border_color);
    };
    let (background, symbol) = match selection.group {
        DiffSelectionType::All => (tokens.diff_selected_border_color, Some(custom::DIFF_CHECK)),
        DiffSelectionType::Partial => (tokens.diff_selected_border_color, Some(custom::DIFF_DASH)),
        DiffSelectionType::None => (tokens.diff_empty_hunk_handle, None),
    };
    let symbol = symbol.filter(|_| group.is_first_row && group.line_count > 1);
    strip.bg(background).when_some(symbol, |strip, symbol| {
        strip.pt(metrics::HUNK_HANDLE_ICON_OFFSET).child(
            icon(symbol, metrics::CHECK_ICON_HEIGHT).text_color(metrics::HUNK_HANDLE_ICON_COLOR),
        )
    })
}

fn line_number(label: Option<&SharedString>, tokens: &Tokens) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .px(tokens.spacing_half)
        .overflow_hidden()
        .text_right()
        .children(label.cloned())
}

fn line_numbers(row: &DiffRow, selection: RowSelection, digits: u8, tokens: &Tokens) -> Div {
    let colors = gutter_colors(row.kind, selection, tokens);
    let check = div()
        .flex()
        .flex_none()
        .justify_center()
        .w(metrics::LINE_NUMBER_CHECK_WIDTH)
        .pt(metrics::LINE_NUMBER_CHECK_OFFSET)
        .when(selection.is_line_selected, |check| {
            check
                .child(icon(custom::DIFF_CHECK, metrics::CHECK_ICON_HEIGHT).text_color(colors.text))
        });
    div()
        .flex()
        .flex_row()
        .flex_none()
        .w(line_gutter_width(digits) + metrics::GUTTER_BORDER_WIDTH)
        .border_r(metrics::GUTTER_BORDER_WIDTH)
        .border_color(colors.border)
        .bg(colors.background)
        .text_color(colors.text)
        .child(check)
        .child(
            line_number(row.old_line_label.as_ref(), tokens)
                .border_r(metrics::GUTTER_BORDER_WIDTH)
                .border_color(colors.border),
        )
        .child(line_number(row.new_line_label.as_ref(), tokens))
}

fn hunk_gutter(digits: u8, tokens: &Tokens) -> Div {
    let width =
        metrics::HUNK_HANDLE_WIDTH + line_gutter_width(digits) + metrics::GUTTER_BORDER_WIDTH;
    div()
        .flex_none()
        .w(width)
        .border_r(metrics::GUTTER_BORDER_WIDTH)
        .border_color(tokens.diff_hunk_gutter_background_color)
        .bg(tokens.diff_hunk_gutter_background_color)
}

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

fn content(shown: ShownRow<'_>, tokens: &Tokens) -> Div {
    let ShownRow { row, syntax } = shown;
    let colors = content_colors(row.kind, tokens);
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

pub(super) fn diff_row(
    shown: ShownRow<'_>,
    selection: RowSelection,
    position: RowPosition,
    digits: u8,
    tokens: &Tokens,
) -> AnyElement {
    let line = div()
        .flex()
        .flex_row()
        .w_full()
        .min_h(metrics::ROW_LINE_HEIGHT)
        .line_height(metrics::ROW_LINE_HEIGHT)
        .font_family(typography::MONOSPACE_FAMILY)
        .text_size(tokens.font_size_sm);
    let row = shown.row;
    let line = match row.kind {
        DiffRowKind::Hunk => line.child(hunk_gutter(digits, tokens)),
        DiffRowKind::Context | DiffRowKind::Added | DiffRowKind::Deleted => line
            .child(hunk_handle(row, selection, tokens))
            .child(line_numbers(row, selection, digits, tokens)),
    };
    let line = line.child(content(shown, tokens));
    match position {
        RowPosition::Inner => line.into_any_element(),
        RowPosition::Last => div()
            .w_full()
            .border_b(metrics::GUTTER_BORDER_WIDTH)
            .border_color(tokens.diff_border_color)
            .child(line)
            .into_any_element(),
    }
}

#[cfg(test)]
mod tests {
    use desktop_models::{DiffSelection, DiffSelectionType, InitialSelection};
    use desktop_state::{ChangeGroup, DiffRow, DiffRowKind};
    use gpui_kit::px;

    use super::{RowSelection, line_gutter_width, line_number_column_width};

    fn row(diff_line: Option<usize>, group: Option<ChangeGroup>) -> DiffRow {
        DiffRow {
            kind: DiffRowKind::Added,
            content: "text".into(),
            old_line_number: None,
            new_line_number: Some(1),
            old_line_label: None,
            new_line_label: Some("1".into()),
            diff_line,
            group,
            changed_range: None,
            has_no_trailing_newline: false,
        }
    }

    #[test]
    fn sizes_the_gutter_from_the_digit_count() {
        assert_eq!(line_number_column_width(3), px(35.0));
        assert_eq!(line_gutter_width(3), px(90.0));
        assert_eq!(line_gutter_width(5), px(130.0));
    }

    #[test]
    fn reads_the_selection_of_a_line_and_of_its_group() {
        let group = ChangeGroup {
            first_line: 4,
            line_count: 2,
            is_first_row: true,
        };
        let all = DiffSelection::from_initial_selection(InitialSelection::All);
        let partial = all.with_line_selection(5, false);
        let selected = RowSelection::of(&row(Some(4), Some(group)), &partial);
        assert!(selected.is_line_selected);
        assert_eq!(selected.group, DiffSelectionType::Partial);
        let excluded = RowSelection::of(&row(Some(5), Some(group)), &partial);
        assert!(!excluded.is_line_selected);
        let context = RowSelection::of(&row(None, None), &all);
        assert!(!context.is_line_selected);
        assert_eq!(context.group, DiffSelectionType::None);
    }
}
