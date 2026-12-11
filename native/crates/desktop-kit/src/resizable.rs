use std::rc::Rc;

use gpui_kit::{
    AnyElement, App, AppContext, ClickEvent, Context, Div, DragMoveEvent, ElementId, Entity,
    InteractiveElement, IntoElement, MouseButton, ParentElement, Pixels, Render, RenderOnce,
    Stateful, StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px,
};

use crate::tokens::layout;

type ResizeHandler = Rc<dyn Fn(Pixels, &mut Window, &mut App)>;
type ResetHandler = Rc<dyn Fn(&mut Window, &mut App)>;

const RESET_CLICK_COUNT: usize = 2;

struct ResizeDrag {
    panel: ElementId,
}

#[derive(Clone, Copy)]
struct Grab {
    pointer: Pixels,
    width: Pixels,
}

struct ResizeOrigin {
    grab: Option<Grab>,
}

struct ResizeGhost;

impl Render for ResizeGhost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<'_, Self>) -> impl IntoElement {
        div()
    }
}

#[derive(IntoElement)]
pub struct Resizable {
    id: ElementId,
    width: Pixels,
    minimum_width: Pixels,
    maximum_width: Pixels,
    on_resize: Option<ResizeHandler>,
    on_reset: Option<ResetHandler>,
    children: Vec<AnyElement>,
}

impl Resizable {
    pub fn new(id: impl Into<ElementId>, width: Pixels) -> Self {
        Self {
            id: id.into(),
            width,
            minimum_width: px(0.0),
            maximum_width: Pixels::MAX,
            on_resize: None,
            on_reset: None,
            children: Vec::new(),
        }
    }

    #[must_use]
    pub const fn minimum_width(mut self, width: Pixels) -> Self {
        self.minimum_width = width;
        self
    }

    #[must_use]
    pub const fn maximum_width(mut self, width: Pixels) -> Self {
        self.maximum_width = width;
        self
    }

    #[must_use]
    pub fn on_resize(mut self, handler: impl Fn(Pixels, &mut Window, &mut App) + 'static) -> Self {
        self.on_resize = Some(Rc::new(handler));
        self
    }

    #[must_use]
    pub fn on_reset(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_reset = Some(Rc::new(handler));
        self
    }
}

impl ParentElement for Resizable {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

pub(crate) fn clamped_width(width: Pixels, minimum: Pixels, maximum: Pixels) -> Pixels {
    width.min(maximum).max(minimum)
}

fn handle(
    panel: ElementId,
    width: Pixels,
    origin: Entity<ResizeOrigin>,
    on_reset: Option<ResetHandler>,
) -> Stateful<Div> {
    div()
        .id("resize-handle")
        .absolute()
        .top_0()
        .right(-layout::RESIZE_HANDLE_OVERHANG)
        .h_full()
        .w(layout::RESIZE_HANDLE_WIDTH)
        .cursor_ew_resize()
        .on_mouse_down(MouseButton::Left, move |event, _window, cx| {
            origin.update(cx, |origin, _cx| {
                origin.grab = Some(Grab {
                    pointer: event.position.x,
                    width,
                });
            });
        })
        .on_drag(ResizeDrag { panel }, |_drag, _offset, _window, cx| {
            cx.new(|_| ResizeGhost)
        })
        .when_some(on_reset, |handle, on_reset| {
            handle.on_click(move |event: &ClickEvent, window, cx| {
                if event.click_count() == RESET_CLICK_COUNT {
                    on_reset(window, cx);
                }
            })
        })
}

impl RenderOnce for Resizable {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let minimum = self.minimum_width;
        let maximum = self.maximum_width;
        let width = clamped_width(self.width, minimum, maximum);
        let dragged_panel = self.id.clone();
        let origin = window.use_keyed_state(self.id.clone(), cx, |_window, _cx| ResizeOrigin {
            grab: None,
        });
        let handle = handle(self.id.clone(), width, origin.clone(), self.on_reset);

        div()
            .id(self.id)
            .relative()
            .flex()
            .flex_col()
            .flex_none()
            .w(width)
            .children(self.children)
            .when_some(self.on_resize, |container, on_resize| {
                container.on_drag_move(move |event: &DragMoveEvent<ResizeDrag>, window, cx| {
                    let is_own_handle = event
                        .dragged_item()
                        .downcast_ref::<ResizeDrag>()
                        .is_some_and(|drag| drag.panel == dragged_panel);
                    let Some(grab) = origin.read(cx).grab.filter(|_| is_own_handle) else {
                        return;
                    };
                    let width = grab.width + event.event.position.x - grab.pointer;
                    on_resize(clamped_width(width, minimum, maximum), window, cx);
                })
            })
            .child(handle)
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::px;

    use super::clamped_width;

    #[test]
    fn keeps_the_width_within_its_limits() {
        assert_eq!(clamped_width(px(250.0), px(200.0), px(400.0)), px(250.0));
        assert_eq!(clamped_width(px(120.0), px(200.0), px(400.0)), px(200.0));
        assert_eq!(clamped_width(px(900.0), px(200.0), px(400.0)), px(400.0));
    }

    #[test]
    fn the_minimum_wins_over_a_smaller_maximum() {
        assert_eq!(clamped_width(px(250.0), px(300.0), px(200.0)), px(300.0));
    }
}
