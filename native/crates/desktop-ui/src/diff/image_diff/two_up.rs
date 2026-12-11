use desktop_kit::tokens::{Tokens, form, image_diff as metrics};
use desktop_state::{DiffImage, ImageSize, SizeChangeKind, aspect_fit_size, size_change};
use gpui_kit::{
    AnyElement, App, Bounds, Div, FontWeight, HighlightStyle, Hsla, IntoElement, ParentElement,
    Pixels, Styled, StyledText, Window, base::ElementExt, div, prelude::FluentBuilder, px,
};

use super::{
    Pair,
    frame::{Backdrop, Framed, Side, footer, framed_image, header},
};

const SUMMARY_PREFIX: &str = "Diff: ";

struct ColumnLimits {
    maximum_width: Option<f32>,
    available: ImageSize,
}

fn column_limits(pair: &Pair<'_>, tokens: &Tokens) -> ColumnLimits {
    let max_size = pair.max_size();
    let maximum_width =
        (max_size.width >= metrics::TWO_UP_MINIMUM_CAPPED_WIDTH).then_some(max_size.width);
    let spacing = f32::from(tokens.spacing_double) * 2.0 + f32::from(tokens.spacing_half) * 2.0;
    let shared_width = ((pair.container.width - spacing) / 2.0).max(0.0);
    let width = maximum_width.map_or(shared_width, |maximum| maximum.min(shared_width));
    let line = f32::from(tokens.font_size) * form::LINE_HEIGHT;
    let reserved =
        line * 3.0 + f32::from(metrics::HEADER_PADDING_BOTTOM) + f32::from(tokens.spacing_half);
    let border = f32::from(metrics::IMAGE_BORDER_WIDTH) * 2.0;
    ColumnLimits {
        maximum_width,
        available: ImageSize::new(width, pair.container.height - reserved).shrunk_by(border),
    }
}

fn column(side: Side, image: &DiffImage, limits: &ColumnLimits, tokens: &Tokens) -> Div {
    let framed = framed_image(
        &Framed {
            source: image.source.as_ref(),
            content: aspect_fit_size(image.size(), limits.available),
            side,
            backdrop: Backdrop::Checkerboard,
        },
        tokens,
    );
    let column = div()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .min_w_0()
        .min_h_0()
        .mb(tokens.spacing_half)
        .when_some(limits.maximum_width, |column, width| {
            column.max_w(px(width))
        })
        .child(header(side, tokens))
        .children(framed)
        .child(footer(image.dimensions(), image.bytes, tokens));
    match side {
        Side::Previous => column.mr(tokens.spacing_half),
        Side::Current => column.ml(tokens.spacing_half),
    }
}

fn change_color(kind: SizeChangeKind, tokens: &Tokens) -> Option<Hsla> {
    match kind {
        SizeChangeKind::Grew => Some(tokens.color_new.into()),
        SizeChangeKind::Shrank => Some(tokens.color_deleted.into()),
        SizeChangeKind::Unchanged => None,
    }
}

fn summary(pair: &Pair<'_>, tokens: &Tokens) -> Div {
    let change = size_change(pair.previous.bytes, pair.current.bytes);
    let text = format!("{SUMMARY_PREFIX}{}", change.text);
    let highlight = change_color(change.kind, tokens).map(|color| {
        (
            SUMMARY_PREFIX.len()..text.len(),
            HighlightStyle {
                color: Some(color),
                ..HighlightStyle::default()
            },
        )
    });
    div()
        .flex_none()
        .text_color(tokens.text_secondary_color)
        .font_weight(FontWeight(f32::from(tokens.font_weight_semibold)))
        .child(StyledText::new(text).with_highlights(highlight))
}

pub(super) fn render(
    pair: &Pair<'_>,
    tracker: impl FnOnce(Bounds<Pixels>, &mut Window, &mut App) + 'static,
    tokens: &Tokens,
) -> AnyElement {
    let limits = column_limits(pair, tokens);
    let columns = div()
        .flex()
        .flex_row()
        .max_h_full()
        .min_w_0()
        .min_h_0()
        .px(tokens.spacing_double)
        .child(column(Side::Previous, pair.previous, &limits, tokens))
        .child(column(Side::Current, pair.current, &limits, tokens));
    div()
        .flex()
        .flex_col()
        .flex_1()
        .w_full()
        .min_w_0()
        .min_h_0()
        .justify_center()
        .items_center()
        .child(columns)
        .child(summary(pair, tokens))
        .on_prepaint(tracker)
        .into_any_element()
}
