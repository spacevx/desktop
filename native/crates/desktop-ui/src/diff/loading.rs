use desktop_kit::{
    icons::{icon, octicons},
    tokens::{Tokens, diff as metrics},
};
use gpui_kit::{
    Animation, AnimationExt, IntoElement, ParentElement, Styled, Transformation, div, percentage,
    relative, size,
};

const HALF: f32 = 0.5;
const MIRRORED: f32 = -1.0;
const UNCHANGED: f32 = 1.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LoadingState {
    Idle,
    Loading,
    Slow,
}

pub(crate) fn indicator(tokens: &Tokens) -> impl IntoElement {
    let spinner = icon(octicons::SYNC, metrics::LOADING_ICON_HEIGHT)
        .text_color(tokens.text_color)
        .with_animation(
            "diff-loading-indicator",
            Animation::new(metrics::LOADING_SPIN_PERIOD).repeat(),
            |spinner, progress| {
                spinner.with_transformation(
                    Transformation::rotate(percentage(progress))
                        .with_scaling(size(MIRRORED, UNCHANGED)),
                )
            },
        );
    div()
        .absolute()
        .top(relative(HALF))
        .left(relative(HALF))
        .child(spinner)
}
