use std::path::Path;

use desktop_kit::{
    Button, OkCancelButtonGroup, TextBox, Theme,
    tokens::{Tokens, worktrees as metrics},
};
use desktop_models::BranchKind;
use desktop_state::{existing_branch, safe_directory_name};
use gpui_kit::{
    ClickEvent, Context, Div, IntoElement, ParentElement, Render, SharedString, Styled, Window, div,
};

use super::AddWorktreeDialog;
use crate::dialogs::{
    action,
    parts::{DescriptionKind, enabled_when, input_description, paragraph, reference, row, words},
};

fn sentence(lead: &'static str, name: impl Into<SharedString>, tokens: &Tokens) -> Div {
    paragraph(tokens).children(words(lead)).child(
        div()
            .flex()
            .flex_row()
            .items_end()
            .min_w_0()
            .child(reference(name, tokens))
            .child("."),
    )
}

fn path_message(full_path: &Path, tokens: &Tokens) -> Div {
    sentence(
        "Worktree will be created at",
        full_path.to_string_lossy().into_owned(),
        tokens,
    )
    .mt(-tokens.spacing)
    .mb(tokens.spacing)
}

impl AddWorktreeDialog {
    fn sanitized_name_warning(&self, tokens: &Tokens, cx: &Context<'_, Self>) -> Option<Div> {
        let name = self.name.read(cx).value();
        let safe_name = safe_directory_name(&name);
        (safe_name != name.as_ref()).then(|| {
            let message = format!("Will be created as {safe_name}");
            input_description(DescriptionKind::Warning, tokens, message)
        })
    }

    fn branch_name_warning(&self, tokens: &Tokens, cx: &Context<'_, Self>) -> Option<Div> {
        let proposed = self.branch.read(cx).value();
        let sanitized = self.sanitized_branch(cx);
        if sanitized == proposed.as_ref() {
            return None;
        }
        if sanitized.is_empty() {
            let message = paragraph(tokens)
                .child(reference(proposed, tokens))
                .children(words("is not a valid name."));
            return Some(input_description(DescriptionKind::Error, tokens, message));
        }
        let message = sentence("Will be created as", sanitized, tokens);
        Some(input_description(DescriptionKind::Warning, tokens, message))
    }

    fn branch_status(&self, tokens: &Tokens, cx: &Context<'_, Self>) -> Option<Div> {
        let effective = self.effective_branch(cx);
        let branches = Self::branches(cx);
        let branch = existing_branch(&effective, &branches)?;
        let lead = match branch.kind {
            BranchKind::Remote => "Will check out remote branch",
            BranchKind::Local => "Will check out existing branch",
        };
        Some(
            sentence(lead, effective, tokens)
                .mt(tokens.spacing_third)
                .text_size(tokens.font_size_sm)
                .text_color(tokens.text_secondary_color),
        )
    }

    fn location_fields(&self, tokens: &Tokens, cx: &Context<'_, Self>) -> Div {
        let choose = Button::new("add-worktree-choose", "Choose…")
            .on_click(cx.listener(|_, _: &ClickEvent, window, cx| Self::choose(window, cx)));
        div()
            .flex()
            .flex_col()
            .gap(tokens.spacing)
            .child(
                row(tokens)
                    .child(TextBox::new("add-worktree-name", &self.name).label("Worktree name")),
            )
            .children(self.sanitized_name_warning(tokens, cx))
            .child(
                row(tokens)
                    .child(TextBox::new("add-worktree-path", &self.path).label("Local path"))
                    .child(choose),
            )
    }

    fn branch_fields(&self, tokens: &Tokens, cx: &Context<'_, Self>) -> Div {
        div()
            .flex()
            .flex_col()
            .child(
                row(tokens)
                    .child(TextBox::new("add-worktree-branch", &self.branch).label("Branch name")),
            )
            .children(self.branch_name_warning(tokens, cx))
            .children(self.branch_status(tokens, cx))
    }

    fn footer(&self, tokens: &Tokens, cx: &Context<'_, Self>) -> Div {
        let message = self
            .full_path(cx)
            .map(|full_path| path_message(&full_path, tokens));
        let buttons = OkCancelButtonGroup::new()
            .ok_text("Create worktree")
            .ok_availability(enabled_when(self.can_create(cx)))
            .on_ok(cx.listener(|this, _: &ClickEvent, window, cx| this.submit(window, cx)))
            .on_cancel(self.shell.cancellation());
        div().flex().flex_col().children(message).child(buttons)
    }
}

impl Render for AddWorktreeDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        self.shell
            .dialog("add-worktree", "Add worktree")
            .width(metrics::ADD_WORKTREE_DIALOG_WIDTH)
            .on_submit(action(cx, Self::submit))
            .child(self.location_fields(tokens, cx))
            .child(self.branch_fields(tokens, cx))
            .footer(self.footer(tokens, cx))
    }
}
