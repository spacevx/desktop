use std::{cell::Cell, rc::Rc};

use gpui_kit::{
    AnyView, App, AppContext, Bounds, BoxShadow, Context, Entity, IntoElement, MouseButton,
    ParentElement, Pixels, Render, SharedString, StatefulInteractiveElement, Styled, Subscription,
    Window,
    base::{
        self, ElementExt, Placement, Root, RootPlugin, TooltipDefaults, TooltipOverlay,
        TooltipRequest,
    },
    point, px, relative,
};

use crate::{
    Theme,
    icons::{custom, icon},
    tokens::{form, layout, motion, typography},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TooltipDirection {
    North,
    #[default]
    South,
}

impl TooltipDirection {
    const fn placement(self) -> Placement {
        match self {
            Self::North => Placement::Top,
            Self::South => Placement::Bottom,
        }
    }
}

pub(crate) struct TooltipLayer {
    overlay: Entity<TooltipOverlay>,
    _overlay_observation: Subscription,
}

impl TooltipLayer {
    fn new(_window: &mut Window, cx: &mut Context<'_, Self>) -> Self {
        let overlay = cx.new(|_| TooltipOverlay::new());
        let observation = cx.observe(&overlay, |_, _, cx| cx.notify());
        Self {
            overlay,
            _overlay_observation: observation,
        }
    }
}

impl Render for TooltipLayer {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<'_, Self>) -> impl IntoElement {
        self.overlay.clone()
    }
}

impl RootPlugin for TooltipLayer {}

pub(crate) fn init(cx: &mut App) {
    Root::register_plugin::<TooltipLayer>(cx, TooltipLayer::new);
    TooltipDefaults::new()
        .with_show_delay(motion::TOOLTIP_SHOW_DELAY)
        .with_grace_period(motion::TOOLTIP_GRACE_PERIOD)
        .with_move_transition(false)
        .install(cx);
}

fn overlay(window: &Window, cx: &App) -> Option<Entity<TooltipOverlay>> {
    let root = window.root::<Root>().flatten()?;
    let layer = root.read(cx).plugin::<TooltipLayer>()?;
    Some(layer.read(cx).overlay.clone())
}

pub fn hide_tooltip(window: &Window, cx: &mut App) {
    if let Some(overlay) = overlay(window, cx) {
        overlay.update(cx, TooltipOverlay::hide);
    }
}

struct TooltipView {
    text: SharedString,
    direction: TooltipDirection,
}

impl Render for TooltipView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let shadow = BoxShadow {
            color: tokens.tooltip_shadow_color.into(),
            offset: point(px(0.0), layout::TOOLTIP_SHADOW_OFFSET),
            blur_radius: layout::TOOLTIP_SHADOW_BLUR,
            spread_radius: px(0.0),
            inset: false,
        };
        let caret_offset = -px(f32::from(layout::TOOLTIP_CARET_HEIGHT));
        let caret = |symbol| {
            icon(symbol, layout::TOOLTIP_CARET_HEIGHT)
                .absolute()
                .left(relative(0.5))
                .ml(-layout::TOOLTIP_CARET_HALF_WIDTH)
                .text_color(tokens.tooltip_background_color)
        };
        let caret = match self.direction {
            TooltipDirection::South => caret(custom::TOOLTIP_CARET_UP).top(caret_offset),
            TooltipDirection::North => caret(custom::TOOLTIP_CARET_DOWN).bottom(caret_offset),
        };

        base::Tooltip::new("tooltip")
            .relative()
            .max_w(layout::TOOLTIP_MAXIMUM_WIDTH)
            .px(tokens.spacing)
            .py(tokens.spacing_half)
            .rounded(tokens.border_radius)
            .bg(tokens.tooltip_background_color)
            .shadow(vec![shadow])
            .text_color(tokens.tooltip_color)
            .text_size(tokens.font_size_sm)
            .font_family(typography::SANS_SERIF_FAMILY)
            .line_height(relative(form::LINE_HEIGHT))
            .child(self.text.clone())
            .child(caret)
    }
}

pub trait TooltipExt: StatefulInteractiveElement + ParentElement + Sized {
    #[must_use]
    fn with_tooltip(self, text: impl Into<SharedString>, direction: TooltipDirection) -> Self {
        let text = text.into();
        let bounds = Rc::new(Cell::new(Bounds::<Pixels>::default()));
        let recorded = Rc::clone(&bounds);
        self.on_prepaint(move |painted, _window, _cx| recorded.set(painted))
            .on_hover(move |is_hovered, window, cx| {
                let Some(overlay) = overlay(window, cx) else {
                    return;
                };
                if *is_hovered {
                    let view: AnyView = cx
                        .new(|_| TooltipView {
                            text: text.clone(),
                            direction,
                        })
                        .into();
                    let request = TooltipRequest::new(bounds.get(), move |_, _| view.clone())
                        .with_placement(direction.placement())
                        .with_offset(px(f32::from(layout::TOOLTIP_CARET_HEIGHT)));
                    overlay.update(cx, |overlay, cx| overlay.request_show(request, window, cx));
                } else {
                    overlay.update(cx, |overlay, cx| overlay.request_hide(window, cx));
                }
            })
            .on_mouse_down(MouseButton::Left, |_event, window, cx| {
                if let Some(overlay) = overlay(window, cx) {
                    overlay.update(cx, TooltipOverlay::hide);
                }
            })
    }
}

impl<E: StatefulInteractiveElement + ParentElement + Sized> TooltipExt for E {}
