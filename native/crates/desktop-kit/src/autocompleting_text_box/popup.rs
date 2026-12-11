use std::rc::Rc;

use gpui_kit::{
    BoxShadow, Context, Div, InteractiveElement, MouseButton, ParentElement, Role, Stateful,
    StatefulInteractiveElement, Styled, WeakEntity, anchored, deferred, div, point,
    prelude::FluentBuilder, px, uniform_list,
};

use super::{AutocompletingTextBox, completions::Completions};
use crate::{
    Theme, highlighted_text,
    icons::{IconSymbol, icon},
    scroll::{ScrollbarVisibility, scrollbar},
    tokens::{Tokens, recent as metrics},
};

const FULL_ROWS: usize = 4;

struct RowParts {
    owner: WeakEntity<AutocompletingTextBox>,
    completions: Rc<Completions>,
    symbol: Option<IconSymbol>,
    tokens: &'static Tokens,
}

fn shadow() -> BoxShadow {
    BoxShadow {
        color: metrics::AUTOCOMPLETION_SHADOW_COLOR.into(),
        offset: point(px(0.0), px(0.0)),
        blur_radius: metrics::AUTOCOMPLETION_SHADOW_BLUR,
        spread_radius: px(0.0),
        inset: false,
    }
}

fn popup_height(count: usize) -> gpui_kit::Pixels {
    let rows = u8::try_from(count.min(FULL_ROWS)).unwrap_or(u8::MAX);
    (metrics::AUTOCOMPLETION_ROW_HEIGHT * f32::from(rows))
        .min(metrics::AUTOCOMPLETION_POPUP_MAXIMUM_HEIGHT)
}

impl RowParts {
    fn is_highlighted(&self, index: usize) -> bool {
        self.completions.highlighted == Some(index)
    }

    fn row(&self, index: usize) -> Stateful<Div> {
        let tokens = self.tokens;
        let is_highlighted = self.is_highlighted(index);
        let follows_highlight = index
            .checked_sub(1)
            .is_some_and(|previous| self.is_highlighted(previous));
        let text = self.completions.items.get(index);
        let label = text.map_or_default(|item| item.item.text.clone());
        let owner = self.owner.clone();
        let text_color = if is_highlighted {
            tokens.box_selected_active_text_color
        } else {
            tokens.text_color
        };
        styled_row(div().id(("autocompletion-row", index)), index, tokens)
            .role(Role::ListBoxOption)
            .aria_label(label)
            .aria_selected(is_highlighted)
            .text_color(text_color)
            .when(follows_highlight, |row| {
                row.border_color(tokens.box_selected_active_background_color)
            })
            .map(|row| {
                if is_highlighted {
                    row.bg(tokens.box_selected_active_background_color)
                        .border_color(tokens.box_selected_active_background_color)
                } else {
                    row.hover(|style| style.bg(tokens.list_item_hover_background_color))
                }
            })
            .on_mouse_down(MouseButton::Left, move |_event, window, cx| {
                owner
                    .update(cx, |owner, cx| owner.insert_row(index, window, cx))
                    .ok();
            })
            .when_some(self.symbol, |row, symbol| {
                row.child(
                    icon(symbol, metrics::AUTOCOMPLETION_ICON_HEIGHT)
                        .flex_none()
                        .mr(tokens.spacing_half)
                        .text_color(text_color),
                )
            })
            .children(text.map(|item| div().min_w_0().truncate().child(highlighted_text(item))))
    }
}

fn styled_row(row: Stateful<Div>, index: usize, tokens: &Tokens) -> Stateful<Div> {
    row.flex()
        .flex_row()
        .items_center()
        .w_full()
        .h(metrics::AUTOCOMPLETION_ROW_HEIGHT)
        .px(tokens.spacing)
        .when(index > 0, |row| {
            row.border_t(tokens.base_border.width)
                .border_color(tokens.base_border.color)
        })
}

impl AutocompletingTextBox {
    pub(super) fn popup(&self, completions: &Completions, cx: &mut Context<'_, Self>) -> Div {
        let tokens = Theme::tokens(cx);
        let count = completions.items.len();
        let parts = RowParts {
            owner: cx.weak_entity(),
            completions: Rc::new(completions.clone()),
            symbol: self.symbol,
            tokens,
        };
        let field = Rc::clone(&self.field_bounds);
        let list = uniform_list("autocompletion-rows", count, move |range, _window, _cx| {
            range.map(|index| parts.row(index)).collect::<Vec<_>>()
        })
        .track_scroll(&self.scroll)
        .size_full();
        let content = div()
            .id("autocompletion-popup")
            .role(Role::ListBox)
            .aria_label(self.label.clone())
            .occlude()
            .relative()
            .flex()
            .flex_col()
            .mt(metrics::AUTOCOMPLETION_ANCHOR_OFFSET)
            .w(self.popup_width)
            .h(popup_height(count))
            .overflow_hidden()
            .rounded(tokens.border_radius)
            .bg(tokens.background_color)
            .text_color(tokens.text_color)
            .shadow(vec![shadow()])
            .on_mouse_down_out(
                cx.listener(move |this, event: &gpui_kit::MouseDownEvent, _, cx| {
                    if !field.get().contains(&event.position) {
                        this.close(cx);
                    }
                }),
            )
            .child(list)
            .child(scrollbar(
                &self.scroll,
                ScrollbarVisibility::WhileHovered,
                tokens,
            ));
        div().absolute().top_full().left_0().child(
            deferred(anchored().snap_to_window().child(content))
                .with_priority(usize::from(tokens.foldout_z_index)),
        )
    }
}
