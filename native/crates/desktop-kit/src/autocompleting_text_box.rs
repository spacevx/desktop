mod completions;
mod popup;

use std::{cell::Cell, rc::Rc};

use gpui_kit::{
    Bounds, Context, Entity, IntoElement, KeystrokeEvent, ParentElement, Pixels, Render,
    ScrollStrategy, SharedString, Styled, Subscription, UniformListScrollHandle, Window,
    base::{
        ElementExt,
        input::{InputEvent, InputState},
    },
    div,
};

use self::completions::{Completions, Step};
use crate::{TextBox, icons::IconSymbol, tokens::recent as metrics};

const UP_KEY: &str = "up";
const DOWN_KEY: &str = "down";
const ENTER_KEY: &str = "enter";
const TAB_KEY: &str = "tab";
const ESCAPE_KEY: &str = "escape";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CompletionSource {
    Keyboard,
    Mouse,
}

pub struct AutocompletingTextBox {
    label: SharedString,
    input: Entity<InputState>,
    candidates: Vec<SharedString>,
    completions: Option<Completions>,
    is_value_empty: bool,
    symbol: Option<IconSymbol>,
    popup_width: Pixels,
    field_bounds: Rc<Cell<Bounds<Pixels>>>,
    scroll: UniformListScrollHandle,
    _subscriptions: [Subscription; 2],
}

impl AutocompletingTextBox {
    pub fn new(
        label: impl Into<SharedString>,
        input: Entity<InputState>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let weak = cx.weak_entity();
        let subscriptions = [
            cx.subscribe_in(&input, window, Self::on_input_event),
            cx.intercept_keystrokes(move |event, window, cx| {
                weak.update(cx, |this, cx| this.on_keystroke(event, window, cx))
                    .ok();
            }),
        ];
        Self {
            label: label.into(),
            is_value_empty: input.read(cx).value().is_empty(),
            input,
            candidates: Vec::new(),
            completions: None,
            symbol: None,
            popup_width: metrics::AUTOCOMPLETION_POPUP_WIDTH,
            field_bounds: Rc::new(Cell::new(Bounds::default())),
            scroll: UniformListScrollHandle::new(),
            _subscriptions: subscriptions,
        }
    }

    #[must_use]
    pub const fn symbol(mut self, symbol: IconSymbol) -> Self {
        self.symbol = Some(symbol);
        self
    }

    #[must_use]
    pub const fn popup_width(mut self, width: Pixels) -> Self {
        self.popup_width = width;
        self
    }

    pub const fn input(&self) -> &Entity<InputState> {
        &self.input
    }

    pub fn set_candidates(&mut self, candidates: Vec<SharedString>, cx: &mut Context<'_, Self>) {
        if self.candidates == candidates {
            return;
        }
        self.candidates = candidates;
        if self.completions.is_some() {
            let query = self.input.read(cx).value();
            self.open(&query, cx);
        }
    }

    fn is_focused(&self, window: &Window, cx: &Context<'_, Self>) -> bool {
        self.input
            .read(cx)
            .presentation()
            .focus_handle()
            .is_focused(window)
    }

    fn open(&mut self, query: &str, cx: &mut Context<'_, Self>) {
        self.completions = Some(Completions::for_query(&self.candidates, query));
        self.scroll.scroll_to_item(0, ScrollStrategy::Top);
        cx.notify();
    }

    fn close(&mut self, cx: &mut Context<'_, Self>) {
        if self.completions.take().is_some() {
            cx.notify();
        }
    }

    fn on_input_event(
        &mut self,
        _input: &Entity<InputState>,
        event: &InputEvent,
        _window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        match event {
            InputEvent::Change => self.value_changed(cx),
            InputEvent::Focus => {
                if self.input.read(cx).value().is_empty() {
                    self.open("", cx);
                }
            }
            InputEvent::Blur => self.close(cx),
            InputEvent::PressEnter { .. } => {}
        }
    }

    fn value_changed(&mut self, cx: &mut Context<'_, Self>) {
        let input = self.input.read(cx);
        let value = input.value();
        let is_caret_at_end = input.cursor() == value.len();
        if is_caret_at_end || self.is_value_empty {
            self.open(&value, cx);
        } else {
            self.close(cx);
        }
        self.is_value_empty = value.is_empty();
    }

    fn on_keystroke(
        &mut self,
        event: &KeystrokeEvent,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let is_open = self
            .completions
            .as_ref()
            .is_some_and(Completions::is_visible);
        if !is_open || !self.is_focused(window, cx) {
            return;
        }
        let keystroke = &event.keystroke;
        let is_handled = match keystroke.key.as_str() {
            UP_KEY => self.step(Step::Up, cx),
            DOWN_KEY => self.step(Step::Down, cx),
            ENTER_KEY => self.insert_highlighted(window, cx),
            TAB_KEY if !keystroke.modifiers.shift => self.insert_highlighted(window, cx),
            ESCAPE_KEY => {
                self.close(cx);
                true
            }
            _ => false,
        };
        if is_handled {
            cx.stop_propagation();
        }
    }

    fn step(&mut self, step: Step, cx: &mut Context<'_, Self>) -> bool {
        let row = self
            .completions
            .as_mut()
            .and_then(|completions| completions.step(step));
        if let Some(row) = row {
            self.scroll.scroll_to_item(row, ScrollStrategy::Nearest);
            cx.notify();
        }
        true
    }

    fn insert_highlighted(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> bool {
        let Some(text) = self
            .completions
            .as_ref()
            .and_then(Completions::highlighted_text)
        else {
            return false;
        };
        self.insert(text, CompletionSource::Keyboard, window, cx);
        true
    }

    fn insert_row(&mut self, row: usize, window: &mut Window, cx: &mut Context<'_, Self>) {
        let text = self
            .completions
            .as_ref()
            .and_then(|completions| completions.text_at(row));
        if let Some(text) = text {
            self.insert(text, CompletionSource::Mouse, window, cx);
        }
    }

    fn insert(
        &mut self,
        text: SharedString,
        source: CompletionSource,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let was_value_empty = self.is_value_empty;
        self.is_value_empty = text.is_empty();
        self.input
            .update(cx, |input, cx| input.set_value(text, window, cx));
        self.completions = None;
        match source {
            CompletionSource::Keyboard if was_value_empty => self.open("", cx),
            CompletionSource::Keyboard => {}
            CompletionSource::Mouse => {
                self.input.update(cx, |input, cx| input.focus(window, cx));
            }
        }
        cx.notify();
    }
}

impl Render for AutocompletingTextBox {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let bounds = Rc::clone(&self.field_bounds);
        let popup = self
            .completions
            .as_ref()
            .filter(|completions| completions.is_visible())
            .map(|completions| self.popup(completions, cx));
        div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .on_prepaint(move |field, _window, _cx| bounds.set(field))
            .child(TextBox::new(self.label.clone(), &self.input).label(self.label.clone()))
            .children(popup)
    }
}
