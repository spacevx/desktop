use desktop_kit::{
    Avatar, Button, ButtonKind, TextArea, TextBox, Theme, TooltipDirection, TooltipExt,
    icons::{icon, octicons},
    tokens::{Tokens, changes as layout, form, squash as metrics},
};
use desktop_state::{AppState, CommitBlocker, ForcePushCheck, Popup, SquashMessageRequest};
use gpui_kit::{
    AppContext, ClickEvent, Context, Entity, InteractiveElement, IntoElement, ParentElement,
    Render, Role, SharedString, StatefulInteractiveElement, Styled, Subscription, Window,
    base::input::{InputEvent, InputState, TextareaState},
    div,
};

use super::availability_of;
use crate::dialogs::{DialogShell, PopupDialog};

const SUMMARY_LABEL: &str = "Summary";
const SUMMARY_ACCESSIBLE_LABEL: &str = "Commit summary";
const DESCRIPTION_LABEL: &str = "Description";
const DESCRIPTION_PLACEHOLDER: &str = "Description";
const OPTIONS_LABEL: &str = "Configure commit options";

pub(crate) struct SquashMessageDialog {
    shell: DialogShell,
    request: SquashMessageRequest,
    summary: Entity<InputState>,
    description: Entity<TextareaState>,
    _subscriptions: [Subscription; 2],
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
        let subscriptions = [
            cx.subscribe(&summary, |this, _, event, cx| this.on_input(event, cx)),
            cx.subscribe(&description, |this, _, event, cx| this.on_input(event, cx)),
        ];
        Self {
            shell: DialogShell::new(popup, cx),
            request,
            summary,
            description,
            _subscriptions: subscriptions,
        }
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
        let plan = self
            .request
            .plan(self.request.commit_context(&summary, &description));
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

fn action_bar(tokens: &Tokens) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .flex_none()
        .p(tokens.spacing)
        .bg(tokens.box_background_color)
        .child(
            div()
                .id("squash-commit-options")
                .role(Role::Button)
                .aria_label(OPTIONS_LABEL)
                .flex()
                .items_center()
                .justify_center()
                .w(layout::ACTION_BUTTON_WIDTH)
                .h(layout::ACTION_BUTTON_HEIGHT)
                .opacity(form::DISABLED_OPACITY)
                .child(
                    icon(octicons::GEAR, layout::ACTION_ICON_HEIGHT)
                        .text_color(tokens.text_secondary_color),
                ),
        )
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
        let description = TextArea::new("squash-commit-description", &self.description)
            .label(DESCRIPTION_LABEL)
            .height(layout::DESCRIPTION_HEIGHT)
            .footer(action_bar(tokens));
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
                    .child(self.commit_button(can_submit, cx)),
            )
    }
}
