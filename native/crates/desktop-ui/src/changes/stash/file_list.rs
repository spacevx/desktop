use std::{cell::Cell, rc::Rc};

use desktop_kit::{
    List, ListHandle, RowContext, Theme, TooltipDirection, TooltipExt,
    icons::icon,
    tokens::{Tokens, changes as layout},
};
use desktop_models::CommittedFileChange;
use desktop_state::{RepositoryState, normalize_path};
use gpui_kit::{
    AnyElement, App, Entity, InteractiveElement, IntoElement, MouseButton, ParentElement, Pixels,
    Rgba, SharedString, Styled, Window, base::ElementExt, div,
};

use super::super::{path_label::PathLabel, status_badge::StatusBadge};
use crate::integrations::editor_on_double_click;

const LIST_LABEL: &str = "Stashed files";
const HORIZONTAL_PADDING_COUNT: f32 = 2.0;

struct StashedRow {
    path: String,
    old_path: Option<String>,
    badge: StatusBadge,
}

fn read_row(repository: &RepositoryState, index: usize) -> Option<StashedRow> {
    let file = repository.stash().loaded_files().get(index)?;
    Some(StashedRow {
        path: file.path.clone(),
        old_path: file.status.old_path().map(str::to_owned),
        badge: StatusBadge::of(&file.status),
    })
}

const fn colors(context: RowContext, badge: StatusBadge, tokens: &Tokens) -> (Rgba, Rgba, Rgba) {
    match (context.is_selected, context.is_list_focused) {
        (false, _) => (
            tokens.text_secondary_color,
            tokens.text_color,
            badge.color(tokens),
        ),
        (true, false) => (
            tokens.box_selected_text_color,
            tokens.box_selected_text_color,
            badge.color(tokens),
        ),
        (true, true) => (
            tokens.box_selected_active_text_color,
            tokens.box_selected_active_text_color,
            tokens.box_selected_active_text_color,
        ),
    }
}

fn path_width(list_width: Pixels, tokens: &Tokens) -> Pixels {
    list_width
        - tokens.spacing * HORIZONTAL_PADDING_COUNT
        - tokens.spacing_half
        - layout::STATUS_ICON_WIDTH
}

fn stashed_row(
    repository: &Entity<RepositoryState>,
    width: Pixels,
    context: RowContext,
    window: &Window,
    cx: &App,
) -> AnyElement {
    let tokens = Theme::tokens(cx);
    let Some(row) = read_row(repository.read(cx), context.index) else {
        return div().into_any_element();
    };
    let (directory_color, text_color, status_color) = colors(context, row.badge, tokens);
    let label = PathLabel {
        path: &row.path,
        old_path: row.old_path.as_deref(),
        available_width: path_width(width, tokens),
        directory_color,
        text_color,
        matches: &[],
    };
    div()
        .flex()
        .flex_row()
        .items_center()
        .size_full()
        .min_w_0()
        .px(tokens.spacing)
        .border_b(tokens.base_border.width)
        .border_color(tokens.base_border.color)
        .on_mouse_down(
            MouseButton::Left,
            editor_on_double_click(repository.clone(), row.path.clone()),
        )
        .child(label.render(tokens, window))
        .child(
            div()
                .id(("stashed-file-status", context.index))
                .flex()
                .flex_none()
                .child(icon(row.badge.icon(), layout::STATUS_ICON_HEIGHT).text_color(status_color))
                .with_tooltip(row.badge.label(), TooltipDirection::South),
        )
        .into_any_element()
}

pub(super) fn stashed_file_list(
    repository: &Entity<RepositoryState>,
    handle: &ListHandle,
    width: &Rc<Cell<Pixels>>,
    cx: &App,
) -> impl IntoElement + use<> {
    let state = repository.read(cx);
    let stash = state.stash();
    let files = stash.loaded_files();
    let selected_id = stash.selected_file().map(CommittedFileChange::id);
    let selected_row = files.iter().position(|file| Some(file.id()) == selected_id);
    let labels: Rc<[SharedString]> = files
        .iter()
        .map(|file| {
            SharedString::from(format!(
                "{} {}",
                normalize_path(&file.path),
                StatusBadge::of(&file.status).label()
            ))
        })
        .collect();
    let rendered = repository.clone();
    let selected = repository.clone();
    let row_width = Rc::clone(width);
    let list = List::new(
        "stashed-files",
        handle,
        layout::ROW_HEIGHT,
        move |context, window, cx| stashed_row(&rendered, row_width.get(), context, window, cx),
    )
    .row_count(files.len())
    .selected_row(selected_row)
    .accessibility_label(LIST_LABEL)
    .row_label(move |index| labels.get(index).cloned().unwrap_or_default())
    .on_selected_row_changed(move |row, _window, cx| {
        let id = selected
            .read(cx)
            .stash()
            .loaded_files()
            .get(row)
            .map(CommittedFileChange::id);
        if let Some(id) = id {
            selected.update(cx, |repository, cx| repository.select_stashed_file(&id, cx));
        }
    });
    let recorded = Rc::clone(width);
    div()
        .relative()
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .on_prepaint(move |bounds, _window, _cx| recorded.set(bounds.size.width))
        .child(list)
}
