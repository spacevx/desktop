use gpui_kit::{
    App, ElementId, Entity, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window,
    base::input::{Textarea, TextareaState},
    div,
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
}

impl TextArea {
    pub fn new(id: impl Into<ElementId>, state: &Entity<TextareaState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            label: None,
            accessibility_label: None,
        }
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

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .children(field_label(self.label, tokens))
            .child(
                text_field_frame(self.id, name, focus, tokens)
                    .min_h(form::TEXT_AREA_MINIMUM_HEIGHT)
                    .child(Textarea::new(&self.state)),
            )
    }
}
