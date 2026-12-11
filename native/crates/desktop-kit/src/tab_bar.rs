use std::rc::Rc;

use gpui_kit::{
    AnyElement, App, Axis, BoxShadow, ElementId, FontWeight, InteractiveElement, IntoElement,
    ParentElement, RenderOnce, SharedString, Styled, Window, base, div, point,
    prelude::FluentBuilder, px, relative,
};

use crate::{
    Theme,
    icons::{IconSymbol, icon},
    style::{RingOffset, focus_ring},
    tokens::{Tokens, layout},
};

type TabClickHandler = Rc<dyn Fn(usize, &mut Window, &mut App)>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TabBarKind {
    #[default]
    Tabs,
    Switch,
    Vertical,
}

struct TabEntry {
    label: SharedString,
    counter: Option<SharedString>,
    icon: Option<IconSymbol>,
}

impl TabEntry {
    fn accessibility_label(&self) -> SharedString {
        match &self.counter {
            Some(counter) => SharedString::from(format!("{} {counter}", self.label)),
            None => self.label.clone(),
        }
    }
}

#[derive(IntoElement)]
pub struct TabBar {
    id: ElementId,
    kind: TabBarKind,
    selected_index: usize,
    tabs: Vec<TabEntry>,
    on_tab_clicked: Option<TabClickHandler>,
}

impl TabBar {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            kind: TabBarKind::default(),
            selected_index: 0,
            tabs: Vec::new(),
            on_tab_clicked: None,
        }
    }

    #[must_use]
    pub const fn kind(mut self, kind: TabBarKind) -> Self {
        self.kind = kind;
        self
    }

    #[must_use]
    pub const fn selected_index(mut self, index: usize) -> Self {
        self.selected_index = index;
        self
    }

    #[must_use]
    pub fn tab(mut self, label: impl Into<SharedString>) -> Self {
        self.tabs.push(TabEntry {
            label: label.into(),
            counter: None,
            icon: None,
        });
        self
    }

    #[must_use]
    pub fn tab_with_icon(mut self, symbol: IconSymbol, label: impl Into<SharedString>) -> Self {
        self.tabs.push(TabEntry {
            label: label.into(),
            counter: None,
            icon: Some(symbol),
        });
        self
    }

    #[must_use]
    pub fn tab_with_counter(
        mut self,
        label: impl Into<SharedString>,
        counter: impl Into<SharedString>,
    ) -> Self {
        self.tabs.push(TabEntry {
            label: label.into(),
            counter: Some(counter.into()),
            icon: None,
        });
        self
    }

    #[must_use]
    pub fn on_tab_clicked(
        mut self,
        handler: impl Fn(usize, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_tab_clicked = Some(Rc::new(handler));
        self
    }
}

#[derive(Clone, Copy)]
struct Slot {
    index: usize,
    count: usize,
    is_selected: bool,
}

impl Slot {
    const fn is_last(self) -> bool {
        self.index + 1 == self.count
    }
}

fn selection_bar(tokens: &Tokens) -> BoxShadow {
    BoxShadow {
        color: tokens.tab_bar_active_color.into(),
        offset: point(px(0.0), -layout::TAB_SELECTION_THICKNESS),
        blur_radius: px(0.0),
        spread_radius: px(0.0),
        inset: true,
    }
}

fn tabs_item(tab: base::Tab, slot: Slot, tokens: &'static Tokens) -> base::Tab {
    let mut focus_shadows = focus_ring(
        tokens,
        RingOffset::Inside(layout::TAB_FOCUS_RING_INSET),
        tokens.background_color,
    );
    if slot.is_selected {
        focus_shadows.push(selection_bar(tokens));
    }
    tab.flex_1()
        .justify_center()
        .border_b_1()
        .border_color(tokens.box_border_color)
        .when(!slot.is_last(), Styled::border_r_1)
        .hover(|style| style.bg(tokens.tab_bar_hover_background_color))
        .styles(|styles| styles.selected(|style| style.shadow(vec![selection_bar(tokens)])))
        .focus_visible(|style| style.shadow(focus_shadows))
}

fn pill_item(tab: base::Tab, tokens: &'static Tokens) -> base::Tab {
    tab.rounded(tokens.border_radius)
        .styles(|styles| {
            styles.selected(|style| {
                style
                    .bg(tokens.tab_bar_active_color)
                    .text_color(tokens.box_selected_active_text_color)
            })
        })
        .focus_visible(|style| {
            style.shadow(focus_ring(
                tokens,
                RingOffset::Outside(layout::SWITCH_FOCUS_RING_OFFSET),
                tokens.background_color,
            ))
        })
}

fn vertical_item(tab: base::Tab, slot: Slot, tokens: &'static Tokens) -> base::Tab {
    pill_item(tab, tokens)
        .justify_start()
        .min_w(layout::VERTICAL_TAB_MINIMUM_WIDTH)
        .p(tokens.spacing)
        .my(tokens.spacing_third)
        .mx(tokens.spacing_double)
        .when(!slot.is_selected, |tab| {
            tab.hover(|style| style.bg(tokens.tab_bar_hover_background_color))
        })
}

fn counter_badge(counter: SharedString, tokens: &Tokens) -> impl IntoElement {
    div()
        .flex_none()
        .ml(layout::TAB_COUNTER_MARGIN)
        .px(layout::TAB_COUNTER_PADDING_X)
        .py(layout::TAB_COUNTER_PADDING_Y)
        .rounded(layout::TAB_COUNTER_RADIUS)
        .bg(tokens.tab_bar_count_background_color)
        .text_color(tokens.tab_bar_count_color)
        .text_size(tokens.font_size_xs)
        .font_weight(FontWeight(f32::from(tokens.font_weight_semibold)))
        .line_height(relative(1.0))
        .child(counter)
}

fn tab_icon(symbol: IconSymbol, slot: Slot, tokens: &Tokens) -> impl IntoElement {
    let color = if slot.is_selected {
        tokens.box_selected_active_text_color
    } else {
        layout::VERTICAL_TAB_ICON_COLOR
    };
    icon(symbol, layout::VERTICAL_TAB_ICON_HEIGHT)
        .flex_none()
        .mr(tokens.spacing)
        .text_color(color)
}

fn separator(tokens: &Tokens) -> AnyElement {
    div()
        .flex_none()
        .w(px(1.0))
        .bg(tokens.box_border_color)
        .into_any_element()
}

fn with_content(tab: base::Tab, entry: TabEntry, slot: Slot, tokens: &Tokens) -> base::Tab {
    tab.when_some(entry.icon, |tab, symbol| {
        tab.child(tab_icon(symbol, slot, tokens))
    })
    .child(entry.label)
    .when_some(entry.counter, |tab, counter| {
        tab.child(counter_badge(counter, tokens))
    })
}

impl RenderOnce for TabBar {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let kind = self.kind;
        let count = self.tabs.len();
        let mut children = Vec::with_capacity(count * 2);
        for (index, entry) in self.tabs.into_iter().enumerate() {
            let slot = Slot {
                index,
                count,
                is_selected: index == self.selected_index,
            };
            let tab = base::Tab::new(("tab-bar-item", index))
                .selected(slot.is_selected)
                .set_position(index + 1, count)
                .accessibility_label(entry.accessibility_label())
                .flex()
                .items_center()
                .bg(tokens.background_color)
                .text_color(tokens.text_color)
                .when_some(self.on_tab_clicked.clone(), |tab, handler| {
                    tab.on_click(move |_event, window, cx| handler(index, window, cx))
                });
            let tab = with_content(tab, entry, slot, tokens);
            let tab = match kind {
                TabBarKind::Tabs => tabs_item(tab, slot, tokens),
                TabBarKind::Switch => pill_item(tab, tokens).flex_1().justify_center(),
                TabBarKind::Vertical => vertical_item(tab, slot, tokens),
            };
            children.push(tab.into_any_element());
            if kind == TabBarKind::Switch && !slot.is_last() {
                children.push(separator(tokens));
            }
        }

        let bar = base::Tabs::new(self.id).flex().children(children);
        match kind {
            TabBarKind::Tabs => bar.axis(Axis::Horizontal).h(tokens.tab_bar_height),
            TabBarKind::Switch => bar
                .axis(Axis::Horizontal)
                .h(tokens.tab_bar_height)
                .gap(tokens.spacing),
            TabBarKind::Vertical => bar
                .axis(Axis::Vertical)
                .flex_col()
                .flex_none()
                .py(tokens.spacing),
        }
    }
}
