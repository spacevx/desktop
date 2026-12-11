use std::path::PathBuf;

use desktop_kit::{DialogKind, OkCancelButtonGroup};
use desktop_state::{GitWarning, INSTALL_GIT_URL, Integrations, Popup};
use gpui_kit::{ClickEvent, Context, FocusHandle, IntoElement, ParentElement, Render, Window, div};

use super::{DialogShell, PopupDialog, action};

const MISSING_GIT: &str = "We were unable to locate Git on your system. This means you won't be able to execute any Git commands in the command prompt.";
const RESOURCES: &str = "To help you get Git installed and configured for your operating system, we have some external resources available.";

pub(crate) struct InstallGitDialog {
    shell: DialogShell,
    path: PathBuf,
    ok_focus: FocusHandle,
}

impl InstallGitDialog {
    pub(crate) fn new(popup: Popup, path: PathBuf, cx: &mut Context<'_, Self>) -> Self {
        Self {
            shell: DialogShell::new(popup, cx),
            path,
            ok_focus: cx.focus_handle(),
        }
    }

    fn open_without_git(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) {
        let path = self.path.clone();
        Integrations::global(cx).update(cx, |integrations, cx| {
            integrations.open_in_shell(path, GitWarning::Ignore, cx);
        });
        self.shell.dismiss(cx);
    }
}

impl PopupDialog for InstallGitDialog {
    fn shell_mut(&mut self) -> &mut DialogShell {
        &mut self.shell
    }

    fn focus_default(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.ok_focus.focus(window, cx);
    }
}

impl Render for InstallGitDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let footer = OkCancelButtonGroup::new()
            .ok_text("Open without Git")
            .cancel_text("Install Git")
            .default_focus(&self.ok_focus)
            .on_ok(cx.listener(|this, _: &ClickEvent, window, cx| {
                this.open_without_git(window, cx);
            }))
            .on_cancel(cx.listener(|_, _: &ClickEvent, _, cx| cx.open_url(INSTALL_GIT_URL)));
        self.shell
            .dialog("install-git", "Unable to locate Git")
            .kind(DialogKind::Warning)
            .on_submit(action(cx, Self::open_without_git))
            .child(div().child(MISSING_GIT))
            .child(div().child(RESOURCES))
            .footer(footer)
    }
}
