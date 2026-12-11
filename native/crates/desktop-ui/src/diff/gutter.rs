use desktop_kit::{
    icons::{custom, icon},
    tokens::{Tokens, diff as metrics},
};
use desktop_models::DiffSelectionType;
use desktop_state::{DiffLayout, DiffRow};
use gpui_kit::{
    AnyElement, Div, InteractiveElement, IntoElement, MouseButton, ParentElement, Pixels, Role,
    SharedString, Stateful, StatefulInteractiveElement, Styled, Toggled, div,
    prelude::FluentBuilder,
};

use super::{
    row_events::{
        DiffColumn, HintAnchor, HintTarget, Interactivity, PointerZone, RowContext, RowEvent,
    },
    row_style::{CellColors, CellKind, gutter_colors, gutter_hover_colors},
    whitespace_hint::{HintSide, whitespace_hint},
};

const HUNK_HANDLE_LABEL: &str = "Change group";
const ELEMENT_SLOTS: usize = 3;
const HUNK_SLOT: usize = 2;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum CellLabels {
    Both(Option<SharedString>, Option<SharedString>),
    Single(Option<SharedString>),
}

impl CellLabels {
    const fn layout(&self) -> DiffLayout {
        match self {
            Self::Both(..) => DiffLayout::Unified,
            Self::Single(_) => DiffLayout::SideBySide,
        }
    }

    fn accessible_name(&self) -> SharedString {
        let label = match self {
            Self::Both(old, new) => new.as_ref().or(old.as_ref()),
            Self::Single(label) => label.as_ref(),
        };
        label.map_or_else(SharedString::default, |label| {
            format!("Line {label}").into()
        })
    }
}

pub(super) struct LineCell {
    pub(super) kind: CellKind,
    pub(super) column: DiffColumn,
    pub(super) labels: CellLabels,
    pub(super) diff_line: Option<usize>,
    pub(super) is_selected: bool,
    pub(super) is_group_hovered: bool,
}

pub(super) fn line_number_column_width(digits: u8) -> Pixels {
    metrics::LINE_NUMBER_DIGIT_WIDTH * f32::from(digits) + metrics::LINE_NUMBER_EXTRA_WIDTH
}

const fn check_width(interactivity: Interactivity) -> Pixels {
    match interactivity {
        Interactivity::Selectable | Interactivity::Hinted => metrics::LINE_NUMBER_CHECK_WIDTH,
        Interactivity::ReadOnly => Pixels::ZERO,
    }
}

pub(super) fn line_gutter_width(
    digits: u8,
    layout: DiffLayout,
    interactivity: Interactivity,
) -> Pixels {
    let columns = match layout {
        DiffLayout::Unified => 2.0,
        DiffLayout::SideBySide => 1.0,
    };
    line_number_column_width(digits) * columns + check_width(interactivity)
}

const fn toggled(is_selected: bool) -> Toggled {
    if is_selected {
        Toggled::True
    } else {
        Toggled::False
    }
}

const fn group_toggled(selection: DiffSelectionType) -> Toggled {
    match selection {
        DiffSelectionType::All => Toggled::True,
        DiffSelectionType::Partial => Toggled::Mixed,
        DiffSelectionType::None => Toggled::False,
    }
}

const fn hint_side(layout: DiffLayout, column: DiffColumn) -> HintSide {
    match (layout, column) {
        (DiffLayout::SideBySide, DiffColumn::Before) => HintSide::End,
        (DiffLayout::Unified, DiffColumn::Before | DiffColumn::After)
        | (DiffLayout::SideBySide, DiffColumn::After) => HintSide::Start,
    }
}

fn number(label: Option<SharedString>, tokens: &Tokens) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .px(tokens.spacing_half)
        .overflow_hidden()
        .text_right()
        .children(label)
}

fn with_hint(
    ctx: &RowContext<'_>,
    hint: HintTarget,
    layout: DiffLayout,
    element: Stateful<Div>,
) -> Stateful<Div> {
    let emit = ctx.emit();
    let side = hint_side(layout, hint.target.column);
    let card =
        (ctx.hint == Some(hint)).then(|| whitespace_hint(hint, side, ctx.emit(), ctx.tokens));
    element
        .relative()
        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
            let is_open = true;
            emit(RowEvent::Hint { hint, is_open }, window, cx);
        })
        .children(card)
}

fn check_column(ctx: &RowContext<'_>, cell: &LineCell, colors: CellColors) -> Option<Div> {
    match ctx.interactivity {
        Interactivity::Selectable | Interactivity::Hinted => Some(
            div()
                .flex()
                .flex_none()
                .justify_center()
                .w(metrics::LINE_NUMBER_CHECK_WIDTH)
                .pt(metrics::LINE_NUMBER_CHECK_OFFSET)
                .when(cell.is_selected, |check| {
                    check.child(
                        icon(custom::DIFF_CHECK, metrics::CHECK_ICON_HEIGHT)
                            .text_color(colors.text),
                    )
                }),
        ),
        Interactivity::ReadOnly => None,
    }
}

fn number_columns(labels: &CellLabels, colors: CellColors, tokens: &Tokens) -> Vec<Div> {
    match labels {
        CellLabels::Both(old, new) => vec![
            number(old.clone(), tokens)
                .border_r(metrics::GUTTER_BORDER_WIDTH)
                .border_color(colors.border),
            number(new.clone(), tokens),
        ],
        CellLabels::Single(label) => vec![number(label.clone(), tokens)],
    }
}

fn interactive(
    ctx: &RowContext<'_>,
    cell: &LineCell,
    hover: Option<CellColors>,
    element: Stateful<Div>,
) -> AnyElement {
    let target = ctx.target(cell.column);
    let emit = ctx.emit();
    let menu = ctx.emit();
    let element = element
        .role(Role::CheckBox)
        .aria_label(cell.labels.accessible_name())
        .aria_toggled(toggled(cell.is_selected))
        .cursor_pointer()
        .when_some(hover, |element, hover| {
            element.hover(move |style| {
                style
                    .bg(hover.background)
                    .text_color(hover.text)
                    .border_color(hover.border)
            })
        })
        .on_mouse_down(MouseButton::Right, move |_, window, cx| {
            menu(RowEvent::LineMenu(target), window, cx);
        });
    match ctx.interactivity {
        Interactivity::Selectable => element
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                emit(RowEvent::LineDown(target), window, cx);
            })
            .into_any_element(),
        Interactivity::Hinted => {
            let anchor = HintAnchor::LineNumber;
            let layout = cell.labels.layout();
            with_hint(ctx, HintTarget { target, anchor }, layout, element).into_any_element()
        }
        Interactivity::ReadOnly => element.into_any_element(),
    }
}

pub(super) fn line_number_cell(ctx: &RowContext<'_>, cell: &LineCell) -> AnyElement {
    let tokens = ctx.tokens;
    let hover = gutter_hover_colors(cell.kind, cell.is_selected, tokens);
    let base = gutter_colors(cell.kind, cell.is_selected, tokens);
    let colors = hover.filter(|_| cell.is_group_hovered).unwrap_or(base);
    let layout = cell.labels.layout();
    let width = line_gutter_width(ctx.digits, layout, ctx.interactivity);
    let element = div()
        .id((
            "diff-line-number",
            ctx.index * ELEMENT_SLOTS + cell.column.slot(),
        ))
        .flex()
        .flex_row()
        .flex_none()
        .bg(colors.background)
        .text_color(colors.text)
        .border_color(colors.border)
        .children(check_column(ctx, cell, colors))
        .children(number_columns(&cell.labels, colors, tokens));
    let element = match layout {
        DiffLayout::Unified => element
            .w(width + metrics::GUTTER_BORDER_WIDTH)
            .border_r(metrics::GUTTER_BORDER_WIDTH),
        DiffLayout::SideBySide => element.w(width),
    };
    match cell.diff_line {
        Some(_) => interactive(ctx, cell, hover, element),
        None => element.into_any_element(),
    }
}

fn handle_decoration(
    ctx: &RowContext<'_>,
    row: &DiffRow,
    strip: Stateful<Div>,
) -> Option<Stateful<Div>> {
    let tokens = ctx.tokens;
    let group = row.group?;
    let selection = ctx.selection_of(row);
    let (background, symbol) = match selection.group {
        DiffSelectionType::All => (tokens.diff_selected_border_color, Some(custom::DIFF_CHECK)),
        DiffSelectionType::Partial => (tokens.diff_selected_border_color, Some(custom::DIFF_DASH)),
        DiffSelectionType::None => (tokens.diff_empty_hunk_handle, None),
    };
    let symbol = symbol.filter(|_| group.is_first_row && group.line_count > 1);
    Some(
        strip
            .role(Role::CheckBox)
            .aria_label(HUNK_HANDLE_LABEL)
            .aria_toggled(group_toggled(selection.group))
            .cursor_pointer()
            .bg(background)
            .when_some(symbol, |strip, symbol| {
                strip.pt(metrics::HUNK_HANDLE_ICON_OFFSET).child(
                    icon(symbol, metrics::CHECK_ICON_HEIGHT)
                        .text_color(metrics::HUNK_HANDLE_ICON_COLOR),
                )
            }),
    )
}

pub(super) fn hunk_handle(
    ctx: &RowContext<'_>,
    row: &DiffRow,
    column: DiffColumn,
    layout: DiffLayout,
) -> Option<AnyElement> {
    match ctx.interactivity {
        Interactivity::Selectable | Interactivity::Hinted => {}
        Interactivity::ReadOnly => return None,
    }
    let strip = div()
        .id(("diff-hunk-handle", ctx.index * ELEMENT_SLOTS + HUNK_SLOT))
        .flex()
        .flex_none()
        .justify_center()
        .w(metrics::HUNK_HANDLE_WIDTH);
    let Some(strip) = handle_decoration(ctx, row, strip) else {
        let strip = div().flex_none().w(metrics::HUNK_HANDLE_WIDTH);
        return Some(strip.bg(ctx.tokens.diff_border_color).into_any_element());
    };
    let target = ctx.target(column);
    let (emit, pointer, menu) = (ctx.emit(), ctx.emit(), ctx.emit());
    let strip = strip
        .on_mouse_move(move |_, window, cx| {
            let zone = PointerZone::HunkHandle;
            pointer(RowEvent::PointerMove { target, zone }, window, cx);
            cx.stop_propagation();
        })
        .on_mouse_down(MouseButton::Right, move |_, window, cx| {
            menu(RowEvent::HunkMenu(target), window, cx);
        });
    let strip = match ctx.interactivity {
        Interactivity::Selectable => {
            strip.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                emit(RowEvent::HunkDown(target), window, cx);
            })
        }
        Interactivity::Hinted => {
            let anchor = HintAnchor::HunkHandle;
            with_hint(ctx, HintTarget { target, anchor }, layout, strip)
        }
        Interactivity::ReadOnly => strip,
    };
    Some(strip.into_any_element())
}
