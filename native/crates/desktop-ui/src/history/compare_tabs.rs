use desktop_kit::{
    Theme,
    style::{KitStyled, RingOffset, focus_ring},
    tokens::{Tokens, compare as metrics, layout},
};
use desktop_models::AheadBehind;
use desktop_state::{BranchComparison, ComparisonMode, RepositoryState, format_count};
use gpui_kit::{
    AnyElement, App, Axis, Entity, InteractiveElement, IntoElement, ParentElement, SharedString,
    Styled, base, div, prelude::FluentBuilder,
};

fn tab_label(mode: ComparisonMode, ahead_behind: AheadBehind) -> SharedString {
    format!(
        "{} ({})",
        mode.label(),
        format_count(mode.count(ahead_behind))
    )
    .into()
}

fn tab(
    repository: &Entity<RepositoryState>,
    comparison: &BranchComparison,
    index: usize,
    mode: ComparisonMode,
    tokens: &'static Tokens,
) -> AnyElement {
    let is_selected = comparison.mode == mode;
    let label = tab_label(mode, comparison.ahead_behind);
    let count = ComparisonMode::ALL.len();
    let is_first = index == 0;
    let is_last = index + 1 == count;
    let repository = repository.clone();
    let branch = comparison.branch.clone();
    let radius = tokens.border_radius;
    base::Tab::new(("compare-tab", index))
        .selected(is_selected)
        .set_position(index + 1, count)
        .accessibility_label(label.clone())
        .flex()
        .flex_1()
        .items_center()
        .justify_center()
        .h(metrics::TAB_ITEM_HEIGHT)
        .px(metrics::TAB_ITEM_PADDING_X)
        .bordered(tokens.base_border)
        .bg(tokens.tab_bar_background_color)
        .text_color(tokens.text_color)
        .when(is_first, |tab| tab.rounded_l(radius))
        .when(is_last, |tab| tab.rounded_r(radius))
        .when(is_selected, |tab| {
            tab.bg(tokens.box_selected_active_background_color)
                .border_color(tokens.box_border_accent_color)
                .text_color(tokens.box_selected_active_text_color)
        })
        .focus_visible(|style| {
            style.shadow(focus_ring(
                tokens,
                RingOffset::Inside(layout::TAB_FOCUS_RING_INSET),
                tokens.background_color,
            ))
        })
        .on_click(move |_event, _window, cx| {
            if is_selected {
                return;
            }
            let branch = branch.clone();
            repository.update(cx, |repository, cx| {
                repository.compare_to_branch(branch, mode, cx);
            });
        })
        .child(label)
        .into_any_element()
}

pub(super) fn comparison_tabs(
    repository: &Entity<RepositoryState>,
    comparison: &BranchComparison,
    cx: &App,
) -> impl IntoElement + use<> {
    let tokens = Theme::tokens(cx);
    let tabs = ComparisonMode::ALL
        .into_iter()
        .enumerate()
        .map(|(index, mode)| tab(repository, comparison, index, mode, tokens));
    div()
        .flex_none()
        .p(tokens.spacing_half)
        .border_b(tokens.base_border.width)
        .border_color(tokens.base_border.color)
        .child(
            base::Tabs::new("compare-tabs")
                .axis(Axis::Horizontal)
                .flex()
                .flex_row()
                .w_full()
                .children(tabs),
        )
}
