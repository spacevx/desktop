mod diff_menu;
mod expansion;
mod gutter;
pub(crate) mod header;
mod hunk_row;
mod image_diff;
mod inline;
mod interaction;
mod line_text;
pub(crate) mod loading;
mod no_changes;
mod options;
pub(crate) mod panels;
pub(crate) mod read_only;
mod row_events;
mod row_style;
pub(crate) mod rows;
mod split_rows;
mod submodule;
mod suggested_action;
mod syntax;
pub(crate) mod text_diff;
pub(crate) mod warning;
mod whitespace_hint;

use std::{cell::Cell, rc::Rc, sync::Arc};

use desktop_kit::{Theme, tokens::diff as metrics};
use desktop_models::{Diff, WorkingDirectoryFileChange};
use desktop_state::{
    ChangesContent, DiffBody, DiffExpansion, DiffOptions, DiffSyntax, LargeDiffs, RepositoryState,
};
use gpui_kit::{
    AnyElement, AnyView, App, AppContext, Context, Entity, FocusHandle, IntoElement, ListAlignment,
    ListState, ParentElement, Pixels, Render, SharedString, Size, Styled, Subscription, Task,
    Window, base::ElementExt, div, prelude::FluentBuilder,
};

use self::{
    header::{DiffHeader, HeaderModel},
    interaction::Interaction,
    loading::LoadingState,
    no_changes::NoChangesModel,
    syntax::PendingSyntax,
    warning::WarningModel,
};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct RowLayout {
    width: Pixels,
    scrollbar: ScrollbarSpace,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum ScrollbarSpace {
    #[default]
    Unreserved,
    Reserved,
}

struct ShownDiff {
    file: WorkingDirectoryFileChange,
    diff: Arc<Diff>,
    body: DiffBody,
    warnings: Vec<WarningModel>,
    view: Option<AnyView>,
    expansion: Option<DiffExpansion>,
}

pub(crate) fn body_view_of(body: &DiffBody, cx: &mut App) -> Option<AnyView> {
    match body {
        DiffBody::Image(layout) => Some(image_diff::view_of(layout, cx).into()),
        DiffBody::Submodule(model) => Some(submodule::view_of(model, cx).into()),
        DiffBody::Text(_)
        | DiffBody::Empty(_)
        | DiffBody::Binary
        | DiffBody::TooLarge
        | DiffBody::Unrenderable => None,
    }
}

struct PreparedDiff {
    file: WorkingDirectoryFileChange,
    diff: Arc<Diff>,
    body: Option<DiffBody>,
}

pub(crate) struct ChangesPane {
    repository: Entity<RepositoryState>,
    content: ChangesContent,
    header: Option<HeaderModel>,
    no_changes: Option<NoChangesModel>,
    multiple_selection: Option<SharedString>,
    shown: Option<ShownDiff>,
    syntax: Option<Arc<DiffSyntax>>,
    pending_syntax: Option<PendingSyntax>,
    loading: LoadingState,
    large_diffs: LargeDiffs,
    list: ListState,
    focus: FocusHandle,
    size: Rc<Cell<Size<Pixels>>>,
    row_layout: Rc<Cell<RowLayout>>,
    prepare_task: Option<Task<()>>,
    slow_loading_task: Option<Task<()>>,
    interaction: Interaction,
    expansion_task: Option<Task<()>>,
    _subscription: Subscription,
    _options_subscription: Subscription,
}

impl ChangesPane {
    pub(crate) fn new(
        repository: Entity<RepositoryState>,
        _window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let mut this = Self {
            _subscription: cx.observe(&repository, |this, _, cx| this.synchronize(cx)),
            _options_subscription: cx.observe_global::<DiffOptions>(Self::apply_options),
            interaction: Interaction {
                options: DiffOptions::get(cx),
                ..Interaction::default()
            },
            expansion_task: None,
            repository,
            content: ChangesContent::Nothing,
            header: None,
            no_changes: None,
            multiple_selection: None,
            shown: None,
            syntax: None,
            pending_syntax: None,
            loading: LoadingState::Idle,
            large_diffs: LargeDiffs::default(),
            list: ListState::new(0, ListAlignment::Top, metrics::LIST_OVERDRAW),
            focus: cx.focus_handle().tab_stop(true),
            size: Rc::new(Cell::new(Size::default())),
            row_layout: Rc::new(Cell::new(RowLayout::default())),
            prepare_task: None,
            slow_loading_task: None,
        };
        this.synchronize(cx);
        this
    }

    fn synchronize(&mut self, cx: &mut Context<'_, Self>) {
        let repository = self.repository.read(cx);
        self.content = ChangesContent::of_repository(repository);
        let selected = match self.content {
            ChangesContent::SingleFile => {
                let changes = repository.changes();
                changes
                    .selected_file()
                    .map(|file| (file.clone(), changes.diff().cloned()))
            }
            ChangesContent::Nothing
            | ChangesContent::NoChanges
            | ChangesContent::MultipleSelection { .. } => None,
        };
        self.no_changes = match self.content {
            ChangesContent::NoChanges => Some(NoChangesModel::of(repository)),
            ChangesContent::Nothing
            | ChangesContent::SingleFile
            | ChangesContent::MultipleSelection { .. } => None,
        };
        self.multiple_selection = match self.content {
            ChangesContent::MultipleSelection { count } => {
                Some(panels::multiple_selection_label(count))
            }
            ChangesContent::Nothing | ChangesContent::NoChanges | ChangesContent::SingleFile => {
                None
            }
        };
        match selected {
            Some((file, diff)) => self.show_file(file, diff, cx),
            None => self.clear_file(),
        }
        self.synchronize_syntax(cx);
        cx.notify();
    }

    fn clear_file(&mut self) {
        self.header = None;
        self.shown = None;
        self.large_diffs = LargeDiffs::default();
        self.prepare_task = None;
        self.expansion_task = None;
        self.stop_loading();
    }

    fn show_file(
        &mut self,
        file: WorkingDirectoryFileChange,
        diff: Option<Arc<Diff>>,
        cx: &mut Context<'_, Self>,
    ) {
        if self
            .header
            .as_ref()
            .is_none_or(|header| !header.is_for(&file))
        {
            self.header = Some(HeaderModel::of(&file));
        }
        let Some(diff) = diff else {
            self.prepare_task = None;
            self.start_loading(cx);
            return;
        };
        let is_shown = self
            .shown
            .as_ref()
            .is_some_and(|shown| Arc::ptr_eq(&shown.diff, &diff) && shown.file.id() == file.id());
        if is_shown {
            if let Some(shown) = &mut self.shown {
                shown.file = file;
            }
            return;
        }
        self.prepare(file, diff, cx);
    }

    fn prepare(
        &mut self,
        file: WorkingDirectoryFileChange,
        diff: Arc<Diff>,
        cx: &mut Context<'_, Self>,
    ) {
        self.start_loading(cx);
        let large_diffs = self.large_diffs;
        let previous = self
            .shown
            .as_ref()
            .filter(|shown| shown.file.id() == file.id())
            .map(|shown| Arc::clone(&shown.diff));
        let work = cx.background_spawn(async move {
            let is_unchanged = previous.is_some_and(|previous| *previous == *diff);
            let body = (!is_unchanged).then(|| DiffBody::prepare(&file, &diff, large_diffs));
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
        let previous = self.shown.take();
        self.shown = match (body, previous) {
            (Some(body), previous) => {
                let is_same_file = previous.is_some_and(|shown| shown.file.id() == file.id());
                let layout = self.interaction.options.layout;
                self.reset_rows(text_diff::row_count(&body, layout), is_same_file);
                self.interaction.drag = None;
                self.interaction.hint = None;
                Some(ShownDiff {
                    warnings: WarningModel::all_of(&body),
                    view: body_view_of(&body, cx),
                    file,
                    diff,
                    body,
                    expansion: None,
                })
            }
            (None, Some(previous)) => Some(ShownDiff {
                file,
                diff,
                ..previous
            }),
            (None, None) => None,
        };
        self.prepare_task = None;
        self.adopt_pending_syntax();
        self.stop_loading();
        if self
            .shown
            .as_ref()
            .is_some_and(|shown| shown.expansion.is_none())
        {
            self.load_file_contents(cx);
        }
        cx.notify();
    }

    fn restore_row_hints(&self, cx: &mut Context<'_, Self>) {
        drop(
            self.list
                .clone()
                .with_uniform_item_height(metrics::ROW_LINE_HEIGHT),
        );
        cx.notify();
    }

    fn reset_rows(&self, row_count: usize, is_same_file: bool) {
        let scroll_top = self.list.logical_scroll_top();
        self.list
            .reset_with_uniform_height(row_count, metrics::ROW_LINE_HEIGHT);
        if is_same_file {
            self.list.scroll_to(scroll_top);
        }
    }

    fn show_large_diff(&mut self, cx: &mut Context<'_, Self>) {
        self.large_diffs = LargeDiffs::Shown;
        let Some(shown) = self.shown.take() else {
            return;
        };
        self.prepare(shown.file, shown.diff, cx);
    }

    fn reveal_shown_file(&self, cx: &App) {
        if let Some(shown) = &self.shown {
            let repository = self.repository.read(cx).repository();
            cx.reveal_path(&panels::absolute_path(
                repository.path.as_path(),
                &shown.file.path,
            ));
        }
    }

    fn start_loading(&mut self, cx: &mut Context<'_, Self>) {
        if self.loading != LoadingState::Idle {
            return;
        }
        self.loading = LoadingState::Loading;
        let timer = cx
            .background_executor()
            .timer(metrics::LOADING_SLOW_THRESHOLD);
        self.slow_loading_task = Some(cx.spawn(async move |this, cx| {
            timer.await;
            this.update(cx, |this, cx| {
                if this.loading == LoadingState::Loading {
                    this.loading = LoadingState::Slow;
                    cx.notify();
                }
            })
            .ok();
        }));
    }

    fn stop_loading(&mut self) {
        self.loading = LoadingState::Idle;
        self.slow_loading_task = None;
    }

    fn file_view(&self, window: &Window, cx: &mut Context<'_, Self>) -> AnyElement {
        let tokens = Theme::tokens(cx);
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .bg(tokens.background_color)
            .when_some(self.header.clone(), |view, header| {
                view.child(DiffHeader::new(header).options(self.options_button(window, cx)))
            })
            .child(self.diff_view(window, cx))
            .into_any_element()
    }

    fn content_view(&self, window: &Window, cx: &mut Context<'_, Self>) -> Option<AnyElement> {
        match self.content {
            ChangesContent::Nothing => None,
            ChangesContent::NoChanges => self
                .no_changes
                .as_ref()
                .map(|model| no_changes::render(model, &self.repository, cx)),
            ChangesContent::MultipleSelection { .. } => {
                self.multiple_selection.clone().map(|label| {
                    panels::multiple_selection(label, self.size.get().width, Theme::tokens(cx))
                })
            }
            ChangesContent::SingleFile => Some(self.file_view(window, cx)),
        }
    }
}

impl Render for ChangesPane {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let size = Rc::clone(&self.size);
        let entity = cx.entity_id();
        div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .on_prepaint(move |bounds, window, _cx| {
                if size.replace(bounds.size) != bounds.size {
                    window.on_next_frame(move |_window, cx| cx.notify(entity));
                }
            })
            .children(self.content_view(window, cx))
    }
}

pub(crate) const fn init(_cx: &mut App) {}
