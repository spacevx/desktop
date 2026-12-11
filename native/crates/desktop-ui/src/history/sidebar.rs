use desktop_kit::{ListHandle, Theme};
use desktop_state::RepositoryState;
use gpui_kit::{
    Context, Entity, InteractiveElement, IntoElement, ParentElement, Render, Styled, Subscription,
    Window, div,
};

use super::{
    blank_slates,
    commit_list::{commit_list, extend_on_key},
    compare_form::{compare_form, placeholder},
};

pub(crate) struct HistorySidebar {
    repository: Entity<RepositoryState>,
    list: ListHandle,
    _subscription: Subscription,
}

impl HistorySidebar {
    pub(crate) fn new(
        repository: Entity<RepositoryState>,
        _window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        Self {
            list: ListHandle::new(cx),
            _subscription: cx.observe(&repository, |_, _, cx| cx.notify()),
            repository,
        }
    }
}

impl Render for HistorySidebar {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let state = self.repository.read(cx);
        let history = state.history();
        let form = compare_form(placeholder(state.branches(), state.tip().branch()), tokens);
        let body = if history.has_loaded() && history.commit_shas().is_empty() {
            blank_slates::no_history(tokens)
        } else {
            commit_list(&self.repository, &self.list, cx).into_any_element()
        };
        div()
            .id("history-sidebar")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .capture_key_down(extend_on_key(self.repository.clone(), self.list.clone()))
            .child(form)
            .child(div().flex().flex_col().flex_1().min_h_0().child(body))
    }
}
