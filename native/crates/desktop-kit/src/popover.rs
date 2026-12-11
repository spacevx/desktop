use gpui_kit::{
    Anchor, AnyElement, App, Edges, ElementId, IntoElement, ParentElement, Pixels, RenderOnce,
    Styled, Window, base, div, prelude::FluentBuilder,
};

use crate::{Theme, style::KitStyled};

type TriggerBuilder = Box<dyn FnOnce(bool, &Window, &App) -> AnyElement>;
type ContentBuilder = Box<dyn FnOnce(&mut Window, &mut App) -> AnyElement>;
type OpenChangeHandler = Box<dyn Fn(bool, &mut Window, &mut App)>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PopoverPlacement {
    #[default]
    BelowStart,
    BelowEnd,
    AboveStart,
    AboveEnd,
}

impl PopoverPlacement {
    const fn anchor(self) -> Anchor {
        match self {
            Self::BelowStart => Anchor::TopLeft,
            Self::BelowEnd => Anchor::TopRight,
            Self::AboveStart => Anchor::BottomLeft,
            Self::AboveEnd => Anchor::BottomRight,
        }
    }
}

#[derive(IntoElement)]
pub struct Popover {
    id: ElementId,
    placement: PopoverPlacement,
    is_open: Option<bool>,
    offset: Option<Pixels>,
    content_padding: Option<Edges<Pixels>>,
    trigger: Option<TriggerBuilder>,
    content: Option<ContentBuilder>,
    on_open_change: Option<OpenChangeHandler>,
}

impl Popover {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            placement: PopoverPlacement::default(),
            is_open: None,
            offset: None,
            content_padding: None,
            trigger: None,
            content: None,
            on_open_change: None,
        }
    }

    #[must_use]
    pub const fn placement(mut self, placement: PopoverPlacement) -> Self {
        self.placement = placement;
        self
    }

    #[must_use]
    pub const fn open(mut self, is_open: bool) -> Self {
        self.is_open = Some(is_open);
        self
    }

    #[must_use]
    pub const fn offset(mut self, offset: Pixels) -> Self {
        self.offset = Some(offset);
        self
    }

    #[must_use]
    pub const fn content_padding(mut self, padding: Edges<Pixels>) -> Self {
        self.content_padding = Some(padding);
        self
    }

    #[must_use]
    pub fn trigger<E: IntoElement>(
        mut self,
        build: impl FnOnce(bool, &Window, &App) -> E + 'static,
    ) -> Self {
        self.trigger = Some(Box::new(move |is_open, window, cx| {
            build(is_open, window, cx).into_any_element()
        }));
        self
    }

    #[must_use]
    pub fn content<E: IntoElement>(
        mut self,
        build: impl FnOnce(&mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.content = Some(Box::new(move |window, cx| {
            build(window, cx).into_any_element()
        }));
        self
    }

    #[must_use]
    pub fn on_open_change(
        mut self,
        handler: impl Fn(bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_change = Some(Box::new(handler));
        self
    }
}

impl RenderOnce for Popover {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        base::Popover::new(self.id)
            .anchor(self.placement.anchor())
            .offset(self.offset.unwrap_or(tokens.spacing_half))
            .when_some(self.is_open, base::Popover::open)
            .when_some(self.trigger, base::Popover::trigger_with)
            .when_some(self.on_open_change, |popover, handler| {
                popover.on_open_change(move |is_open, window, cx| handler(*is_open, window, cx))
            })
            .when_some(self.content, |popover, build| {
                popover.content(move |_state, window, cx| {
                    div()
                        .bordered(tokens.base_border)
                        .rounded(tokens.border_radius)
                        .bg(tokens.background_color)
                        .text_color(tokens.text_color)
                        .shadow(vec![tokens.base_box_shadow.to_box_shadow()])
                        .child(
                            div()
                                .p(tokens.spacing_double)
                                .when_some(self.content_padding, |content, padding| {
                                    content
                                        .pt(padding.top)
                                        .pr(padding.right)
                                        .pb(padding.bottom)
                                        .pl(padding.left)
                                })
                                .rounded(tokens.border_radius)
                                .child(build(window, cx)),
                        )
                })
            })
    }
}
