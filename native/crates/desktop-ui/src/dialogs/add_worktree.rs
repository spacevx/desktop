mod view;

use std::path::PathBuf;

use desktop_kit::{
    AutocompletingTextBox, icons::octicons, tokens::recent::ADD_WORKTREE_AUTOCOMPLETION_WIDTH,
};
use desktop_models::Branch;
use desktop_state::{
    AppState, Popup, Services, add_worktree_options, default_directory, effective_branch_name,
    repository_full_path, sanitized_ref_name,
};
use gpui_kit::{
    App, AppContext, Context, Entity, SharedString, Subscription, Task, Window,
    base::input::{InputEvent, InputState},
};

use super::{DialogShell, PopupDialog, parts::choose_directory};

const NAME_PLACEHOLDER: &str = "worktree name";
const PATH_PLACEHOLDER: &str = "worktree path";
const BRANCH_LABEL: &str = "Branch name";

pub(crate) struct AddWorktreeDialog {
    shell: DialogShell,
    name: Entity<InputState>,
    path: Entity<InputState>,
    branch: Entity<InputState>,
    branch_box: Entity<AutocompletingTextBox>,
    is_creating: bool,
    creation: Option<Task<()>>,
    _subscriptions: [Subscription; 3],
}

fn text_input(
    placeholder: String,
    value: String,
    window: &mut Window,
    cx: &mut Context<'_, AddWorktreeDialog>,
) -> Entity<InputState> {
    cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder(placeholder)
            .default_value(value)
    })
}

fn branch_autocompletion(
    branch: &Entity<InputState>,
    window: &mut Window,
    cx: &mut Context<'_, AddWorktreeDialog>,
) -> Entity<AutocompletingTextBox> {
    let candidates: Vec<SharedString> = AddWorktreeDialog::branches(cx)
        .iter()
        .map(|branch| SharedString::from(branch.name.as_str().to_owned()))
        .collect();
    cx.new(|cx| {
        let mut text_box = AutocompletingTextBox::new(BRANCH_LABEL, branch.clone(), window, cx)
            .symbol(octicons::GIT_BRANCH)
            .popup_width(ADD_WORKTREE_AUTOCOMPLETION_WIDTH);
        text_box.set_candidates(candidates, cx);
        text_box
    })
}

fn initial_directory(cx: &Context<'_, AddWorktreeDialog>) -> String {
    default_directory(&Services::get(cx).storage)
        .unwrap_or_else(|error| {
            log::error!("cannot read the default worktree directory: {error}");
            PathBuf::new()
        })
        .to_string_lossy()
        .into_owned()
}

impl AddWorktreeDialog {
    pub(crate) fn new(
        popup: Popup,
        initial_branch_name: Option<&str>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let initial = initial_branch_name.unwrap_or_default().to_owned();
        let directory = initial_directory(cx);
        let name = text_input(NAME_PLACEHOLDER.to_owned(), initial.clone(), window, cx);
        let path = text_input(PATH_PLACEHOLDER.to_owned(), directory, window, cx);
        let branch = text_input(sanitized_ref_name(&initial), initial, window, cx);
        let branch_box = branch_autocompletion(&branch, window, cx);
        let subscriptions = [
            cx.subscribe_in(&name, window, Self::name_event),
            cx.observe(&path, |_, _, cx| cx.notify()),
            cx.observe(&branch, |_, _, cx| cx.notify()),
        ];
        Self {
            shell: DialogShell::new(popup, cx),
            name,
            path,
            branch,
            branch_box,
            is_creating: false,
            creation: None,
            _subscriptions: subscriptions,
        }
    }

    fn name_event(
        &mut self,
        _input: &Entity<InputState>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        match event {
            InputEvent::Change => {
                let placeholder = sanitized_ref_name(&self.name.read(cx).value());
                self.branch.update(cx, |branch, cx| {
                    branch.set_placeholder(placeholder, window, cx);
                });
                cx.notify();
            }
            InputEvent::PressEnter { .. } | InputEvent::Focus | InputEvent::Blur => {}
        }
    }

    fn full_path(&self, cx: &Context<'_, Self>) -> Option<PathBuf> {
        repository_full_path(&self.path.read(cx).value(), &self.name.read(cx).value())
    }

    fn sanitized_branch(&self, cx: &Context<'_, Self>) -> String {
        sanitized_ref_name(&self.branch.read(cx).value())
    }

    fn effective_branch(&self, cx: &Context<'_, Self>) -> String {
        effective_branch_name(&self.sanitized_branch(cx), &self.name.read(cx).value())
    }

    fn branches(cx: &App) -> Vec<Branch> {
        AppState::global(cx)
            .read(cx)
            .selected_repository()
            .map_or_else(Vec::new, |state| state.read(cx).branches().to_vec())
    }

    fn can_create(&self, cx: &Context<'_, Self>) -> bool {
        self.full_path(cx).is_some() && !self.is_creating && !self.effective_branch(cx).is_empty()
    }

    fn submit(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) {
        if !self.can_create(cx) {
            return;
        }
        let Some(path) = self.full_path(cx) else {
            return;
        };
        let options = add_worktree_options(&self.effective_branch(cx), &Self::branches(cx));
        let creating =
            AppState::global(cx).update(cx, |state, cx| state.add_worktree(path, options, cx));
        self.is_creating = true;
        cx.notify();
        self.creation = Some(cx.spawn(async move |this, cx| {
            let is_created = creating.await;
            this.update(cx, |this, cx| {
                this.is_creating = false;
                cx.notify();
                if is_created {
                    this.shell.dismiss(cx);
                }
            })
            .ok();
        }));
    }

    fn choose(window: &mut Window, cx: &mut Context<'_, Self>) {
        let chosen = choose_directory(cx);
        cx.spawn_in(window, async move |this, cx| {
            let Some(directory) = chosen.await else {
                return;
            };
            this.update_in(cx, |this, window, cx| {
                let shown = directory.to_string_lossy().into_owned();
                this.path
                    .update(cx, |input, cx| input.set_value(shown, window, cx));
            })
            .ok();
        })
        .detach();
    }
}

impl PopupDialog for AddWorktreeDialog {
    fn shell_mut(&mut self) -> &mut DialogShell {
        &mut self.shell
    }

    fn focus_default(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.name.update(cx, |name, cx| name.focus(window, cx));
    }
}
