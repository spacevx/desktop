use desktop_kit::{
    icons::{IconSymbol, icon, octicons},
    tokens::{Tokens, toolbar as metrics},
};
use desktop_models::AheadBehind;
use desktop_state::format_compact_number;
use gpui_kit::{Div, FontWeight, ParentElement, Rgba, Styled, div, prelude::FluentBuilder};

fn count(value: u32, symbol: IconSymbol, color: Rgba, tokens: &Tokens) -> Div {
    let arrow = icon(symbol, metrics::AHEAD_BEHIND_ARROW_HEIGHT)
        .ml(tokens.spacing_third)
        .text_color(color);
    div()
        .flex()
        .items_center()
        .child(format_compact_number(value))
        .child(arrow)
}

pub(crate) fn ahead_behind_badge(counts: AheadBehind, color: Rgba, tokens: &Tokens) -> Option<Div> {
    if counts.ahead == 0 && counts.behind == 0 {
        return None;
    }
    let ahead = (counts.ahead > 0).then(|| count(counts.ahead, octicons::ARROW_UP, color, tokens));
    let behind = (counts.behind > 0).then(|| {
        count(counts.behind, octicons::ARROW_DOWN, color, tokens)
            .when(ahead.is_some(), |behind| behind.ml(tokens.spacing_half))
    });
    Some(
        div()
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .h(metrics::AHEAD_BEHIND_HEIGHT)
            .px(metrics::AHEAD_BEHIND_PADDING)
            .rounded(metrics::AHEAD_BEHIND_RADIUS)
            .bg(tokens.toolbar_badge_background_color)
            .text_size(tokens.font_size_xs)
            .font_weight(FontWeight(f32::from(tokens.font_weight_semibold)))
            .children(ahead)
            .children(behind),
    )
}
