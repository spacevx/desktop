use std::sync::Arc;

use desktop_kit::{
    Theme,
    tokens::{Tokens, image_diff as metrics},
};
use desktop_state::{DiffImage, ImageSize, aspect_fit_size, max_fit_size};
use gpui_kit::{
    AnyElement, App, Bounds, Context, Div, Entity, FocusHandle, IntoElement, ObjectFit,
    ParentElement, Pixels, RenderImage, Styled, StyledImage, Window, base::ElementExt,
    base::slider::SliderState, div, img, px,
};

use super::{
    ImageDiffView, Pair,
    frame::{Backdrop, Framed, Side, checkerboard, framed_image, sized},
    slider::{RangeSlider, slider_value},
};

const SWIPE_LABEL: &str = "Swipe between the previous and the current image";
const ONION_SKIN_LABEL: &str = "Fade between the previous and the current image";

pub(super) struct SliderModel<'a> {
    pub(super) state: &'a Entity<SliderState>,
    pub(super) focus: &'a FocusHandle,
}

fn mode_column() -> Div {
    div().flex().flex_col().flex_1().min_w_0().min_h_0()
}

fn sizing_container(
    tracker: impl FnOnce(Bounds<Pixels>, &mut Window, &mut App) + 'static,
    tokens: &Tokens,
) -> Div {
    div()
        .flex()
        .flex_1()
        .justify_center()
        .items_center()
        .min_w_0()
        .min_h_0()
        .mb(tokens.spacing_half)
        .on_prepaint(tracker)
}

fn image_container(max_size: ImageSize) -> Div {
    sized(div().relative().flex_none(), max_size)
}

fn layer(side: Side, image: &DiffImage, max_size: ImageSize, tokens: &Tokens) -> Div {
    let border = f32::from(metrics::IMAGE_BORDER_WIDTH) * 2.0;
    let content = aspect_fit_size(image.size(), max_size.shrunk_by(border));
    sized(div().absolute().top_0().left_0(), max_size)
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .children(framed_image(
            &Framed {
                source: image.source.as_ref(),
                content,
                side,
                backdrop: Backdrop::Transparent,
            },
            tokens,
        ))
}

fn clipped(layer: Div, left: f32, width: f32, max_size: ImageSize) -> Div {
    div()
        .absolute()
        .top_0()
        .left(px(left))
        .w(px(width.max(0.0)))
        .h(px(max_size.height))
        .overflow_hidden()
        .child(layer.left(px(-left)))
}

pub(super) fn swipe_clips(width: f32, percentage: f32) -> (f32, f32) {
    let swiper = width * (1.0 - percentage / metrics::SLIDER_MAXIMUM);
    let previous_width = (width - swiper.floor()).max(0.0);
    let current_left = (width - swiper).floor().max(0.0);
    (previous_width, current_left)
}

pub(super) fn swipe(
    pair: &Pair<'_>,
    slider: &SliderModel<'_>,
    tracker: impl FnOnce(Bounds<Pixels>, &mut Window, &mut App) + 'static,
    cx: &Context<'_, ImageDiffView>,
) -> AnyElement {
    let tokens = Theme::tokens(cx);
    let max_size = pair.max_size();
    let (previous_width, current_left) =
        swipe_clips(max_size.width, slider_value(slider.state, cx));
    let previous = layer(Side::Previous, pair.previous, max_size, tokens);
    let current = layer(Side::Current, pair.current, max_size, tokens);
    let images = image_container(max_size)
        .child(checkerboard())
        .child(clipped(previous, 0.0, previous_width, max_size))
        .child(clipped(
            current,
            current_left,
            max_size.width - current_left,
            max_size,
        ));
    let width = px(max_size.width) + metrics::SWIPE_SLIDER_OVERFLOW;
    mode_column()
        .child(RangeSlider::new(
            slider.state,
            slider.focus,
            SWIPE_LABEL,
            width,
        ))
        .child(sizing_container(tracker, tokens).child(images))
        .into_any_element()
}

pub(super) fn onion_skin(
    pair: &Pair<'_>,
    slider: &SliderModel<'_>,
    tracker: impl FnOnce(Bounds<Pixels>, &mut Window, &mut App) + 'static,
    cx: &Context<'_, ImageDiffView>,
) -> AnyElement {
    let tokens = Theme::tokens(cx);
    let max_size = pair.max_size();
    let opacity = slider_value(slider.state, cx) / metrics::SLIDER_MAXIMUM;
    let images = image_container(max_size)
        .child(checkerboard())
        .child(layer(Side::Previous, pair.previous, max_size, tokens))
        .child(layer(Side::Current, pair.current, max_size, tokens).opacity(opacity));
    let width = px(max_size.width * metrics::ONION_SKIN_SLIDER_WIDTH_FRACTION);
    mode_column()
        .child(RangeSlider::new(
            slider.state,
            slider.focus,
            ONION_SKIN_LABEL,
            width,
        ))
        .child(sizing_container(tracker, tokens).child(images))
        .into_any_element()
}

fn blended_size(pair: &Pair<'_>, max_size: ImageSize) -> ImageSize {
    let canvas = max_fit_size(
        pair.previous.size(),
        pair.current.size(),
        ImageSize::new(f32::INFINITY, f32::INFINITY),
    );
    aspect_fit_size(canvas, max_size)
}

pub(super) fn difference(
    pair: &Pair<'_>,
    blended: Option<&Arc<RenderImage>>,
    tracker: impl FnOnce(Bounds<Pixels>, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let max_size = pair.max_size();
    let image = blended.map(|blended| {
        sized(
            img(Arc::clone(blended)).flex_none(),
            blended_size(pair, max_size),
        )
        .object_fit(ObjectFit::Fill)
    });
    let images = image_container(max_size)
        .flex()
        .items_center()
        .justify_center()
        .children(image);
    mode_column()
        .on_prepaint(tracker)
        .child(
            div()
                .flex()
                .flex_1()
                .justify_center()
                .items_center()
                .min_w_0()
                .min_h_0()
                .child(images),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::swipe_clips;

    #[test]
    fn reveals_the_previous_image_from_the_left_as_the_slider_moves() {
        assert_eq!(swipe_clips(200.0, 0.0), (0.0, 0.0));
        assert_eq!(swipe_clips(200.0, 100.0), (200.0, 200.0));
        assert_eq!(swipe_clips(200.0, 25.0), (50.0, 50.0));
        assert_eq!(swipe_clips(101.0, 50.0), (51.0, 50.0));
    }
}
