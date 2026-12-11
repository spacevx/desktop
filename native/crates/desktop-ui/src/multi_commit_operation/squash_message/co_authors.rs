use std::rc::Rc;

use desktop_models::CommitContext;
use desktop_state::{
    AppState, Author, Popup, RepositoryState, SquashPlan, UnknownCoAuthorsRequest,
    UnknownCoAuthorsTarget, co_author_trailers, unknown_usernames,
};
use gpui_kit::{AnyElement, Context, Window};

use super::SquashMessageDialog;
use crate::co_authors::{
    ActionButtons, AuthorEditor, AuthorInputSource, CoAuthorToggle, Editability, OptionsSurface,
    action_buttons, open_options_menu,
};

impl SquashMessageDialog {
    fn is_co_author_input_enabled(&self, cx: &Context<'_, Self>) -> bool {
        self.repository
            .as_ref()
            .is_some_and(|repository| repository.read(cx).is_co_author_input_enabled())
    }

    fn is_co_author_input_visible(&self, cx: &Context<'_, Self>) -> bool {
        self.is_showing_co_authors && self.is_co_author_input_enabled(cx)
    }

    pub(super) fn sync_co_authors(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(repository) = self
            .repository
            .clone()
            .filter(|_| self.is_co_author_input_visible(cx))
        else {
            self.author_editor = None;
            return;
        };
        let provider = repository.read(cx).co_author_provider();
        let source = AuthorInputSource {
            authors: &self.co_authors,
            provider,
            editability: Editability::Editable,
        };
        if let Some(editor) = &self.author_editor {
            editor.sync(source, cx);
        } else {
            let editor = AuthorEditor::new(source, Self::store_co_authors, window, cx);
            self.author_editor = Some(editor);
        }
        repository.update(cx, RepositoryState::load_co_author_candidates);
    }

    fn store_co_authors(&mut self, authors: Vec<Author>, cx: &mut Context<'_, Self>) {
        self.co_authors = authors;
        cx.notify();
    }

    fn toggle_co_authors(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.is_showing_co_authors = !self.is_showing_co_authors;
        if !self.is_showing_co_authors {
            self.co_authors.clear();
        }
        self.sync_co_authors(window, cx);
        if let Some(editor) = self
            .author_editor
            .as_ref()
            .filter(|_| self.is_showing_co_authors)
        {
            editor.view.update(cx, |view, cx| view.focus(window, cx));
        }
        cx.notify();
    }

    pub(super) fn with_co_authors(
        &self,
        mut context: CommitContext,
        cx: &Context<'_, Self>,
    ) -> CommitContext {
        context.trailers = if self.is_co_author_input_enabled(cx) {
            co_author_trailers(&self.co_authors)
        } else {
            Vec::new()
        };
        context
    }

    pub(super) fn confirm_unknown_co_authors(
        &self,
        plan: &SquashPlan,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        let usernames = if self.is_co_author_input_visible(cx) {
            unknown_usernames(&self.co_authors)
        } else {
            Vec::new()
        };
        if usernames.is_empty() {
            return false;
        }
        let request = UnknownCoAuthorsRequest {
            usernames,
            target: UnknownCoAuthorsTarget::Squash(Box::new(plan.clone())),
        };
        AppState::global(cx).update(cx, |state, cx| {
            state.show_popup(Popup::UnknownCoAuthors(Box::new(request)), cx);
        });
        true
    }

    pub(super) fn action_buttons(&self, cx: &Context<'_, Self>) -> Vec<AnyElement> {
        let toggle = self
            .is_co_author_input_enabled(cx)
            .then_some(CoAuthorToggle {
                is_shown: self.is_showing_co_authors,
                is_enabled: true,
            });
        let toggled = cx.weak_entity();
        let options = self.repository.clone();
        let buttons = ActionButtons {
            id: "squash",
            toggle,
            is_busy: false,
            on_toggle: Rc::new(move |window, cx| {
                toggled
                    .update(cx, |this, cx| this.toggle_co_authors(window, cx))
                    .ok();
            }),
            on_options: Rc::new(move |window, cx| {
                if let Some(repository) = &options {
                    open_options_menu(repository, OptionsSurface::Squash, window, cx);
                }
            }),
        };
        action_buttons(&buttons, cx)
    }
}
