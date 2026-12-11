use std::time::SystemTime;

use desktop_kit::{
    icons::{icon, octicons},
    tokens::{Tokens, history as layout, squash as metrics},
};
use desktop_models::Commit;
use desktop_state::{CommitDropTarget, attribution, avatar_users, relative_time, summary_text};
use gpui_kit::{
    AnyElement, BoxShadow, Div, FontWeight, IntoElement, ParentElement, SharedString, Styled, div,
    linear_color_stop, linear_gradient, point, px,
};

use crate::history::avatar_stack::avatar_stack;

const BYLINE_SEPARATOR: &str = " • ";
const COPY_TO: &str = "Copy to";
const GRADIENT_ANGLE: f32 = 180.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ElementMode {
    Mouse,
    Keyboard,
}

fn commit_item(commit: &Commit, tokens: &Tokens) -> Div {
    let authors = avatar_users(commit);
    let time = relative_time(commit.author.date, SystemTime::now()).text;
    let byline = format!("{}{BYLINE_SEPARATOR}{time}", attribution(&authors));
    div()
        .flex()
        .flex_row()
        .items_center()
        .h(layout::COMMIT_ROW_HEIGHT)
        .max_w(metrics::DRAG_ELEMENT_COMMIT_MAXIMUM_WIDTH)
        .min_w_0()
        .pl(tokens.spacing)
        .pr(tokens.spacing + tokens.spacing_half)
        .bg(tokens.background_color)
        .child(
            div()
                .flex()
                .flex_col()
                .min_w_0()
                .overflow_hidden()
                .mt(layout::COMMIT_INFO_TOP_OFFSET)
                .child(
                    div()
                        .truncate()
                        .font_weight(FontWeight(f32::from(tokens.font_weight_semibold)))
                        .child(SharedString::from(summary_text(commit).to_owned())),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .mt(layout::COMMIT_DESCRIPTION_TOP_MARGIN)
                        .child(avatar_stack(&authors))
                        .child(div().min_w_0().truncate().child(SharedString::from(byline))),
                ),
        )
}

fn count_badge(count: usize, mode: ElementMode) -> Div {
    let badge = div()
        .absolute()
        .top(metrics::COUNT_BADGE_TOP)
        .flex()
        .items_center()
        .justify_center()
        .size(metrics::COUNT_BADGE_SIZE)
        .rounded_full()
        .bg(linear_gradient(
            GRADIENT_ANGLE,
            linear_color_stop(metrics::COUNT_BADGE_TOP_COLOR, 0.0),
            linear_color_stop(metrics::COUNT_BADGE_BOTTOM_COLOR, 1.0),
        ))
        .text_color(metrics::COUNT_BADGE_TEXT_COLOR)
        .text_size(metrics::COUNT_BADGE_FONT_SIZE)
        .font_weight(FontWeight(metrics::COUNT_BADGE_FONT_WEIGHT))
        .child(SharedString::from(count.to_string()));
    match mode {
        ElementMode::Mouse => badge.left(metrics::COUNT_BADGE_LEFT),
        ElementMode::Keyboard => badge.left_0(),
    }
}

fn box_shadow(tokens: &Tokens) -> BoxShadow {
    BoxShadow {
        color: tokens.box_border_color.into(),
        offset: point(
            metrics::DRAG_ELEMENT_SHADOW_OFFSET_X,
            metrics::DRAG_ELEMENT_SHADOW_OFFSET_Y,
        ),
        blur_radius: metrics::DRAG_ELEMENT_SHADOW_BLUR,
        spread_radius: px(0.0),
        inset: false,
    }
}

fn stacked_card(tokens: &Tokens) -> Div {
    div()
        .absolute()
        .left(metrics::STACKED_CARD_OFFSET_X)
        .top(metrics::STACKED_CARD_OFFSET_Y)
        .size_full()
        .bg(tokens.background_color)
        .shadow(vec![BoxShadow {
            color: tokens.box_border_color.into(),
            offset: point(metrics::STACKED_CARD_SHADOW, metrics::STACKED_CARD_SHADOW),
            blur_radius: metrics::STACKED_CARD_SHADOW,
            spread_radius: metrics::STACKED_CARD_SHADOW,
            inset: false,
        }])
}

fn tooltip_contents(target: &CommitDropTarget, count: usize, tokens: &Tokens) -> Div {
    let row = div().flex().flex_row().items_center().whitespace_nowrap();
    match target {
        CommitDropTarget::Branch { name } => row
            .child(
                icon(octicons::PLUS, metrics::DRAG_TOOLTIP_ICON_HEIGHT)
                    .text_color(tokens.link_button_color),
            )
            .child(div().text_color(tokens.link_button_color).child(COPY_TO))
            .child(
                div()
                    .ml(tokens.spacing_third)
                    .child(SharedString::from(name.clone())),
            ),
        CommitDropTarget::Commit { .. } => row.child(SharedString::from(format!(
            "Squash {} commits",
            count.saturating_add(1)
        ))),
        CommitDropTarget::Insertion { .. } => {
            let pluralized = if count == 1 { "commit" } else { "commits" };
            row.child(SharedString::from(format!("Move {pluralized} here")))
        }
    }
}

fn tooltip(target: &CommitDropTarget, count: usize, tokens: &Tokens) -> Div {
    div()
        .absolute()
        .bottom(metrics::DRAG_TOOLTIP_BOTTOM)
        .left_0()
        .bg(tokens.background_color)
        .border_1()
        .border_color(tokens.box_border_color)
        .text_color(tokens.text_color)
        .py(tokens.spacing_third)
        .px(tokens.spacing_half)
        .child(tooltip_contents(target, count, tokens))
}

pub(super) struct DragElement<'a> {
    pub(super) commit: &'a Commit,
    pub(super) count: usize,
    pub(super) mode: ElementMode,
    pub(super) tooltip: Option<&'a CommitDropTarget>,
}

pub(super) fn drag_element(element: &DragElement<'_>, tokens: &Tokens) -> AnyElement {
    let commit_box = div()
        .relative()
        .flex()
        .flex_row()
        .items_center()
        .size_full()
        .border_t_1()
        .border_l_1()
        .border_color(tokens.box_border_color)
        .bg(tokens.background_color)
        .shadow(vec![box_shadow(tokens)])
        .child(count_badge(element.count, element.mode))
        .child(commit_item(element.commit, tokens));
    let stacked = (element.count > 1).then(|| stacked_card(tokens));
    div()
        .relative()
        .h(metrics::DRAG_ELEMENT_HEIGHT)
        .min_w(metrics::DRAG_ELEMENT_MINIMUM_WIDTH)
        .text_color(tokens.text_color)
        .text_size(tokens.font_size)
        .children(stacked)
        .child(commit_box)
        .children(
            element
                .tooltip
                .map(|target| tooltip(target, element.count, tokens)),
        )
        .into_any_element()
}
