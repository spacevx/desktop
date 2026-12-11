mod commit_controls;
mod commit_message;
mod context_menu;
mod file_list;
mod file_row;
mod path_label;
mod selection;
mod status_badge;

use std::{cell::Cell, rc::Rc};

use desktop_kit::{ListHandle, tokens::changes as layout};
use desktop_state::RepositoryState;
use gpui_kit::{
    App, AppContext, Context, Entity, IntoElement, ParentElement, Pixels, Render, Styled,
    Subscription, Window, div,
};

use self::{
    commit_message::CommitMessageView,
    file_list::{FileList, header},
};

pub(crate) struct ChangesSidebar {
    repository: Entity<RepositoryState>,
    list: ListHandle,
    list_width: Rc<Cell<Pixels>>,
    commit_message: Entity<CommitMessageView>,
    _subscription: Subscription,
}

impl ChangesSidebar {
    pub(crate) fn new(
        repository: Entity<RepositoryState>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        Self {
            list: ListHandle::new(cx),
            list_width: Rc::new(Cell::new(Pixels::ZERO)),
            commit_message: cx.new(|cx| CommitMessageView::new(repository.clone(), window, cx)),
            _subscription: cx.observe(&repository, |_, _, cx| cx.notify()),
            repository,
        }
    }
}

impl Render for ChangesSidebar {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let files = FileList {
            repository: &self.repository,
            handle: &self.list,
            width: &self.list_width,
        };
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
                    .child(header(&self.repository, cx))
                    .child(files.render(cx)),
            )
            .child(self.commit_message.clone())
    }
}

pub(crate) const fn init(_cx: &mut App) {}
