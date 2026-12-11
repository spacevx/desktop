use std::rc::Rc;

use desktop_kit::{
    Theme,
    scroll::{ScrollbarVisibility, scrollbar},
    tokens::{Tokens, diff as metrics, form},
};
use desktop_state::{DiffBody, DiffLayout};
use gpui_kit::{
    AnyElement, App, Bounds, Context, Div, InteractiveElement, IntoElement, KeyDownEvent,
    ListOffset, MouseButton, ParentElement, Pixels, Role, SharedString, StatefulInteractiveElement,
    Styled, Window, base::ElementExt, div, list, prelude::FluentBuilder,
};

use super::{
    ChangesPane, RowLayout, ScrollbarSpace, ShownDiff,
    header::HeaderModel,
    loading::{self, LoadingState},
    panels,
    row_events::{RowContext, RowPosition},
    rows::unified_row,
    split_rows::split_row,
    warning,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ScrollMotion {
    LineUp,
    LineDown,
    PageUp,
    PageDown,
    Start,
    End,
}

impl ScrollMotion {
    pub(crate) fn of_key(key: &str) -> Option<Self> {
        match key {
            "up" => Some(Self::LineUp),
            "down" => Some(Self::LineDown),
            "pageup" => Some(Self::PageUp),
            "pagedown" => Some(Self::PageDown),
            "home" => Some(Self::Start),
            "end" => Some(Self::End),
            _ => None,
        }
    }
}

pub(crate) fn page_distance(viewport_height: Pixels) -> Pixels {
    (viewport_height * metrics::KEYBOARD_PAGE_FRACTION).max(metrics::KEYBOARD_LINE_SCROLL)
}

pub(crate) fn focus_outline(tokens: &Tokens) -> Div {
    div()
        .absolute()
        .inset_0()
        .rounded(tokens.border_radius)
        .border(form::FOCUS_RING_WIDTH)
        .border_color(tokens.focus_color)
}

pub(crate) fn row_count(body: &DiffBody, layout: DiffLayout) -> usize {
    match body {
        DiffBody::Text(text) => match layout {
            DiffLayout::Unified => text.rows.len(),
            DiffLayout::SideBySide => text.split_rows.len(),
        },
        DiffBody::Empty(_)
        | DiffBody::Binary
        | DiffBody::TooLarge
        | DiffBody::Unrenderable
        | DiffBody::Image(_)
        | DiffBody::Submodule(_) => 0,
    }
}

impl ChangesPane {
    fn scroll(&mut self, motion: ScrollMotion, cx: &mut Context<'_, Self>) {
        let page = page_distance(self.list.viewport_bounds().size.height);
        match motion {
            ScrollMotion::LineUp => self.list.scroll_by(-metrics::KEYBOARD_LINE_SCROLL),
            ScrollMotion::LineDown => self.list.scroll_by(metrics::KEYBOARD_LINE_SCROLL),
            ScrollMotion::PageUp => self.list.scroll_by(-page),
            ScrollMotion::PageDown => self.list.scroll_by(page),
            ScrollMotion::Start => self.list.scroll_to(ListOffset::default()),
            ScrollMotion::End => self.list.scroll_to_end(),
        }
        cx.notify();
    }

    fn on_key_down(
        &mut self,
        event: &KeyDownEvent,
        _window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if event.keystroke.modifiers.modified() {
            return;
        }
        if let Some(motion) = ScrollMotion::of_key(&event.keystroke.key) {
            self.scroll(motion, cx);
            cx.stop_propagation();
        }
    }

    fn is_scrollable(&self) -> bool {
        let overflow = self.list.max_offset_for_scrollbar().y;
        if self.list.viewport_bounds().size.height > Pixels::ZERO {
            overflow > Pixels::ZERO
        } else {
            overflow > self.size.get().height
        }
    }

    fn row_layout_tracker(
        &self,
        is_scrollable: bool,
        cx: &Context<'_, Self>,
    ) -> impl FnOnce(Bounds<Pixels>, &mut Window, &mut App) + 'static {
        let recorded = Rc::clone(&self.row_layout);
        let entity = cx.weak_entity();
        let scrollbar = if is_scrollable {
            ScrollbarSpace::Reserved
        } else {
            ScrollbarSpace::Unreserved
        };
        move |bounds, window, _cx| {
            let layout = RowLayout {
                width: bounds.size.width,
                scrollbar,
            };
            if recorded.replace(layout) != layout {
                window.on_next_frame(move |_window, cx| {
                    entity
                        .update(cx, |this, cx| this.restore_row_hints(cx))
                        .ok();
                });
            }
        }
    }

    fn row(&self, index: usize, cx: &Context<'_, Self>) -> AnyElement {
        let (Some(shown), Some(text)) = (self.shown.as_ref(), self.text_rows()) else {
            return div().into_any_element();
        };
        let layout = self.interaction.options.layout;
        let position = if index.saturating_add(1) == row_count(&shown.body, layout) {
            RowPosition::Last
        } else {
            RowPosition::Inner
        };
        let ctx = RowContext {
            tokens: Theme::tokens(cx),
            digits: text.line_number_digits,
            interactivity: self.interaction.interactivity(),
            selection: &shown.file.selection,
            drag: self.interaction.drag.as_ref(),
            hovered_group: self.interaction.hovered_group,
            hint: self.interaction.hint,
            handler: Self::row_handler(cx),
            index,
            position,
            syntax: self.syntax.as_deref(),
        };
        let row = match layout {
            DiffLayout::Unified => text.rows.get(index).map(|row| unified_row(&ctx, row)),
            DiffLayout::SideBySide => text
                .split_rows
                .get(index)
                .map(|split| split_row(&ctx, *split, &text.rows)),
        };
        row.unwrap_or_else(|| div().into_any_element())
    }

    fn row_list(&self, is_scrollable: bool, cx: &mut Context<'_, Self>) -> Div {
        let tokens = Theme::tokens(cx);
        let rows = list(
            self.list.clone(),
            cx.processor(|this, index: usize, _window, cx| this.row(index, cx)),
        )
        .size_full()
        .when(is_scrollable, |rows| rows.pr(tokens.win32_scroll_bar_size));
        div()
            .size_full()
            .child(rows)
            .on_prepaint(self.row_layout_tracker(is_scrollable, cx))
    }

    fn text_view(
        &self,
        shown: &ShownDiff,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        let tokens = Theme::tokens(cx);
        let is_scrollable = self.is_scrollable();
        let has_focus_ring = self.focus.is_focused(window) && window.last_input_was_keyboard();
        let label = self
            .header
            .as_ref()
            .map_or_else(SharedString::default, HeaderModel::diff_label);
        let grid = div()
            .id("diff-rows")
            .role(Role::List)
            .aria_label(label)
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key_down))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| this.finish_drag(cx)),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| this.finish_drag(cx)),
            )
            .on_hover(cx.listener(|this, is_hovered: &bool, _, cx| {
                if !*is_hovered {
                    this.clear_hover(cx);
                }
            }))
            .relative()
            .flex_1()
            .min_h_0()
            .child(self.row_list(is_scrollable, cx))
            .when(is_scrollable, |grid| {
                grid.child(scrollbar(&self.list, ScrollbarVisibility::Always, tokens))
            })
            .when(has_focus_ring, |grid| grid.child(focus_outline(tokens)));
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .children(warning::container(&shown.warnings, tokens))
            .child(grid)
            .into_any_element()
    }

    fn body_view(
        &self,
        shown: &ShownDiff,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        let tokens = Theme::tokens(cx);
        match &shown.body {
            DiffBody::Text(_) => self.text_view(shown, window, cx),
            DiffBody::Empty(message) => panels::empty_diff(*message, tokens),
            DiffBody::Binary => panels::binary(
                cx.listener(|this, _, _, cx| this.reveal_shown_file(cx)),
                self.loading,
                tokens,
            ),
            DiffBody::TooLarge => panels::too_large(
                cx.listener(|this, _, _, cx| this.show_large_diff(cx)),
                tokens,
            ),
            DiffBody::Unrenderable => panels::unrenderable(tokens),
            DiffBody::Image(_) | DiffBody::Submodule(_) => shown
                .view
                .clone()
                .map_or_else(|| div().into_any_element(), IntoElement::into_any_element),
        }
    }

    pub(super) fn diff_view(&self, window: &Window, cx: &mut Context<'_, Self>) -> AnyElement {
        let tokens = Theme::tokens(cx);
        let (is_faded, has_indicator) = match (self.loading, self.shown.is_some()) {
            (LoadingState::Idle, _) | (LoadingState::Loading, true) => (false, false),
            (LoadingState::Loading | LoadingState::Slow, false) => (false, true),
            (LoadingState::Slow, true) => (true, true),
        };
        let body = self.shown.as_ref().map(|shown| {
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .when(is_faded, |body| {
                    body.opacity(metrics::LOADING_FADED_OPACITY)
                })
                .child(self.body_view(shown, window, cx))
        });
        div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .children(body)
            .when(has_indicator, |view| view.child(loading::indicator(tokens)))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use desktop_kit::tokens::diff as metrics;
    use desktop_state::{DiffBody, DiffLayout, EmptyDiffMessage};
    use gpui_kit::px;

    use super::{ScrollMotion, page_distance, row_count};

    #[test]
    fn maps_navigation_keys_to_scroll_motions() {
        assert_eq!(ScrollMotion::of_key("up"), Some(ScrollMotion::LineUp));
        assert_eq!(
            ScrollMotion::of_key("pagedown"),
            Some(ScrollMotion::PageDown)
        );
        assert_eq!(ScrollMotion::of_key("home"), Some(ScrollMotion::Start));
        assert_eq!(ScrollMotion::of_key("end"), Some(ScrollMotion::End));
        assert_eq!(ScrollMotion::of_key("a"), None);
    }

    #[test]
    fn scrolls_by_most_of_the_viewport_for_a_page() {
        assert_eq!(page_distance(px(400.0)), px(350.0));
        assert_eq!(page_distance(px(0.0)), metrics::KEYBOARD_LINE_SCROLL);
    }

    #[test]
    fn only_text_diffs_have_rows() {
        let layout = DiffLayout::Unified;
        assert_eq!(row_count(&DiffBody::Binary, layout), 0);
        assert_eq!(
            row_count(&DiffBody::Empty(EmptyDiffMessage::EmptyFile), layout),
            0
        );
    }
}
