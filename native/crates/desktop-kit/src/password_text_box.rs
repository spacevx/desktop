use gpui_kit::{
    App, ElementId, Entity, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window,
    base::{self, input::InputState},
    div,
};

use crate::{
    TextBox, Theme, TooltipDirection, TooltipExt,
    icons::{icon, octicons},
    tokens::credentials as metrics,
};

const TOGGLE_LABEL: &str = "Toggle password visibility";

#[derive(IntoElement)]
pub struct PasswordTextBox {
    id: ElementId,
    state: Entity<InputState>,
    label: Option<SharedString>,
}

impl PasswordTextBox {
    pub fn new(id: impl Into<ElementId>, state: &Entity<InputState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            label: None,
        }
    }

    #[must_use]
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
}

fn visibility_toggle(state: &Entity<InputState>, is_masked: bool, cx: &App) -> impl IntoElement {
    let tokens = Theme::tokens(cx);
    let symbol = if is_masked {
        octicons::EYE_CLOSED
    } else {
        octicons::EYE
    };
    let state = state.clone();
    base::Button::new("password-visibility")
        .accessibility_label(TOGGLE_LABEL)
        .absolute()
        .bottom_0()
        .right_0()
        .flex()
        .items_center()
        .justify_center()
        .h(tokens.text_field_height)
        .px(metrics::PASSWORD_TOGGLE_HORIZONTAL_PADDING)
        .cursor_pointer()
        .on_click(move |_event, window, cx| {
            state.update(cx, |state, cx| {
                state.toggle_masked(window, cx);
                state.focus(window, cx);
            });
        })
        .with_tooltip(TOGGLE_LABEL, TooltipDirection::North)
        .child(
            icon(symbol, metrics::PASSWORD_TOGGLE_ICON_HEIGHT)
                .text_color(tokens.text_secondary_color),
        )
}

impl RenderOnce for PasswordTextBox {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let is_masked = self.state.read(cx).presentation().is_masked();
        let mut text_box = TextBox::new(self.id, &self.state).trailing_inset(tokens.spacing_triple);
        if let Some(label) = self.label {
            text_box = text_box.label(label);
        }
        div()
            .relative()
            .flex()
            .flex_1()
            .min_w_0()
            .child(text_box)
            .child(visibility_toggle(&self.state, is_masked, cx))
    }
}
