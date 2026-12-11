use std::{cell::Cell, rc::Rc};

use desktop_kit::{List, ListHandle, tokens::changes as layout};
use desktop_state::{FilteredFiles, RepositoryState, SelectionDirection, SelectionGesture};
use gpui_kit::{
    App, Entity, InteractiveElement, IntoElement, KeyDownEvent, ParentElement, Pixels,
    SharedString, Styled, base::ElementExt, div,
};

use super::{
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
    pub(super) rows: &'a Rc<FilteredFiles>,
}

fn extend_on_key(
    repository: Entity<RepositoryState>,
    rows: Rc<FilteredFiles>,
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
        if let Some(row) = selection::extend_selection(&repository, &rows, direction, cx) {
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
        let labels: Rc<[SharedString]> = self
            .rows
            .file_indices()
            .map(|index| row_label(state, index))
            .collect();
        let source = RowSource {
            repository: self.repository.clone(),
            list: self.handle.clone(),
            list_width: Pixels::ZERO,
            rows: Rc::clone(self.rows),
        };
        let rows = Rc::clone(self.rows);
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
        .row_count(self.rows.len())
        .selected_row(
            selection::selected_visible_rows(state, self.rows)
                .last()
                .copied(),
        )
        .accessibility_label(LIST_LABEL)
        .row_label(move |index| labels.get(index).cloned().unwrap_or_default())
        .on_selected_row_changed(move |row, _window, cx| {
            selection::click_visible_row(&selected, &rows, row, SelectionGesture::Replace, cx);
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
            .capture_key_down(extend_on_key(
                self.repository.clone(),
                Rc::clone(self.rows),
                self.handle.clone(),
            ))
            .on_key_down(toggle_on_key(self.repository.clone()))
            .child(self.list(cx))
    }
}
