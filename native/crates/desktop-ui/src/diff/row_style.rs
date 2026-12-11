use desktop_kit::tokens::Tokens;
use desktop_state::DiffRowKind;
use gpui_kit::Rgba;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CellKind {
    Hunk,
    Context,
    Added,
    Deleted,
    Empty,
}

impl CellKind {
    pub(super) const fn of(kind: DiffRowKind) -> Self {
        match kind {
            DiffRowKind::Hunk => Self::Hunk,
            DiffRowKind::Context => Self::Context,
            DiffRowKind::Added => Self::Added,
            DiffRowKind::Deleted => Self::Deleted,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct CellColors {
    pub(super) background: Rgba,
    pub(super) border: Rgba,
    pub(super) text: Rgba,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct ContentColors {
    pub(super) background: Rgba,
    pub(super) text: Rgba,
    pub(super) inner: Rgba,
}

pub(super) const fn gutter_colors(
    kind: CellKind,
    is_selected: bool,
    tokens: &Tokens,
) -> CellColors {
    if is_selected {
        return CellColors {
            background: tokens.diff_selected_background_color,
            border: tokens.diff_selected_border_color,
            text: tokens.diff_selected_text_color,
        };
    }
    let (background, border) = match kind {
        CellKind::Hunk => (
            tokens.diff_hunk_gutter_background_color,
            tokens.diff_hunk_gutter_background_color,
        ),
        CellKind::Context => (
            tokens.diff_gutter_background_color,
            tokens.diff_border_color,
        ),
        CellKind::Added => (
            tokens.diff_add_gutter_background_color,
            tokens.diff_add_border_color,
        ),
        CellKind::Deleted => (
            tokens.diff_delete_gutter_background_color,
            tokens.diff_delete_border_color,
        ),
        CellKind::Empty => (
            tokens.diff_empty_row_gutter_background_color,
            tokens.diff_border_color,
        ),
    };
    CellColors {
        background,
        border,
        text: tokens.diff_line_number_color,
    }
}

pub(super) const fn gutter_hover_colors(
    kind: CellKind,
    is_selected: bool,
    tokens: &Tokens,
) -> Option<CellColors> {
    if is_selected {
        return Some(CellColors {
            background: tokens.diff_hover_background_color,
            border: tokens.diff_hover_border_color,
            text: tokens.diff_hover_text_color,
        });
    }
    match kind {
        CellKind::Added => Some(CellColors {
            background: tokens.diff_add_hover_background_color,
            border: tokens.diff_add_hover_border_color,
            text: tokens.diff_add_hover_text_color,
        }),
        CellKind::Deleted => Some(CellColors {
            background: tokens.diff_delete_hover_background_color,
            border: tokens.diff_delete_hover_border_color,
            text: tokens.diff_delete_hover_text_color,
        }),
        CellKind::Hunk | CellKind::Context | CellKind::Empty => None,
    }
}

pub(super) const fn content_colors(kind: CellKind, tokens: &Tokens) -> ContentColors {
    match kind {
        CellKind::Hunk => ContentColors {
            background: tokens.diff_hunk_background_color,
            text: tokens.diff_hunk_text_color,
            inner: tokens.diff_hunk_background_color,
        },
        CellKind::Context => ContentColors {
            background: tokens.background_color,
            text: tokens.diff_text_color,
            inner: tokens.background_color,
        },
        CellKind::Added => ContentColors {
            background: tokens.diff_add_background_color,
            text: tokens.diff_add_text_color,
            inner: tokens.diff_add_inner_background_color,
        },
        CellKind::Deleted => ContentColors {
            background: tokens.diff_delete_background_color,
            text: tokens.diff_delete_text_color,
            inner: tokens.diff_delete_inner_background_color,
        },
        CellKind::Empty => ContentColors {
            background: tokens.diff_empty_row_background_color,
            text: tokens.diff_text_color,
            inner: tokens.diff_empty_row_background_color,
        },
    }
}
