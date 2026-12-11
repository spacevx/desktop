use gpui_kit::{
    AnyElement, App, ClickEvent, ElementId, InteractiveElement, IntoElement, ParentElement,
    RenderOnce, SharedString, Styled, Window, base, prelude::FluentBuilder,
};

use crate::{
    Availability, Theme,
    style::{KitStyled, RingOffset},
    tokens::form,
};

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct LinkButton {
    id: ElementId,
    label: SharedString,
    uri: Option<SharedString>,
    availability: Availability,
    on_click: Option<ClickHandler>,
    children: Vec<AnyElement>,
}

impl LinkButton {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            uri: None,
            availability: Availability::default(),
            on_click: None,
            children: Vec::new(),
        }
    }

    #[must_use]
    pub fn uri(mut self, uri: impl Into<SharedString>) -> Self {
        self.uri = Some(uri.into());
        self
    }

    #[must_use]
    pub const fn availability(mut self, availability: Availability) -> Self {
        self.availability = availability;
        self
    }

    #[must_use]
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }
}

impl ParentElement for LinkButton {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for LinkButton {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let is_enabled = self.availability.is_enabled();

        base::Link::new(self.id)
            .disabled(!is_enabled)
            .flex()
            .flex_none()
            .items_center()
            .gap(tokens.spacing_half)
            .text_color(tokens.link_button_color)
            .when(is_enabled, |link| {
                link.cursor_pointer().hover(Styled::underline)
            })
            .focus_visible(|style| {
                style.focus_ring(
                    tokens,
                    RingOffset::Outside(gpui_kit::px(0.0)),
                    tokens.background_color,
                )
            })
            .styles(|styles| styles.disabled(|style| style.opacity(form::DISABLED_OPACITY)))
            .when_some(self.uri, |link, uri| {
                link.href(uri)
                    .open_with(|href, _event, _window, cx| cx.open_url(href))
            })
            .when_some(self.on_click, base::Link::on_activate)
            .accessibility_label(self.label.clone())
            .child(self.label)
            .children(self.children)
    }
}
