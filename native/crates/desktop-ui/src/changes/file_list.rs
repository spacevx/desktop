use std::{cell::Cell, rc::Rc};

use desktop_kit::{
    Availability, Checkbox, CheckboxValue, List, ListHandle, Theme, tokens::changes as layout,
};
use desktop_models::{IncludeAllState, WorkingDirectoryStatus};
use desktop_state::{RepositoryState, SelectionDirection, SelectionGesture, changed_files_label};
use gpui_kit::{
    App, Entity, InteractiveElement, IntoElement, KeyDownEvent, MouseButton, ParentElement, Pixels,
    SharedString, Styled, base::ElementExt, div,
};

use super::{
    context_menu,
    file_row::{RowSource, file_row, row_label},
    selection,
};

const LIST_LABEL: &str = "Changed files";
const UP_KEY: &str = "up";
const DOWN_KEY: &str = "down";
const TOGGLE_KEY: &str = "space";

pub(super) struct FileList<'a> {
    pub(super) repository: &'a Entity<RepositoryState>,
    pub(super) handle: &'a ListHandle,
    pub(super) width: &'a Rc<Cell<Pixels>>,
}

const fn include_all_value(working_directory: &WorkingDirectoryStatus) -> CheckboxValue {
    match working_directory.include_all() {
        IncludeAllState::All => CheckboxValue::On,
        IncludeAllState::Partial => CheckboxValue::Mixed,
        IncludeAllState::None => CheckboxValue::Off,
    }
}

pub(super) fn header(repository: &Entity<RepositoryState>, cx: &App) -> impl IntoElement {
    let tokens = Theme::tokens(cx);
    let state = repository.read(cx);
    let working_directory = state.changes().working_directory();
    let file_count = working_directory.files().len();
    let availability = if file_count == 0 || state.is_committing() {
        Availability::Disabled
    } else {
        Availability::Enabled
    };
    let toggled = repository.clone();
    let menu = repository.clone();
    div()
        .id("changes-header")
        .flex()
        .flex_row()
        .flex_none()
        .items_center()
        .px(tokens.spacing)
        .py(tokens.spacing_half)
        .bg(tokens.box_alt_background_color)
        .border_b(tokens.base_border.width)
        .border_color(tokens.box_border_color)
        .on_mouse_down(MouseButton::Right, move |_event, window, cx| {
            context_menu::open_for_header(&menu, window, cx);
        })
        .child(
            Checkbox::new("include-all-files", changed_files_label(file_count))
                .label_gap(layout::HEADER_CHECKBOX_LABEL_GAP)
                .value(include_all_value(working_directory))
                .availability(availability)
                .on_change(move |_value, _window, cx| {
                    selection::toggle_all_files(&toggled, cx);
                }),
        )
}

fn extend_on_key(
    repository: Entity<RepositoryState>,
    handle: ListHandle,
) -> impl Fn(&KeyDownEvent, &mut gpui_kit::Window, &mut App) + 'static {
    move |event, _window, cx| {
        let modifiers = event.keystroke.modifiers;
        if !modifiers.shift || modifiers.control || modifiers.alt || modifiers.platform {
            return;
        }
        let direction = match event.keystroke.key.as_str() {
            UP_KEY => SelectionDirection::Up,
            DOWN_KEY => SelectionDirection::Down,
            _ => return,
        };
        if let Some(row) = selection::extend_selection(&repository, direction, cx) {
            handle.reveal(row);
        }
        cx.stop_propagation();
    }
}

fn toggle_on_key(
    repository: Entity<RepositoryState>,
) -> impl Fn(&KeyDownEvent, &mut gpui_kit::Window, &mut App) + 'static {
    move |event, _window, cx| {
        if event.keystroke.key == TOGGLE_KEY && !event.keystroke.modifiers.modified() {
            selection::toggle_selected_files(&repository, cx);
            cx.stop_propagation();
        }
    }
}

impl FileList<'_> {
    fn list(&self, cx: &App) -> List {
        let state = self.repository.read(cx);
        let files = state.changes().working_directory().files();
        let labels: Rc<[SharedString]> = (0..files.len())
            .map(|index| row_label(state, index))
            .collect();
        let source = RowSource {
            repository: self.repository.clone(),
            list: self.handle.clone(),
            list_width: Pixels::ZERO,
        };
        let width = Rc::clone(self.width);
        let selected = self.repository.clone();
        let activated = self.repository.clone();
        List::new(
            "changed-files",
            self.handle,
            layout::ROW_HEIGHT,
            move |context, window, cx| {
                let source = RowSource {
                    list_width: width.get(),
                    ..source.clone()
                };
                file_row(&source, context, window, cx)
            },
        )
        .row_count(files.len())
        .selected_row(selection::selected_rows(state).last().copied())
        .accessibility_label(LIST_LABEL)
        .row_label(move |index| labels.get(index).cloned().unwrap_or_default())
        .on_selected_row_changed(move |row, _window, cx| {
            selection::click_row(&selected, row, SelectionGesture::Replace, cx);
        })
        .on_row_activated(move |_row, _window, cx| {
            selection::toggle_selected_files(&activated, cx);
        })
    }

    pub(super) fn render(&self, cx: &App) -> impl IntoElement + use<> {
        let recorded = Rc::clone(self.width);
        div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .on_prepaint(move |bounds, _window, _cx| recorded.set(bounds.size.width))
            .capture_key_down(extend_on_key(self.repository.clone(), self.handle.clone()))
            .on_key_down(toggle_on_key(self.repository.clone()))
            .child(self.list(cx))
    }
}
