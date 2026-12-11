mod rows;

use std::rc::Rc;

use gpui_kit::{
    AnyElement, App, AppContext, Context, Entity, EventEmitter, FontWeight, HighlightStyle,
    InteractiveElement, IntoElement, KeyDownEvent, ParentElement, Pixels, Render, SharedString,
    Styled, StyledText, Subscription, Window,
    base::input::{InputEvent, InputState},
    div,
};

use crate::{
    List, ListHandle, RowContext, TextBox, Theme,
    list::navigation::{Extent, Motion, destination},
    tokens::Tokens,
};

pub use self::rows::{FilterListGroup, FilterListItem, FilteredItem};
use self::rows::{Row, filtered_rows, is_item, row_of};

type ItemRenderer = Rc<dyn Fn(&FilteredItem, RowContext, &mut Window, &mut App) -> AnyElement>;
type HeaderRenderer = Rc<dyn Fn(&SharedString, &mut Window, &mut App) -> AnyElement>;
type SlotRenderer = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;

const NO_RESULTS_TEXT: &str = "Sorry, I can't find that";
const CLEAR_KEY: &str = "escape";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FilterListEvent {
    ItemClicked(SharedString),
    SelectionChanged(Option<SharedString>),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RowClick {
    #[default]
    Activates,
    Selects,
}

pub struct FilterList {
    label: SharedString,
    filter: Entity<InputState>,
    list: ListHandle,
    groups: Vec<FilterListGroup>,
    rows: Rc<Vec<Row>>,
    selected_row: Option<usize>,
    resting_item: Option<SharedString>,
    row_height: Pixels,
    row_click: RowClick,
    render_item: Option<ItemRenderer>,
    render_group_header: Option<HeaderRenderer>,
    render_post_filter: Option<SlotRenderer>,
    render_no_results: Option<SlotRenderer>,
    _filter_subscription: Subscription,
}

impl EventEmitter<FilterListEvent> for FilterList {}

impl FilterList {
    pub fn new(
        placeholder: impl Into<SharedString>,
        row_height: Pixels,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let label = placeholder.into();
        let filter = cx.new(|cx| InputState::new(window, cx).placeholder(label.clone()));
        let subscription = cx.subscribe_in(&filter, window, Self::on_filter_event);
        Self {
            label,
            filter,
            list: ListHandle::new(cx),
            groups: Vec::new(),
            rows: Rc::new(Vec::new()),
            selected_row: None,
            resting_item: None,
            row_height,
            row_click: RowClick::default(),
            render_item: None,
            render_group_header: None,
            render_post_filter: None,
            render_no_results: None,
            _filter_subscription: subscription,
        }
    }

    pub fn set_groups(&mut self, groups: Vec<FilterListGroup>, cx: &mut Context<'_, Self>) {
        self.groups = groups;
        self.refilter(cx);
    }

    pub const fn set_row_click(&mut self, row_click: RowClick) {
        self.row_click = row_click;
    }

    pub fn set_item_renderer(
        &mut self,
        renderer: impl Fn(&FilteredItem, RowContext, &mut Window, &mut App) -> AnyElement + 'static,
    ) {
        self.render_item = Some(Rc::new(renderer));
    }

    pub fn set_group_header_renderer(
        &mut self,
        renderer: impl Fn(&SharedString, &mut Window, &mut App) -> AnyElement + 'static,
    ) {
        self.render_group_header = Some(Rc::new(renderer));
    }

    pub fn set_post_filter(
        &mut self,
        renderer: impl Fn(&mut Window, &mut App) -> AnyElement + 'static,
    ) {
        self.render_post_filter = Some(Rc::new(renderer));
    }

    pub fn set_no_results_renderer(
        &mut self,
        renderer: impl Fn(&mut Window, &mut App) -> AnyElement + 'static,
    ) {
        self.render_no_results = Some(Rc::new(renderer));
    }

    pub fn filter_text(&self, cx: &App) -> SharedString {
        self.filter.read(cx).value()
    }

    pub fn clear_filter(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.filter.update(cx, |filter, cx| {
            filter.set_value(SharedString::default(), window, cx);
        });
        self.refilter(cx);
    }

    pub fn set_resting_item(&mut self, id: Option<SharedString>) {
        self.resting_item = id;
    }

    pub fn select_item(&mut self, id: &SharedString, cx: &mut Context<'_, Self>) {
        if let Some(row) = row_of(&self.rows, id) {
            self.select_row(row, cx);
        }
    }

    pub fn item_count(&self) -> usize {
        self.rows
            .iter()
            .filter(|row| matches!(row, Row::Item(_)))
            .count()
    }

    pub fn selected_item(&self) -> Option<&FilterListItem> {
        match self.rows.get(self.selected_row?)? {
            Row::Item(filtered) => Some(&filtered.item),
            Row::Header(_) => None,
        }
    }

    pub fn focus_filter(&self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.filter
            .update(cx, |filter, cx| filter.focus(window, cx));
    }

    fn refilter(&mut self, cx: &mut Context<'_, Self>) {
        let query = self.filter.read(cx).value();
        let previous = self.selected_item().map(|item| item.id.clone());
        let rows = filtered_rows(&self.groups, &query);
        let selected_row = if query.is_empty() {
            let resting = self.resting_item.as_ref().and_then(|id| row_of(&rows, id));
            resting.or_else(|| previous.as_ref().and_then(|id| row_of(&rows, id)))
        } else {
            (0..rows.len()).find(|&index| is_item(&rows, index))
        };
        self.rows = Rc::new(rows);
        self.selected_row = selected_row;
        if let Some(row) = selected_row {
            self.list.reveal(row);
        }
        let current = self.selected_item().map(|item| item.id.clone());
        if current != previous {
            cx.emit(FilterListEvent::SelectionChanged(current));
        }
        cx.notify();
    }

    fn select_row(&mut self, row: usize, cx: &mut Context<'_, Self>) {
        if !is_item(&self.rows, row) || self.selected_row == Some(row) {
            return;
        }
        self.selected_row = Some(row);
        self.list.reveal(row);
        let current = self.selected_item().map(|item| item.id.clone());
        cx.emit(FilterListEvent::SelectionChanged(current));
        cx.notify();
    }

    fn activate_row(&mut self, row: usize, cx: &mut Context<'_, Self>) {
        if let Some(Row::Item(filtered)) = self.rows.get(row) {
            cx.emit(FilterListEvent::ItemClicked(filtered.item.id.clone()));
        }
    }

    fn activate_selection(&mut self, cx: &mut Context<'_, Self>) {
        let row = self
            .selected_row
            .or_else(|| (0..self.rows.len()).find(|&index| is_item(&self.rows, index)));
        if let Some(row) = row {
            self.activate_row(row, cx);
        }
    }

    fn on_filter_event(
        &mut self,
        _filter: &Entity<InputState>,
        event: &InputEvent,
        _window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        match event {
            InputEvent::Change => self.refilter(cx),
            InputEvent::PressEnter { .. } => self.activate_selection(cx),
            InputEvent::Focus | InputEvent::Blur => {}
        }
    }

    fn on_filter_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if event.keystroke.key == CLEAR_KEY {
            if !self.filter.read(cx).value().is_empty() {
                self.clear_filter(window, cx);
                cx.stop_propagation();
            }
            return;
        }
        let motion = match Motion::for_key(event.keystroke.key.as_str()) {
            Some(Motion::Next) => Motion::First,
            Some(Motion::Previous) => Motion::Last,
            Some(Motion::First | Motion::Last | Motion::PageUp | Motion::PageDown) | None => {
                return;
            }
        };
        let rows = Rc::clone(&self.rows);
        let extent = Extent {
            row_count: rows.len(),
            page_size: 1,
        };
        let can_select = |index| is_item(&rows, index);
        if let Some(row) = destination(motion, None, extent, &can_select) {
            self.select_row(row, cx);
            self.list.focus(window, cx);
            cx.stop_propagation();
        }
    }

    fn list(&self, cx: &mut Context<'_, Self>) -> List {
        let tokens = Theme::tokens(cx);
        let rows = Rc::clone(&self.rows);
        let selectable = Rc::clone(&self.rows);
        let labels = Rc::clone(&self.rows);
        let renderer = self.render_item.clone();
        let header_renderer = self.render_group_header.clone();
        let select = cx.entity().downgrade();
        let activate = select.clone();
        let click = select.clone();
        List::new("filter-list-rows", &self.list, self.row_height, {
            move |context, window, cx| match rows.get(context.index) {
                Some(Row::Header(header)) => match &header_renderer {
                    Some(render) => render(header, window, cx),
                    None => group_header(header.clone(), tokens),
                },
                Some(Row::Item(filtered)) => match &renderer {
                    Some(render) => render(filtered, context, window, cx),
                    None => default_item(filtered, tokens),
                },
                None => div().into_any_element(),
            }
        })
        .row_count(self.rows.len())
        .selected_row(self.selected_row)
        .accessibility_label(self.label.clone())
        .row_label(move |index| labels.get(index).map_or_default(Row::label))
        .can_select_row(move |index| is_item(&selectable, index))
        .on_selected_row_changed(move |row, _window, cx| {
            select.update(cx, |this, cx| this.select_row(row, cx)).ok();
        })
        .on_row_activated(move |row, _window, cx| {
            activate
                .update(cx, |this, cx| this.activate_row(row, cx))
                .ok();
        })
        .on_row_clicked(move |row, _window, cx| {
            click
                .update(cx, |this, cx| {
                    if this.row_click == RowClick::Activates {
                        this.activate_row(row, cx);
                    }
                })
                .ok();
        })
    }
}

fn group_header(header: SharedString, tokens: &Tokens) -> AnyElement {
    div()
        .px(tokens.spacing)
        .font_weight(FontWeight(f32::from(tokens.font_weight_semibold)))
        .truncate()
        .child(header)
        .into_any_element()
}

fn default_item(filtered: &FilteredItem, tokens: &Tokens) -> AnyElement {
    div()
        .px(tokens.spacing)
        .truncate()
        .child(highlighted_text(filtered))
        .into_any_element()
}

pub fn highlighted_text(filtered: &FilteredItem) -> StyledText {
    let bold = HighlightStyle {
        font_weight: Some(FontWeight::BOLD),
        ..HighlightStyle::default()
    };
    StyledText::new(filtered.item.text.clone())
        .with_highlights(filtered.matches.iter().cloned().map(|range| (range, bold)))
}

impl Render for FilterList {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let content = match (self.rows.is_empty(), &self.render_no_results) {
            (true, Some(render)) => render(window, cx),
            (true, None) => div()
                .w_full()
                .text_center()
                .child(NO_RESULTS_TEXT)
                .into_any_element(),
            (false, _) => self.list(cx).into_any_element(),
        };
        let post_filter = self.render_post_filter.as_ref().map(|render| {
            div()
                .flex_none()
                .ml(tokens.spacing)
                .child(render(window, cx))
        });

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(
                div()
                    .id("filter-field-row")
                    .flex()
                    .flex_none()
                    .m(tokens.spacing)
                    .min_w_0()
                    .on_key_down(cx.listener(Self::on_filter_key))
                    .child(TextBox::new("filter-field", &self.filter))
                    .children(post_filter),
            )
            .child(div().flex().flex_1().min_h_0().child(content))
    }
}
