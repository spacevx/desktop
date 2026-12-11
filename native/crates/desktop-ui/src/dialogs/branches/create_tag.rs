use std::collections::BTreeMap;

use desktop_kit::{
    OkCancelButtonGroup, Theme,
    tokens::{Tokens, branches as metrics},
};
use desktop_models::CommitSha;
use desktop_state::{MAXIMUM_TAG_NAME_LENGTH, Popup, TagNameProblem, tag_name_problem};
use gpui_kit::{
    ClickEvent, Context, Div, Entity, IntoElement, ParentElement, Render, Task, Window,
    base::input::InputState,
};

use super::{
    ref_name::{ref_name_box, ref_name_input, sanitized_value},
    selected_repository,
};
use crate::dialogs::{
    DialogShell, PopupDialog, action,
    discard_changes::{Progress, dismissal_while},
    parts::{dialog_error, dialog_error_content, enabled_when, paragraph, reference, words},
};

pub(crate) struct CreateTagDialog {
    shell: DialogShell,
    target: CommitSha,
    name: Entity<InputState>,
    local_tags: Option<BTreeMap<String, CommitSha>>,
    progress: Progress,
    background: Option<Task<()>>,
}

fn problem_banner(problem: TagNameProblem, tokens: &Tokens) -> Div {
    match problem {
        TagNameProblem::TooLong => dialog_error(
            format!("The tag name cannot be longer than {MAXIMUM_TAG_NAME_LENGTH} characters"),
            tokens,
        ),
        TagNameProblem::AlreadyExists(name) => {
            let message = paragraph(tokens)
                .children(words("A tag named"))
                .child(reference(name, tokens))
                .children(words("already exists"));
            dialog_error_content(message, tokens)
        }
    }
}

impl CreateTagDialog {
    pub(crate) fn new(
        popup: Popup,
        target: CommitSha,
        initial_name: &str,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let name = ref_name_input(initial_name, window, cx);
        cx.observe(&name, |_, _, cx| cx.notify()).detach();
        let loading = selected_repository(cx).map(|repository| {
            let task = repository.update(cx, |repository, cx| repository.load_local_tags(cx));
            cx.spawn(async move |this, cx| {
                let tags = task.await;
                this.update(cx, |this, cx| {
                    this.local_tags = tags;
                    cx.notify();
                })
                .ok();
            })
        });
        Self {
            shell: DialogShell::new(popup, cx),
            target,
            name,
            local_tags: None,
            progress: Progress::Idle,
            background: loading,
        }
    }

    fn problem(&self, name: &str) -> Option<TagNameProblem> {
        tag_name_problem(name, self.local_tags.as_ref())
    }

    fn create(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) {
        let name = sanitized_value(&self.name, cx);
        let is_ready =
            self.progress == Progress::Idle && !name.is_empty() && self.problem(&name).is_none();
        let Some(repository) = selected_repository(cx).filter(|_| is_ready) else {
            return;
        };
        let target = self.target.clone();
        let task = repository.update(cx, |repository, cx| repository.create_tag(name, target, cx));
        self.progress = Progress::Running;
        cx.notify();
        self.background = Some(cx.spawn(async move |this, cx| {
            task.await;
            this.update(cx, |this, cx| this.shell.dismiss(cx)).ok();
        }));
    }
}

impl PopupDialog for CreateTagDialog {
    fn shell_mut(&mut self) -> &mut DialogShell {
        &mut self.shell
    }

    fn focus_default(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.name.update(cx, |name, cx| name.focus(window, cx));
    }
}

impl Render for CreateTagDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let name = sanitized_value(&self.name, cx);
        let problem = self.problem(&name);
        let is_idle = self.progress == Progress::Idle;
        let can_create = is_idle && problem.is_none() && !name.is_empty();
        let footer = OkCancelButtonGroup::new()
            .ok_text("Create tag")
            .ok_availability(enabled_when(can_create))
            .cancel_availability(enabled_when(is_idle))
            .on_ok(cx.listener(|this, _: &ClickEvent, window, cx| this.create(window, cx)))
            .on_cancel(self.shell.cancellation());
        let dialog = self
            .shell
            .dialog("create-tag", "Create a tag")
            .width(metrics::CREATE_TAG_DIALOG_WIDTH)
            .dismissal(dismissal_while(self.progress))
            .on_submit(action(cx, Self::create))
            .child(ref_name_box("create-tag-name", &self.name, tokens, cx))
            .footer(footer);
        match problem {
            Some(problem) => dialog.banner(problem_banner(problem, tokens)),
            None => dialog,
        }
    }
}
