use gpui_kit::{
    App, BoxShadow, ElementId, Entity, IntoElement, ParentElement, Pixels, RenderOnce,
    SharedString, Styled, Window,
    base::{
        InputBase,
        input::{Input, InputState},
    },
    div, point,
    prelude::FluentBuilder,
    px,
};

use crate::{Theme, style::KitStyled, tokens::Tokens};

pub(crate) fn text_field_frame(
    id: ElementId,
    label: SharedString,
    focus: FieldFocus,
    tokens: &Tokens,
) -> InputBase {
    let focus_shadow = BoxShadow {
        color: tokens.text_field_focus_shadow_color.into(),
        offset: point(px(0.0), px(0.0)),
        blur_radius: px(0.0),
        spread_radius: px(1.0),
        inset: false,
    };
    InputBase::new(id)
        .accessibility_label(label)
        .focused(focus.is_focused)
        .disabled(focus.is_disabled)
        .flex()
        .px(tokens.spacing_half)
        .bordered(tokens.contrast_border)
        .rounded(tokens.border_radius)
        .bg(tokens.box_background_color)
        .styles(|styles| {
            styles
                .focused(|style| {
                    style
                        .border_color(tokens.focus_color)
                        .shadow(vec![focus_shadow])
                })
                .disabled(|style| {
                    style
                        .bg(tokens.box_alt_background_color)
                        .text_color(tokens.text_secondary_color)
                })
        })
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct FieldFocus {
    pub(crate) is_focused: bool,
    pub(crate) is_disabled: bool,
}

pub(crate) fn field_label(
    label: Option<SharedString>,
    tokens: &Tokens,
) -> Option<impl IntoElement> {
    label.map(|label| div().mb(tokens.spacing_third).child(label))
}

#[derive(IntoElement)]
pub struct TextBox {
    id: ElementId,
    state: Entity<InputState>,
    label: Option<SharedString>,
    accessibility_label: Option<SharedString>,
    trailing_inset: Option<Pixels>,
}

impl TextBox {
    pub fn new(id: impl Into<ElementId>, state: &Entity<InputState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            label: None,
            accessibility_label: None,
            trailing_inset: None,
        }
    }

    #[must_use]
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    #[must_use]
    pub const fn trailing_inset(mut self, inset: Pixels) -> Self {
        self.trailing_inset = Some(inset);
        self
    }

    #[must_use]
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }
}

impl RenderOnce for TextBox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let presentation = self.state.read(cx).presentation();
        let focus = FieldFocus {
            is_focused: presentation.focus_handle().is_focused(window),
            is_disabled: !presentation.is_editable(),
        };
        let name = self
            .accessibility_label
            .or_else(|| self.label.clone())
            .unwrap_or_else(|| presentation.placeholder().clone());

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .children(field_label(self.label, tokens))
            .child(
                text_field_frame(self.id, name, focus, tokens)
                    .items_center()
                    .h(tokens.text_field_height)
                    .when_some(self.trailing_inset, Styled::pr)
                    .child(Input::new(&self.state)),
            )
    }
}
