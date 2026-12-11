mod palette;
mod selection;

use std::ops::Range;

use desktop_kit::{
    Theme,
    scroll::{ScrollbarVisibility, scrollbar},
    tokens::{
        hooks::{
            TERMINAL_BACKGROUND, TERMINAL_FALLBACK_CELL_HEIGHT, TERMINAL_FALLBACK_CELL_WIDTH,
            TERMINAL_FONT_SIZE, TERMINAL_FOREGROUND, TERMINAL_LINE_HEIGHT,
            TERMINAL_SELECTION_BACKGROUND,
        },
        typography,
    },
};
use desktop_state::{TerminalLine, TerminalPoint, TerminalScreen, TerminalStyle};
use gpui_kit::{
    App, ClipboardItem, Context, Div, FocusHandle, HighlightStyle, InteractiveElement, IntoElement,
    KeyBinding, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Pixels,
    Point, Render, Role, SharedString, StatefulInteractiveElement, Styled, StyledText,
    UniformListScrollHandle, Window, base::input, div, font, prelude::FluentBuilder, uniform_list,
};

use self::selection::{CellMetrics, Selection, point_at};

const KEY_CONTEXT: &str = "Terminal";
const ACCESSIBLE_LABEL: &str = "Terminal output";
const MEASURED_CHARACTER: char = 'W';

pub(crate) fn init(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("ctrl-c", input::Copy, Some(KEY_CONTEXT))]);
}

struct RenderedLine {
    text: SharedString,
    highlights: Vec<(Range<usize>, HighlightStyle)>,
}

impl RenderedLine {
    fn new(line: &TerminalLine) -> Self {
        let mut text = String::new();
        let mut highlights = Vec::new();
        for run in &line.runs {
            let start = text.len();
            text.push_str(&run.text);
            if run.style != TerminalStyle::default() {
                highlights.push((start..text.len(), palette::highlight(&run.style)));
            }
        }
        Self {
            text: text.into(),
            highlights,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pointer {
    Idle,
    Selecting,
}

pub(crate) struct TerminalView {
    screen: TerminalScreen,
    rows: usize,
    lines: Vec<RenderedLine>,
    accessible_text: SharedString,
    scroll: UniformListScrollHandle,
    focus_handle: FocusHandle,
    metrics: CellMetrics,
    selection: Option<Selection>,
    pointer: Pointer,
}

impl TerminalView {
    pub(crate) fn new(rows: usize, columns: usize, cx: &mut Context<'_, Self>) -> Self {
        let screen = TerminalScreen::new(columns);
        let lines = screen.lines().iter().map(RenderedLine::new).collect();
        Self {
            screen,
            rows: rows.max(1),
            lines,
            accessible_text: SharedString::default(),
            scroll: UniformListScrollHandle::new(),
            focus_handle: cx.focus_handle().tab_stop(true),
            metrics: CellMetrics {
                width: TERMINAL_FALLBACK_CELL_WIDTH,
                height: TERMINAL_FALLBACK_CELL_HEIGHT,
            },
            selection: None,
            pointer: Pointer::Idle,
        }
    }

    pub(crate) fn write(&mut self, bytes: &[u8], cx: &mut Context<'_, Self>) {
        let is_at_bottom = self.scroll.is_scrolled_to_end().unwrap_or(true);
        let change = self.screen.feed(bytes);
        if change.removed_lines > 0 {
            self.selection = None;
        }
        self.lines
            .drain(..change.removed_lines.min(self.lines.len()));
        self.lines
            .truncate(change.first_changed_line.min(self.lines.len()));
        let changed = self.screen.lines().iter().skip(self.lines.len());
        self.lines
            .extend(changed.map(RenderedLine::new).collect::<Vec<_>>());
        self.accessible_text = self.screen.plain_text().into();
        if is_at_bottom {
            self.scroll.scroll_to_bottom();
        }
        cx.notify();
    }

    fn point(&self, position: Point<Pixels>) -> TerminalPoint {
        let state = self.scroll.0.borrow();
        let bounds = state.base_handle.bounds();
        let offset = state.base_handle.offset();
        let x = position.x - bounds.origin.x;
        let y = position.y - bounds.origin.y - offset.y;
        point_at(x, y, self.metrics, self.lines.len(), self.screen.columns())
    }

    fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        window.focus(&self.focus_handle, cx);
        self.selection = Some(Selection::at(self.point(event.position)));
        self.pointer = Pointer::Selecting;
        cx.notify();
    }

    fn on_mouse_move(&mut self, event: &MouseMoveEvent, cx: &mut Context<'_, Self>) {
        if self.pointer != Pointer::Selecting || event.pressed_button != Some(MouseButton::Left) {
            return;
        }
        let head = self.point(event.position);
        if let Some(selection) = self.selection.as_mut()
            && selection.head != head
        {
            selection.head = head;
            cx.notify();
        }
    }

    fn on_mouse_up(&mut self, _event: &MouseUpEvent, cx: &mut Context<'_, Self>) {
        self.pointer = Pointer::Idle;
        if self.selection.is_some_and(|selection| selection.is_empty()) {
            self.selection = None;
            cx.notify();
        }
    }

    fn copy(&mut self, _: &input::Copy, _window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(selection) = self.selection.filter(|selection| !selection.is_empty()) else {
            return;
        };
        let text = self.screen.selected_text(selection.anchor, selection.head);
        cx.write_to_clipboard(ClipboardItem::new_string(text));
    }

    fn measure(window: &Window) -> CellMetrics {
        let system = window.text_system();
        let font_id = system.resolve_font(&font(typography::MONOSPACE_FAMILY));
        let width = system
            .advance(font_id, TERMINAL_FONT_SIZE, MEASURED_CHARACTER)
            .map_or(TERMINAL_FALLBACK_CELL_WIDTH, |size| size.width);
        let ascent = system.ascent(font_id, TERMINAL_FONT_SIZE);
        let descent = system.descent(font_id, TERMINAL_FONT_SIZE).abs();
        let height = ((ascent + descent) * TERMINAL_LINE_HEIGHT).ceil();
        CellMetrics {
            width,
            height: if height > Pixels::ZERO {
                height
            } else {
                TERMINAL_FALLBACK_CELL_HEIGHT
            },
        }
    }

    fn render_rows(&self, range: Range<usize>) -> Vec<Div> {
        let columns = self.screen.columns();
        let metrics = self.metrics;
        self.lines
            .iter()
            .enumerate()
            .skip(range.start)
            .take(range.len())
            .map(|(index, line)| {
                let selected = self
                    .selection
                    .and_then(|selection| selection.columns_on(index, columns));
                row(line, selected, metrics)
            })
            .collect()
    }
}

fn row(line: &RenderedLine, selected: Option<(usize, usize)>, metrics: CellMetrics) -> Div {
    div()
        .relative()
        .h(metrics.height)
        .line_height(metrics.height)
        .whitespace_nowrap()
        .overflow_hidden()
        .child(StyledText::new(line.text.clone()).with_highlights(line.highlights.clone()))
        .when_some(selected, |row, (from, to)| {
            row.child(
                div()
                    .absolute()
                    .top_0()
                    .left(metrics.width * from)
                    .w(metrics.width * to.saturating_sub(from))
                    .h_full()
                    .bg(TERMINAL_SELECTION_BACKGROUND),
            )
        })
}

impl Render for TerminalView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        self.metrics = Self::measure(window);
        let tokens = Theme::tokens(cx);
        let metrics = self.metrics;
        let list = uniform_list(
            "terminal-lines",
            self.lines.len(),
            cx.processor(|this, range: Range<usize>, _window, _cx| this.render_rows(range)),
        )
        .track_scroll(&self.scroll)
        .size_full();
        div()
            .id("terminal")
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus_handle)
            .role(Role::Terminal)
            .aria_label(ACCESSIBLE_LABEL)
            .aria_value(self.accessible_text.clone())
            .on_action(cx.listener(Self::copy))
            .relative()
            .flex_none()
            .p(tokens.spacing)
            .bg(TERMINAL_BACKGROUND)
            .text_color(TERMINAL_FOREGROUND)
            .font_family(typography::MONOSPACE_FAMILY)
            .text_size(TERMINAL_FONT_SIZE)
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_mouse_move(cx.listener(|this, event, _window, cx| this.on_mouse_move(event, cx)))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, event, _window, cx| this.on_mouse_up(event, cx)),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, event, _window, cx| this.on_mouse_up(event, cx)),
            )
            .child(
                div()
                    .w(metrics.width * self.screen.columns())
                    .h(metrics.height * self.rows)
                    .child(list),
            )
            .child(scrollbar(&self.scroll, ScrollbarVisibility::Always, tokens))
    }
}
