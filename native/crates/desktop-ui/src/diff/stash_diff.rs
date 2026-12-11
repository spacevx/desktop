use std::sync::Arc;

use desktop_kit::{
    Theme,
    scroll::{ScrollbarVisibility, scrollbar},
    tokens::diff as metrics,
};
use desktop_models::{
    CommittedFileChange, Diff, DiffSelection, InitialSelection, WorkingDirectoryFileChange,
};
use desktop_state::{DiffBody, DiffSyntax, LargeDiffs, RepositoryState};
use gpui_kit::{
    AnyElement, AnyView, AppContext, Context, Entity, InteractiveElement, IntoElement,
    ListAlignment, ListState, ParentElement, Pixels, Render, Role, StatefulInteractiveElement,
    Styled, Subscription, Task, Window, div, list, prelude::FluentBuilder,
};

use super::{
    body_view_of,
    loading::{self, LoadingState},
    panels,
    read_only::{ReadOnlyRows, RowPosition, load_committed_syntax, read_only_row},
    warning::{self, WarningModel},
};

struct StashedDiff {
    file: CommittedFileChange,
    diff: Arc<Diff>,
    body: DiffBody,
    warnings: Vec<WarningModel>,
    view: Option<AnyView>,
    syntax: Option<DiffSyntax>,
}

fn read_only_file(file: &CommittedFileChange) -> WorkingDirectoryFileChange {
    WorkingDirectoryFileChange::new(
        file.path.clone(),
        file.status.clone(),
        DiffSelection::from_initial_selection(InitialSelection::None),
    )
}

fn read_only_body(file: &CommittedFileChange, diff: &Diff, large_diffs: LargeDiffs) -> DiffBody {
    let mut body = DiffBody::prepare(&read_only_file(file), diff, large_diffs);
    if let DiffBody::Text(text) = &mut body {
        for row in &mut text.rows {
            row.group = None;
        }
    }
    body
}

pub(crate) struct StashDiffView {
    repository: Entity<RepositoryState>,
    shown: Option<StashedDiff>,
    selected: Option<CommittedFileChange>,
    large_diffs: LargeDiffs,
    list: ListState,
    prepare_task: Option<Task<()>>,
    syntax_task: Option<Task<()>>,
    _subscription: Subscription,
}

impl StashDiffView {
    pub(crate) fn new(repository: Entity<RepositoryState>, cx: &mut Context<'_, Self>) -> Self {
        let mut this = Self {
            _subscription: cx.observe(&repository, |this, _, cx| this.synchronize(cx)),
            repository,
            shown: None,
            selected: None,
            large_diffs: LargeDiffs::default(),
            list: ListState::new(0, ListAlignment::Top, metrics::LIST_OVERDRAW),
            prepare_task: None,
            syntax_task: None,
        };
        this.synchronize(cx);
        this
    }

    fn synchronize(&mut self, cx: &mut Context<'_, Self>) {
        let stash = self.repository.read(cx).stash();
        let selected = stash.selected_file().cloned();
        let diff = stash.diff().cloned();
        if selected.as_ref().map(CommittedFileChange::id)
            != self.selected.as_ref().map(CommittedFileChange::id)
        {
            self.large_diffs = LargeDiffs::default();
        }
        self.selected.clone_from(&selected);
        if let (Some(file), Some(diff)) = (selected, diff) {
            self.prepare(file, diff, cx);
        } else {
            self.prepare_task = None;
            if self.selected.is_none() {
                self.shown = None;
            }
        }
        cx.notify();
    }

    fn prepare(&mut self, file: CommittedFileChange, diff: Arc<Diff>, cx: &mut Context<'_, Self>) {
        let is_shown = self
            .shown
            .as_ref()
            .is_some_and(|shown| Arc::ptr_eq(&shown.diff, &diff) && shown.file.id() == file.id());
        if is_shown {
            return;
        }
        let large_diffs = self.large_diffs;
        let work = cx.background_spawn(async move {
            let body = read_only_body(&file, &diff, large_diffs);
            (file, diff, body)
        });
        self.prepare_task = Some(cx.spawn(async move |this, cx| {
            let (file, diff, body) = work.await;
            this.update(cx, |this, cx| {
                let prepared = StashedDiff {
                    warnings: WarningModel::all_of(&body),
                    view: body_view_of(&body, cx),
                    syntax: None,
                    file,
                    diff,
                    body,
                };
                let count = match &prepared.body {
                    DiffBody::Text(text) => text.rows.len(),
                    DiffBody::Empty(_)
                    | DiffBody::Binary
                    | DiffBody::TooLarge
                    | DiffBody::Unrenderable
                    | DiffBody::Image(_)
                    | DiffBody::Submodule(_) => 0,
                };
                this.list
                    .reset_with_uniform_height(count, metrics::ROW_LINE_HEIGHT);
                this.shown = Some(prepared);
                this.start_syntax(cx);
                this.prepare_task = None;
                cx.notify();
            })
            .ok();
        }));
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

    fn reveal(&self, cx: &Context<'_, Self>) {
        if let Some(shown) = &self.shown {
            let repository = self.repository.read(cx).repository();
            cx.reveal_path(&panels::absolute_path(
                repository.path.as_path(),
                &shown.file.path,
            ));
        }
    }

    fn row(&self, index: usize, cx: &Context<'_, Self>) -> AnyElement {
        let Some(shown) = &self.shown else {
            return div().into_any_element();
        };
        let DiffBody::Text(text) = &shown.body else {
            return div().into_any_element();
        };
        let Some(row) = text.rows.get(index) else {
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
            syntax: shown.syntax.as_ref(),
        };
        read_only_row(&rows, row, index, position)
    }

    fn rows(&self, shown: &StashedDiff, cx: &mut Context<'_, Self>) -> AnyElement {
        let tokens = Theme::tokens(cx);
        let is_scrollable = self.list.max_offset_for_scrollbar().y > Pixels::ZERO;
        let rows = list(
            self.list.clone(),
            cx.processor(|this, index: usize, _window, cx| this.row(index, cx)),
        )
        .size_full()
        .when(is_scrollable, |rows| rows.pr(tokens.win32_scroll_bar_size));
        let grid = div()
            .id("stashed-diff-rows")
            .role(Role::List)
            .aria_label(format!("Diff of {}", shown.file.path))
            .relative()
            .flex_1()
            .min_h_0()
            .child(rows)
            .when(is_scrollable, |grid| {
                grid.child(scrollbar(&self.list, ScrollbarVisibility::Always, tokens))
            });
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .children(warning::container(&shown.warnings, tokens))
            .child(grid)
            .into_any_element()
    }

    fn body(&self, shown: &StashedDiff, cx: &mut Context<'_, Self>) -> AnyElement {
        let tokens = Theme::tokens(cx);
        match &shown.body {
            DiffBody::Text(_) => self.rows(shown, cx),
            DiffBody::Empty(message) => panels::empty_diff(*message, tokens),
            DiffBody::Binary => panels::binary(
                cx.listener(|this, _, _, cx| this.reveal(cx)),
                LoadingState::Idle,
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

impl Render for StashDiffView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let is_loading = self.selected.is_some()
            && self.shown.as_ref().map(|shown| shown.file.id())
                != self.selected.as_ref().map(CommittedFileChange::id);
        let body = self
            .shown
            .as_ref()
            .filter(|_| !is_loading)
            .map(|shown| self.body(shown, cx));
        div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .bg(tokens.background_color)
            .children(body)
            .when(is_loading, |view| view.child(loading::indicator(tokens)))
    }
}
