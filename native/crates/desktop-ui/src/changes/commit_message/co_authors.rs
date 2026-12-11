use std::rc::Rc;

use desktop_state::{Author, RepositoryState};
use gpui_kit::{AnyElement, Context, Window};

use super::CommitMessageView;
use crate::co_authors::{
    ActionButtons, AuthorEditor, AuthorInputSource, CoAuthorToggle, OptionsSurface, action_buttons,
    editability_while, open_co_authors_menu, open_options_menu,
};

fn toggle_of(state: &RepositoryState) -> CoAuthorToggle {
    CoAuthorToggle {
        is_shown: state.shows_co_authors(),
        is_enabled: state.is_co_author_input_enabled() && !state.is_committing(),
    }
}

impl CommitMessageView {
    fn toggle_co_authors(&mut self, cx: &mut Context<'_, Self>) {
        self.is_co_author_focus_requested = !self.repository.read(cx).shows_co_authors();
        self.repository
            .update(cx, RepositoryState::toggle_co_authors);
    }

    pub(super) fn open_toggle_menu(&self, window: &Window, cx: &mut Context<'_, Self>) {
        let toggle = toggle_of(self.repository.read(cx));
        let view = cx.weak_entity();
        open_co_authors_menu(
            toggle,
            move |cx| {
                view.update(cx, Self::toggle_co_authors).ok();
            },
            window,
            cx,
        );
    }

    pub(super) fn sync_co_authors(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let state = self.repository.read(cx);
        if !state.is_co_author_input_visible() {
            self.co_authors = None;
            return;
        }
        let authors = state.co_authors().to_vec();
        let provider = state.co_author_provider();
        let editability = editability_while(state.is_committing());
        let source = AuthorInputSource {
            authors: &authors,
            provider,
            editability,
        };
        if let Some(editor) = &self.co_authors {
            editor.sync(source, cx);
        } else {
            let editor = AuthorEditor::new(source, Self::store_co_authors, window, cx);
            if std::mem::take(&mut self.is_co_author_focus_requested) {
                editor.view.update(cx, |view, cx| view.focus(window, cx));
            }
            self.co_authors = Some(editor);
        }
        self.repository
            .update(cx, RepositoryState::load_co_author_candidates);
    }

    fn store_co_authors(&mut self, authors: Vec<Author>, cx: &mut Context<'_, Self>) {
        self.repository
            .update(cx, |repository, cx| repository.set_co_authors(authors, cx));
    }

    pub(super) fn action_buttons(&self, cx: &Context<'_, Self>) -> Vec<AnyElement> {
        let state = self.repository.read(cx);
        let toggle = state.is_co_author_input_enabled().then(|| toggle_of(state));
        let toggled = cx.weak_entity();
        let options = self.repository.clone();
        let buttons = ActionButtons {
            id: "commit",
            toggle,
            is_busy: state.is_committing(),
            on_toggle: Rc::new(move |_window, cx| {
                toggled.update(cx, Self::toggle_co_authors).ok();
            }),
            on_options: Rc::new(move |window, cx| {
                open_options_menu(&options, OptionsSurface::Changes, window, cx);
            }),
        };
        action_buttons(&buttons, cx)
    }
}
