mod keys;
mod render;

use std::sync::Arc;

use desktop_state::{
    Author, CoAuthorProvider, RemovalDirection, UserHit, added_announcement, co_author_hits,
    next_focus, previous_focus, remove_author, resolve_hit,
};
use gpui_kit::{
    AppContext, Context, Entity, EventEmitter, FocusHandle, SharedString, Subscription, Window,
    base::input::{InputEvent, InputState},
};

const PLACEHOLDER: &str = "@username";
const MENTION_PREFIX: char = '@';

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum AuthorInputEvent {
    Changed(Vec<Author>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Editability {
    Editable,
    ReadOnly,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Completions {
    pub(crate) hits: Vec<UserHit>,
    pub(crate) selected: Option<usize>,
}

pub(crate) struct AuthorInputSource<'a> {
    pub(crate) authors: &'a [Author],
    pub(crate) provider: Arc<dyn CoAuthorProvider>,
    pub(crate) editability: Editability,
}

pub(crate) struct AuthorInputView {
    authors: Vec<Author>,
    provider: Arc<dyn CoAuthorProvider>,
    editability: Editability,
    input: Entity<InputState>,
    chips_focus: FocusHandle,
    focused_author: Option<usize>,
    completions: Option<Completions>,
    last_action: Option<SharedString>,
    _subscription: Subscription,
}

impl EventEmitter<AuthorInputEvent> for AuthorInputView {}

impl AuthorInputView {
    pub(crate) fn new(
        source: AuthorInputSource<'_>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(PLACEHOLDER));
        let subscription = cx.subscribe_in(&input, window, |this, _, event, window, cx| {
            this.on_input_event(event, window, cx);
        });
        let mut view = Self {
            authors: source.authors.to_vec(),
            provider: source.provider,
            editability: Editability::Editable,
            input,
            chips_focus: cx.focus_handle(),
            focused_author: None,
            completions: None,
            last_action: None,
            _subscription: subscription,
        };
        view.set_editability(source.editability, cx);
        view
    }

    pub(crate) fn sync(&mut self, source: AuthorInputSource<'_>, cx: &mut Context<'_, Self>) {
        let mut is_changed = false;
        if self.authors != source.authors {
            self.authors = source.authors.to_vec();
            self.focused_author = self
                .focused_author
                .filter(|index| *index < self.authors.len());
            is_changed = true;
        }
        if !Arc::ptr_eq(&self.provider, &source.provider) {
            self.provider = source.provider;
            is_changed = true;
        }
        if self.editability != source.editability {
            self.set_editability(source.editability, cx);
            is_changed = true;
        }
        if is_changed {
            if self.completions.is_some() {
                self.open_completions(cx);
            }
            cx.notify();
        }
    }

    fn set_editability(&mut self, editability: Editability, cx: &mut Context<'_, Self>) {
        self.editability = editability;
        let is_read_only = editability == Editability::ReadOnly;
        self.input
            .update(cx, |input, cx| input.set_readonly(is_read_only, cx));
        if is_read_only {
            self.completions = None;
        }
    }

    pub(crate) fn focus(&self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.input.update(cx, |input, cx| input.focus(window, cx));
    }

    fn value(&self, cx: &Context<'_, Self>) -> String {
        self.input.read(cx).value().to_string()
    }

    fn on_input_event(
        &mut self,
        event: &InputEvent,
        _window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        match event {
            InputEvent::Change | InputEvent::Focus => {
                self.focused_author = None;
                self.open_completions(cx);
            }
            InputEvent::Blur => {
                self.completions = None;
                cx.notify();
            }
            InputEvent::PressEnter { .. } => {}
        }
    }

    fn open_completions(&mut self, cx: &mut Context<'_, Self>) {
        if self.editability == Editability::ReadOnly {
            return;
        }
        let text = self.value(cx);
        let hits = co_author_hits(self.provider.as_ref(), &text, &self.authors);
        self.completions = Some(Completions {
            hits,
            selected: None,
        });
        cx.notify();
    }

    fn emit_authors(&mut self, authors: Vec<Author>, cx: &mut Context<'_, Self>) {
        self.authors.clone_from(&authors);
        cx.emit(AuthorInputEvent::Changed(authors));
        cx.notify();
    }

    fn insert(&mut self, hit: &UserHit, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.editability == Editability::ReadOnly {
            return;
        }
        let author = resolve_hit(self.provider.as_ref(), hit, &self.authors);
        self.last_action = Some(added_announcement(&author).into());
        let mut authors = self.authors.clone();
        authors.push(author);
        self.emit_authors(authors, cx);
        self.input.update(cx, |input, cx| {
            input.set_value(SharedString::default(), window, cx);
            input.focus(window, cx);
        });
        self.open_completions(cx);
    }

    fn insert_typed(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let value = self.value(cx);
        let trimmed = value.trim();
        let username = trimmed.strip_prefix(MENTION_PREFIX).unwrap_or(trimmed);
        if username.is_empty() {
            return;
        }
        let hit = UserHit::Unknown {
            username: username.to_owned(),
        };
        self.insert(&hit, window, cx);
    }

    fn insert_at(&mut self, row: usize, window: &mut Window, cx: &mut Context<'_, Self>) {
        let hit = self
            .completions
            .as_ref()
            .and_then(|completions| completions.hits.get(row))
            .cloned();
        if let Some(hit) = hit {
            self.insert(&hit, window, cx);
        }
    }

    fn remove(
        &mut self,
        index: usize,
        direction: RemovalDirection,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.editability == Editability::ReadOnly {
            return;
        }
        let Some(removal) = remove_author(&self.authors, index, direction) else {
            return;
        };
        self.last_action = Some(removal.announcement.into());
        self.emit_authors(removal.authors, cx);
        self.focus_author(removal.focused, window, cx);
    }

    fn focus_author(
        &mut self,
        index: Option<usize>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.focused_author = index;
        match index {
            Some(_) => {
                self.completions = None;
                self.chips_focus.focus(window, cx);
            }
            None => self.focus(window, cx),
        }
        cx.notify();
    }

    fn focus_previous_author(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let previous = previous_focus(self.focused_author, self.authors.len());
        if previous.is_some() {
            self.focus_author(previous, window, cx);
        }
    }

    fn focus_next_author(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let next = next_focus(self.focused_author, self.authors.len());
        self.focus_author(next, window, cx);
    }

    fn select_completion(&mut self, row: Option<usize>, cx: &mut Context<'_, Self>) {
        if let Some(completions) = self.completions.as_mut() {
            completions.selected = row;
            cx.notify();
        }
    }
}
