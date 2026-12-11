use std::rc::Rc;

use desktop_kit::tokens::Tokens;
use desktop_models::{DiffHunkExpansionType, DiffSelection, DiffSelectionType};
use desktop_state::{DiffRow, DiffSyntax, LineDrag, is_line_shown_selected};
use gpui_kit::{App, Window};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum DiffColumn {
    Before,
    After,
}

impl DiffColumn {
    pub(super) const fn slot(self) -> usize {
        match self {
            Self::Before => 0,
            Self::After => 1,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct LineTarget {
    pub(super) row: usize,
    pub(super) column: DiffColumn,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum HintAnchor {
    LineNumber,
    HunkHandle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct HintTarget {
    pub(super) target: LineTarget,
    pub(super) anchor: HintAnchor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PointerZone {
    Line,
    HunkHandle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RowEvent {
    LineDown(LineTarget),
    LineMenu(LineTarget),
    HunkDown(LineTarget),
    HunkMenu(LineTarget),
    PointerMove {
        target: LineTarget,
        zone: PointerZone,
    },
    Hint {
        hint: HintTarget,
        is_open: bool,
    },
    ShowWhitespace,
    Expand {
        hunk_index: usize,
        expansion: DiffHunkExpansionType,
    },
    ExpansionMenu,
    TextMenu,
}

pub(super) type RowHandler = Rc<dyn Fn(RowEvent, &mut Window, &mut App)>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Interactivity {
    Selectable,
    Hinted,
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "the rows also render the read-only diffs of history and stashes, which the changes pane never shows"
        )
    )]
    ReadOnly,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RowPosition {
    Inner,
    Last,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct RowSelection {
    pub(super) is_line_selected: bool,
    pub(super) group: DiffSelectionType,
}

impl RowSelection {
    pub(super) fn of(row: &DiffRow, selection: &DiffSelection, drag: Option<&LineDrag>) -> Self {
        Self {
            is_line_selected: row
                .diff_line
                .is_some_and(|line| is_line_shown_selected(line, selection, drag)),
            group: row.group.map_or(DiffSelectionType::None, |group| {
                selection.is_range_selected(group.first_line, group.line_count)
            }),
        }
    }
}

pub(super) struct RowContext<'a> {
    pub(super) tokens: &'a Tokens,
    pub(super) digits: u8,
    pub(super) interactivity: Interactivity,
    pub(super) selection: &'a DiffSelection,
    pub(super) drag: Option<&'a LineDrag>,
    pub(super) hovered_group: Option<usize>,
    pub(super) hint: Option<HintTarget>,
    pub(super) handler: RowHandler,
    pub(super) index: usize,
    pub(super) position: RowPosition,
    pub(super) syntax: Option<&'a DiffSyntax>,
}

impl RowContext<'_> {
    pub(super) fn selection_of(&self, row: &DiffRow) -> RowSelection {
        match self.interactivity {
            Interactivity::Selectable | Interactivity::Hinted => {
                RowSelection::of(row, self.selection, self.drag)
            }
            Interactivity::ReadOnly => RowSelection {
                is_line_selected: false,
                group: DiffSelectionType::None,
            },
        }
    }

    pub(super) fn is_group_hovered(&self, row: &DiffRow) -> bool {
        self.drag.is_none()
            && row
                .group
                .is_some_and(|group| Some(group.first_line) == self.hovered_group)
    }

    pub(super) const fn target(&self, column: DiffColumn) -> LineTarget {
        LineTarget {
            row: self.index,
            column,
        }
    }

    pub(super) fn emit(&self) -> impl Fn(RowEvent, &mut Window, &mut App) + Clone + 'static {
        let handler = Rc::clone(&self.handler);
        move |event, window, cx| handler(event, window, cx)
    }
}
