mod check_all;
mod empty;
mod hidden_changes;
mod options;

use std::{cell::Cell, rc::Rc};

use desktop_kit::{ListHandle, TextBox, Theme};
use desktop_state::{
    AppState, ChangesFilterVisibility, FilteredFiles, RepositoryEvent, RepositoryState,
    SelectionGesture,
};
use gpui_kit::{
    App, AppContext, Context, Entity, InteractiveElement, IntoElement, KeyDownEvent, ParentElement,
    Pixels, Render, SharedString, Styled, Subscription, Window,
    base::input::{InputEvent, InputState},
    div,
};

use super::{filtering::filtered_files, selection};

const FILTER_PLACEHOLDER: &str = "Filter";
const FILTER_LABEL: &str = "Filter changed files";
const UP_KEY: &str = "up";
const DOWN_KEY: &str = "down";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OptionsPopover {
    Open,
    Closed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ListEdge {
    First,
    Last,
}

pub(super) struct ChangesFilterView {
    repository: Entity<RepositoryState>,
    list: ListHandle,
    input: Entity<InputState>,
    rows: Rc<FilteredFiles>,
    options: OptionsPopover,
    empty_height: Rc<Cell<Pixels>>,
    _subscriptions: [Subscription; 4],
}

fn visibility(cx: &App) -> ChangesFilterVisibility {
    AppState::global(cx).read(cx).changes_filter_visibility()
}

impl ChangesFilterView {
    pub(super) fn new(
        repository: Entity<RepositoryState>,
        list: ListHandle,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let state = repository.read(cx);
        let text = state.file_list_filter().text().to_owned();
        let rows = Rc::new(filtered_files(state, cx));
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(FILTER_PLACEHOLDER)
                .default_value(text)
        });
        let app_state = AppState::global(cx);
        let subscriptions = [
            cx.subscribe(&input, |this, _, event, cx| this.on_input_event(event, cx)),
            cx.subscribe(&repository, |this, _, event, cx| {
                this.on_repository_event(event, cx);
            }),
            cx.observe_in(&repository, window, |this, _, window, cx| {
                this.synchronize(window, cx);
            }),
            cx.observe_in(&app_state, window, |this, _, window, cx| {
                this.synchronize(window, cx);
            }),
        ];
        Self {
            repository,
            list,
            input,
            rows,
            options: OptionsPopover::Closed,
            empty_height: empty::initial_height(),
            _subscriptions: subscriptions,
        }
    }

    pub(super) fn rows(&self) -> Rc<FilteredFiles> {
        Rc::clone(&self.rows)
    }

    fn synchronize(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let state = self.repository.read(cx);
        let text = state.file_list_filter().text().to_owned();
        let rows = filtered_files(state, cx);
        if self.input.read(cx).value().as_ref() != text {
            self.input.update(cx, |input, cx| {
                input.set_value(SharedString::from(text), window, cx);
            });
        }
        if *self.rows != rows {
            self.rows = Rc::new(rows);
        }
        cx.notify();
    }

    fn on_input_event(&mut self, event: &InputEvent, cx: &mut Context<'_, Self>) {
        match event {
            InputEvent::Change => {
                let text = self.input.read(cx).value().to_string();
                self.repository.update(cx, |repository, cx| {
                    repository.set_changes_filter_text(&text, cx);
                });
            }
            InputEvent::PressEnter { .. } => self.toggle_first_row(cx),
            InputEvent::Focus | InputEvent::Blur => {}
        }
    }

    fn on_repository_event(&mut self, event: &RepositoryEvent, cx: &mut Context<'_, Self>) {
        if *event == RepositoryEvent::Committed {
            self.repository.update(cx, |repository, cx| {
                repository.set_changes_filter_text("", cx);
            });
        }
    }

    fn toggle_first_row(&self, cx: &mut Context<'_, Self>) {
        let has_text = !self.input.read(cx).value().trim().is_empty();
        if let Some(index) = self.rows.file_index(0).filter(|_| has_text) {
            selection::toggle_file(&self.repository, index, cx);
        }
    }

    fn select_edge(&self, edge: ListEdge, window: &mut Window, cx: &mut Context<'_, Self>) {
        let row = match edge {
            ListEdge::First => (!self.rows.is_empty()).then_some(0),
            ListEdge::Last => self.rows.len().checked_sub(1),
        };
        if let Some(row) = row {
            selection::click_visible_row(
                &self.repository,
                &self.rows,
                row,
                SelectionGesture::Replace,
                cx,
            );
            self.list.focus(window, cx);
            self.list.reveal(row);
        }
    }

    fn on_filter_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if event.keystroke.modifiers.modified() {
            return;
        }
        let edge = match event.keystroke.key.as_str() {
            DOWN_KEY => ListEdge::First,
            UP_KEY => ListEdge::Last,
            _ => return,
        };
        self.select_edge(edge, window, cx);
        cx.stop_propagation();
    }

    fn on_list_key(&self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<'_, Self>) {
        let is_plain = !event.keystroke.modifiers.modified();
        if !is_plain
            || visibility(cx) == ChangesFilterVisibility::Hidden
            || !self.list.is_focused(window, cx)
        {
            return;
        }
        let selected = selection::selected_visible_rows(self.repository.read(cx), &self.rows);
        let edge = match event.keystroke.key.as_str() {
            UP_KEY => 0,
            DOWN_KEY => self.rows.len().saturating_sub(1),
            _ => return,
        };
        if selected.last() == Some(&edge) {
            self.input.update(cx, |input, cx| input.focus(window, cx));
            cx.stop_propagation();
        }
    }

    pub(super) fn list_key_handler(
        view: &Entity<Self>,
    ) -> impl Fn(&KeyDownEvent, &mut Window, &mut App) + 'static {
        let view = view.downgrade();
        move |event, window, cx| {
            view.update(cx, |this, cx| this.on_list_key(event, window, cx))
                .ok();
        }
    }

    fn filter_box(&self, cx: &mut Context<'_, Self>) -> impl IntoElement + use<> {
        let options = self.options_button(cx);
        let on_key = cx.listener(Self::on_filter_key);
        let tokens = Theme::tokens(cx);
        let repository = self.repository.clone();
        let text_box = TextBox::new("changes-filter", &self.input)
            .accessibility_label(FILTER_LABEL)
            .square_leading_corners()
            .on_clear(move |_window, cx| {
                repository.update(cx, |repository, cx| {
                    repository.set_changes_filter_text("", cx);
                });
            });
        div()
            .flex()
            .flex_row()
            .items_center()
            .mb(tokens.spacing_half)
            .child(options)
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .capture_key_down(on_key)
                    .child(text_box),
            )
    }
}

impl Render for ChangesFilterView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let is_shown = visibility(cx) == ChangesFilterVisibility::Shown;
        let filter_box = is_shown.then(|| self.filter_box(cx));
        let check_all = self.check_all(cx);
        let tokens = Theme::tokens(cx);
        div()
            .flex()
            .flex_col()
            .flex_none()
            .px(tokens.spacing)
            .py(tokens.spacing_half)
            .bg(tokens.box_alt_background_color)
            .border_b(tokens.base_border.width)
            .border_color(tokens.box_border_color)
            .children(filter_box)
            .child(check_all)
    }
}
