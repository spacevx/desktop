use std::rc::Rc;

use desktop_kit::{
    Availability, Theme, TooltipDirection, TooltipExt,
    style::{KitStyled, RingOffset},
    tokens::form,
};
use desktop_state::MessagePart;
use gpui_kit::{
    AnyElement, App, InteractiveElement, IntoElement, ParentElement, RenderOnce, SharedString,
    Styled, Window, base, div, prelude::FluentBuilder,
};

use crate::rich_text::{plain_text, rich_text};

type SubmitHandler = Rc<dyn Fn(&mut Window, &mut App)>;

#[derive(IntoElement)]
pub(super) struct SubmitButton {
    pub(super) label: Vec<MessagePart>,
    pub(super) availability: Availability,
    pub(super) tooltip: Option<&'static str>,
    pub(super) on_submit: SubmitHandler,
}

impl RenderOnce for SubmitButton {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let is_enabled = self.availability.is_enabled();
        let hover = tokens.button_hover_background;
        let on_submit = self.on_submit;
        let button = base::Button::new("cherry-pick-submit")
            .disabled(!is_enabled)
            .flex()
            .w_full()
            .items_center()
            .justify_center()
            .p(tokens.spacing_half)
            .border_1()
            .border_color(tokens.button_background)
            .rounded(tokens.button_border_radius)
            .bg(tokens.button_background)
            .text_color(tokens.button_text_color)
            .when(is_enabled, |button| {
                button.hover(move |style| style.bg(hover))
            })
            .focus_visible(|style| {
                style.focus_ring(
                    tokens,
                    RingOffset::Outside(form::BUTTON_FOCUS_RING_OFFSET),
                    tokens.background_color,
                )
            })
            .styles(|styles| styles.disabled(|style| style.opacity(form::DISABLED_OPACITY)))
            .accessibility_label(SharedString::from(plain_text(&self.label)))
            .child(div().min_w_0().truncate().child(rich_text(&self.label)))
            .on_click(move |_event, window, cx| on_submit(window, cx));
        let wrapper = div()
            .id("cherry-pick-submit-tooltip")
            .w_full()
            .child(button);
        match self.tooltip {
            Some(tooltip) => wrapper
                .with_tooltip(tooltip, TooltipDirection::North)
                .into_any_element(),
            None => wrapper.into_any_element(),
        }
    }
}

pub(super) fn submit_button(
    label: Vec<MessagePart>,
    availability: Availability,
    tooltip: Option<&'static str>,
    on_submit: SubmitHandler,
) -> AnyElement {
    SubmitButton {
        label,
        availability,
        tooltip,
        on_submit,
    }
    .into_any_element()
}
