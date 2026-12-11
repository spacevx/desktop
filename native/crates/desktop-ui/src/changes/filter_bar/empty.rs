use std::{cell::Cell, rc::Rc};

use desktop_kit::{
    Button, Theme,
    illustrations::{EMPTY_NO_FILE_SELECTED, illustration},
    tokens::{Tokens, changes_filter as layout},
};
use desktop_state::RepositoryState;
use gpui_kit::{
    AnyElement, App, Div, FontWeight, IntoElement, ParentElement, Pixels, Styled, base::ElementExt,
    div, prelude::FluentBuilder, relative,
};

use super::ChangesFilterView;

const TITLE: &str = "No files match your current filters";
const CLEAR_LABEL: &str = "Clear filters";

fn is_tall(height: Pixels) -> bool {
    height > layout::EMPTY_STATE_IMAGE_MINIMUM_CONTAINER_HEIGHT
}

pub(super) fn initial_height() -> Rc<Cell<Pixels>> {
    Rc::new(Cell::new(Pixels::MAX))
}

fn image(tokens: &Tokens) -> impl IntoElement + use<> {
    let width = layout::EMPTY_STATE_IMAGE_MAXIMUM_WIDTH;
    illustration(EMPTY_NO_FILE_SELECTED)
        .w(width)
        .h(EMPTY_NO_FILE_SELECTED.height_for_width(width))
        .mb(tokens.spacing)
        .opacity(layout::EMPTY_STATE_IMAGE_OPACITY)
}

fn texts(message: String, tokens: &Tokens) -> [Div; 2] {
    [
        div()
            .flex_none()
            .mb(tokens.spacing_half)
            .text_size(tokens.font_size)
            .font_weight(FontWeight(f32::from(tokens.font_weight_semibold)))
            .line_height(relative(layout::EMPTY_STATE_TITLE_LINE_HEIGHT))
            .text_color(tokens.text_color)
            .child(TITLE),
        div()
            .max_h(layout::EMPTY_STATE_SUBTITLE_MAXIMUM_HEIGHT)
            .mx(tokens.spacing_half)
            .mb(tokens.spacing)
            .overflow_hidden()
            .text_size(tokens.font_size_sm)
            .line_height(relative(layout::EMPTY_STATE_SUBTITLE_LINE_HEIGHT))
            .text_color(tokens.text_secondary_color)
            .child(message),
    ]
}

impl ChangesFilterView {
    pub(in crate::changes) fn empty_state(&self, cx: &App) -> Option<AnyElement> {
        let filter = self.repository.read(cx).file_list_filter();
        if !self.rows.is_empty() || !filter.has_active_filters() {
            return None;
        }
        let message = filter.no_results_message().unwrap_or_default();
        let tokens = Theme::tokens(cx);
        let height = Rc::clone(&self.empty_height);
        let has_image = is_tall(height.get());
        let repository = self.repository.clone();
        let clear = Button::new("changes-filter-empty-clear", CLEAR_LABEL)
            .minimum_width(layout::CLEAR_FILTERS_BUTTON_MINIMUM_WIDTH)
            .on_click(move |_event, _window, cx| {
                repository.update(cx, RepositoryState::clear_changes_filters);
            });
        let element = div()
            .flex()
            .flex_col()
            .flex_1()
            .items_center()
            .w_full()
            .min_w(layout::EMPTY_STATE_MINIMUM_WIDTH)
            .max_w(layout::EMPTY_STATE_MAXIMUM_WIDTH)
            .mx_auto()
            .my(tokens.spacing_half)
            .p(tokens.spacing)
            .overflow_hidden()
            .text_center()
            .on_prepaint(move |bounds, window, _cx| {
                if is_tall(height.replace(bounds.size.height)) != is_tall(bounds.size.height) {
                    window.refresh();
                }
            })
            .when(has_image, |state| state.child(image(tokens)))
            .children(texts(message, tokens))
            .child(div().flex_none().mt(tokens.spacing_half).child(clear));
        Some(element.into_any_element())
    }
}
