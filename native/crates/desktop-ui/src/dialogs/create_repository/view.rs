use std::path::Path;

use desktop_kit::{
    Button, Checkbox, CheckboxValue, Dialog, LinkButton, OkCancelButtonGroup, TextBox, Theme,
    tokens::{Tokens, dialogs as metrics},
};
use desktop_state::{CreationDestination, ReadmeChoice, safe_directory_name};
use gpui_kit::{
    ClickEvent, Context, Div, IntoElement, ParentElement, Render, Styled, Window, div,
    prelude::FluentBuilder,
};

use super::CreateRepositoryDialog;
use crate::dialogs::{
    action,
    parts::{
        DescriptionKind, dialog_error, enabled_when, input_description, paragraph, reference, row,
        words,
    },
};

const SUBMODULE_DOCUMENTATION_URL: &str = "https://gh.io/git-submodules";
const DIRECTORY_NOT_WRITABLE: &str = "Directory could not be created at this path. You may not have permissions to create a directory here.";

fn shown(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn path_message(full_path: &Path, tokens: &Tokens) -> Div {
    paragraph(tokens)
        .mt(-tokens.spacing)
        .mb(tokens.spacing)
        .children(words("The repository will be created at"))
        .child(
            div()
                .flex()
                .flex_row()
                .items_end()
                .min_w_0()
                .child(reference(shown(full_path), tokens))
                .child("."),
        )
}

fn subfolder_warning(full_path: &Path, tokens: &Tokens) -> Div {
    let learn = LinkButton::new("create-repository-submodules", "Learn about submodules.")
        .uri(SUBMODULE_DOCUMENTATION_URL);
    let message = paragraph(tokens)
        .children(words("The directory"))
        .child(reference(shown(full_path), tokens))
        .children(words("appears to be a subfolder of Git repository."))
        .child(learn);
    input_description(DescriptionKind::Warning, tokens, message)
}

impl CreateRepositoryDialog {
    fn sanitized_name_warning(&self, tokens: &Tokens, cx: &Context<'_, Self>) -> Option<Div> {
        let name = self.name.read(cx).value();
        let safe_name = safe_directory_name(&name);
        (safe_name != name.as_ref()).then(|| {
            let message = format!("Will be created as {safe_name}");
            input_description(DescriptionKind::Warning, tokens, message)
        })
    }

    fn repository_error(full_path: &Path, tokens: &Tokens, cx: &Context<'_, Self>) -> Div {
        let add = LinkButton::new("create-repository-add", "add this repository")
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.add_instead(window, cx)));
        let message = paragraph(tokens)
            .children(words("The directory"))
            .child(reference(shown(full_path), tokens))
            .children(words("appears to be a Git repository. Would you like to"))
            .child(add)
            .children(words("instead?"));
        input_description(DescriptionKind::Error, tokens, message)
    }

    fn destination_message(
        &self,
        full_path: Option<&Path>,
        tokens: &Tokens,
        cx: &Context<'_, Self>,
    ) -> Option<Div> {
        let full_path = full_path?;
        match self.destination {
            CreationDestination::Free => None,
            CreationDestination::Repository => Some(Self::repository_error(full_path, tokens, cx)),
            CreationDestination::SubfolderOfRepository => {
                Some(subfolder_warning(full_path, tokens))
            }
        }
    }

    fn location_fields(&self, tokens: &Tokens, cx: &Context<'_, Self>) -> Div {
        let choose = Button::new("create-repository-choose", "Choose…")
            .on_click(cx.listener(|_, _: &ClickEvent, window, cx| Self::choose(window, cx)));
        div()
            .flex()
            .flex_col()
            .children(self.sanitized_name_warning(tokens, cx))
            .child(
                row(tokens)
                    .child(TextBox::new("create-repository-path", &self.path).label("Local path"))
                    .child(choose),
            )
    }

    fn readme_checkbox(&self, cx: &Context<'_, Self>) -> Checkbox {
        let dialog = cx.weak_entity();
        let value = match self.readme {
            ReadmeChoice::Create => CheckboxValue::On,
            ReadmeChoice::Skip => CheckboxValue::Off,
        };
        Checkbox::new(
            "create-repository-readme",
            "Initialize this repository with a README",
        )
        .value(value)
        .on_change(move |value, _window, cx| {
            dialog
                .update(cx, |this, cx| this.set_readme(value, cx))
                .ok();
        })
    }

    fn footer(&self, full_path: Option<&Path>, tokens: &Tokens, cx: &Context<'_, Self>) -> Div {
        let is_repository = self.destination == CreationDestination::Repository;
        let message = full_path
            .filter(|_| !is_repository)
            .map(|full_path| path_message(full_path, tokens));
        let buttons = OkCancelButtonGroup::new()
            .ok_text("Create repository")
            .ok_availability(enabled_when(self.can_create(cx)))
            .on_ok(cx.listener(|this, _: &ClickEvent, window, cx| this.submit(window, cx)))
            .on_cancel(self.shell.cancellation());
        div().flex().flex_col().children(message).child(buttons)
    }

    fn content(&self, dialog: Dialog, full_path: Option<&Path>, cx: &Context<'_, Self>) -> Dialog {
        let tokens = Theme::tokens(cx);
        dialog
            .child(
                row(tokens).child(TextBox::new("create-repository-name", &self.name).label("Name")),
            )
            .child(self.location_fields(tokens, cx))
            .child(
                row(tokens).child(
                    TextBox::new("create-repository-description", &self.description)
                        .label("Description"),
                ),
            )
            .children(self.destination_message(full_path, tokens, cx))
            .child(row(tokens).child(self.readme_checkbox(cx)))
            .child(row(tokens).child(self.git_ignore.clone()))
            .child(row(tokens).child(self.license.clone()))
    }
}

impl Render for CreateRepositoryDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let full_path = self.full_path(cx);
        let dialog = self
            .shell
            .dialog("create-repository", "Create a new repository")
            .width(metrics::CREATE_REPOSITORY_WIDTH)
            .on_submit(action(cx, Self::submit))
            .when(!self.is_directory_writable, |dialog| {
                dialog.banner(dialog_error(DIRECTORY_NOT_WRITABLE, tokens))
            })
            .footer(self.footer(full_path.as_deref(), tokens, cx));
        self.content(dialog, full_path.as_deref(), cx)
    }
}
