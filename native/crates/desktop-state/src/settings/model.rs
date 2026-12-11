use desktop_storage::preferences::PreferenceEnum;

use super::formats::{DEFAULT_DATE_FORMAT, DEFAULT_NUMBER_FORMAT, DEFAULT_TIME_FORMAT};
use crate::{UncommittedChangesStrategy, WorktreeDropdownVisibility};

pub const TAB_SIZES: [u8; 9] = [1, 2, 3, 4, 5, 6, 8, 10, 12];
pub const DEFAULT_TAB_SIZE: u8 = 4;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ApplicationTheme {
    Light,
    Dark,
    #[default]
    System,
}

impl ApplicationTheme {
    pub const ALL: [Self; 3] = [Self::Light, Self::Dark, Self::System];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Light => "Light",
            Self::Dark => "Dark",
            Self::System => "System",
        }
    }
}

impl PreferenceEnum for ApplicationTheme {
    const VARIANTS: &'static [Self] = &Self::ALL;

    fn stored_value(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
            Self::System => "system",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HookShell {
    #[default]
    GitBash,
    PowerShellCore,
    WindowsPowerShell,
    CommandPrompt,
}

impl HookShell {
    pub const ALL: [Self; 4] = [
        Self::GitBash,
        Self::PowerShellCore,
        Self::WindowsPowerShell,
        Self::CommandPrompt,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::GitBash => "Git Bash",
            Self::PowerShellCore => "PowerShell Core",
            Self::WindowsPowerShell => "Windows PowerShell",
            Self::CommandPrompt => "Command Prompt",
        }
    }
}

impl PreferenceEnum for HookShell {
    const VARIANTS: &'static [Self] = &Self::ALL;

    fn stored_value(self) -> &'static str {
        match self {
            Self::GitBash => "git-bash",
            Self::PowerShellCore => "pwsh",
            Self::WindowsPowerShell => "powershell",
            Self::CommandPrompt => "cmd",
        }
    }
}

impl UncommittedChangesStrategy {
    pub const ALL: [Self; 3] = [
        Self::AskForConfirmation,
        Self::MoveToNewBranch,
        Self::StashOnCurrentBranch,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::AskForConfirmation => "Ask me where I want the changes to go",
            Self::MoveToNewBranch => "Always bring my changes to my new branch",
            Self::StashOnCurrentBranch => "Always stash and leave my changes on the current branch",
        }
    }
}

impl PreferenceEnum for UncommittedChangesStrategy {
    const VARIANTS: &'static [Self] = &Self::ALL;

    fn stored_value(self) -> &'static str {
        match self {
            Self::AskForConfirmation => "AskForConfirmation",
            Self::MoveToNewBranch => "MoveToNewBranch",
            Self::StashOnCurrentBranch => "StashOnCurrentBranch",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AppearancePreferences {
    pub theme: ApplicationTheme,
    pub tab_size: u8,
    pub worktree_list: WorktreeDropdownVisibility,
}

impl Default for AppearancePreferences {
    fn default() -> Self {
        Self {
            theme: ApplicationTheme::default(),
            tab_size: DEFAULT_TAB_SIZE,
            worktree_list: WorktreeDropdownVisibility::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FormattingPreferences {
    pub date_format: &'static str,
    pub time_format: &'static str,
    pub number_format: &'static str,
    pub prefers_absolute_dates: bool,
}

impl Default for FormattingPreferences {
    fn default() -> Self {
        Self {
            date_format: DEFAULT_DATE_FORMAT,
            time_format: DEFAULT_TIME_FORMAT,
            number_format: DEFAULT_NUMBER_FORMAT,
            prefers_absolute_dates: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PromptPreferences {
    pub is_confirming_repository_removal: bool,
    pub shows_commit_length_warning: bool,
    pub uncommitted_changes: UncommittedChangesStrategy,
}

impl Default for PromptPreferences {
    fn default() -> Self {
        Self {
            is_confirming_repository_removal: true,
            shows_commit_length_warning: false,
            uncommitted_changes: UncommittedChangesStrategy::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AdvancedPreferences {
    pub has_repository_indicators: bool,
    pub uses_windows_open_ssh: bool,
    pub uses_credential_manager: bool,
}

impl Default for AdvancedPreferences {
    fn default() -> Self {
        Self {
            has_repository_indicators: true,
            uses_windows_open_ssh: false,
            uses_credential_manager: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AccessibilityPreferences {
    pub has_underlined_links: bool,
    pub has_diff_check_marks: bool,
    pub has_notifications: bool,
}

impl Default for AccessibilityPreferences {
    fn default() -> Self {
        Self {
            has_underlined_links: true,
            has_diff_check_marks: true,
            has_notifications: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HookPreferences {
    pub is_enabled: bool,
    pub is_cached: bool,
    pub shell: HookShell,
}

impl Default for HookPreferences {
    fn default() -> Self {
        Self {
            is_enabled: true,
            is_cached: true,
            shell: HookShell::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Preferences {
    pub appearance: AppearancePreferences,
    pub formatting: FormattingPreferences,
    pub prompts: PromptPreferences,
    pub advanced: AdvancedPreferences,
    pub accessibility: AccessibilityPreferences,
    pub hooks: HookPreferences,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PreferencesTab {
    #[default]
    Accounts,
    Integrations,
    Git,
    Appearance,
    Notifications,
    Prompts,
    Advanced,
    Accessibility,
}

impl PreferencesTab {
    pub const ALL: [Self; 8] = [
        Self::Accounts,
        Self::Integrations,
        Self::Git,
        Self::Appearance,
        Self::Notifications,
        Self::Prompts,
        Self::Advanced,
        Self::Accessibility,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Accounts => "Accounts",
            Self::Integrations => "Integrations",
            Self::Git => "Git",
            Self::Appearance => "Appearance",
            Self::Notifications => "Notifications",
            Self::Prompts => "Prompts",
            Self::Advanced => "Advanced",
            Self::Accessibility => "Accessibility",
        }
    }

    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|tab| *tab == self)
            .unwrap_or_default()
    }

    pub fn at(index: usize) -> Self {
        Self::ALL.get(index).copied().unwrap_or_default()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GitTab {
    #[default]
    Author,
    DefaultBranch,
    Hooks,
}

impl GitTab {
    pub const ALL: [Self; 3] = [Self::Author, Self::DefaultBranch, Self::Hooks];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Author => "Author",
            Self::DefaultBranch => "Default branch",
            Self::Hooks => "Hooks",
        }
    }

    pub fn at(index: usize) -> Self {
        Self::ALL.get(index).copied().unwrap_or_default()
    }
}
