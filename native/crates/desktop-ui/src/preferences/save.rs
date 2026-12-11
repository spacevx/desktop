use desktop_state::{
    AppState, Confirmation, GitPreferencesError, IntegrationChoice, IntegrationSource,
    Integrations, PreferencesTab, Services, Settings, Shell, StateError,
    is_valid_custom_integration, save_git_preferences,
};
use gpui_kit::{App, AppContext, Context, Window};

use super::dialog::{PreferencesDialog, PromptDraft};

const CONFIRMATIONS: [Confirmation; 6] = [
    Confirmation::DiscardChanges,
    Confirmation::DiscardChangesPermanently,
    Confirmation::DiscardStash,
    Confirmation::CheckoutCommit,
    Confirmation::ForcePush,
    Confirmation::UndoCommit,
];

fn source(choice_is_custom: bool, is_valid: bool) -> IntegrationSource {
    if choice_is_custom && is_valid {
        IntegrationSource::Custom
    } else {
        IntegrationSource::Detected
    }
}

fn apply_integrations(
    editor: IntegrationChoice<String>,
    terminal: IntegrationChoice<Shell>,
    cx: &mut App,
) {
    let is_valid_editor = is_valid_custom_integration(&editor.custom);
    let is_valid_shell = is_valid_custom_integration(&terminal.custom);
    Integrations::global(cx).update(cx, |integrations, cx| {
        let current = integrations.preferences().clone();
        let editor_source = source(editor.is_custom(), is_valid_editor);
        if current.editor_source != editor_source {
            integrations.set_editor_source(editor_source, cx);
        }
        if is_valid_editor && current.custom_editor.as_ref() != Some(&editor.custom) {
            integrations.set_custom_editor(editor.custom, cx);
        }
        let shell_source = source(terminal.is_custom(), is_valid_shell);
        if current.shell_source != shell_source {
            integrations.set_shell_source(shell_source, cx);
        }
        if is_valid_shell && current.custom_shell.as_ref() != Some(&terminal.custom) {
            integrations.set_custom_shell(terminal.custom, cx);
        }
        if let Some(name) = editor.selected
            && integrations.selected_editor() != Some(name.as_str())
        {
            integrations.set_selected_editor(name, cx);
        }
        if let Some(shell) = terminal.selected
            && current.shell != shell
        {
            integrations.set_shell(shell, cx);
        }
    });
}

fn apply_prompts(prompts: PromptDraft, cx: &mut App) {
    AppState::global(cx).update(cx, |state, cx| {
        for confirmation in CONFIRMATIONS {
            let is_asking = prompts.confirmations.is_asking(confirmation);
            state.set_confirmation(confirmation, is_asking, cx);
        }
        state.set_filtered_commit_confirmation(prompts.filtered_commit, cx);
        if state.is_confirming_worktree_removal() != prompts.is_confirming_worktree_removal {
            state.set_confirm_worktree_removal(prompts.is_confirming_worktree_removal, cx);
        }
    });
}

impl PreferencesDialog {
    pub(super) fn save(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.git.name_problem(cx).is_some() {
            return;
        }
        let change = self.git.change(cx);
        let git = Services::get(cx).git;
        let saving = cx.background_spawn(async move {
            match change {
                Some((initial, next)) => save_git_preferences(&git, &initial, &next).await,
                None => Ok(()),
            }
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = saving.await;
            this.update(cx, |this, cx| this.finish_save(result, cx))
                .ok();
        })
        .detach();
    }

    fn finish_save(&mut self, result: Result<(), GitPreferencesError>, cx: &mut Context<'_, Self>) {
        match result {
            Ok(()) => {}
            Err(GitPreferencesError::LockFileExists(path)) => {
                self.git.lock_file = Some(path);
                self.tab = PreferencesTab::Git;
                cx.notify();
                return;
            }
            Err(GitPreferencesError::Failed(message)) => {
                self.shell.dismiss(cx);
                AppState::global(cx).update(cx, |state, cx| {
                    state.report_error(StateError::Message(message), cx);
                });
                return;
            }
        }
        let draft = self.draft;
        Settings::global(cx).update(cx, |settings, cx| settings.save(draft, cx));
        apply_prompts(self.prompts, cx);
        apply_integrations(self.editor.clone(), self.terminal.clone(), cx);
        self.shell.dismiss(cx);
    }

    pub(super) fn cancel(&mut self, cx: &mut Context<'_, Self>) {
        self.draft.appearance.theme = self.initial.appearance.theme;
        self.draft.appearance.tab_size = self.initial.appearance.tab_size;
        self.preview_appearance(cx);
        self.shell.dismiss(cx);
    }
}
