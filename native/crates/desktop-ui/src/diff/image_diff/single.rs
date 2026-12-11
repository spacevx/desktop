use desktop_kit::tokens::{Tokens, form, image_diff as metrics};
use desktop_state::{DiffImage, ImageSize, aspect_fit_size};
use gpui_kit::{
    AnyElement, App, Bounds, IntoElement, ParentElement, Pixels, Styled, Window, base::ElementExt,
    div,
};

use super::{
    frame::{Backdrop, Framed, Side, framed_image, header},
    panel,
};

fn available(container: ImageSize, tokens: &Tokens) -> ImageSize {
    let header =
        f32::from(tokens.font_size) * form::LINE_HEIGHT + f32::from(metrics::HEADER_PADDING_BOTTOM);
    let border = f32::from(metrics::IMAGE_BORDER_WIDTH) * 2.0;
    ImageSize::new(container.width, container.height - header).shrunk_by(border)
}

pub(super) fn render(
    side: Side,
    image: &DiffImage,
    container: ImageSize,
    tracker: impl FnOnce(Bounds<Pixels>, &mut Window, &mut App) + 'static,
    tokens: &Tokens,
) -> AnyElement {
    let framed = framed_image(
        &Framed {
            source: image.source.as_ref(),
            content: aspect_fit_size(image.size(), available(container, tokens)),
            side,
            backdrop: Backdrop::Checkerboard,
        },
        tokens,
    );
    let column = div()
        .flex()
        .flex_col()
        .flex_none()
        .items_center()
        .justify_center()
        .min_w_0()
        .min_h_0()
        .child(header(side, tokens))
        .children(framed);
    panel(tokens)
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .child(column)
                .on_prepaint(tracker),
        )
        .into_any_element()
}
