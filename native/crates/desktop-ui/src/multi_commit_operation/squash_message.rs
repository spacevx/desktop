mod co_authors;

use desktop_kit::{
    Avatar, Button, ButtonKind, TextArea, TextBox, Theme, TooltipDirection, TooltipExt,
    tokens::{Tokens, changes as layout, squash as metrics},
};
use desktop_state::{
    AppState, Author, CommitBlocker, ForcePushCheck, Popup, RepositoryState, SquashMessageRequest,
    authors_from_git,
};
use gpui_kit::{
    AnyElement, AppContext, ClickEvent, Context, Entity, InteractiveElement, IntoElement,
    ParentElement, Render, SharedString, Styled, Subscription, Window,
    base::input::{InputEvent, InputState, TextareaState},
    div,
    prelude::FluentBuilder,
};

use super::availability_of;
use crate::{
    co_authors::AuthorEditor,
    dialogs::{DialogShell, PopupDialog},
};

const SUMMARY_LABEL: &str = "Summary";
const SUMMARY_ACCESSIBLE_LABEL: &str = "Commit summary";
const DESCRIPTION_LABEL: &str = "Description";
const DESCRIPTION_PLACEHOLDER: &str = "Description";

pub(crate) struct SquashMessageDialog {
    shell: DialogShell,
    request: SquashMessageRequest,
    summary: Entity<InputState>,
    description: Entity<TextareaState>,
    repository: Option<Entity<RepositoryState>>,
    co_authors: Vec<Author>,
    is_showing_co_authors: bool,
    author_editor: Option<AuthorEditor>,
    _subscriptions: Vec<Subscription>,
}

impl SquashMessageDialog {
    pub(crate) fn new(
        popup: Popup,
        request: SquashMessageRequest,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let summary =
            cx.new(|cx| InputState::new(window, cx).default_value(request.summary.clone()));
        let description = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder(DESCRIPTION_PLACEHOLDER)
                .default_value(request.description.clone())
        });
        let repository = AppState::global(cx).read(cx).selected_repository().cloned();
        let mut subscriptions = vec![
            cx.subscribe(&summary, |this, _, event, cx| this.on_input(event, cx)),
            cx.subscribe(&description, |this, _, event, cx| this.on_input(event, cx)),
        ];
        if let Some(repository) = &repository {
            subscriptions.push(cx.observe_in(repository, window, |this, _, window, cx| {
                this.sync_co_authors(window, cx);
            }));
        }
        let co_authors = authors_from_git(&request.co_authors);
        let mut dialog = Self {
            shell: DialogShell::new(popup, cx),
            is_showing_co_authors: !co_authors.is_empty(),
            co_authors,
            request,
            summary,
            description,
            repository,
            author_editor: None,
            _subscriptions: subscriptions,
        };
        dialog.sync_co_authors(window, cx);
        dialog
    }

    fn on_input(&mut self, event: &InputEvent, cx: &mut Context<'_, Self>) {
        match event {
            InputEvent::Change => cx.notify(),
            InputEvent::PressEnter {
                secondary: true, ..
            } => self.submit(cx),
            InputEvent::PressEnter {
                secondary: false, ..
            }
            | InputEvent::Focus
            | InputEvent::Blur => {}
        }
    }

    fn summary_text(&self, cx: &Context<'_, Self>) -> String {
        self.summary.read(cx).value().to_string()
    }

    fn submit(&mut self, cx: &mut Context<'_, Self>) {
        let summary = self.summary_text(cx);
        if !SquashMessageRequest::can_submit(&summary) {
            return;
        }
        let description = self.description.read(cx).value().to_string();
        let context = self.request.commit_context(&summary, &description);
        let plan = self.request.plan(self.with_co_authors(context, cx));
        if self.confirm_unknown_co_authors(&plan, cx) {
            return;
        }
        self.shell.dismiss(cx);
        let Some(repository) = AppState::global(cx).read(cx).selected_repository().cloned() else {
            return;
        };
        repository.update(cx, |repository, cx| {
            repository.squash(plan, ForcePushCheck::Ask, cx);
        });
    }

    fn summary_row(&self, tokens: &Tokens) -> impl IntoElement + use<> {
        div()
            .flex()
            .flex_row()
            .items_end()
            .gap(tokens.spacing_half)
            .mb(tokens.spacing)
            .child(Avatar::new().size(metrics::COMMIT_MESSAGE_AVATAR_SIZE))
            .child(
                div().flex_1().min_w_0().child(
                    TextBox::new("squash-commit-summary", &self.summary)
                        .label(SUMMARY_LABEL)
                        .accessibility_label(SUMMARY_ACCESSIBLE_LABEL),
                ),
            )
    }

    fn commit_button(&self, can_submit: bool, cx: &Context<'_, Self>) -> impl IntoElement + use<> {
        let text = self.request.button_text();
        let button = Button::new("squash-commit-button", text.clone())
            .kind(ButtonKind::Primary)
            .availability(availability_of(can_submit))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.submit(cx)));
        let frame = div()
            .id("squash-commit-button-frame")
            .flex()
            .flex_col()
            .mt(Theme::tokens(cx).spacing)
            .child(button);
        if can_submit {
            frame.into_any_element()
        } else {
            frame
                .with_tooltip(
                    CommitBlocker::MissingSummary.message(),
                    TooltipDirection::North,
                )
                .into_any_element()
        }
    }
}

fn action_bar(buttons: Vec<AnyElement>, tokens: &Tokens) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .flex_none()
        .p(tokens.spacing)
        .bg(tokens.box_background_color)
        .children(buttons)
}

impl PopupDialog for SquashMessageDialog {
    fn shell_mut(&mut self) -> &mut DialogShell {
        &mut self.shell
    }

    fn focus_default(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.summary
            .update(cx, |summary, cx| summary.focus(window, cx));
    }
}

impl Render for SquashMessageDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let can_submit = SquashMessageRequest::can_submit(&self.summary_text(cx));
        let author_input = self
            .author_editor
            .as_ref()
            .map(|editor| editor.view.clone());
        let description = TextArea::new("squash-commit-description", &self.description)
            .label(DESCRIPTION_LABEL)
            .height(layout::DESCRIPTION_HEIGHT)
            .footer(action_bar(self.action_buttons(cx), tokens))
            .when(author_input.is_some(), TextArea::square_bottom_corners);
        self.shell
            .dialog(
                "commit-message-dialog",
                SharedString::from(self.request.title()),
            )
            .child(
                div()
                    .m(-(tokens.spacing_double - tokens.spacing))
                    .flex()
                    .flex_col()
                    .child(self.summary_row(tokens))
                    .child(description)
                    .children(author_input)
                    .child(self.commit_button(can_submit, cx)),
            )
    }
}
