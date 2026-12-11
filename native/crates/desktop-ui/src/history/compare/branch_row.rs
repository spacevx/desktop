use desktop_kit::{
    FilteredItem, RowContext, highlighted_text,
    icons::{IconSymbol, icon, octicons},
    tokens::{Tokens, compare as metrics},
};
use desktop_models::{AheadBehind, Branch, BranchKind};
use desktop_state::{BranchGroupKind, format_count};
use gpui_kit::{
    AnyElement, Div, FontWeight, IntoElement, ParentElement, Rgba, Styled, div, relative,
};

#[derive(Clone, Copy, Debug, PartialEq)]
struct RowColors {
    text: Rgba,
    secondary: Rgba,
}

const fn colors(context: RowContext, tokens: &Tokens) -> RowColors {
    match (context.is_selected, context.is_list_focused) {
        (true, true) => RowColors {
            text: tokens.box_selected_active_text_color,
            secondary: tokens.box_selected_active_text_color,
        },
        (true, false) => RowColors {
            text: tokens.box_selected_text_color,
            secondary: tokens.box_selected_text_color,
        },
        (false, _) => RowColors {
            text: tokens.text_color,
            secondary: tokens.text_secondary_color,
        },
    }
}

pub(super) struct BranchRowModel<'a> {
    pub(super) branch: &'a Branch,
    pub(super) filtered: &'a FilteredItem,
    pub(super) current: Option<&'a Branch>,
    pub(super) ahead_behind: Option<AheadBehind>,
}

fn counter_item(count: u32, symbol: IconSymbol, color: Rgba) -> Div {
    div()
        .flex()
        .flex_row()
        .items_center()
        .child(format_count(count))
        .child(
            div()
                .flex()
                .items_center()
                .ml(metrics::COUNTER_ICON_MARGIN_LEFT)
                .child(icon(symbol, metrics::COUNTER_ICON_HEIGHT).text_color(color)),
        )
}

fn counter(ahead_behind: AheadBehind, color: Rgba, tokens: &Tokens) -> Div {
    div()
        .flex()
        .flex_row()
        .flex_1()
        .justify_end()
        .items_center()
        .whitespace_nowrap()
        .text_size(tokens.font_size_sm)
        .text_color(color)
        .child(
            counter_item(ahead_behind.behind, octicons::ARROW_DOWN, color).mr(tokens.spacing_half),
        )
        .child(counter_item(ahead_behind.ahead, octicons::ARROW_UP, color))
}

pub(super) fn branch_row(
    model: &BranchRowModel<'_>,
    context: RowContext,
    tokens: &Tokens,
) -> AnyElement {
    let RowColors { text, secondary } = colors(context, tokens);
    let is_current = model.current.is_some_and(|current| {
        current.name == model.branch.name && model.branch.kind == BranchKind::Local
    });
    let symbol = if is_current {
        octicons::CHECK
    } else {
        octicons::GIT_BRANCH
    };
    let glyph = div()
        .flex()
        .flex_none()
        .w(metrics::BRANCH_ICON_WIDTH)
        .mr(tokens.spacing_half)
        .child(icon(symbol, metrics::BRANCH_ICON_HEIGHT).text_color(text));
    let name = div()
        .min_w_0()
        .max_w(relative(metrics::BRANCH_NAME_MAXIMUM_WIDTH))
        .mr(tokens.spacing_half)
        .truncate()
        .text_color(text)
        .child(highlighted_text(model.filtered));
    div()
        .flex()
        .flex_row()
        .items_center()
        .size_full()
        .min_w_0()
        .px(tokens.spacing)
        .child(glyph)
        .child(name)
        .children(
            model
                .ahead_behind
                .map(|ahead_behind| counter(ahead_behind, secondary, tokens)),
        )
        .into_any_element()
}

pub(super) fn group_header(kind: BranchGroupKind, tokens: &Tokens) -> AnyElement {
    div()
        .px(tokens.spacing)
        .font_weight(FontWeight(f32::from(tokens.font_weight_semibold)))
        .truncate()
        .child(kind.label())
        .into_any_element()
}
