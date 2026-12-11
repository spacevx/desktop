use gpui_kit::{
    AnyElement, App, ElementId, Entity, IntoElement, ParentElement, Pixels, RenderOnce,
    SharedString, Styled, Window,
    base::input::{Textarea, TextareaState},
    div, px,
};

use crate::{
    Theme,
    text_box::{FieldFocus, field_label, text_field_frame},
    tokens::form,
};

#[derive(IntoElement)]
pub struct TextArea {
    id: ElementId,
    state: Entity<TextareaState>,
    label: Option<SharedString>,
    accessibility_label: Option<SharedString>,
    height: Option<Pixels>,
    footer: Option<AnyElement>,
    bottom_corners: BottomCorners,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum BottomCorners {
    #[default]
    Rounded,
    Square,
}

impl TextArea {
    pub fn new(id: impl Into<ElementId>, state: &Entity<TextareaState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            label: None,
            accessibility_label: None,
            height: None,
            footer: None,
            bottom_corners: BottomCorners::Rounded,
        }
    }

    #[must_use]
    pub const fn square_bottom_corners(mut self) -> Self {
        self.bottom_corners = BottomCorners::Square;
        self
    }

    #[must_use]
    pub const fn height(mut self, height: Pixels) -> Self {
        self.height = Some(height);
        self
    }

    #[must_use]
    pub fn footer(mut self, footer: impl IntoElement) -> Self {
        self.footer = Some(footer.into_any_element());
        self
    }

    #[must_use]
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    #[must_use]
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }
}

impl RenderOnce for TextArea {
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
        let frame = text_field_frame(self.id, name, focus, tokens);
        let frame = match self.bottom_corners {
            BottomCorners::Rounded => frame,
            BottomCorners::Square => frame.rounded_bl(px(0.0)).rounded_br(px(0.0)),
        };

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .children(field_label(self.label, tokens))
            .child(match (self.height, self.footer) {
                (None, None) => frame
                    .min_h(form::TEXT_AREA_MINIMUM_HEIGHT)
                    .child(Textarea::new(&self.state)),
                (height, footer) => frame
                    .flex_col()
                    .px_0()
                    .overflow_hidden()
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .px(tokens.spacing_half)
                            .h(height.unwrap_or(form::TEXT_AREA_MINIMUM_HEIGHT))
                            .child(Textarea::new(&self.state)),
                    )
                    .children(footer),
            })
    }
}
