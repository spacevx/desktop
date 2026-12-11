use std::{cell::Cell, rc::Rc};

use gpui_kit::{
    BoxShadow, Context, Div, EventEmitter, FocusHandle, InteractiveElement, IntoElement,
    KeyDownEvent, MouseButton, ParentElement, Pixels, Render, Role, SharedString, Stateful,
    StatefulInteractiveElement, Styled, Subscription, Window, anchored, base::ElementExt, deferred,
    div, point, prelude::FluentBuilder, px,
};

use crate::{
    Availability, Theme,
    icons::{icon, octicons},
    list::navigation::{Extent, Motion, destination},
    style::KitStyled,
    tokens::{Tokens, form},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectEvent {
    Changed(usize),
}

pub struct Select {
    label: Option<SharedString>,
    accessibility_label: Option<SharedString>,
    options: Vec<SharedString>,
    selected_index: Option<usize>,
    highlighted_index: Option<usize>,
    availability: Availability,
    is_open: bool,
    focus: FocusHandle,
    trigger_width: Rc<Cell<Pixels>>,
    _blur_subscription: Subscription,
}

impl EventEmitter<SelectEvent> for Select {}

impl Select {
    pub fn new(
        options: Vec<SharedString>,
        selected_index: Option<usize>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let focus = cx.focus_handle().tab_stop(true);
        let blur = cx.on_blur(&focus, window, |this, _window, cx| this.close(cx));
        Self {
            label: None,
            accessibility_label: None,
            options,
            selected_index,
            highlighted_index: None,
            availability: Availability::Enabled,
            is_open: false,
            focus,
            trigger_width: Rc::new(Cell::new(px(0.0))),
            _blur_subscription: blur,
        }
    }

    pub fn set_label(&mut self, label: impl Into<SharedString>, cx: &mut Context<'_, Self>) {
        self.label = Some(label.into());
        cx.notify();
    }

    pub fn set_accessibility_label(
        &mut self,
        label: impl Into<SharedString>,
        cx: &mut Context<'_, Self>,
    ) {
        self.accessibility_label = Some(label.into());
        cx.notify();
    }

    pub fn set_options(
        &mut self,
        options: Vec<SharedString>,
        selected_index: Option<usize>,
        cx: &mut Context<'_, Self>,
    ) {
        self.options = options;
        self.selected_index = selected_index;
        self.highlighted_index = None;
        cx.notify();
    }

    pub fn set_availability(&mut self, availability: Availability, cx: &mut Context<'_, Self>) {
        self.availability = availability;
        if !availability.is_enabled() {
            self.is_open = false;
        }
        cx.notify();
    }

    pub const fn selected_index(&self) -> Option<usize> {
        self.selected_index
    }

    pub fn set_selected_index(&mut self, index: Option<usize>, cx: &mut Context<'_, Self>) {
        self.selected_index = index.filter(|&index| index < self.options.len());
        cx.notify();
    }

    fn selected_text(&self) -> SharedString {
        self.selected_index
            .and_then(|index| self.options.get(index))
            .cloned()
            .unwrap_or_default()
    }

    pub fn open(&mut self, cx: &mut Context<'_, Self>) {
        if !self.availability.is_enabled() || self.options.is_empty() {
            return;
        }
        self.is_open = true;
        self.highlighted_index = self.selected_index;
        cx.notify();
    }

    fn close(&mut self, cx: &mut Context<'_, Self>) {
        if self.is_open {
            self.is_open = false;
            cx.notify();
        }
    }

    fn choose(&mut self, index: usize, cx: &mut Context<'_, Self>) {
        if index >= self.options.len() {
            return;
        }
        self.is_open = false;
        if self.selected_index != Some(index) {
            self.selected_index = Some(index);
            cx.emit(SelectEvent::Changed(index));
        }
        cx.notify();
    }

    fn highlight(&mut self, index: usize, cx: &mut Context<'_, Self>) {
        if self.highlighted_index != Some(index) {
            self.highlighted_index = Some(index);
            cx.notify();
        }
    }

    fn step(&self, motion: Motion, from: Option<usize>) -> Option<usize> {
        let extent = Extent {
            row_count: self.options.len(),
            page_size: 1,
        };
        let stepped = destination(motion, from, extent, &|_| true)?;
        let wrapped = match (motion, from) {
            (Motion::Next, Some(from)) => stepped < from,
            (Motion::Previous, Some(from)) => stepped > from,
            (Motion::Next | Motion::Previous, None)
            | (Motion::First | Motion::Last | Motion::PageUp | Motion::PageDown, _) => false,
        };
        (!wrapped).then_some(stepped)
    }

    fn on_key(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<'_, Self>) {
        if !self.availability.is_enabled() {
            return;
        }
        let key = event.keystroke.key.as_str();
        let is_handled = if self.is_open {
            self.on_open_key(key, cx)
        } else {
            self.on_closed_key(key, event.keystroke.modifiers.alt, cx)
        };
        if is_handled {
            cx.stop_propagation();
        }
    }

    fn on_open_key(&mut self, key: &str, cx: &mut Context<'_, Self>) -> bool {
        match (key, Motion::for_key(key)) {
            ("escape", _) => self.close(cx),
            ("enter" | "space", _) => match self.highlighted_index {
                Some(index) => self.choose(index, cx),
                None => self.close(cx),
            },
            (_, Some(motion)) => {
                if let Some(index) = self.step(motion, self.highlighted_index) {
                    self.highlight(index, cx);
                }
            }
            (_, None) => return false,
        }
        true
    }

    fn on_closed_key(&mut self, key: &str, is_alt_held: bool, cx: &mut Context<'_, Self>) -> bool {
        match (key, Motion::for_key(key)) {
            ("space", _) => self.open(cx),
            (_, Some(Motion::Next | Motion::Previous)) if is_alt_held => self.open(cx),
            (_, Some(motion)) => {
                if let Some(index) = self.step(motion, self.selected_index) {
                    self.choose(index, cx);
                }
            }
            (_, None) => return false,
        }
        true
    }

    fn toggle(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.focus.focus(window, cx);
        if self.is_open {
            self.close(cx);
        } else {
            self.open(cx);
        }
    }

    fn trigger(&self, window: &Window, cx: &mut Context<'_, Self>) -> Stateful<Div> {
        let tokens = Theme::tokens(cx);
        let is_enabled = self.availability.is_enabled();
        let is_focused = self.focus.is_focused(window);
        let text = self.selected_text();
        let width = Rc::clone(&self.trigger_width);
        let text_color = if is_enabled {
            tokens.text_color
        } else {
            tokens.text_secondary_color
        };
        frame(is_enabled, is_focused, tokens)
            .role(Role::ComboBox)
            .aria_expanded(self.is_open)
            .aria_value(text.clone())
            .when_some(
                self.label
                    .clone()
                    .or_else(|| self.accessibility_label.clone()),
                StatefulInteractiveElement::aria_label,
            )
            .track_focus(&self.focus)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _event, window, cx| this.toggle(window, cx)),
            )
            .on_key_down(cx.listener(Self::on_key))
            .on_prepaint(move |bounds, _window, _cx| width.set(bounds.size.width))
            .child(div().flex_1().min_w_0().truncate().child(text))
            .child(div().flex().flex_none().px(form::SELECT_ARROW_INSET).child(
                icon(octicons::CHEVRON_DOWN, form::SELECT_ARROW_HEIGHT).text_color(text_color),
            ))
    }

    fn popup(&self, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let options = self.options.iter().enumerate().map(|(index, option)| {
            let is_highlighted = self.highlighted_index == Some(index);
            div()
                .id(("select-option", index))
                .role(Role::ListBoxOption)
                .aria_selected(self.selected_index == Some(index))
                .flex()
                .flex_none()
                .items_center()
                .h(form::SELECT_OPTION_HEIGHT)
                .px(form::SELECT_TEXT_INSET)
                .truncate()
                .when(is_highlighted, |option| {
                    option
                        .bg(form::SELECT_HIGHLIGHT_BACKGROUND_COLOR)
                        .text_color(form::SELECT_HIGHLIGHT_TEXT_COLOR)
                })
                .on_mouse_move(cx.listener(move |this, _event, _window, cx| {
                    this.highlight(index, cx);
                }))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _event, _window, cx| this.choose(index, cx)),
                )
                .child(option.clone())
        });

        div()
            .id("select-popup")
            .role(Role::ListBox)
            .occlude()
            .flex()
            .flex_col()
            .min_w(self.trigger_width.get())
            .max_h(form::SELECT_POPUP_MAXIMUM_HEIGHT)
            .overflow_y_scroll()
            .border_1()
            .border_color(Theme::controls(cx).border)
            .bg(tokens.box_background_color)
            .text_color(tokens.text_color)
            .on_mouse_down_out(cx.listener(|this, _event, _window, cx| this.close(cx)))
            .children(options)
    }
}

fn frame(is_enabled: bool, is_focused: bool, tokens: &Tokens) -> Stateful<Div> {
    let focus_shadow = BoxShadow {
        color: tokens.text_field_focus_shadow_color.into(),
        offset: point(px(0.0), px(0.0)),
        blur_radius: px(0.0),
        spread_radius: px(1.0),
        inset: false,
    };
    div()
        .id("select-trigger")
        .flex()
        .items_center()
        .w_full()
        .h(tokens.text_field_height)
        .pl(form::SELECT_TEXT_INSET)
        .bordered(tokens.contrast_border)
        .rounded(tokens.border_radius)
        .bg(tokens.box_background_color)
        .when(is_focused, |frame| {
            frame
                .border_color(tokens.focus_color)
                .shadow(vec![focus_shadow])
        })
        .when(!is_enabled, |frame| {
            frame
                .bg(tokens.box_alt_background_color)
                .text_color(tokens.text_secondary_color)
        })
}

impl Render for Select {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let label = self
            .label
            .clone()
            .map(|label| div().mb(tokens.spacing_third).truncate().child(label));
        let popup = self.is_open.then(|| {
            div().absolute().top_full().left_0().child(
                deferred(anchored().snap_to_window().child(self.popup(cx)))
                    .with_priority(usize::from(tokens.foldout_z_index)),
            )
        });

        div()
            .flex()
            .flex_col()
            .flex_grow(1.0)
            .min_w_0()
            .children(label)
            .child(
                div()
                    .relative()
                    .child(self.trigger(window, cx))
                    .children(popup),
            )
    }
}
