pub(crate) mod navigation;

use std::rc::Rc;

use gpui_kit::{
    AnyElement, App, ElementId, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent,
    MouseButton, ParentElement, Pixels, RenderOnce, Role, ScrollStrategy, SharedString, Stateful,
    StatefulInteractiveElement, Styled, UniformListScrollHandle, Window, div, point,
    prelude::FluentBuilder, uniform_list,
};

use self::navigation::{Extent, Motion, destination};
use crate::{
    Theme,
    scroll::{ScrollbarVisibility, scrollbar},
    tokens::Tokens,
};

type RowRenderer = Rc<dyn Fn(RowContext, &mut Window, &mut App) -> AnyElement>;
type RowHandler = Rc<dyn Fn(usize, &mut Window, &mut App)>;
type RowLabel = Rc<dyn Fn(usize) -> SharedString>;
type RowPredicate = Rc<dyn Fn(usize) -> bool>;

const ACTIVATION_KEY: &str = "enter";
const FALLBACK_PAGE_SIZE: usize = 10;

#[derive(Clone)]
pub struct ListHandle {
    focus: FocusHandle,
    scroll: UniformListScrollHandle,
}

impl ListHandle {
    pub fn new(cx: &mut App) -> Self {
        Self {
            focus: cx.focus_handle(),
            scroll: UniformListScrollHandle::new(),
        }
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        self.focus.focus(window, cx);
    }

    pub fn is_focused(&self, window: &Window, cx: &App) -> bool {
        self.focus.contains_focused(window, cx)
    }

    pub fn reveal(&self, row: usize) {
        self.scroll.scroll_to_item(row, ScrollStrategy::Nearest);
    }

    pub fn scroll_offset(&self) -> Pixels {
        self.scroll.0.borrow().base_handle.offset().y
    }

    pub fn scroll_by(&self, delta: Pixels) {
        let handle = self.scroll.0.borrow().base_handle.clone();
        let offset = handle.offset();
        let lowest = -handle.max_offset().y;
        let y = (offset.y - delta).max(lowest).min(Pixels::ZERO);
        handle.set_offset(point(offset.x, y));
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RowContext {
    pub index: usize,
    pub is_selected: bool,
    pub is_list_focused: bool,
}

#[derive(IntoElement)]
pub struct List {
    id: ElementId,
    handle: ListHandle,
    row_count: usize,
    row_height: Pixels,
    selected_row: Option<usize>,
    accessibility_label: Option<SharedString>,
    render_row: RowRenderer,
    can_select_row: Option<RowPredicate>,
    row_label: Option<RowLabel>,
    on_selected_row_changed: Option<RowHandler>,
    on_row_activated: Option<RowHandler>,
    on_row_clicked: Option<RowHandler>,
}

impl List {
    pub fn new(
        id: impl Into<ElementId>,
        handle: &ListHandle,
        row_height: Pixels,
        render_row: impl Fn(RowContext, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            handle: handle.clone(),
            row_count: 0,
            row_height,
            selected_row: None,
            accessibility_label: None,
            render_row: Rc::new(render_row),
            can_select_row: None,
            row_label: None,
            on_selected_row_changed: None,
            on_row_activated: None,
            on_row_clicked: None,
        }
    }

    #[must_use]
    pub const fn row_count(mut self, row_count: usize) -> Self {
        self.row_count = row_count;
        self
    }

    #[must_use]
    pub const fn selected_row(mut self, row: Option<usize>) -> Self {
        self.selected_row = row;
        self
    }

    #[must_use]
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    #[must_use]
    pub fn row_label(mut self, label: impl Fn(usize) -> SharedString + 'static) -> Self {
        self.row_label = Some(Rc::new(label));
        self
    }

    #[must_use]
    pub fn can_select_row(mut self, predicate: impl Fn(usize) -> bool + 'static) -> Self {
        self.can_select_row = Some(Rc::new(predicate));
        self
    }

    #[must_use]
    pub fn on_selected_row_changed(
        mut self,
        handler: impl Fn(usize, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_selected_row_changed = Some(Rc::new(handler));
        self
    }

    #[must_use]
    pub fn on_row_activated(
        mut self,
        handler: impl Fn(usize, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_row_activated = Some(Rc::new(handler));
        self
    }

    #[must_use]
    pub fn on_row_clicked(
        mut self,
        handler: impl Fn(usize, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_row_clicked = Some(Rc::new(handler));
        self
    }
}

#[derive(Clone)]
struct Rows {
    handle: ListHandle,
    row_count: usize,
    row_height: Pixels,
    selected_row: Option<usize>,
    render_row: RowRenderer,
    can_select_row: Option<RowPredicate>,
    row_label: Option<RowLabel>,
    on_selected_row_changed: Option<RowHandler>,
    on_row_activated: Option<RowHandler>,
    on_row_clicked: Option<RowHandler>,
}

impl Rows {
    fn handle_key(&self, event: &KeyDownEvent, window: &mut Window, cx: &mut App) {
        let key = event.keystroke.key.as_str();
        if key == ACTIVATION_KEY {
            if let (Some(row), Some(handler)) = (self.selected_row, &self.on_row_activated) {
                handler(row, window, cx);
                cx.stop_propagation();
            }
            return;
        }
        let Some(motion) = Motion::for_key(key) else {
            return;
        };
        let extent = Extent {
            row_count: self.row_count,
            page_size: page_size(&self.handle, self.row_height),
        };
        let can_select = |row| self.can_select(row);
        if let Some(row) = destination(motion, self.selected_row, extent, &can_select) {
            self.select(row, window, cx);
        }
        cx.stop_propagation();
    }

    fn can_select(&self, row: usize) -> bool {
        self.can_select_row
            .as_ref()
            .is_none_or(|predicate| predicate(row))
    }

    fn select(&self, row: usize, window: &mut Window, cx: &mut App) {
        if !self.can_select(row) {
            return;
        }
        self.handle.reveal(row);
        if let Some(handler) = &self.on_selected_row_changed {
            handler(row, window, cx);
        }
    }

    fn row(&self, index: usize, window: &mut Window, cx: &mut App) -> Stateful<gpui_kit::Div> {
        let tokens = Theme::tokens(cx);
        let context = RowContext {
            index,
            is_selected: self.selected_row == Some(index),
            is_list_focused: self.handle.is_focused(window, cx),
        };
        let rows = self.clone();
        let is_selectable = self.can_select(index);
        let on_clicked = self.on_row_clicked.clone().filter(|_| is_selectable);
        colored(
            div()
                .id(("list-row", index))
                .role(Role::ListBoxOption)
                .aria_selected(context.is_selected)
                .when_some(
                    self.row_label.as_ref().map(|label| label(index)),
                    StatefulInteractiveElement::aria_label,
                )
                .flex()
                .flex_row()
                .items_center()
                .w_full()
                .h(self.row_height),
            context,
            is_selectable,
            tokens,
        )
        .on_mouse_down(MouseButton::Left, move |_event, window, cx| {
            rows.handle.focus(window, cx);
            rows.select(index, window, cx);
        })
        .when_some(on_clicked, |row, handler| {
            row.on_click(move |_event, window, cx| handler(index, window, cx))
        })
        .child((self.render_row)(context, window, cx))
    }
}

fn colored(
    row: Stateful<gpui_kit::Div>,
    context: RowContext,
    is_selectable: bool,
    tokens: &'static Tokens,
) -> Stateful<gpui_kit::Div> {
    let hover = |row: Stateful<gpui_kit::Div>| {
        row.hover(|style| style.bg(tokens.list_item_hover_background_color))
    };
    match (context.is_selected, context.is_list_focused) {
        (true, true) => row
            .bg(tokens.box_selected_active_background_color)
            .text_color(tokens.box_selected_active_text_color),
        (true, false) => hover(
            row.bg(tokens.box_selected_background_color)
                .text_color(tokens.box_selected_text_color),
        ),
        (false, _) => row.when(is_selectable, hover),
    }
}

fn page_size(handle: &ListHandle, row_height: Pixels) -> usize {
    let viewport = handle.scroll.0.borrow().base_handle.bounds().size.height;
    if row_height <= Pixels::ZERO || viewport <= Pixels::ZERO {
        return FALLBACK_PAGE_SIZE;
    }
    let mut rows = 0;
    let mut covered = row_height;
    while covered <= viewport {
        rows += 1;
        covered += row_height;
    }
    rows.max(1)
}

impl RenderOnce for List {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let row_count = self.row_count;
        let rows = Rows {
            handle: self.handle.clone(),
            row_count,
            row_height: self.row_height,
            selected_row: self.selected_row,
            render_row: self.render_row,
            can_select_row: self.can_select_row,
            row_label: self.row_label,
            on_selected_row_changed: self.on_selected_row_changed,
            on_row_activated: self.on_row_activated,
            on_row_clicked: self.on_row_clicked,
        };
        let keyboard = rows.clone();
        let painter = rows;

        div()
            .id(self.id)
            .role(Role::ListBox)
            .when_some(self.accessibility_label, |list, label| {
                list.aria_label(label)
            })
            .track_focus(&self.handle.focus)
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .size_full()
            .overflow_hidden()
            .bg(tokens.background_color)
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                keyboard.handle_key(event, window, cx);
            })
            .child(
                uniform_list("list-rows", row_count, move |range, window, cx| {
                    range
                        .map(|index| painter.row(index, window, cx))
                        .collect::<Vec<_>>()
                })
                .track_scroll(&self.handle.scroll)
                .size_full(),
            )
            .child(scrollbar(
                &self.handle.scroll,
                ScrollbarVisibility::WhileHovered,
                tokens,
            ))
    }
}
