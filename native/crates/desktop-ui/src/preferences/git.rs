use std::path::PathBuf;

use desktop_git::get_global_config_path;
use desktop_state::{
    AppState, GitPreferences, Services, StateError, author_name_problem, load_git_preferences,
    sanitized_ref_name,
};
use gpui_kit::{
    App, AppContext, Context, Entity, Subscription, Window,
    base::input::{InputEvent, InputState},
};

use super::dialog::PreferencesDialog;
use crate::integrations::open_in_external_editor;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum IdentityEditor {
    Collapsed,
    Expanded,
}

pub(super) struct GitDraft {
    pub(super) initial: Option<GitPreferences>,
    pub(super) name: Entity<InputState>,
    pub(super) email: Entity<InputState>,
    pub(super) default_branch: Entity<InputState>,
    pub(super) identity: IdentityEditor,
    pub(super) lock_file: Option<PathBuf>,
}

fn input(placeholder: &'static str, window: &mut Window, cx: &mut App) -> Entity<InputState> {
    cx.new(|cx| InputState::new(window, cx).placeholder(placeholder))
}

fn notify_on_change(
    input: &Entity<InputState>,
    cx: &mut Context<'_, PreferencesDialog>,
) -> Subscription {
    cx.subscribe(input, |_, _, event: &InputEvent, cx| {
        if matches!(event, InputEvent::Change) {
            cx.notify();
        }
    })
}

impl GitDraft {
    pub(super) fn new(
        window: &mut Window,
        cx: &mut Context<'_, PreferencesDialog>,
    ) -> (Self, Vec<Subscription>) {
        let name = input("", window, cx);
        let email = input("", window, cx);
        let default_branch = input("", window, cx);
        let subscriptions = vec![
            notify_on_change(&name, cx),
            notify_on_change(&email, cx),
            notify_on_change(&default_branch, cx),
        ];
        let draft = Self {
            initial: None,
            name,
            email,
            default_branch,
            identity: IdentityEditor::Collapsed,
            lock_file: None,
        };
        (draft, subscriptions)
    }

    pub(super) fn values(&self, cx: &App) -> GitPreferences {
        GitPreferences {
            name: self.name.read(cx).value().to_string(),
            email: self.email.read(cx).value().to_string(),
            default_branch: sanitized_ref_name(&self.default_branch.read(cx).value()),
        }
    }

    pub(super) fn change(&self, cx: &App) -> Option<(GitPreferences, GitPreferences)> {
        let initial = self.initial.clone()?;
        Some((initial, self.values(cx)))
    }

    pub(super) fn name_problem(&self, cx: &App) -> Option<&'static str> {
        author_name_problem(&self.name.read(cx).value())
    }

    pub(super) const fn is_loading(&self) -> bool {
        self.initial.is_none()
    }

    fn fill(&mut self, loaded: GitPreferences, window: &mut Window, cx: &mut App) {
        let values = [
            (&self.name, loaded.name.clone()),
            (&self.email, loaded.email.clone()),
            (&self.default_branch, loaded.default_branch.clone()),
        ];
        for (input, value) in values {
            input.update(cx, |input, cx| input.set_value(value, window, cx));
        }
        self.initial = Some(loaded);
    }
}

impl PreferencesDialog {
    pub(super) fn load_git(window: &mut Window, cx: &mut Context<'_, Self>) {
        let git = Services::get(cx).git;
        let loading = cx.background_spawn(async move { load_git_preferences(&git).await });
        cx.spawn_in(window, async move |this, cx| {
            let loaded = loading.await;
            this.update_in(cx, |this, window, cx| {
                this.git.fill(loaded, window, cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn toggle_identity(&mut self, cx: &mut Context<'_, Self>) {
        self.git.identity = match self.git.identity {
            IdentityEditor::Collapsed => IdentityEditor::Expanded,
            IdentityEditor::Expanded => IdentityEditor::Collapsed,
        };
        cx.notify();
    }

    pub(super) fn delete_lock_file(&mut self, cx: &mut Context<'_, Self>) {
        let Some(path) = self.git.lock_file.clone() else {
            return;
        };
        let removal = cx.background_spawn(async move {
            match std::fs::remove_file(&path) {
                Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
                Err(_) | Ok(()) => Ok(()),
            }
        });
        cx.spawn(async move |this, cx| {
            let result = removal.await;
            this.update(cx, |this, cx| {
                if let Err(error) = result {
                    AppState::global(cx).update(cx, |state, cx| {
                        state.report_error(StateError::Message(error.to_string()), cx);
                    });
                    return;
                }
                this.git.lock_file = None;
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn edit_global_config(cx: &mut Context<'_, Self>) {
        let git = Services::get(cx).git;
        let lookup = cx.background_spawn(async move { get_global_config_path(&git).await });
        cx.spawn(async move |_, cx| match lookup.await {
            Ok(path) => cx.update(|cx| open_in_external_editor(&path, cx)),
            Err(error) => log::error!("Could not open global Git config for editing: {error}"),
        })
        .detach();
    }
}
