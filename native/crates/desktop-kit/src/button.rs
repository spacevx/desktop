use gpui_kit::{
    AnyElement, App, ClickEvent, ElementId, FocusHandle, InteractiveElement, IntoElement,
    ParentElement, Pixels, RenderOnce, Rgba, SharedString, Styled, Window, base,
    prelude::FluentBuilder,
};

use crate::{
    Availability, Theme,
    style::{KitStyled, RingOffset},
    tokens::{Tokens, form},
};

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonKind {
    #[default]
    Secondary,
    Primary,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonSize {
    #[default]
    Normal,
    Small,
}

struct Palette {
    text: Rgba,
    background: Rgba,
    border: Rgba,
    hover_background: Rgba,
    hover_border: Rgba,
}

impl Palette {
    const fn of(kind: ButtonKind, tokens: &Tokens) -> Self {
        match kind {
            ButtonKind::Secondary => Self {
                text: tokens.secondary_button_text_color,
                background: tokens.secondary_button_background,
                border: tokens.secondary_button_border_color,
                hover_background: tokens.secondary_button_hover_background,
                hover_border: tokens.secondary_button_hover_border_color,
            },
            ButtonKind::Primary => Self {
                text: tokens.button_text_color,
                background: tokens.button_background,
                border: tokens.button_background,
                hover_background: tokens.button_hover_background,
                hover_border: tokens.button_background,
            },
        }
    }
}

struct Metrics {
    height: Pixels,
    padding: Pixels,
    font_size: Pixels,
}

impl Metrics {
    const fn of(size: ButtonSize, tokens: &Tokens) -> Self {
        match size {
            ButtonSize::Normal => Self {
                height: tokens.button_height,
                padding: tokens.spacing,
                font_size: tokens.font_size,
            },
            ButtonSize::Small => Self {
                height: form::SMALL_BUTTON_HEIGHT,
                padding: tokens.spacing_half,
                font_size: tokens.font_size_sm,
            },
        }
    }
}

#[derive(IntoElement)]
pub struct Button {
    id: ElementId,
    kind: ButtonKind,
    size: ButtonSize,
    label: SharedString,
    is_label_visible: bool,
    availability: Availability,
    minimum_width: Option<Pixels>,
    accessibility_label: Option<SharedString>,
    focus: Option<FocusHandle>,
    on_click: Option<ClickHandler>,
    children: Vec<AnyElement>,
}

impl Button {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            is_label_visible: true,
            kind: ButtonKind::default(),
            size: ButtonSize::default(),
            availability: Availability::default(),
            minimum_width: None,
            accessibility_label: None,
            focus: None,
            on_click: None,
            children: Vec::new(),
        }
    }

    #[must_use]
    pub const fn without_visible_label(mut self) -> Self {
        self.is_label_visible = false;
        self
    }

    #[must_use]
    pub const fn kind(mut self, kind: ButtonKind) -> Self {
        self.kind = kind;
        self
    }

    #[must_use]
    pub const fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    #[must_use]
    pub const fn availability(mut self, availability: Availability) -> Self {
        self.availability = availability;
        self
    }

    #[must_use]
    pub const fn minimum_width(mut self, width: Pixels) -> Self {
        self.minimum_width = Some(width);
        self
    }

    #[must_use]
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    #[must_use]
    pub fn track_focus(mut self, focus: &FocusHandle) -> Self {
        self.focus = Some(focus.clone());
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

impl ParentElement for Button {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Button {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let palette = Palette::of(self.kind, tokens);
        let metrics = Metrics::of(self.size, tokens);
        let is_enabled = self.availability.is_enabled();
        let is_primary = self.kind == ButtonKind::Primary;
        let Palette {
            hover_background,
            hover_border,
            ..
        } = palette;

        base::Button::new(self.id)
            .disabled(!is_enabled)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .gap(tokens.spacing)
            .h(metrics.height)
            .px(metrics.padding)
            .border_1()
            .border_color(palette.border)
            .rounded(tokens.button_border_radius)
            .bg(palette.background)
            .text_color(palette.text)
            .text_size(metrics.font_size)
            .truncate()
            .when_some(self.minimum_width, Styled::min_w)
            .when(is_enabled, |button| {
                button.hover(|style| style.bg(hover_background).border_color(hover_border))
            })
            .when(is_primary, |button| {
                button.focus(|style| style.bg(hover_background))
            })
            .focus_visible(|style| {
                style.focus_ring(
                    tokens,
                    RingOffset::Outside(form::BUTTON_FOCUS_RING_OFFSET),
                    tokens.background_color,
                )
            })
            .styles(|styles| styles.disabled(|style| style.opacity(form::DISABLED_OPACITY)))
            .accessibility_label(
                self.accessibility_label
                    .unwrap_or_else(|| self.label.clone()),
            )
            .when_some(self.focus.as_ref(), base::Button::track_focus)
            .when_some(self.on_click, base::Button::on_click)
            .when(self.is_label_visible, |button| button.child(self.label))
            .children(self.children)
    }
}
