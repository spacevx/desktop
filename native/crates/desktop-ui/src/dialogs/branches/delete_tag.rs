use desktop_kit::{DialogKind, OkAction, OkCancelButtonGroup, Theme};
use desktop_state::Popup;
use gpui_kit::{
    ClickEvent, Context, FocusHandle, IntoElement, ParentElement, Render, Styled, Task, Window, div,
};

use super::selected_repository;
use crate::dialogs::{
    DialogShell, PopupDialog, action,
    discard_changes::{Progress, dismissal_while},
    parts::{enabled_when, paragraph, reference, words},
};

pub(crate) struct DeleteTagDialog {
    shell: DialogShell,
    name: String,
    progress: Progress,
    cancel_focus: FocusHandle,
    deleting: Option<Task<()>>,
}

impl DeleteTagDialog {
    pub(crate) fn new(popup: Popup, name: String, cx: &mut Context<'_, Self>) -> Self {
        Self {
            shell: DialogShell::new(popup, cx),
            name,
            progress: Progress::Idle,
            cancel_focus: cx.focus_handle(),
            deleting: None,
        }
    }

    fn delete(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(repository) = selected_repository(cx).filter(|_| self.progress == Progress::Idle)
        else {
            return;
        };
        let name = self.name.clone();
        let task = repository.update(cx, |repository, cx| repository.delete_tag(name, cx));
        self.progress = Progress::Running;
        cx.notify();
        self.deleting = Some(cx.spawn(async move |this, cx| {
            task.await;
            this.update(cx, |this, cx| this.shell.dismiss(cx)).ok();
        }));
    }
}

impl PopupDialog for DeleteTagDialog {
    fn shell_mut(&mut self) -> &mut DialogShell {
        &mut self.shell
    }

    fn focus_default(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.cancel_focus.focus(window, cx);
    }
}

impl Render for DeleteTagDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let availability = enabled_when(self.progress == Progress::Idle);
        let footer = OkCancelButtonGroup::new()
            .action(OkAction::Destructive)
            .ok_text("Delete")
            .ok_availability(availability)
            .cancel_availability(availability)
            .default_focus(&self.cancel_focus)
            .on_ok(cx.listener(|this, _: &ClickEvent, window, cx| this.delete(window, cx)))
            .on_cancel(self.shell.cancellation());
        let question = paragraph(tokens)
            .children(words("Are you sure you want to delete the tag"))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .child(reference(self.name.clone(), tokens))
                    .child("?"),
            );
        self.shell
            .dialog("delete-tag", "Delete tag")
            .kind(DialogKind::Warning)
            .dismissal(dismissal_while(self.progress))
            .on_submit(action(cx, Self::delete))
            .child(question)
            .footer(footer)
    }
}
