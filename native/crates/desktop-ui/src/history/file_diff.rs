use std::sync::Arc;

use desktop_kit::{
    Theme,
    scroll::{ScrollbarVisibility, scrollbar},
    tokens::diff as metrics,
};
use desktop_models::{CommittedFileChange, Diff};
use desktop_state::{DiffBody, DiffLayout, DiffSyntax, LargeDiffs, RepositoryState};
use gpui_kit::{
    AnyElement, AnyView, AppContext, Context, Entity, FocusHandle, InteractiveElement, IntoElement,
    KeyDownEvent, ListAlignment, ListOffset, ListState, ParentElement, Render, Role, SharedString,
    StatefulInteractiveElement, Styled, Subscription, Task, Window, div, list,
    prelude::FluentBuilder,
};

use crate::diff::{
    body_view_of,
    header::{DiffHeader, HeaderModel},
    loading::{self, LoadingState},
    panels,
    read_only::{ReadOnlyRows, RowPosition, load_committed_syntax, read_only_row},
    text_diff::{ScrollMotion, focus_outline, page_distance, row_count},
    warning::{self, WarningModel},
};

struct ShownDiff {
    file: CommittedFileChange,
    diff: Arc<Diff>,
    body: DiffBody,
    warnings: Vec<WarningModel>,
    view: Option<AnyView>,
    syntax: Option<DiffSyntax>,
}

struct PreparedDiff {
    file: CommittedFileChange,
    diff: Arc<Diff>,
    body: DiffBody,
}

pub(super) struct CommittedFileDiff {
    repository: Entity<RepositoryState>,
    file: Option<CommittedFileChange>,
    header: Option<HeaderModel>,
    shown: Option<ShownDiff>,
    pending: Option<Arc<Diff>>,
    loading: LoadingState,
    large_diffs: LargeDiffs,
    list: ListState,
    focus: FocusHandle,
    prepare_task: Option<Task<()>>,
    syntax_task: Option<Task<()>>,
    _subscription: Subscription,
}

impl CommittedFileDiff {
    pub(super) fn new(repository: Entity<RepositoryState>, cx: &mut Context<'_, Self>) -> Self {
        let mut this = Self {
            _subscription: cx.observe(&repository, |this, _, cx| this.synchronize(cx)),
            repository,
            file: None,
            header: None,
            shown: None,
            pending: None,
            loading: LoadingState::Idle,
            large_diffs: LargeDiffs::default(),
            list: ListState::new(0, ListAlignment::Top, metrics::LIST_OVERDRAW),
            focus: cx.focus_handle().tab_stop(true),
            prepare_task: None,
            syntax_task: None,
        };
        this.synchronize(cx);
        this
    }

    fn synchronize(&mut self, cx: &mut Context<'_, Self>) {
        let selection = self.repository.read(cx).history().selection();
        let file = selection.file().cloned();
        let diff = selection.diff().cloned();
        let Some(file) = file else {
            self.file = None;
            self.header = None;
            self.shown = None;
            self.pending = None;
            self.prepare_task = None;
            self.loading = LoadingState::Idle;
            return;
        };
        if self.file.as_ref() != Some(&file) {
            self.large_diffs = LargeDiffs::default();
            self.shown = None;
            self.header = Some(HeaderModel::of_parts(file.id(), &file.path, &file.status));
            self.file = Some(file.clone());
        }
        if let Some(diff) = diff {
            let is_current = self
                .shown
                .as_ref()
                .map(|shown| &shown.diff)
                .into_iter()
                .chain(self.pending.as_ref())
                .any(|known| Arc::ptr_eq(known, &diff));
            if !is_current {
                self.prepare(file, diff, cx);
            }
        } else {
            self.prepare_task = None;
            self.pending = None;
            self.loading = LoadingState::Loading;
        }
        cx.notify();
    }

    fn prepare(&mut self, file: CommittedFileChange, diff: Arc<Diff>, cx: &mut Context<'_, Self>) {
        self.loading = LoadingState::Loading;
        self.pending = Some(Arc::clone(&diff));
        let large_diffs = self.large_diffs;
        let work = cx.background_spawn(async move {
            let body = DiffBody::prepare_for_status(&file.status, &diff, large_diffs);
            PreparedDiff { file, diff, body }
        });
        self.prepare_task = Some(cx.spawn(async move |this, cx| {
            let prepared = work.await;
            this.update(cx, |this, cx| this.finish_prepare(prepared, cx))
                .ok();
        }));
    }

    fn finish_prepare(&mut self, prepared: PreparedDiff, cx: &mut Context<'_, Self>) {
        let PreparedDiff { file, diff, body } = prepared;
        let is_same_file = self.shown.as_ref().is_some_and(|shown| shown.file == file);
        if self.file.as_ref() != Some(&file) {
            return;
        }
        let scroll_top = self.list.logical_scroll_top();
        self.list.reset_with_uniform_height(
            row_count(&body, DiffLayout::Unified),
            metrics::ROW_LINE_HEIGHT,
        );
        if is_same_file {
            self.list.scroll_to(scroll_top);
        }
        self.shown = Some(ShownDiff {
            warnings: WarningModel::all_of(&body),
            view: body_view_of(&body, cx),
            syntax: None,
            file,
            diff,
            body,
        });
        self.start_syntax(cx);
        self.prepare_task = None;
        self.pending = None;
        self.loading = LoadingState::Idle;
        cx.notify();
    }

    fn start_syntax(&mut self, cx: &mut Context<'_, Self>) {
        self.syntax_task = None;
        let Some(shown) = &self.shown else {
            return;
        };
        if !matches!(shown.body, DiffBody::Text(_)) {
            return;
        }
        let file = shown.file.clone();
        let diff = Arc::clone(&shown.diff);
        self.syntax_task = Some(load_committed_syntax(
            &self.repository,
            file,
            diff,
            Self::apply_syntax,
            cx,
        ));
    }

    fn apply_syntax(&mut self, diff: &Arc<Diff>, syntax: DiffSyntax) -> bool {
        let Some(shown) = self
            .shown
            .as_mut()
            .filter(|shown| Arc::ptr_eq(&shown.diff, diff))
        else {
            return false;
        };
        shown.syntax = Some(syntax);
        true
    }

    fn show_large_diff(&mut self, cx: &mut Context<'_, Self>) {
        self.large_diffs = LargeDiffs::Shown;
        if let Some(shown) = self.shown.take() {
            self.prepare(shown.file, shown.diff, cx);
        }
    }

    fn reveal_shown_file(&self, cx: &Context<'_, Self>) {
        if let Some(shown) = &self.shown {
            let repository = self.repository.read(cx).repository();
            cx.reveal_path(&panels::absolute_path(
                repository.path.as_path(),
                &shown.file.path,
            ));
        }
    }

    fn scroll(&mut self, motion: ScrollMotion, cx: &mut Context<'_, Self>) {
        let page = page_distance(self.list.viewport_bounds().size.height);
        match motion {
            ScrollMotion::LineUp => self.list.scroll_by(-metrics::KEYBOARD_LINE_SCROLL),
            ScrollMotion::LineDown => self.list.scroll_by(metrics::KEYBOARD_LINE_SCROLL),
            ScrollMotion::PageUp => self.list.scroll_by(-page),
            ScrollMotion::PageDown => self.list.scroll_by(page),
            ScrollMotion::Start => self.list.scroll_to(ListOffset::default()),
            ScrollMotion::End => self.list.scroll_to_end(),
        }
        cx.notify();
    }

    fn on_key_down(
        &mut self,
        event: &KeyDownEvent,
        _window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if event.keystroke.modifiers.modified() {
            return;
        }
        if let Some(motion) = ScrollMotion::of_key(&event.keystroke.key) {
            self.scroll(motion, cx);
            cx.stop_propagation();
        }
    }

    fn row(&self, index: usize, cx: &Context<'_, Self>) -> AnyElement {
        let text = self.shown.as_ref().and_then(|shown| match &shown.body {
            DiffBody::Text(text) => Some(text),
            DiffBody::Empty(_)
            | DiffBody::Binary
            | DiffBody::TooLarge
            | DiffBody::Unrenderable
            | DiffBody::Image(_)
            | DiffBody::Submodule(_) => None,
        });
        let Some((text, row)) = text.and_then(|text| text.rows.get(index).map(|row| (text, row)))
        else {
            return div().into_any_element();
        };
        let position = if index.saturating_add(1) == text.rows.len() {
            RowPosition::Last
        } else {
            RowPosition::Inner
        };
        let rows = ReadOnlyRows {
            tokens: Theme::tokens(cx),
            digits: text.line_number_digits,
            syntax: self.shown.as_ref().and_then(|shown| shown.syntax.as_ref()),
        };
        read_only_row(&rows, row, index, position)
    }

    fn text_view(
        &self,
        shown: &ShownDiff,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        let tokens = Theme::tokens(cx);
        let is_scrollable = self.list.max_offset_for_scrollbar().y > gpui_kit::Pixels::ZERO;
        let has_focus_ring = self.focus.is_focused(window) && window.last_input_was_keyboard();
        let label = self
            .header
            .as_ref()
            .map_or_else(SharedString::default, HeaderModel::diff_label);
        let rows = list(
            self.list.clone(),
            cx.processor(|this, index: usize, _window, cx| this.row(index, cx)),
        )
        .size_full()
        .when(is_scrollable, |rows| rows.pr(tokens.win32_scroll_bar_size));
        let grid = div()
            .id("committed-diff-rows")
            .role(Role::List)
            .aria_label(label)
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key_down))
            .relative()
            .flex_1()
            .min_h_0()
            .child(rows)
            .when(is_scrollable, |grid| {
                grid.child(scrollbar(&self.list, ScrollbarVisibility::Always, tokens))
            })
            .when(has_focus_ring, |grid| grid.child(focus_outline(tokens)));
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .children(warning::container(&shown.warnings, tokens))
            .child(grid)
            .into_any_element()
    }

    fn body_view(
        &self,
        shown: &ShownDiff,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        let tokens = Theme::tokens(cx);
        match &shown.body {
            DiffBody::Text(_) => self.text_view(shown, window, cx),
            DiffBody::Empty(message) => panels::empty_diff(*message, tokens),
            DiffBody::Binary => panels::binary(
                cx.listener(|this, _, _, cx| this.reveal_shown_file(cx)),
                self.loading,
                tokens,
            ),
            DiffBody::TooLarge => panels::too_large(
                cx.listener(|this, _, _, cx| this.show_large_diff(cx)),
                tokens,
            ),
            DiffBody::Unrenderable => panels::unrenderable(tokens),
            DiffBody::Image(_) | DiffBody::Submodule(_) => shown
                .view
                .clone()
                .map_or_else(|| div().into_any_element(), IntoElement::into_any_element),
        }
    }
}

impl Render for CommittedFileDiff {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let is_loading = self.loading != LoadingState::Idle;
        let body = self.shown.as_ref().map(|shown| {
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .child(self.body_view(shown, window, cx))
        });
        div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .bg(tokens.background_color)
            .when_some(self.header.clone(), |view, header| {
                view.child(DiffHeader::new(header))
            })
            .children(body)
            .when(is_loading && self.shown.is_none(), |view| {
                view.child(loading::indicator(tokens))
            })
    }
}
