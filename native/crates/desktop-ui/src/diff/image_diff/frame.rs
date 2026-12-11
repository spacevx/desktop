use std::{ops::Range, sync::Arc};

use desktop_kit::tokens::{Tokens, image_diff as metrics};
use desktop_state::{ImageSize, byte_count};
use gpui_kit::{
    AnyElement, Bounds, Div, FontWeight, HighlightStyle, Image, IntoElement, ObjectFit,
    ParentElement, Pixels, Rgba, Styled, StyledImage, StyledText, canvas, div, fill, img, point,
    prelude::FluentBuilder, px, size,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Side {
    Previous,
    Current,
}

impl Side {
    pub(super) const fn header(self) -> &'static str {
        match self {
            Self::Previous => "Deleted",
            Self::Current => "Added",
        }
    }

    pub(super) const fn color(self, tokens: &Tokens) -> Rgba {
        match self {
            Self::Previous => tokens.color_deleted,
            Self::Current => tokens.color_new,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Backdrop {
    Checkerboard,
    Transparent,
}

pub(super) fn sized<E: Styled>(element: E, dimensions: ImageSize) -> E {
    element.w(px(dimensions.width)).h(px(dimensions.height))
}

pub(super) fn image_size(bounds: gpui_kit::Size<Pixels>) -> ImageSize {
    ImageSize::new(f32::from(bounds.width), f32::from(bounds.height))
}

fn paint_checkerboard(bounds: Bounds<Pixels>, window: &mut gpui_kit::Window) {
    window.paint_quad(fill(bounds, metrics::CHECKERBOARD_LIGHT));
    let square = metrics::CHECKERBOARD_SQUARE;
    let mut top = bounds.origin.y;
    let mut row = 0_usize;
    while top < bounds.bottom() {
        let mut left = bounds.origin.x;
        let mut column = 0_usize;
        while left < bounds.right() {
            if (row + column).is_multiple_of(2) {
                let cell = Bounds::new(point(left, top), size(square, square));
                window.paint_quad(fill(cell.intersect(&bounds), metrics::CHECKERBOARD_DARK));
            }
            left += square;
            column += 1;
        }
        top += square;
        row += 1;
    }
}

pub(super) fn checkerboard() -> AnyElement {
    canvas(
        |_, _, _| (),
        |bounds, (), window, _| paint_checkerboard(bounds, window),
    )
    .absolute()
    .inset_0()
    .into_any_element()
}

pub(super) struct Framed<'a> {
    pub(super) source: Option<&'a Arc<Image>>,
    pub(super) content: ImageSize,
    pub(super) side: Side,
    pub(super) backdrop: Backdrop,
}

pub(super) fn framed_image(framed: &Framed<'_>, tokens: &Tokens) -> Option<AnyElement> {
    let source = framed.source?;
    let content = sized(div().relative(), framed.content)
        .when(framed.backdrop == Backdrop::Checkerboard, |content| {
            content.child(checkerboard())
        })
        .child(
            img(Arc::clone(source))
                .absolute()
                .inset_0()
                .size_full()
                .object_fit(ObjectFit::Fill),
        );
    Some(
        div()
            .flex_none()
            .border(metrics::IMAGE_BORDER_WIDTH)
            .border_color(framed.side.color(tokens))
            .child(content)
            .into_any_element(),
    )
}

pub(super) fn header(side: Side, tokens: &Tokens) -> Div {
    div()
        .flex_none()
        .pb(metrics::HEADER_PADDING_BOTTOM)
        .font_weight(FontWeight(f32::from(tokens.font_weight_semibold)))
        .text_color(side.color(tokens))
        .child(side.header())
}

pub(super) fn footer_text(dimensions: (u32, u32), bytes: usize) -> (String, Vec<Range<usize>>) {
    let mut text = String::new();
    let mut strong = Vec::new();
    let parts = [
        ("W:", format!(" {}px | ", dimensions.0)),
        ("H:", format!(" {}px | ", dimensions.1)),
        ("Size:", format!(" {}", byte_count(bytes))),
    ];
    for (label, value) in parts {
        let start = text.len();
        text.push_str(label);
        strong.push(start..text.len());
        text.push_str(&value);
    }
    (text, strong)
}

pub(super) fn strong_text(text: String, ranges: Vec<Range<usize>>, tokens: &Tokens) -> StyledText {
    let weight = FontWeight(f32::from(tokens.font_weight_semibold));
    StyledText::new(text).with_highlights(ranges.into_iter().map(|range| {
        (
            range,
            HighlightStyle {
                font_weight: Some(weight),
                ..HighlightStyle::default()
            },
        )
    }))
}

pub(super) fn footer(dimensions: (u32, u32), bytes: usize, tokens: &Tokens) -> Div {
    let (text, strong) = footer_text(dimensions, bytes);
    div()
        .flex_none()
        .text_color(tokens.text_secondary_color)
        .child(strong_text(text, strong, tokens))
}

#[cfg(test)]
mod tests {
    use super::footer_text;

    #[test]
    fn writes_the_dimensions_and_size_with_bold_labels() {
        let (text, strong) = footer_text((120, 80), 1536);
        assert_eq!(text, "W: 120px | H: 80px | Size: 1.5 KiB");
        let labels: Vec<&str> = strong
            .iter()
            .filter_map(|range| text.get(range.clone()))
            .collect();
        assert_eq!(labels, ["W:", "H:", "Size:"]);
    }
}
