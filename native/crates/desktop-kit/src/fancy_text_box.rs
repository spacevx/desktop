use std::rc::Rc;

use gpui_kit::{
    App, ElementId, Entity, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window,
    base::input::{Input, InputState},
    div,
    prelude::FluentBuilder,
    px,
};

use crate::{
    Theme,
    icons::{IconSymbol, icon},
    style::KitStyled,
    text_box::{ClearHandler, FieldFocus, clear_button, text_field_frame},
    tokens::history as fancy,
};

#[derive(IntoElement)]
pub struct FancyTextBox {
    id: ElementId,
    state: Entity<InputState>,
    symbol: IconSymbol,
    accessibility_label: SharedString,
    on_clear: Option<ClearHandler>,
}

impl FancyTextBox {
    pub fn new(
        id: impl Into<ElementId>,
        state: &Entity<InputState>,
        symbol: IconSymbol,
        accessibility_label: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            symbol,
            accessibility_label: accessibility_label.into(),
            on_clear: None,
        }
    }

    #[must_use]
    pub fn on_clear(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_clear = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for FancyTextBox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let state = self.state.read(cx);
        let presentation = state.presentation();
        let focus = FieldFocus {
            is_focused: presentation.focus_handle().is_focused(window),
            is_disabled: !presentation.is_editable(),
        };
        let has_value = !state.value().is_empty();
        let clear = self
            .on_clear
            .filter(|_| has_value && !focus.is_disabled)
            .map(|handler| clear_button(&self.state, handler, tokens));
        let icon_color = if focus.is_disabled {
            tokens.text_secondary_color
        } else {
            tokens.text_color
        };
        let symbol = div()
            .flex()
            .flex_none()
            .items_center()
            .pl(fancy::FANCY_ICON_LEFT_PADDING)
            .when(!focus.is_focused, |symbol| {
                symbol.opacity(fancy::FANCY_ICON_OPACITY)
            })
            .child(icon(self.symbol, fancy::FANCY_ICON_HEIGHT).text_color(icon_color));
        let field = div()
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .px(tokens.spacing_half)
            .when(clear.is_some(), |field| field.pr(tokens.text_field_height))
            .child(Input::new(&self.state));
        let frame = text_field_frame(self.id, self.accessibility_label, focus, tokens)
            .bordered(tokens.base_border)
            .px(px(0.0))
            .items_center()
            .h(tokens.text_field_height)
            .child(symbol)
            .child(field);
        div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .child(frame)
            .children(clear)
    }
}
