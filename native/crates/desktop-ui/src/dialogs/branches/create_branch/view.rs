use desktop_kit::{
    LinkButton, OkCancelButtonGroup, SegmentedItem, Theme, VerticalSegmentedControl,
    tokens::{Tokens, branches as metrics},
};
use desktop_models::StartPoint;
use desktop_state::{BranchBase, can_create_branch};
use gpui_kit::{
    ClickEvent, Context, Div, IntoElement, ParentElement, Render, SharedString, Styled, Window, div,
};

use super::{CreateBranchDialog, CreateBranchPurpose, Progress};
use crate::dialogs::{
    action,
    branches::ref_name::{error_row, ref_name_box, warning_row},
    parts::{enabled_when, paragraph, reference, words},
};

const DEFAULT_BRANCH_HELP_URL: &str =
    "https://help.github.com/articles/setting-the-default-branch/";
const DEFAULT_DESCRIPTION: &str = "The default branch in your repository. Pick this to start on something new that's not dependent on your current branch.";
const CURRENT_DESCRIPTION: &str =
    "The currently checked out branch. Pick this if you need to build on work done on this branch.";
const DETACHED_TEXT: &str = "You do not currently have any branch checked out (your HEAD reference is detached). As such your new branch will be based on your currently checked out commit";
const UNBORN_TEXT: &str = "Your current branch is unborn (does not contain any commits). Creating a new branch will rename the current branch.";

fn sentence(text: String) -> Div {
    div().w_full().child(SharedString::from(text))
}

fn current_branch_text(name: String, is_default: bool, tokens: &Tokens) -> Div {
    let text = paragraph(tokens)
        .children(words(
            "Your new branch will be based on your currently checked out branch",
        ))
        .child(
            div()
                .flex()
                .flex_row()
                .child("(")
                .child(reference(name.clone(), tokens))
                .child(")."),
        );
    if !is_default {
        return text;
    }
    let link = LinkButton::new("create-branch-default-help", "default branch")
        .uri(DEFAULT_BRANCH_HELP_URL);
    text.child(reference(name, tokens))
        .children(words("is the"))
        .child(link)
        .children(words("for your repository."))
}

impl CreateBranchDialog {
    fn base_selection(&self, base: BranchBase, tokens: &Tokens, cx: &Context<'_, Self>) -> Div {
        match base {
            BranchBase::TargetCommit { summary, short_sha } => sentence(format!(
                "Your new branch will be based on the commit '{summary}' ({short_sha}) from your repository."
            )),
            BranchBase::Detached { short_sha } => {
                sentence(format!("{DETACHED_TEXT} ({short_sha})."))
            }
            BranchBase::Unborn => sentence(UNBORN_TEXT.to_owned()),
            BranchBase::Current { name, is_default } => {
                current_branch_text(name, is_default, tokens)
            }
            BranchBase::Choice {
                default_name,
                current_name,
            } => div()
                .w_full()
                .child(self.start_point_choice(default_name, current_name, cx)),
        }
    }

    fn start_point_choice(
        &self,
        default_name: String,
        current_name: String,
        cx: &Context<'_, Self>,
    ) -> VerticalSegmentedControl {
        let items = vec![
            SegmentedItem {
                title: default_name.into(),
                description: DEFAULT_DESCRIPTION.into(),
            },
            SegmentedItem {
                title: current_name.into(),
                description: CURRENT_DESCRIPTION.into(),
            },
        ];
        let selected = match self.start_point {
            StartPoint::CurrentBranch => 1,
            StartPoint::DefaultBranch | StartPoint::Head | StartPoint::UpstreamDefaultBranch => 0,
        };
        let dialog = cx.weak_entity();
        VerticalSegmentedControl::new("create-branch-base", "Create branch based on…", items)
            .selected(selected)
            .on_select(move |index, _window, cx| {
                let start_point = if index == 0 {
                    StartPoint::DefaultBranch
                } else {
                    StartPoint::CurrentBranch
                };
                dialog
                    .update(cx, |this, cx| this.choose_start_point(start_point, cx))
                    .ok();
            })
    }

    fn remote_warning(name: String, tokens: &Tokens) -> Div {
        let message = paragraph(tokens)
            .children(words("A branch named"))
            .child(reference(name, tokens))
            .children(words("already exists on the remote."));
        warning_row(message, tokens)
    }
}

impl Render for CreateBranchDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let validation = self.validation(cx);
        let is_idle = self.progress == Progress::Editing;
        let can_create =
            is_idle && can_create_branch(&validation.name, validation.error.as_deref());
        let (title, ok_text) = match self.purpose {
            CreateBranchPurpose::Branch => ("Create a branch", "Create branch"),
            CreateBranchPurpose::CherryPick => {
                ("Cherry-pick to new branch", "Create branch and cherry-pick")
            }
        };
        let footer = OkCancelButtonGroup::new()
            .ok_text(ok_text)
            .ok_availability(enabled_when(can_create))
            .cancel_availability(enabled_when(is_idle))
            .on_ok(cx.listener(|this, _: &ClickEvent, window, cx| this.create(window, cx)))
            .on_cancel(cx.listener(|this, _: &ClickEvent, window, cx| this.dismiss(window, cx)));
        let remote_warning = (validation.error.is_none() && validation.has_remote_namesake)
            .then(|| Self::remote_warning(validation.name.clone(), tokens));
        let base = self
            .base(cx)
            .map(|base| self.base_selection(base, tokens, cx));
        self.shell
            .dialog("create-branch", title)
            .width(metrics::CREATE_BRANCH_DIALOG_WIDTH)
            .on_submit(action(cx, Self::create))
            .on_dismissed(action(cx, Self::dismiss))
            .child(ref_name_box("create-branch-name", &self.name, tokens, cx))
            .children(validation.error.map(|error| error_row(error, tokens)))
            .children(remote_warning)
            .children(base)
            .footer(footer)
    }
}
