use std::rc::Rc;

use desktop_kit::{Availability, Button, ButtonKind, Theme, style::KitStyled, tokens::Tokens};
use gpui_kit::{
    App, ClickEvent, Div, FontWeight, InteractiveElement, IntoElement, ParentElement, RenderOnce,
    Role, SharedString, StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder,
};

use super::inline::{Inline, InlineFlow};

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ActionEmphasis {
    Normal,
    Primary,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum GroupPosition {
    Only,
    First,
    Middle,
    Last,
}

impl GroupPosition {
    pub(super) const fn of(index: usize, count: usize) -> Self {
        let is_first = index == 0;
        let is_last = index.saturating_add(1) >= count;
        match (is_first, is_last) {
            (true, true) => Self::Only,
            (true, false) => Self::First,
            (false, true) => Self::Last,
            (false, false) => Self::Middle,
        }
    }

    const fn has_top_radius(self) -> bool {
        matches!(self, Self::Only | Self::First)
    }

    const fn has_bottom_edge(self) -> bool {
        matches!(self, Self::Only | Self::Last)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ActionText {
    pub(super) title: SharedString,
    pub(super) description: Option<Rc<[Inline]>>,
    pub(super) discoverability: Rc<[Inline]>,
    pub(super) button: SharedString,
}

#[derive(IntoElement)]
pub(super) struct SuggestedAction {
    id: SharedString,
    text: ActionText,
    emphasis: ActionEmphasis,
    position: GroupPosition,
    availability: Availability,
    on_click: Option<ClickHandler>,
}

impl SuggestedAction {
    pub(super) fn new(id: &'static str, text: ActionText) -> Self {
        Self {
            id: SharedString::new_static(id),
            text,
            emphasis: ActionEmphasis::Normal,
            position: GroupPosition::Only,
            availability: Availability::Enabled,
            on_click: None,
        }
    }

    pub(super) const fn emphasis(mut self, emphasis: ActionEmphasis) -> Self {
        self.emphasis = emphasis;
        self
    }

    pub(super) const fn position(mut self, position: GroupPosition) -> Self {
        self.position = position;
        self
    }

    pub(super) const fn availability(mut self, availability: Availability) -> Self {
        self.availability = availability;
        self
    }

    pub(super) fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }

    fn frame(&self, tokens: &Tokens) -> Div {
        let border = tokens.base_border;
        let frame = div()
            .flex()
            .flex_row()
            .items_center()
            .p(tokens.spacing_double)
            .bordered(border)
            .when(!self.position.has_bottom_edge(), Styled::border_b_0)
            .when(self.position.has_top_radius(), |frame| {
                frame.rounded_t(tokens.border_radius)
            })
            .when(self.position.has_bottom_edge(), |frame| {
                frame.rounded_b(tokens.border_radius)
            });
        match self.emphasis {
            ActionEmphasis::Normal => frame,
            ActionEmphasis::Primary => frame
                .bg(tokens.primary_suggested_action_background)
                .border_color(tokens.primary_suggested_action_border_color),
        }
    }
}

impl RenderOnce for SuggestedAction {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let frame = self.frame(tokens);
        let Self {
            id,
            text,
            emphasis,
            availability,
            on_click,
            ..
        } = self;
        let kind = match emphasis {
            ActionEmphasis::Normal => ButtonKind::default(),
            ActionEmphasis::Primary => ButtonKind::Primary,
        };
        let description = text.description.map(|description| {
            div()
                .mb(tokens.spacing_half)
                .child(InlineFlow::new("suggested-action-description", description))
        });
        let discoverability = div()
            .text_color(tokens.text_secondary_color)
            .child(InlineFlow::new(
                "suggested-action-discoverability",
                text.discoverability,
            ));
        let wording = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .mr(tokens.spacing_double)
            .child(
                div()
                    .font_weight(FontWeight(f32::from(tokens.font_weight_semibold)))
                    .child(text.title.clone()),
            )
            .children(description)
            .child(discoverability);
        let button = Button::new("suggested-action-button", text.button)
            .kind(kind)
            .availability(availability)
            .when_some(on_click, |button, on_click| button.on_click(on_click));
        frame
            .id(id)
            .role(Role::Group)
            .aria_label(text.title)
            .child(wording)
            .child(div().flex_none().child(button))
    }
}

#[cfg(test)]
mod tests {
    use super::GroupPosition;

    #[test]
    fn places_an_action_within_its_group() {
        assert_eq!(GroupPosition::of(0, 1), GroupPosition::Only);
        assert_eq!(GroupPosition::of(0, 3), GroupPosition::First);
        assert_eq!(GroupPosition::of(1, 3), GroupPosition::Middle);
        assert_eq!(GroupPosition::of(2, 3), GroupPosition::Last);
        assert!(GroupPosition::First.has_top_radius());
        assert!(!GroupPosition::First.has_bottom_edge());
        assert!(GroupPosition::Last.has_bottom_edge());
    }
}
