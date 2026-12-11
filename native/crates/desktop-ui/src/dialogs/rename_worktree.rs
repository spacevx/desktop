use std::path::PathBuf;

use desktop_kit::{OkCancelButtonGroup, TextBox};
use desktop_state::{AppState, Popup, can_rename_worktree, renamed_worktree_path};
use gpui_kit::{
    AppContext, ClickEvent, Context, Entity, IntoElement, ParentElement, Render, Subscription,
    Task, Window, base::input::InputState,
};

use super::{DialogShell, PopupDialog, action, parts::enabled_when};

pub(crate) struct RenameWorktreeDialog {
    shell: DialogShell,
    path: PathBuf,
    current_name: String,
    name: Entity<InputState>,
    is_renaming: bool,
    renaming: Option<Task<()>>,
    _subscription: Subscription,
}

impl RenameWorktreeDialog {
    pub(crate) fn new(
        popup: Popup,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let current_name = path
            .file_name()
            .map_or_default(|name| name.to_string_lossy().into_owned());
        let initial = current_name.clone();
        let name = cx.new(|cx| InputState::new(window, cx).default_value(initial));
        Self {
            shell: DialogShell::new(popup, cx),
            _subscription: cx.observe(&name, |_, _, cx| cx.notify()),
            path,
            current_name,
            name,
            is_renaming: false,
            renaming: None,
        }
    }

    fn can_rename(&self, cx: &Context<'_, Self>) -> bool {
        !self.is_renaming && can_rename_worktree(&self.name.read(cx).value(), &self.path)
    }

    fn submit(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) {
        if !self.can_rename(cx) {
            return;
        }
        let new_path = renamed_worktree_path(&self.path, &self.name.read(cx).value());
        let path = self.path.clone();
        let moving =
            AppState::global(cx).update(cx, |state, cx| state.move_worktree(path, new_path, cx));
        self.is_renaming = true;
        cx.notify();
        self.renaming = Some(cx.spawn(async move |this, cx| {
            let is_moved = moving.await;
            this.update(cx, |this, cx| {
                this.is_renaming = false;
                cx.notify();
                if is_moved {
                    this.shell.dismiss(cx);
                }
            })
            .ok();
        }));
    }
}

impl PopupDialog for RenameWorktreeDialog {
    fn shell_mut(&mut self) -> &mut DialogShell {
        &mut self.shell
    }

    fn focus_default(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.name.update(cx, |name, cx| name.focus(window, cx));
    }
}

impl Render for RenameWorktreeDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let footer = OkCancelButtonGroup::new()
            .ok_text(format!("Rename {}", self.current_name))
            .ok_availability(enabled_when(self.can_rename(cx)))
            .on_ok(cx.listener(|this, _: &ClickEvent, window, cx| this.submit(window, cx)))
            .on_cancel(self.shell.cancellation());
        self.shell
            .dialog("rename-worktree", "Rename worktree")
            .on_submit(action(cx, Self::submit))
            .child(TextBox::new("rename-worktree-name", &self.name).label("Name"))
            .footer(footer)
    }
}
