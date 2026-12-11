use desktop_state::{
    AppState, Confirmations, FilteredCommitConfirmation, GitTab, IntegrationChoice, Integrations,
    Popup, Preferences, PreferencesTab, Settings, Shell,
};
use gpui_kit::{AppContext, Context, Entity, Subscription, Window};

use super::{
    controls::{Controls, SelectLabel, format_selects, format_subscriptions, on_change, select},
    git::GitDraft,
    integrations::{editor_form, shell_form},
};
use crate::{
    accounts::AccountsSettings,
    dialogs::{CustomIntegrationForm, DialogShell, PopupDialog},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum OpenSsh {
    Unknown,
    Available,
    Unavailable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Detection {
    Pending,
    Done,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct PromptDraft {
    pub(super) confirmations: Confirmations,
    pub(super) filtered_commit: FilteredCommitConfirmation,
    pub(super) is_confirming_worktree_removal: bool,
}

pub(super) struct Forms {
    pub(super) editor: Entity<CustomIntegrationForm>,
    pub(super) shell: Entity<CustomIntegrationForm>,
}

pub(crate) struct PreferencesDialog {
    pub(super) shell: DialogShell,
    pub(super) tab: PreferencesTab,
    pub(super) git_tab: GitTab,
    pub(super) initial: Preferences,
    pub(super) draft: Preferences,
    pub(super) prompts: PromptDraft,
    pub(super) git: GitDraft,
    pub(super) editor: IntegrationChoice<String>,
    pub(super) terminal: IntegrationChoice<Shell>,
    pub(super) controls: Controls,
    pub(super) forms: Forms,
    pub(super) open_ssh: OpenSsh,
    pub(super) detection: Detection,
    pub(super) accounts: Entity<AccountsSettings>,
    _subscriptions: Vec<Subscription>,
}

fn prompt_draft(state: &AppState) -> PromptDraft {
    PromptDraft {
        confirmations: state.confirmations(),
        filtered_commit: state.filtered_commit_confirmation(),
        is_confirming_worktree_removal: state.is_confirming_worktree_removal(),
    }
}

fn controls(
    preferences: &Preferences,
    editor: &IntegrationChoice<String>,
    terminal: &IntegrationChoice<Shell>,
    window: &mut Window,
    cx: &mut Context<'_, PreferencesDialog>,
) -> Controls {
    let formats = format_selects(preferences, window, cx);
    Controls {
        editor: select(
            editor.options(),
            editor.selected_index(),
            SelectLabel::Hidden("External editor"),
            window,
            cx,
        ),
        shell: select(
            terminal.options(),
            terminal.selected_index(),
            SelectLabel::Hidden("Shell"),
            window,
            cx,
        ),
        formats,
    }
}

impl PreferencesDialog {
    pub(crate) fn new(
        popup: Popup,
        tab: PreferencesTab,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let preferences = Settings::current(cx);
        let prompts = prompt_draft(AppState::global(cx).read(cx));
        let integrations = Integrations::global(cx).read(cx);
        let editor =
            IntegrationChoice::editor(integrations.preferences(), integrations.selected_editor());
        let terminal = IntegrationChoice::shell(integrations.preferences());
        let controls = controls(&preferences, &editor, &terminal, window, cx);
        let forms = Forms {
            editor: editor_form(&editor.custom, window, cx),
            shell: shell_form(&terminal.custom, window, cx),
        };
        let mut subscriptions = format_subscriptions(&controls.formats, cx);
        subscriptions.push(on_change(&controls.editor, Self::select_editor, cx));
        subscriptions.push(on_change(&controls.shell, Self::select_shell, cx));
        subscriptions.extend(Self::form_subscriptions(&forms, cx));
        let (git, git_subscriptions) = GitDraft::new(window, cx);
        subscriptions.extend(git_subscriptions);
        Self::load(window, cx);
        Self {
            shell: DialogShell::new(popup, cx),
            accounts: cx.new(AccountsSettings::new),
            tab,
            git_tab: GitTab::default(),
            initial: preferences,
            draft: preferences,
            prompts,
            git,
            editor,
            terminal,
            controls,
            forms,
            open_ssh: OpenSsh::Unknown,
            detection: Detection::Pending,
            _subscriptions: subscriptions,
        }
    }

    fn load(window: &mut Window, cx: &mut Context<'_, Self>) {
        Self::load_integrations(window, cx);
        Self::load_git(window, cx);
        Self::detect_open_ssh(cx);
    }

    pub(super) fn select_tab(&mut self, index: usize, cx: &mut Context<'_, Self>) {
        self.tab = PreferencesTab::at(index);
        cx.notify();
    }

    pub(super) fn select_git_tab(&mut self, index: usize, cx: &mut Context<'_, Self>) {
        self.git_tab = GitTab::at(index);
        cx.notify();
    }

    pub(super) fn preview_appearance(&self, cx: &mut Context<'_, Self>) {
        let theme = self.draft.appearance.theme;
        let tab_size = self.draft.appearance.tab_size;
        Settings::global(cx).update(cx, |settings, cx| {
            let mut appearance = settings.preferences().appearance;
            appearance.theme = theme;
            appearance.tab_size = tab_size;
            settings.set_appearance(appearance, cx);
        });
    }
}

impl PopupDialog for PreferencesDialog {
    fn shell_mut(&mut self) -> &mut DialogShell {
        &mut self.shell
    }

    fn focus_default(&mut self, _window: &mut Window, _cx: &mut Context<'_, Self>) {}
}
