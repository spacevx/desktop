use std::rc::Rc;

use desktop_kit::{
    List, ListHandle, RowContext, Theme, TooltipDirection, TooltipExt,
    icons::icon,
    tokens::{Tokens, history as layout},
};
use desktop_models::CommittedFileChange;
use desktop_state::{RepositoryState, changed_files_header, normalize_path};
use gpui_kit::{
    AnyElement, App, Entity, InteractiveElement, IntoElement, MouseButton, ParentElement, Pixels,
    Rgba, SharedString, Styled, Window, div,
};

use super::{blank_slates, file_menu};
use crate::{
    changes::{path_label::PathLabel, status_badge::StatusBadge},
    integrations::editor_on_double_click,
};

const LIST_LABEL: &str = "Committed files";
const ROW_ID: &str = "committed-file";
const STATUS_ID: &str = "committed-file-status";
const HORIZONTAL_PADDING_COUNT: f32 = 2.0;

#[derive(Clone)]
struct RowSource {
    repository: Entity<RepositoryState>,
    files: Rc<[CommittedFileChange]>,
    path_width: Pixels,
}

fn path_width(available: Pixels, tokens: &Tokens) -> Pixels {
    available
        - tokens.spacing * HORIZONTAL_PADDING_COUNT
        - tokens.spacing_half
        - layout::STATUS_ICON_WIDTH
}

const fn text_colors(context: RowContext, tokens: &Tokens) -> (Rgba, Rgba) {
    match (context.is_selected, context.is_list_focused) {
        (false, _) => (tokens.text_secondary_color, tokens.text_color),
        (true, false) => (
            tokens.box_selected_text_color,
            tokens.box_selected_text_color,
        ),
        (true, true) => (
            tokens.box_selected_active_text_color,
            tokens.box_selected_active_text_color,
        ),
    }
}

fn file_row(source: &RowSource, context: RowContext, window: &Window, cx: &App) -> AnyElement {
    let tokens = Theme::tokens(cx);
    let Some(file) = source.files.get(context.index) else {
        return div().into_any_element();
    };
    let badge = StatusBadge::of(&file.status);
    let (directory_color, text_color) = text_colors(context, tokens);
    let status_color = if context.is_selected && context.is_list_focused {
        tokens.box_selected_active_text_color
    } else {
        badge.color(tokens)
    };
    let label = PathLabel {
        path: &file.path,
        old_path: file.status.old_path(),
        available_width: source.path_width,
        directory_color,
        text_color,
        matches: &[],
    };
    let repository = source.repository.clone();
    let clicked = file.clone();
    div()
        .id((ROW_ID, context.index))
        .flex()
        .flex_row()
        .items_center()
        .size_full()
        .min_w_0()
        .px(tokens.spacing)
        .on_mouse_down(
            MouseButton::Left,
            editor_on_double_click(source.repository.clone(), file.path.clone()),
        )
        .on_mouse_down(MouseButton::Right, move |_event, window, cx| {
            file_menu::open(&repository, &clicked, window, cx);
        })
        .child(label.render(tokens, window))
        .child(
            div()
                .id((STATUS_ID, context.index))
                .flex()
                .flex_none()
                .child(icon(badge.icon(), layout::STATUS_ICON_HEIGHT).text_color(status_color))
                .with_tooltip(badge.label(), TooltipDirection::North),
        )
        .into_any_element()
}

fn header(count: usize, tokens: &Tokens) -> impl IntoElement {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .h(layout::FILE_LIST_HEADER_HEIGHT)
        .px(tokens.spacing)
        .bg(tokens.box_alt_background_color)
        .border_b(tokens.base_border.width)
        .border_color(tokens.box_border_color)
        .child(SharedString::from(changed_files_header(count)))
}

pub(super) fn file_list(
    repository: &Entity<RepositoryState>,
    handle: &ListHandle,
    available: Pixels,
    cx: &App,
) -> AnyElement {
    let tokens = Theme::tokens(cx);
    let selection = repository.read(cx).history().selection();
    let files: Rc<[CommittedFileChange]> = selection.changeset().files.iter().cloned().collect();
    if files.is_empty() {
        return blank_slates::no_files_in_commit();
    }
    let selected_id = selection.file().map(CommittedFileChange::id);
    let selected_row = files.iter().position(|file| Some(file.id()) == selected_id);
    let labels: Rc<[SharedString]> = files
        .iter()
        .map(|file| {
            let status = StatusBadge::of(&file.status).label();
            SharedString::from(format!("{} {status}", normalize_path(&file.path)))
        })
        .collect();
    let source = RowSource {
        repository: repository.clone(),
        files: Rc::clone(&files),
        path_width: path_width(available, tokens),
    };
    let selected = repository.clone();
    let selectable = Rc::clone(&files);
    let list = List::new(
        "committed-files",
        handle,
        layout::FILE_ROW_HEIGHT,
        move |context, window, cx| file_row(&source, context, window, cx),
    )
    .row_count(files.len())
    .selected_row(selected_row)
    .accessibility_label(LIST_LABEL)
    .row_label(move |row| labels.get(row).cloned().unwrap_or_default())
    .on_selected_row_changed(move |row, _window, cx| {
        if let Some(file) = selectable.get(row).cloned() {
            selected.update(cx, |repository, cx| repository.select_commit_file(file, cx));
        }
    });
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .child(header(files.len(), tokens))
        .child(div().flex().flex_col().flex_1().min_h_0().child(list))
        .into_any_element()
}
