mod action_bar;
mod author_input;
mod menus;
mod unknown_authors;

use desktop_state::Author;
use gpui_kit::{AppContext, Context, Entity, Subscription, Window};

pub(crate) use self::{
    action_bar::{ActionButtons, action_buttons},
    author_input::{AuthorInputEvent, AuthorInputSource, AuthorInputView, Editability},
    menus::{CoAuthorToggle, OptionsSurface, open_co_authors_menu, open_options_menu},
    unknown_authors::UnknownCoAuthorsDialog,
};

pub(crate) struct AuthorEditor {
    pub(crate) view: Entity<AuthorInputView>,
    _subscription: Subscription,
}

impl AuthorEditor {
    pub(crate) fn new<T: 'static>(
        source: AuthorInputSource<'_>,
        on_change: impl Fn(&mut T, Vec<Author>, &mut Context<'_, T>) + 'static,
        window: &mut Window,
        cx: &mut Context<'_, T>,
    ) -> Self {
        let view = cx.new(|cx| AuthorInputView::new(source, window, cx));
        let subscription = cx.subscribe(&view, move |this, _, event, cx| match event {
            AuthorInputEvent::Changed(authors) => on_change(this, authors.clone(), cx),
        });
        Self {
            view,
            _subscription: subscription,
        }
    }

    pub(crate) fn sync<T: 'static>(&self, source: AuthorInputSource<'_>, cx: &mut Context<'_, T>) {
        self.view.update(cx, |view, cx| view.sync(source, cx));
    }
}

pub(crate) const fn editability_while(is_busy: bool) -> Editability {
    if is_busy {
        Editability::ReadOnly
    } else {
        Editability::Editable
    }
}
