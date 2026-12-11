use std::sync::Arc;

use desktop_kit::{LinkButton, Theme};
use desktop_state::{
    CustomIntegration, FoundEditor, FoundShell, Integrations, SUGGESTED_EDITOR_NAME,
    SUGGESTED_EDITOR_URL,
};
use gpui_kit::{
    AppContext, Context, Div, Entity, ParentElement, Styled, Subscription, Window, div,
    prelude::FluentBuilder,
};

use super::{
    dialog::{Detection, Forms, PreferencesDialog},
    layout::{heading, tab_content},
};
use crate::dialogs::{CustomIntegrationEvent, CustomIntegrationForm};

const EDITOR_FORM_ID: &str = "custom-editor";
const SHELL_FORM_ID: &str = "custom-shell";

fn form(
    id: &'static str,
    custom: &CustomIntegration,
    window: &mut Window,
    cx: &mut Context<'_, PreferencesDialog>,
) -> Entity<CustomIntegrationForm> {
    let path = custom.path.to_string_lossy().into_owned();
    let arguments = custom.arguments.clone();
    cx.new(|cx| CustomIntegrationForm::new(id, &path, &arguments, window, cx))
}

pub(super) fn editor_form(
    custom: &CustomIntegration,
    window: &mut Window,
    cx: &mut Context<'_, PreferencesDialog>,
) -> Entity<CustomIntegrationForm> {
    form(EDITOR_FORM_ID, custom, window, cx)
}

pub(super) fn shell_form(
    custom: &CustomIntegration,
    window: &mut Window,
    cx: &mut Context<'_, PreferencesDialog>,
) -> Entity<CustomIntegrationForm> {
    form(SHELL_FORM_ID, custom, window, cx)
}

fn apply(custom: &mut CustomIntegration, event: &CustomIntegrationEvent) {
    match event {
        CustomIntegrationEvent::PathChanged(path) => custom.path.clone_from(path),
        CustomIntegrationEvent::ArgumentsChanged(arguments) => {
            custom.arguments.clone_from(arguments);
        }
    }
}

impl PreferencesDialog {
    pub(super) fn form_subscriptions(
        forms: &Forms,
        cx: &mut Context<'_, Self>,
    ) -> [Subscription; 2] {
        [
            cx.subscribe(
                &forms.editor,
                |this, _, event: &CustomIntegrationEvent, cx| {
                    apply(&mut this.editor.custom, event);
                    cx.notify();
                },
            ),
            cx.subscribe(
                &forms.shell,
                |this, _, event: &CustomIntegrationEvent, cx| {
                    apply(&mut this.terminal.custom, event);
                    cx.notify();
                },
            ),
        ]
    }

    pub(super) fn load_integrations(window: &mut Window, cx: &mut Context<'_, Self>) {
        let (editors, shells) = Integrations::global(cx).update(cx, |integrations, cx| {
            (
                integrations.detected_editors(cx),
                integrations.detected_shells(cx),
            )
        });
        cx.spawn_in(window, async move |this, cx| {
            let editors: Arc<[FoundEditor]> = editors.await;
            let shells: Arc<[FoundShell]> = shells.await;
            this.update(cx, |this, cx| {
                this.editor
                    .detect(editors.iter().map(|found| found.editor.clone()).collect());
                this.terminal
                    .detect(shells.iter().map(|found| found.shell).collect());
                this.detection = Detection::Done;
                this.refresh_integration_selects(cx);
            })
            .ok();
        })
        .detach();
    }

    fn refresh_integration_selects(&self, cx: &mut Context<'_, Self>) {
        let editor_options = self.editor.options().into_iter().map(Into::into).collect();
        let editor_index = self.editor.selected_index();
        self.controls.editor.update(cx, |select, cx| {
            select.set_options(editor_options, editor_index, cx);
        });
        let shell_options = self
            .terminal
            .options()
            .into_iter()
            .map(Into::into)
            .collect();
        let shell_index = self.terminal.selected_index();
        self.controls.shell.update(cx, |select, cx| {
            select.set_options(shell_options, shell_index, cx);
        });
    }

    pub(super) fn select_editor(&mut self, index: usize, _cx: &mut Context<'_, Self>) {
        self.editor.select_index(index);
    }

    pub(super) fn select_shell(&mut self, index: usize, _cx: &mut Context<'_, Self>) {
        self.terminal.select_index(index);
    }

    fn editor_hint(&self, cx: &Context<'_, Self>) -> Option<Div> {
        if self.detection == Detection::Pending || !self.editor.detected.is_empty() {
            return None;
        }
        let tokens = Theme::tokens(cx);
        let install = LinkButton::new(
            "install-suggested-editor",
            format!("Install {SUGGESTED_EDITOR_NAME}?"),
        )
        .uri(SUGGESTED_EDITOR_URL);
        Some(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap_x(tokens.spacing_third)
                .text_color(tokens.text_secondary_color)
                .child("No other editors found.")
                .child(install),
        )
    }

    pub(super) fn render_integrations(&self, cx: &Context<'_, Self>) -> Div {
        let tokens = Theme::tokens(cx);
        let is_detected = self.detection == Detection::Done;
        let editor = div()
            .flex()
            .flex_col()
            .gap(tokens.spacing)
            .mb(tokens.spacing_double)
            .child(heading("External editor", tokens).mb_0())
            .when(is_detected, |section| {
                section.child(self.controls.editor.clone())
            })
            .when(self.editor.is_custom(), |section| {
                section.child(self.forms.editor.clone())
            })
            .children(self.editor_hint(cx));
        let shell = div()
            .flex()
            .flex_col()
            .gap(tokens.spacing)
            .child(heading("Shell", tokens).mb_0())
            .when(is_detected, |section| {
                section.child(self.controls.shell.clone())
            })
            .when(self.terminal.is_custom(), |section| {
                section.child(self.forms.shell.clone())
            });
        tab_content(tokens).child(editor).child(shell)
    }
}
