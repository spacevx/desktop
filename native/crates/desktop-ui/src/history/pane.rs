use std::{cell::Cell, rc::Rc};

use desktop_kit::{ListHandle, Resizable, Theme, tokens::history as layout};
use desktop_state::{
    AppState, RepositoryState, Storage, forget_commit_summary_width, remember_commit_summary_width,
    stored_commit_summary_width,
};
use gpui_kit::{
    AnyElement, AppContext, ClipboardItem, Context, Entity, IntoElement, ParentElement, Pixels,
    Render, Styled, Subscription, Task, Window, base::ElementExt, div, px,
};

use super::{
    blank_slates,
    file_diff::CommittedFileDiff,
    file_list::file_list,
    summary::{Expansion, SummaryHandlers, SummaryModel, commit_summary},
    summary_meta::{CopyState, MetaHandlers},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PaneContent {
    NoCommit,
    NonConsecutive,
    Commits,
}

pub(crate) struct HistoryPane {
    repository: Entity<RepositoryState>,
    storage: Storage,
    files: ListHandle,
    diff: Entity<CommittedFileDiff>,
    content: PaneContent,
    summary: Option<SummaryModel>,
    expansion: Expansion,
    copy: CopyState,
    copy_task: Option<Task<()>>,
    summary_width: f32,
    width: Rc<Cell<Pixels>>,
    _subscription: Subscription,
}

fn summary_width_bounds(available: Pixels) -> (Pixels, Pixels) {
    let maximum =
        (available - layout::DIFF_PANE_MINIMUM_WIDTH).max(layout::COMMIT_SUMMARY_MINIMUM_WIDTH);
    (layout::COMMIT_SUMMARY_MINIMUM_WIDTH, maximum)
}

impl HistoryPane {
    pub(crate) fn new(
        repository: Entity<RepositoryState>,
        _window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let storage = AppState::global(cx).read(cx).services().storage.clone();
        let summary_width = stored_commit_summary_width(&storage)
            .ok()
            .flatten()
            .unwrap_or(layout::COMMIT_SUMMARY_DEFAULT_WIDTH);
        let mut this = Self {
            _subscription: cx.observe(&repository, |this, _, cx| this.synchronize(cx)),
            diff: cx.new(|cx| CommittedFileDiff::new(repository.clone(), cx)),
            repository,
            storage,
            files: ListHandle::new(cx),
            content: PaneContent::NoCommit,
            summary: None,
            expansion: Expansion::default(),
            copy: CopyState::default(),
            copy_task: None,
            summary_width,
            width: Rc::new(Cell::new(Pixels::ZERO)),
        };
        this.synchronize(cx);
        this
    }

    fn synchronize(&mut self, cx: &mut Context<'_, Self>) {
        let history = self.repository.read(cx).history();
        let selection = history.selection();
        self.content = if selection.shas().is_empty() {
            PaneContent::NoCommit
        } else if selection.can_show_diff() {
            PaneContent::Commits
        } else {
            PaneContent::NonConsecutive
        };
        self.summary = SummaryModel::of(history);
        cx.notify();
    }

    fn toggle_expansion(&mut self, cx: &mut Context<'_, Self>) {
        self.expansion = self.expansion.toggled();
        cx.notify();
    }

    fn copy_sha(&mut self, cx: &mut Context<'_, Self>) {
        let Some(SummaryModel::Single(commit)) = &self.summary else {
            return;
        };
        cx.write_to_clipboard(ClipboardItem::new_string(commit.sha.to_string()));
        self.copy = CopyState::Copied;
        let timer = cx
            .background_executor()
            .timer(layout::COPIED_FEEDBACK_DURATION);
        self.copy_task = Some(cx.spawn(async move |this, cx| {
            timer.await;
            this.update(cx, |this, cx| {
                this.copy = CopyState::Idle;
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    fn resize_summary(&mut self, width: Pixels, cx: &mut Context<'_, Self>) {
        self.summary_width = f32::from(width);
        let storage = self.storage.clone();
        let stored = self.summary_width;
        cx.background_spawn(async move {
            if let Err(error) = remember_commit_summary_width(&storage, stored) {
                log::error!("Could not save the commit summary width: {error}");
            }
        })
        .detach();
        cx.notify();
    }

    fn reset_summary(&mut self, cx: &mut Context<'_, Self>) {
        self.summary_width = layout::COMMIT_SUMMARY_DEFAULT_WIDTH;
        let storage = self.storage.clone();
        cx.background_spawn(async move {
            if let Err(error) = forget_commit_summary_width(&storage) {
                log::error!("Could not reset the commit summary width: {error}");
            }
        })
        .detach();
        cx.notify();
    }

    fn summary_view(&self, cx: &mut Context<'_, Self>) -> Option<AnyElement> {
        let model = self.summary.as_ref()?;
        let handlers = SummaryHandlers {
            on_toggle: Box::new(cx.listener(|this, _, _, cx| this.toggle_expansion(cx))),
            meta: MetaHandlers {
                copy: self.copy,
                on_copy: Box::new(cx.listener(|this, _, _, cx| this.copy_sha(cx))),
            },
        };
        Some(commit_summary(model, self.expansion, handlers, Theme::tokens(cx)).into_any_element())
    }

    fn details_view(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let tokens = Theme::tokens(cx);
        let (minimum, maximum) = summary_width_bounds(self.width.get());
        let width = px(self.summary_width).clamp(minimum, maximum);
        let selection = self.repository.read(cx).history().selection();
        let has_files = !selection.changeset().files.is_empty();
        let diff = if selection.file().is_some() {
            self.diff.clone().into_any_element()
        } else {
            blank_slates::no_file_selected(has_files, tokens)
        };
        let resized = cx.entity().downgrade();
        let reset = cx.entity().downgrade();
        let files = Resizable::new("commit-summary-width", width)
            .minimum_width(minimum)
            .maximum_width(maximum)
            .on_resize(move |width, _window, cx| {
                resized
                    .update(cx, |this, cx| this.resize_summary(width, cx))
                    .ok();
            })
            .on_reset(move |_window, cx| {
                reset.update(cx, HistoryPane::reset_summary).ok();
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .border_r(tokens.base_border.width)
                    .border_color(tokens.base_border.color)
                    .child(file_list(
                        &self.repository,
                        &self.files,
                        width - tokens.base_border.width,
                        cx,
                    )),
            );
        div()
            .flex()
            .flex_row()
            .flex_1()
            .min_h(layout::COMMIT_DETAILS_MINIMUM_HEIGHT)
            .overflow_hidden()
            .child(files)
            .child(diff)
            .into_any_element()
    }

    fn content_view(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let tokens = Theme::tokens(cx);
        let available = self.width.get();
        match self.content {
            PaneContent::NoCommit => blank_slates::no_commit_selected(available, tokens),
            PaneContent::NonConsecutive => {
                blank_slates::non_consecutive_selection(available, tokens)
            }
            PaneContent::Commits => div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .children(self.summary_view(cx))
                .child(self.details_view(cx))
                .into_any_element(),
        }
    }
}

impl Render for HistoryPane {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let width = Rc::clone(&self.width);
        let entity = cx.entity_id();
        div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .on_prepaint(move |bounds, window, _cx| {
                if width.replace(bounds.size.width) != bounds.size.width {
                    window.on_next_frame(move |_window, cx| cx.notify(entity));
                }
            })
            .child(self.content_view(cx))
            .children(super::commit_drag::drag_overlay(cx))
    }
}

#[cfg(test)]
mod tests {
    use desktop_kit::tokens::history as layout;
    use gpui_kit::px;

    use super::summary_width_bounds;

    #[test]
    fn leaves_room_for_the_diff() {
        assert_eq!(summary_width_bounds(px(800.0)), (px(100.0), px(650.0)));
        assert_eq!(
            summary_width_bounds(px(200.0)),
            (
                layout::COMMIT_SUMMARY_MINIMUM_WIDTH,
                layout::COMMIT_SUMMARY_MINIMUM_WIDTH
            )
        );
    }
}
