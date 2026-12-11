use std::{rc::Rc, sync::Arc};

use desktop_kit::tokens::Tokens;
use desktop_models::{CommittedFileChange, Diff, DiffSelection, InitialSelection};
use desktop_state::{DiffRow, DiffSyntax, RepositoryState};
use gpui_kit::{AnyElement, Context, Entity, Task};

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

pub(crate) fn load_committed_syntax<V: 'static>(
    repository: &Entity<RepositoryState>,
    file: CommittedFileChange,
    diff: Arc<Diff>,
    apply: fn(&mut V, &Arc<Diff>, DiffSyntax) -> bool,
    cx: &mut Context<'_, V>,
) -> Task<()> {
    let work = repository.read(cx).load_committed_syntax(file, &diff, cx);
    cx.spawn(async move |this, cx| {
        let Some(syntax) = work.await else {
            return;
        };
        this.update(cx, |this, cx| {
            if apply(this, &diff, syntax) {
                cx.notify();
            }
        })
        .ok();
    })
}
