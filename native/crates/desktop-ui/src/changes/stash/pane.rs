use std::{cell::Cell, rc::Rc};

use desktop_kit::{
    Availability, ListHandle, OkCancelButtonGroup, Resizable, Theme,
    tokens::{Tokens, repository as repository_layout, stash as metrics},
};
use desktop_state::{AppState, RepositoryState};
use gpui_kit::{
    AppContext, ClickEvent, Context, Div, Entity, FontWeight, HighlightStyle, InteractiveElement,
    IntoElement, ParentElement, Pixels, Render, Styled, StyledText, Subscription, Window, div, px,
    relative,
};

use super::file_list::stashed_file_list;
use crate::diff::StashDiffView;

const RESTORE_WORD: &str = "Restore";
const RESTORE_EXPLANATION: &str = "Restore will move your stashed files to the Changes list.";

fn explanation(tokens: &Tokens) -> Div {
    let emphasis = HighlightStyle {
        font_weight: Some(FontWeight::BOLD),
        ..HighlightStyle::default()
    };
    let text =
        StyledText::new(RESTORE_EXPLANATION).with_highlights([(0..RESTORE_WORD.len(), emphasis)]);
    div().flex_1().min_w_0().ml(tokens.spacing_half).child(text)
}

pub(crate) struct StashPane {
    repository: Entity<RepositoryState>,
    files: ListHandle,
    files_width: Pixels,
    measured_width: Rc<Cell<Pixels>>,
    diff: Entity<StashDiffView>,
    _subscription: Subscription,
}

impl StashPane {
    pub(crate) fn new(repository: Entity<RepositoryState>, cx: &mut Context<'_, Self>) -> Self {
        Self {
            files: ListHandle::new(cx),
            files_width: metrics::STASHED_FILES_DEFAULT_WIDTH,
            measured_width: Rc::new(Cell::new(Pixels::ZERO)),
            diff: cx.new(|cx| StashDiffView::new(repository.clone(), cx)),
            _subscription: cx.observe(&repository, |_, _, cx| cx.notify()),
            repository,
        }
    }

    fn restore(&self, cx: &mut Context<'_, Self>) {
        self.repository
            .update(cx, RepositoryState::restore_stash)
            .detach();
    }

    fn discard(&self, cx: &mut Context<'_, Self>) {
        let Some(entry) = self.repository.read(cx).stash().entry().cloned() else {
            return;
        };
        let repository = self.repository.clone();
        let discarding = AppState::global(cx).update(cx, |state, cx| {
            state.request_discard_stash(&repository, entry, cx)
        });
        if let Some(task) = discarding {
            task.detach();
        }
    }

    fn header(&self, cx: &mut Context<'_, Self>) -> impl IntoElement + use<> {
        let tokens = Theme::tokens(cx);
        let availability = if self.repository.read(cx).stash_operation().is_none() {
            Availability::Enabled
        } else {
            Availability::Disabled
        };
        let buttons = OkCancelButtonGroup::new()
            .ok_text(RESTORE_WORD)
            .cancel_text("Discard")
            .ok_availability(availability)
            .cancel_availability(availability)
            .on_ok(cx.listener(|this, _: &ClickEvent, _, cx| this.restore(cx)))
            .on_cancel(cx.listener(|this, _: &ClickEvent, _, cx| this.discard(cx)));
        div()
            .flex()
            .flex_col()
            .flex_none()
            .py(tokens.spacing_triple)
            .px(tokens.spacing_double)
            .border_b(tokens.base_border.width)
            .border_color(tokens.base_border.color)
            .child(
                div()
                    .mb(tokens.spacing)
                    .text_size(tokens.font_size_xl)
                    .font_weight(FontWeight(f32::from(tokens.font_weight_light)))
                    .line_height(relative(metrics::STASH_HEADER_TITLE_LINE_HEIGHT))
                    .child("Stashed changes"),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .mt(tokens.spacing)
                    .gap(tokens.spacing)
                    .child(buttons)
                    .child(explanation(tokens)),
            )
    }

    fn maximum_files_width(window: &Window, cx: &Context<'_, Self>) -> Pixels {
        let sidebar = px(AppState::global(cx).read(cx).sidebar_width());
        let available = window.viewport_size().width
            - sidebar.max(repository_layout::SIDEBAR_MINIMUM_WIDTH)
            - metrics::STASH_DIFF_MINIMUM_WIDTH;
        available.max(metrics::STASHED_FILES_MINIMUM_WIDTH)
    }

    fn files(&self, window: &Window, cx: &mut Context<'_, Self>) -> Resizable {
        let tokens = Theme::tokens(cx);
        let maximum = Self::maximum_files_width(window, cx);
        let width = self
            .files_width
            .clamp(metrics::STASHED_FILES_MINIMUM_WIDTH, maximum);
        let resized = cx.weak_entity();
        let reset = cx.weak_entity();
        Resizable::new("stashed-files-width", width)
            .minimum_width(metrics::STASHED_FILES_MINIMUM_WIDTH)
            .maximum_width(maximum)
            .on_resize(move |width, _, cx| {
                resized.update(cx, |this, cx| this.resize(width, cx)).ok();
            })
            .on_reset(move |_, cx| {
                reset
                    .update(cx, |this, cx| {
                        this.resize(metrics::STASHED_FILES_DEFAULT_WIDTH, cx);
                    })
                    .ok();
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .size_full()
                    .border_r(tokens.base_border.width)
                    .border_color(tokens.base_border.color)
                    .child(stashed_file_list(
                        &self.repository,
                        &self.files,
                        &self.measured_width,
                        cx,
                    )),
            )
    }

    fn resize(&mut self, width: Pixels, cx: &mut Context<'_, Self>) {
        self.files_width = width;
        cx.notify();
    }
}

impl Render for StashPane {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let files = self.files(window, cx);
        div()
            .id("stash-diff-viewer")
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .bg(tokens.background_color)
            .child(self.header(cx))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_1()
                    .min_h_0()
                    .child(files)
                    .child(self.diff.clone()),
            )
    }
}
