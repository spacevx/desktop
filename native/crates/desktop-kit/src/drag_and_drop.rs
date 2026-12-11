use gpui_kit::{
    App, AppContext, BoxShadow, Context, Div, InteractiveElement, IntoElement, ParentElement,
    Render, SharedString, StatefulInteractiveElement, Styled, Window, div, point, px, relative,
};

use crate::{
    Theme,
    tokens::{Tokens, form, layout, typography},
};

struct DragPreview {
    label: SharedString,
}

impl Render for DragPreview {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let shadow = BoxShadow {
            color: tokens.box_border_color.into(),
            offset: point(px(2.0), px(1.0)),
            blur_radius: px(1.0),
            spread_radius: px(0.0),
            inset: false,
        };
        div()
            .flex()
            .items_center()
            .h(layout::DRAG_PREVIEW_HEIGHT)
            .px(tokens.spacing)
            .border_t_1()
            .border_l_1()
            .border_color(tokens.box_border_color)
            .bg(tokens.background_color)
            .shadow(vec![shadow])
            .text_color(tokens.text_color)
            .text_size(tokens.font_size)
            .font_family(typography::SANS_SERIF_FAMILY)
            .line_height(relative(form::LINE_HEIGHT))
            .child(self.label.clone())
    }
}

pub trait DraggableExt: StatefulInteractiveElement + Sized {
    #[must_use]
    fn draggable<T: 'static>(self, payload: T, label: impl Into<SharedString>) -> Self {
        let label = label.into();
        self.on_drag(payload, move |_payload, _offset, _window, cx| {
            cx.new(|_| DragPreview {
                label: label.clone(),
            })
        })
    }
}

impl<E: StatefulInteractiveElement + Sized> DraggableExt for E {}

pub trait DropTargetExt: InteractiveElement + Sized {
    #[must_use]
    fn drop_target<T: 'static>(
        self,
        on_drop: impl Fn(&T, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.drag_over::<T>(|style, _payload, _window, cx| {
            style.bg(Theme::tokens(cx).list_item_hover_background_color)
        })
        .on_drop(on_drop)
    }
}

impl<E: InteractiveElement + Sized> DropTargetExt for E {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InsertionEdge {
    Top,
    Bottom,
}

pub fn insertion_indicator(edge: InsertionEdge, tokens: &Tokens) -> Div {
    let half_line = layout::INSERTION_LINE_THICKNESS / 2.0;
    let half_circle = layout::INSERTION_CIRCLE_SIZE / 2.0;
    let line = div()
        .absolute()
        .left(layout::INSERTION_LINE_INSET)
        .right_0()
        .h(layout::INSERTION_LINE_THICKNESS)
        .bg(tokens.focus_color);
    let circle = div()
        .absolute()
        .left_0()
        .size(layout::INSERTION_CIRCLE_SIZE)
        .rounded_full()
        .border_2()
        .border_color(tokens.focus_color);
    let (line, circle) = match edge {
        InsertionEdge::Top => (line.top(-half_line), circle.top(-half_circle)),
        InsertionEdge::Bottom => (line.bottom(-half_line), circle.bottom(-half_circle)),
    };
    div()
        .absolute()
        .left_0()
        .right_0()
        .top_0()
        .bottom_0()
        .child(line)
        .child(circle)
}
