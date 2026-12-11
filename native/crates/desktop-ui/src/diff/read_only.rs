use std::rc::Rc;

use desktop_kit::tokens::Tokens;
use desktop_models::{DiffSelection, InitialSelection};
use desktop_state::{DiffRow, DiffSyntax};
use gpui_kit::AnyElement;

pub(crate) use super::row_events::RowPosition;
use super::{
    row_events::{Interactivity, RowContext, RowHandler},
    rows::unified_row,
};

pub(crate) struct ReadOnlyRows<'a> {
    pub(crate) tokens: &'a Tokens,
    pub(crate) digits: u8,
    pub(crate) syntax: Option<&'a DiffSyntax>,
}

pub(crate) fn read_only_row(
    rows: &ReadOnlyRows<'_>,
    row: &DiffRow,
    index: usize,
    position: RowPosition,
) -> AnyElement {
    let selection = DiffSelection::from_initial_selection(InitialSelection::None);
    let handler: RowHandler = Rc::new(|_, _, _| {});
    let ctx = RowContext {
        tokens: rows.tokens,
        digits: rows.digits,
        interactivity: Interactivity::ReadOnly,
        selection: &selection,
        drag: None,
        hovered_group: None,
        hint: None,
        handler,
        index,
        position,
        syntax: rows.syntax,
    };
    unified_row(&ctx, row)
}
