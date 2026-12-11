mod amend_notice;
mod commit_controls;
mod commit_message;
mod commit_progress;
mod context_menu;
mod file_list;
mod file_row;
mod filter_bar;
mod filtering;
pub(crate) mod path_label;
mod selection;
mod stash;
pub(crate) mod status_badge;
mod undo_commit;

use std::{cell::Cell, rc::Rc};

use desktop_kit::{ListHandle, tokens::changes as layout};
use desktop_state::RepositoryState;
use gpui_kit::{
    App, AppContext, Context, Entity, InteractiveElement, IntoElement, ParentElement, Pixels,
    Render, Styled, Subscription, Window, div,
};

use self::{
    commit_message::CommitMessageView, file_list::FileList, filter_bar::ChangesFilterView,
    stash::stashed_changes_row, undo_commit::undo_commit_row,
};
pub(crate) use self::{
    filtering::{commit_included_files, commit_now, continue_commit},
    stash::StashPane,
};

pub(crate) struct ChangesSidebar {
    repository: Entity<RepositoryState>,
    list: ListHandle,
    list_width: Rc<Cell<Pixels>>,
    filter: Entity<ChangesFilterView>,
    commit_message: Entity<CommitMessageView>,
    _subscriptions: [Subscription; 2],
}

impl ChangesSidebar {
    pub(crate) fn new(
        repository: Entity<RepositoryState>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let list = ListHandle::new(cx);
        let filter =
            cx.new(|cx| ChangesFilterView::new(repository.clone(), list.clone(), window, cx));
        Self {
            list,
            list_width: Rc::new(Cell::new(Pixels::ZERO)),
            commit_message: cx.new(|cx| CommitMessageView::new(repository.clone(), window, cx)),
            _subscriptions: [
                cx.observe(&repository, |_, _, cx| cx.notify()),
                cx.observe(&filter, |_, _, cx| cx.notify()),
            ],
            filter,
            repository,
        }
    }
}

impl Render for ChangesSidebar {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let filter = self.filter.read(cx);
        let rows = filter.rows();
        let files = FileList {
            repository: &self.repository,
            handle: &self.list,
            width: &self.list_width,
            rows: &rows,
        };
        let list = filter
            .empty_state(cx)
            .unwrap_or_else(|| files.render(cx).into_any_element());
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h(layout::LIST_CONTAINER_MINIMUM_HEIGHT)
                    .child(self.filter.clone())
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_h_0()
                            .capture_key_down(ChangesFilterView::list_key_handler(&self.filter))
                            .child(list),
                    ),
            )
            .children(stashed_changes_row(&self.repository, cx))
            .children(filter.hidden_changes_warning(cx))
            .child(self.commit_message.clone())
            .children(undo_commit_row(&self.repository, cx))
    }
}

pub(crate) const fn init(_cx: &mut App) {}
