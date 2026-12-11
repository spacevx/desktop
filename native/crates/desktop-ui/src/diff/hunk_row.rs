use desktop_kit::{
    TooltipDirection, TooltipExt,
    icons::{IconSymbol, icon, octicons},
    tokens::{Tokens, diff as metrics},
};
use desktop_models::DiffHunkExpansionType;
use desktop_state::{DiffLayout, DiffRow};
use gpui_kit::{
    AnyElement, Div, InteractiveElement, IntoElement, MouseButton, ParentElement, Pixels, Rgba,
    Role, StatefulInteractiveElement, Styled, div,
};

use super::{
    gutter::line_gutter_width,
    line_text::line_text,
    row_events::{Interactivity, RowContext, RowEvent},
};

const HANDLE_GROUP: &str = "diff-hunk-expansion";
const EXPANSION_SLOTS: usize = 2;

struct ExpansionButton {
    expansion: DiffHunkExpansionType,
    symbol: IconSymbol,
    title: &'static str,
}

const fn button(expansion: DiffHunkExpansionType) -> Option<ExpansionButton> {
    let (symbol, title) = match expansion {
        DiffHunkExpansionType::Up => (octicons::FOLD_UP, "Expand Up"),
        DiffHunkExpansionType::Down => (octicons::FOLD_DOWN, "Expand Down"),
        DiffHunkExpansionType::Short => (octicons::FOLD, "Expand All"),
        DiffHunkExpansionType::None | DiffHunkExpansionType::Both => return None,
    };
    Some(ExpansionButton {
        expansion,
        symbol,
        title,
    })
}

fn buttons(expansion: DiffHunkExpansionType) -> Vec<ExpansionButton> {
    match expansion {
        DiffHunkExpansionType::Both => [DiffHunkExpansionType::Down, DiffHunkExpansionType::Up]
            .into_iter()
            .filter_map(button)
            .collect(),
        DiffHunkExpansionType::None
        | DiffHunkExpansionType::Up
        | DiffHunkExpansionType::Down
        | DiffHunkExpansionType::Short => button(expansion).into_iter().collect(),
    }
}

pub(super) fn hunk_gutter_width(ctx: &RowContext<'_>, layout: DiffLayout) -> Pixels {
    let handle = match ctx.interactivity {
        Interactivity::Selectable | Interactivity::Hinted => metrics::HUNK_HANDLE_WIDTH,
        Interactivity::ReadOnly => Pixels::ZERO,
    };
    let border = match layout {
        DiffLayout::Unified => metrics::GUTTER_BORDER_WIDTH,
        DiffLayout::SideBySide => Pixels::ZERO,
    };
    line_gutter_width(ctx.digits, layout, ctx.interactivity) + handle + border
}

const fn gutter_background(layout: DiffLayout, tokens: &Tokens) -> Rgba {
    match layout {
        DiffLayout::Unified => tokens.diff_hunk_gutter_background_color,
        DiffLayout::SideBySide => tokens.diff_hunk_background_color,
    }
}

#[derive(Clone, Copy)]
struct HandleSlot {
    hunk_index: usize,
    slot: usize,
    padding: Pixels,
}

fn handle_icon(symbol: IconSymbol, tokens: &Tokens) -> Div {
    let hover_text = tokens.diff_hover_text_color;
    div()
        .flex()
        .flex_1()
        .justify_center()
        .items_center()
        .m(metrics::HUNK_EXPANSION_MARGIN)
        .pt(metrics::HUNK_EXPANSION_PADDING_TOP)
        .pb(metrics::HUNK_EXPANSION_PADDING_BOTTOM)
        .child(
            icon(symbol, metrics::HUNK_EXPANSION_ICON_HEIGHT)
                .text_color(tokens.diff_hunk_text_color)
                .group_hover(HANDLE_GROUP, move |style| style.text_color(hover_text)),
        )
}

fn expansion_handle(
    ctx: &RowContext<'_>,
    place: &HandleSlot,
    button: &ExpansionButton,
) -> AnyElement {
    let HandleSlot {
        hunk_index,
        slot,
        padding,
    } = *place;
    let tokens = ctx.tokens;
    let emit = ctx.emit();
    let menu = ctx.emit();
    let expansion = button.expansion;
    let hover_background = tokens.diff_hover_background_color;
    div()
        .id(("diff-hunk-expand", ctx.index * EXPANSION_SLOTS + slot))
        .group(HANDLE_GROUP)
        .role(Role::Button)
        .aria_label(button.title)
        .flex()
        .flex_none()
        .px(padding)
        .cursor_pointer()
        .hover(move |style| style.bg(hover_background).border_color(hover_background))
        .child(handle_icon(button.symbol, tokens))
        .on_click(move |_, window, cx| {
            emit(
                RowEvent::Expand {
                    hunk_index,
                    expansion,
                },
                window,
                cx,
            );
        })
        .on_mouse_down(MouseButton::Right, move |_, window, cx| {
            menu(RowEvent::ExpansionMenu, window, cx);
        })
        .with_tooltip(button.title, TooltipDirection::South)
        .into_any_element()
}

fn hunk_gutter(ctx: &RowContext<'_>, row: &DiffRow, layout: DiffLayout) -> Div {
    let tokens = ctx.tokens;
    let background = gutter_background(layout, tokens);
    let gutter = div()
        .flex()
        .flex_col()
        .flex_none()
        .self_stretch()
        .justify_center()
        .w(hunk_gutter_width(ctx, layout))
        .bg(background)
        .text_color(tokens.diff_hunk_text_color);
    let gutter = match layout {
        DiffLayout::Unified => gutter
            .border_r(metrics::GUTTER_BORDER_WIDTH)
            .border_color(background),
        DiffLayout::SideBySide => gutter,
    };
    let padding = match ctx.interactivity {
        Interactivity::Selectable | Interactivity::Hinted => metrics::HUNK_HANDLE_WIDTH / 2.0,
        Interactivity::ReadOnly => Pixels::ZERO,
    };
    let Some(hunk) = row.hunk else {
        return gutter;
    };
    let handles = buttons(hunk.expansion);
    gutter.children(handles.iter().enumerate().map(|(slot, button)| {
        let place = HandleSlot {
            hunk_index: hunk.hunk_index,
            slot,
            padding,
        };
        expansion_handle(ctx, &place, button)
    }))
}

pub(super) fn hunk_row(ctx: &RowContext<'_>, row: &DiffRow, layout: DiffLayout) -> Div {
    let menu = ctx.emit();
    div()
        .flex()
        .flex_row()
        .w_full()
        .items_center()
        .bg(ctx.tokens.diff_hunk_background_color)
        .child(hunk_gutter(ctx, row, layout))
        .child(
            line_text(
                row,
                ctx.syntax.and_then(|syntax| syntax.row(row)),
                ctx.tokens,
            )
            .self_stretch()
            .items_center()
            .on_mouse_down(MouseButton::Right, move |_, window, cx| {
                menu(RowEvent::TextMenu, window, cx);
            }),
        )
}
