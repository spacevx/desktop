use std::rc::Rc;

use gpui_kit::{
    App, BoxShadow, ElementId, Entity, IntoElement, ParentElement, Pixels, RenderOnce,
    SharedString, Styled, Window,
    base::{
        self, InputBase,
        input::{Input, InputState},
    },
    div, point,
    prelude::FluentBuilder,
    px,
};

use crate::{
    Theme,
    icons::{icon, octicons},
    style::KitStyled,
    tokens::{Tokens, layout},
};

pub(crate) type ClearHandler = Rc<dyn Fn(&mut Window, &mut App)>;

const CLEAR_LABEL: &str = "Clear";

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
    leading_corners: LeadingCorners,
    on_clear: Option<ClearHandler>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum LeadingCorners {
    #[default]
    Rounded,
    Square,
}

impl TextBox {
    pub fn new(id: impl Into<ElementId>, state: &Entity<InputState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            label: None,
            accessibility_label: None,
            trailing_inset: None,
            leading_corners: LeadingCorners::Rounded,
            on_clear: None,
        }
    }

    #[must_use]
    pub const fn square_leading_corners(mut self) -> Self {
        self.leading_corners = LeadingCorners::Square;
        self
    }

    #[must_use]
    pub fn on_clear(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_clear = Some(Rc::new(handler));
        self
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

        let has_value = !self.state.read(cx).value().is_empty();
        let clear = self
            .on_clear
            .filter(|_| has_value)
            .map(|handler| clear_button(&self.state, handler, tokens));
        let trailing_inset = self
            .trailing_inset
            .or_else(|| clear.is_some().then_some(tokens.text_field_height));
        let frame = text_field_frame(self.id, name, focus, tokens)
            .items_center()
            .h(tokens.text_field_height)
            .when_some(trailing_inset, Styled::pr)
            .when(self.leading_corners == LeadingCorners::Square, |frame| {
                frame.rounded_tl(px(0.0)).rounded_bl(px(0.0))
            })
            .child(Input::new(&self.state));

        div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .children(field_label(self.label, tokens))
            .child(frame)
            .children(clear)
    }
}

pub(crate) fn clear_button(
    state: &Entity<InputState>,
    handler: ClearHandler,
    tokens: &Tokens,
) -> impl IntoElement + use<> {
    let state = state.clone();
    base::Button::new("text-box-clear")
        .accessibility_label(CLEAR_LABEL)
        .absolute()
        .bottom_0()
        .right(layout::TEXT_BOX_CLEAR_BUTTON_INSET)
        .flex()
        .items_center()
        .justify_center()
        .size(tokens.text_field_height)
        .cursor_pointer()
        .on_click(move |_event, window, cx| {
            state.update(cx, |state, cx| {
                state.set_value(SharedString::default(), window, cx);
                state.focus(window, cx);
            });
            handler(window, cx);
        })
        .child(icon(octicons::X, layout::TEXT_BOX_CLEAR_ICON_HEIGHT).text_color(tokens.text_color))
}
