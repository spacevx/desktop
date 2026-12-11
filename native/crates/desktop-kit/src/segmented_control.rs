use std::rc::Rc;

use gpui_kit::{
    App, Axis, Div, ElementId, FontWeight, InteractiveElement, IntoElement, ParentElement,
    RenderOnce, SharedString, Styled, Window, base, div, prelude::FluentBuilder, px,
};

use crate::{
    RadioSelection, Theme,
    radio_button::indicator,
    tokens::{Tokens, branches as metrics},
};

type SelectHandler = Rc<dyn Fn(usize, &mut Window, &mut App)>;

const HOVER_GROUP: &str = "segmented-item";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SegmentedItem {
    pub title: SharedString,
    pub description: SharedString,
}

#[derive(IntoElement)]
pub struct VerticalSegmentedControl {
    id: ElementId,
    label: SharedString,
    items: Vec<SegmentedItem>,
    selected: usize,
    on_select: Option<SelectHandler>,
}

impl VerticalSegmentedControl {
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        items: Vec<SegmentedItem>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            items,
            selected: 0,
            on_select: None,
        }
    }

    #[must_use]
    pub const fn selected(mut self, index: usize) -> Self {
        self.selected = index;
        self
    }

    #[must_use]
    pub fn on_select(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }
}

struct ItemPlace {
    id: ElementId,
    index: usize,
    count: usize,
    selection: RadioSelection,
}

impl ItemPlace {
    const fn is_first(&self) -> bool {
        self.index == 0
    }

    const fn is_last(&self) -> bool {
        self.index + 1 == self.count
    }
}

fn item_text(item: SegmentedItem, tokens: &Tokens) -> Div {
    let semibold = FontWeight(f32::from(tokens.font_weight_semibold));
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .ml(tokens.spacing_half)
        .child(div().font_weight(semibold).truncate().child(item.title))
        .child(
            div()
                .text_color(tokens.text_secondary_color)
                .group_hover(HOVER_GROUP, |style| {
                    style.text_color(tokens.box_hover_text_color)
                })
                .child(item.description),
        )
}

fn item_radio(
    place: ItemPlace,
    item: SegmentedItem,
    on_select: Option<SelectHandler>,
    tokens: &Tokens,
    cx: &App,
) -> base::Radio {
    let index = place.index;
    let selection = place.selection;
    let is_first = place.is_first();
    let is_last = place.is_last();
    let position = (place.index + 1, place.count);
    let mark = indicator(selection, true, tokens, Theme::controls(cx))
        .mt(metrics::SEGMENTED_RADIO_TOP_MARGIN)
        .mx(tokens.spacing_half);
    base::Radio::new(place.id)
        .checked(selection == RadioSelection::Selected)
        .accessibility_label(item.title.clone())
        .set_position(position.0, position.1)
        .group(HOVER_GROUP)
        .flex()
        .flex_row()
        .items_start()
        .w_full()
        .p(tokens.spacing)
        .border_l(tokens.base_border.width)
        .border_r(tokens.base_border.width)
        .border_t(tokens.base_border.width)
        .border_color(tokens.base_border.color)
        .when(is_first, |radio| radio.rounded_t(tokens.border_radius))
        .when(is_last, |radio| {
            radio
                .border_b(tokens.base_border.width)
                .rounded_b(tokens.border_radius)
        })
        .hover(|style| {
            style
                .bg(tokens.box_hover_background_color)
                .text_color(tokens.box_hover_text_color)
        })
        .focus(|style| {
            style
                .bg(tokens.box_hover_background_color)
                .text_color(tokens.box_hover_text_color)
        })
        .when_some(on_select, |radio, handler| {
            radio.on_change(move |is_checked, _event, window, cx| {
                if is_checked {
                    handler(index, window, cx);
                }
            })
        })
        .child(mark)
        .child(item_text(item, tokens))
}

impl RenderOnce for VerticalSegmentedControl {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let count = self.items.len();
        let selected = self.selected;
        let on_select = self.on_select;
        let id = self.id.clone();
        let radios = self.items.into_iter().enumerate().map(|(index, item)| {
            let selection = if index == selected {
                RadioSelection::Selected
            } else {
                RadioSelection::Unselected
            };
            let place = ItemPlace {
                id: ElementId::named_usize(id.to_string(), index),
                index,
                count,
                selection,
            };
            item_radio(place, item, on_select.clone(), tokens, cx)
        });
        div()
            .flex()
            .flex_col()
            .w_full()
            .min_w_0()
            .child(
                div()
                    .mb(tokens.spacing_third)
                    .pb(metrics::SEGMENTED_LEGEND_BOTTOM_PADDING)
                    .truncate()
                    .child(self.label),
            )
            .child(
                base::RadioGroup::new(self.id)
                    .axis(Axis::Vertical)
                    .flex()
                    .flex_col()
                    .p(px(0.0))
                    .children(radios),
            )
    }
}
