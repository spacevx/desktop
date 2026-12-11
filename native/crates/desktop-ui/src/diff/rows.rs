use desktop_kit::tokens::{Tokens, diff as metrics, typography};
use desktop_state::{DiffLayout, DiffRow, DiffRowKind};
use gpui_kit::{
    AnyElement, Div, InteractiveElement, IntoElement, MouseButton, ParentElement, Styled, div,
};

use super::{
    gutter::{CellLabels, LineCell, hunk_handle, line_number_cell},
    hunk_row::hunk_row,
    line_text::line_text,
    row_events::{DiffColumn, PointerZone, RowContext, RowEvent, RowPosition},
    row_style::CellKind,
};

pub(super) fn row_frame(tokens: &Tokens) -> Div {
    div()
        .flex()
        .flex_row()
        .w_full()
        .min_h(metrics::ROW_LINE_HEIGHT)
        .line_height(metrics::ROW_LINE_HEIGHT)
        .font_family(typography::MONOSPACE_FAMILY)
        .text_size(tokens.font_size_sm)
}

pub(super) fn tracked(ctx: &RowContext<'_>, element: Div, column: DiffColumn) -> Div {
    let emit = ctx.emit();
    let target = ctx.target(column);
    element.on_mouse_move(move |_, window, cx| {
        let zone = PointerZone::Line;
        emit(RowEvent::PointerMove { target, zone }, window, cx);
    })
}

pub(super) fn text_cell(ctx: &RowContext<'_>, row: &DiffRow) -> Div {
    let emit = ctx.emit();
    line_text(
        row,
        ctx.syntax.and_then(|syntax| syntax.row(row)),
        ctx.tokens,
    )
    .on_mouse_down(MouseButton::Right, move |_, window, cx| {
        emit(RowEvent::TextMenu, window, cx);
    })
}

pub(super) fn finished(ctx: &RowContext<'_>, line: Div) -> AnyElement {
    match ctx.position {
        RowPosition::Inner => line.into_any_element(),
        RowPosition::Last => div()
            .w_full()
            .border_b(metrics::GUTTER_BORDER_WIDTH)
            .border_color(ctx.tokens.diff_border_color)
            .child(line)
            .into_any_element(),
    }
}

pub(super) const fn column_of(kind: DiffRowKind) -> DiffColumn {
    match kind {
        DiffRowKind::Added => DiffColumn::After,
        DiffRowKind::Hunk | DiffRowKind::Context | DiffRowKind::Deleted => DiffColumn::Before,
    }
}

pub(super) fn unified_row(ctx: &RowContext<'_>, row: &DiffRow) -> AnyElement {
    let line = row_frame(ctx.tokens);
    let column = column_of(row.kind);
    let line = match row.kind {
        DiffRowKind::Hunk => line.child(hunk_row(ctx, row, DiffLayout::Unified).flex_1()),
        DiffRowKind::Context | DiffRowKind::Added | DiffRowKind::Deleted => {
            let selection = ctx.selection_of(row);
            let cell = LineCell {
                kind: CellKind::of(row.kind),
                column,
                labels: CellLabels::Both(row.old_line_label.clone(), row.new_line_label.clone()),
                diff_line: row.diff_line,
                is_selected: selection.is_line_selected,
                is_group_hovered: ctx.is_group_hovered(row),
            };
            line.children(hunk_handle(ctx, row, column, DiffLayout::Unified))
                .child(line_number_cell(ctx, &cell))
                .child(text_cell(ctx, row))
        }
    };
    finished(ctx, tracked(ctx, line, column))
}

#[cfg(test)]
mod tests {
    use desktop_models::{DiffSelection, DiffSelectionType, InitialSelection};
    use desktop_state::{ChangeGroup, DiffLayout, DiffRow, DiffRowKind, LineDrag};
    use gpui_kit::px;

    use super::super::{
        gutter::{line_gutter_width, line_number_column_width},
        row_events::{Interactivity, RowSelection},
    };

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
            hunk: None,
        }
    }

    #[test]
    fn sizes_the_gutter_from_the_digit_count() {
        let selectable = Interactivity::Selectable;
        assert_eq!(line_number_column_width(3), px(35.0));
        assert_eq!(
            line_gutter_width(3, DiffLayout::Unified, selectable),
            px(90.0)
        );
        assert_eq!(
            line_gutter_width(5, DiffLayout::Unified, selectable),
            px(130.0)
        );
        assert_eq!(
            line_gutter_width(3, DiffLayout::SideBySide, selectable),
            px(55.0)
        );
        assert_eq!(
            line_gutter_width(3, DiffLayout::SideBySide, Interactivity::ReadOnly),
            px(35.0)
        );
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
        let selected = RowSelection::of(&row(Some(4), Some(group)), &partial, None);
        assert!(selected.is_line_selected);
        assert_eq!(selected.group, DiffSelectionType::Partial);
        let excluded = RowSelection::of(&row(Some(5), Some(group)), &partial, None);
        assert!(!excluded.is_line_selected);
        let context = RowSelection::of(&row(None, None), &all, None);
        assert!(!context.is_line_selected);
        assert_eq!(context.group, DiffSelectionType::None);
    }

    #[test]
    fn shows_a_drag_over_the_stored_selection() {
        let all = DiffSelection::from_initial_selection(InitialSelection::All);
        let drag = LineDrag::start(4, true);
        let dragged = RowSelection::of(&row(Some(4), None), &all, Some(&drag));
        assert!(!dragged.is_line_selected);
        let outside = RowSelection::of(&row(Some(6), None), &all, Some(&drag));
        assert!(outside.is_line_selected);
    }
}
