use desktop_state::{DiffLayout, DiffRow, DiffRowKind, SplitRow};
use gpui_kit::{AnyElement, Div, ParentElement, Styled, div};

use super::{
    gutter::{CellLabels, LineCell, hunk_handle, line_number_cell},
    hunk_row::hunk_row,
    line_text::empty_text,
    row_events::{DiffColumn, Interactivity, RowContext},
    row_style::CellKind,
    rows::{finished, row_frame, text_cell, tracked},
};

fn label_of(row: &DiffRow, column: DiffColumn) -> CellLabels {
    let label = match column {
        DiffColumn::Before => row.old_line_label.clone(),
        DiffColumn::After => row.new_line_label.clone(),
    };
    CellLabels::Single(label)
}

fn column_frame(ctx: &RowContext<'_>, column: DiffColumn) -> Div {
    let frame = div().flex().flex_1().min_w_0();
    match (column, ctx.interactivity) {
        (DiffColumn::Before, Interactivity::Selectable | Interactivity::Hinted) => {
            frame.flex_row_reverse()
        }
        (DiffColumn::Before, Interactivity::ReadOnly)
        | (
            DiffColumn::After,
            Interactivity::Selectable | Interactivity::Hinted | Interactivity::ReadOnly,
        ) => frame.flex_row(),
    }
}

fn side(ctx: &RowContext<'_>, row: Option<&DiffRow>, column: DiffColumn) -> Div {
    let frame = column_frame(ctx, column);
    let cell = row.map_or(
        LineCell {
            kind: CellKind::Empty,
            column,
            labels: CellLabels::Single(None),
            diff_line: None,
            is_selected: false,
            is_group_hovered: false,
        },
        |row| LineCell {
            kind: CellKind::of(row.kind),
            column,
            labels: label_of(row, column),
            diff_line: row.diff_line,
            is_selected: ctx.selection_of(row).is_line_selected,
            is_group_hovered: ctx.is_group_hovered(row),
        },
    );
    let text = row.map_or_else(|| empty_text(ctx.tokens), |row| text_cell(ctx, row));
    tracked(
        ctx,
        frame.child(line_number_cell(ctx, &cell)).child(text),
        column,
    )
}

pub(super) fn split_row(ctx: &RowContext<'_>, split: SplitRow, rows: &[DiffRow]) -> AnyElement {
    let before = split.before.and_then(|index| rows.get(index));
    let after = split.after.and_then(|index| rows.get(index));
    let line = row_frame(ctx.tokens);
    if let Some(row) = before.filter(|row| row.kind == DiffRowKind::Hunk) {
        let hunk = hunk_row(ctx, row, DiffLayout::SideBySide).flex_1();
        return finished(ctx, tracked(ctx, line.child(hunk), DiffColumn::Before));
    }
    let handle = match (before, after) {
        (Some(row), _) => hunk_handle(ctx, row, DiffColumn::Before, DiffLayout::SideBySide),
        (None, Some(row)) => hunk_handle(ctx, row, DiffColumn::After, DiffLayout::SideBySide),
        (None, None) => None,
    };
    let line = line
        .child(side(ctx, before, DiffColumn::Before))
        .children(handle)
        .child(side(ctx, after, DiffColumn::After));
    finished(ctx, line)
}
