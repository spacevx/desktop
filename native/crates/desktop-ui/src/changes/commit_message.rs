use desktop_kit::{Avatar, TextArea, TextBox, Theme, hide_tooltip, tokens::changes as layout};
use desktop_state::{
    CommitBlocker, CommitForm, CommitMessage, CommitMode, RepositoryEvent, RepositoryState,
    Settings, commit_progress_text,
};
use gpui_kit::{
    AppContext, Context, Entity, InteractiveElement, IntoElement, MouseButton, ParentElement,
    Render, Role, SharedString, StatefulInteractiveElement, Styled, Subscription, Window,
    base::input::{InputEvent, InputState, TextareaState},
    div,
    prelude::FluentBuilder,
};

mod co_authors;

use super::{
    amend_notice::notice,
    commit_controls::{action_bar, commit_button, length_hint},
    commit_progress::commit_progress,
    filtering::request_commit,
};
use crate::co_authors::AuthorEditor;

const GROUP_LABEL: &str = "Create commit";
const SUMMARY_LABEL: &str = "Commit summary";
const DESCRIPTION_LABEL: &str = "Commit description";
const DESCRIPTION_PLACEHOLDER: &str = "Description";

pub(super) struct CommitMessageView {
    repository: Entity<RepositoryState>,
    summary: Entity<InputState>,
    description: Entity<TextareaState>,
    blocker: Option<CommitBlocker>,
    message_revision: u64,
    co_authors: Option<AuthorEditor>,
    is_co_author_focus_requested: bool,
    _subscriptions: [Subscription; 4],
}

impl CommitMessageView {
    pub(super) fn new(
        repository: Entity<RepositoryState>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let state = repository.read(cx);
        let form = CommitForm::of(state);
        let placeholder = form.placeholder().to_owned();
        let draft = state.commit_message().clone();
        let message_revision = state.commit_message_revision();
        let summary = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(placeholder)
                .default_value(draft.summary)
        });
        let description = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder(DESCRIPTION_PLACEHOLDER)
                .default_value(draft.description)
        });
        let subscriptions = [
            cx.subscribe(&summary, |this, _, event, cx| {
                this.on_input_event(event, cx);
            }),
            cx.subscribe(&description, |this, _, event, cx| {
                this.on_input_event(event, cx);
            }),
            cx.subscribe_in(&repository, window, Self::on_repository_event),
            cx.observe_in(&repository, window, |this, _, window, cx| {
                this.on_repository_changed(window, cx);
            }),
        ];
        let mut this = Self {
            repository,
            summary,
            description,
            blocker: form.blocker(),
            message_revision,
            co_authors: None,
            is_co_author_focus_requested: false,
            _subscriptions: subscriptions,
        };
        this.sync_co_authors(window, cx);
        this.focus_summary_if_requested(window, cx);
        this
    }

    fn focus_summary_if_requested(&self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let is_requested = self.repository.update(cx, |repository, _| {
            repository.take_commit_message_focus_request()
        });
        if is_requested {
            self.summary
                .update(cx, |summary, cx| summary.focus(window, cx));
        }
    }

    fn on_input_event(&mut self, event: &InputEvent, cx: &mut Context<'_, Self>) {
        match event {
            InputEvent::Change => self.store_draft(cx),
            InputEvent::PressEnter {
                secondary: true, ..
            } => self.commit(cx),
            InputEvent::PressEnter {
                secondary: false, ..
            }
            | InputEvent::Focus
            | InputEvent::Blur => {}
        }
    }

    fn store_draft(&self, cx: &mut Context<'_, Self>) {
        let draft = CommitMessage {
            summary: self.summary.read(cx).value().to_string(),
            description: self.description.read(cx).value().to_string(),
        };
        self.repository.update(cx, |repository, cx| {
            if *repository.commit_message() != draft {
                repository.set_commit_message(draft, cx);
            }
        });
    }

    fn commit(&self, cx: &mut Context<'_, Self>) {
        self.store_draft(cx);
        request_commit(&self.repository, cx);
    }

    fn on_repository_event(
        &mut self,
        _repository: &Entity<RepositoryState>,
        event: &RepositoryEvent,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        match event {
            RepositoryEvent::Committed => {
                self.summary.update(cx, |summary, cx| {
                    summary.set_value(SharedString::default(), window, cx);
                });
                self.description.update(cx, |description, cx| {
                    description.set_value(SharedString::default(), window, cx);
                });
            }
            RepositoryEvent::Error(_)
            | RepositoryEvent::ShowPopup(_)
            | RepositoryEvent::Operation(_) => {}
        }
    }

    fn restore_message_if_replaced(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let state = self.repository.read(cx);
        let revision = state.commit_message_revision();
        if revision == self.message_revision {
            return;
        }
        self.message_revision = revision;
        let draft = state.commit_message().clone();
        self.summary.update(cx, |summary, cx| {
            summary.set_value(SharedString::from(draft.summary), window, cx);
        });
        self.description.update(cx, |description, cx| {
            description.set_value(SharedString::from(draft.description), window, cx);
        });
    }

    fn on_repository_changed(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.restore_message_if_replaced(window, cx);
        let form = CommitForm::of(self.repository.read(cx));
        self.summary.update(cx, |summary, cx| {
            if summary.presentation().placeholder().as_ref() != form.placeholder() {
                summary.set_placeholder(form.placeholder().to_owned(), window, cx);
            }
            summary.set_readonly(form.is_committing(), cx);
        });
        self.description.update(cx, |description, cx| {
            description.set_readonly(form.is_committing(), cx);
        });
        if self.blocker != form.blocker() {
            self.blocker = form.blocker();
            hide_tooltip(window, cx);
        }
        self.sync_co_authors(window, cx);
        self.focus_summary_if_requested(window, cx);
        cx.notify();
    }

    fn summary_row(&self, form: &CommitForm, cx: &Context<'_, Self>) -> impl IntoElement + use<> {
        let tokens = Theme::tokens(cx);
        let open_menu = cx.listener(|this, _event, window, cx| this.open_toggle_menu(window, cx));
        let summary =
            TextBox::new("commit-summary", &self.summary).accessibility_label(SUMMARY_LABEL);
        let is_hinting =
            form.is_summary_too_long() && Settings::current(cx).prompts.shows_commit_length_warning;
        div()
            .relative()
            .flex()
            .flex_row()
            .gap(tokens.spacing_half)
            .mb(tokens.spacing)
            .child(
                div()
                    .id("commit-avatar")
                    .on_mouse_down(MouseButton::Right, open_menu)
                    .child(Avatar::new().size(layout::COMMIT_AVATAR_SIZE)),
            )
            .child(if is_hinting {
                summary.trailing_inset(layout::SUMMARY_TRAILING_INSET)
            } else {
                summary
            })
            .when(is_hinting, |row| row.child(length_hint(tokens)))
    }
}

impl Render for CommitMessageView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let form = CommitForm::of(self.repository.read(cx));
        let focus_description = cx.listener(|this, _event, window, cx| {
            this.description
                .update(cx, |description, cx| description.focus(window, cx));
        });
        let commit = cx.listener(|this, _event, _window, cx| this.commit(cx));
        let progress = self
            .repository
            .read(cx)
            .hook_progress()
            .filter(|_| form.is_committing())
            .map(|progress| SharedString::from(commit_progress_text(progress)));
        let show_progress = cx.listener(|this, _event, _window, cx| {
            this.repository
                .update(cx, RepositoryState::show_commit_progress);
        });
        let open_menu = cx.listener(|this, _event, window, cx| this.open_toggle_menu(window, cx));
        let bar = action_bar(&form, self.action_buttons(cx), tokens)
            .on_mouse_down(MouseButton::Left, focus_description)
            .on_mouse_down(MouseButton::Right, open_menu);
        let author_input = self.co_authors.as_ref().map(|editor| editor.view.clone());
        let description = TextArea::new("commit-description", &self.description)
            .accessibility_label(DESCRIPTION_LABEL)
            .height(layout::DESCRIPTION_HEIGHT)
            .footer(bar)
            .when(author_input.is_some(), TextArea::square_bottom_corners);
        div()
            .id("commit-message")
            .role(Role::Group)
            .aria_label(GROUP_LABEL)
            .flex()
            .flex_col()
            .flex_none()
            .p(tokens.spacing)
            .bg(tokens.box_alt_background_color)
            .border_t(tokens.base_border.width)
            .border_color(tokens.box_border_color)
            .child(self.summary_row(&form, cx))
            .child(description)
            .children(author_input)
            .when(form.mode() == CommitMode::Amend, |message| {
                message.child(notice(&self.repository, tokens))
            })
            .child(commit_button(&form, commit, tokens))
            .when_some(progress, |frame, text| {
                frame.child(commit_progress(text, show_progress, tokens))
            })
    }
}
