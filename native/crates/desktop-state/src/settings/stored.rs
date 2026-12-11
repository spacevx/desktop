use desktop_storage::{Database, StorageError, preferences};

use super::{
    formats::{date_format, number_format, time_format},
    model::{
        AccessibilityPreferences, AdvancedPreferences, AppearancePreferences,
        FormattingPreferences, HookPreferences, Preferences, PromptPreferences, TAB_SIZES,
    },
};
use crate::WorktreeDropdownVisibility;

const THEME_KEY: &str = "theme";
const TAB_SIZE_KEY: &str = "tab-size";
const WORKTREE_LIST_KEY: &str = "always-show-worktree-list";
const DATE_FORMAT_KEY: &str = "dateFormat";
const TIME_FORMAT_KEY: &str = "timeFormat";
const NUMBER_FORMAT_KEY: &str = "numberFormat";
const ABSOLUTE_DATES_KEY: &str = "preferAbsoluteDates";
const REPOSITORY_REMOVAL_KEY: &str = "confirmRepoRemoval";
const COMMIT_LENGTH_WARNING_KEY: &str = "showCommitLengthWarning";
const UNCOMMITTED_CHANGES_KEY: &str = "uncommittedChangesStrategyKind";
const REPOSITORY_INDICATORS_KEY: &str = "enable-repository-indicators";
const WINDOWS_OPEN_SSH_KEY: &str = "useWindowsOpenSSH";
const CREDENTIAL_MANAGER_KEY: &str = "useExternalCredentialHelper";
const UNDERLINE_LINKS_KEY: &str = "underline-links";
const DIFF_CHECK_MARKS_KEY: &str = "diff-check-marks-visible";
const NOTIFICATIONS_KEY: &str = "high-signal-notifications-enabled";
const HOOKS_ENABLED_KEY: &str = "git-hooks-env-enabled";
const HOOKS_CACHED_KEY: &str = "git-cache-hooks-env";
const HOOKS_SHELL_KEY: &str = "git-hook-env-shell";

fn boolean(database: &Database, key: &str, fallback: bool) -> Result<bool, StorageError> {
    Ok(preferences::get_boolean(database, key)?.unwrap_or(fallback))
}

fn appearance(database: &Database) -> Result<AppearancePreferences, StorageError> {
    let defaults = AppearancePreferences::default();
    let tab_size = preferences::get_integer(database, TAB_SIZE_KEY)?
        .and_then(|size| u8::try_from(size).ok())
        .filter(|size| TAB_SIZES.contains(size));
    let worktree_list = if boolean(database, WORKTREE_LIST_KEY, false)? {
        WorktreeDropdownVisibility::Always
    } else {
        WorktreeDropdownVisibility::WhenSeveral
    };
    Ok(AppearancePreferences {
        theme: preferences::get_enum(database, THEME_KEY)?.unwrap_or(defaults.theme),
        tab_size: tab_size.unwrap_or(defaults.tab_size),
        worktree_list,
    })
}

fn formatting(database: &Database) -> Result<FormattingPreferences, StorageError> {
    let defaults = FormattingPreferences::default();
    let stored = |key| preferences::get_string(database, key);
    Ok(FormattingPreferences {
        date_format: stored(DATE_FORMAT_KEY)?
            .and_then(|pattern| date_format(&pattern))
            .unwrap_or(defaults.date_format),
        time_format: stored(TIME_FORMAT_KEY)?
            .and_then(|pattern| time_format(&pattern))
            .unwrap_or(defaults.time_format),
        number_format: stored(NUMBER_FORMAT_KEY)?
            .and_then(|key| number_format(&key))
            .unwrap_or(defaults.number_format),
        prefers_absolute_dates: boolean(database, ABSOLUTE_DATES_KEY, false)?,
    })
}

fn prompts(database: &Database) -> Result<PromptPreferences, StorageError> {
    let defaults = PromptPreferences::default();
    Ok(PromptPreferences {
        is_confirming_repository_removal: boolean(
            database,
            REPOSITORY_REMOVAL_KEY,
            defaults.is_confirming_repository_removal,
        )?,
        shows_commit_length_warning: boolean(
            database,
            COMMIT_LENGTH_WARNING_KEY,
            defaults.shows_commit_length_warning,
        )?,
        uncommitted_changes: preferences::get_enum(database, UNCOMMITTED_CHANGES_KEY)?
            .unwrap_or(defaults.uncommitted_changes),
    })
}

fn advanced(database: &Database) -> Result<AdvancedPreferences, StorageError> {
    let defaults = AdvancedPreferences::default();
    Ok(AdvancedPreferences {
        has_repository_indicators: boolean(
            database,
            REPOSITORY_INDICATORS_KEY,
            defaults.has_repository_indicators,
        )?,
        uses_windows_open_ssh: boolean(
            database,
            WINDOWS_OPEN_SSH_KEY,
            defaults.uses_windows_open_ssh,
        )?,
        uses_credential_manager: boolean(
            database,
            CREDENTIAL_MANAGER_KEY,
            defaults.uses_credential_manager,
        )?,
    })
}

fn accessibility(database: &Database) -> Result<AccessibilityPreferences, StorageError> {
    let defaults = AccessibilityPreferences::default();
    Ok(AccessibilityPreferences {
        has_underlined_links: boolean(
            database,
            UNDERLINE_LINKS_KEY,
            defaults.has_underlined_links,
        )?,
        has_diff_check_marks: boolean(
            database,
            DIFF_CHECK_MARKS_KEY,
            defaults.has_diff_check_marks,
        )?,
        has_notifications: boolean(database, NOTIFICATIONS_KEY, defaults.has_notifications)?,
    })
}

fn hooks(database: &Database) -> Result<HookPreferences, StorageError> {
    let defaults = HookPreferences::default();
    Ok(HookPreferences {
        is_enabled: boolean(database, HOOKS_ENABLED_KEY, defaults.is_enabled)?,
        is_cached: boolean(database, HOOKS_CACHED_KEY, defaults.is_cached)?,
        shell: preferences::get_enum(database, HOOKS_SHELL_KEY)?.unwrap_or(defaults.shell),
    })
}

pub(crate) fn load(database: &Database) -> Result<Preferences, StorageError> {
    Ok(Preferences {
        appearance: appearance(database)?,
        formatting: formatting(database)?,
        prompts: prompts(database)?,
        advanced: advanced(database)?,
        accessibility: accessibility(database)?,
        hooks: hooks(database)?,
    })
}

pub(crate) fn save_appearance(
    database: &Database,
    appearance: AppearancePreferences,
) -> Result<(), StorageError> {
    preferences::set_enum(database, THEME_KEY, appearance.theme)?;
    preferences::set_integer(database, TAB_SIZE_KEY, i64::from(appearance.tab_size))?;
    let is_always = appearance.worktree_list == WorktreeDropdownVisibility::Always;
    preferences::set_boolean(database, WORKTREE_LIST_KEY, is_always)
}

fn save_formatting(
    database: &Database,
    formatting: &FormattingPreferences,
) -> Result<(), StorageError> {
    preferences::set_string(database, DATE_FORMAT_KEY, formatting.date_format)?;
    preferences::set_string(database, TIME_FORMAT_KEY, formatting.time_format)?;
    preferences::set_string(database, NUMBER_FORMAT_KEY, formatting.number_format)?;
    preferences::set_boolean(
        database,
        ABSOLUTE_DATES_KEY,
        formatting.prefers_absolute_dates,
    )
}

fn save_prompts(database: &Database, prompts: PromptPreferences) -> Result<(), StorageError> {
    preferences::set_boolean(
        database,
        REPOSITORY_REMOVAL_KEY,
        prompts.is_confirming_repository_removal,
    )?;
    preferences::set_boolean(
        database,
        COMMIT_LENGTH_WARNING_KEY,
        prompts.shows_commit_length_warning,
    )?;
    preferences::set_enum(
        database,
        UNCOMMITTED_CHANGES_KEY,
        prompts.uncommitted_changes,
    )
}

fn save_advanced(database: &Database, advanced: AdvancedPreferences) -> Result<(), StorageError> {
    preferences::set_boolean(
        database,
        REPOSITORY_INDICATORS_KEY,
        advanced.has_repository_indicators,
    )?;
    preferences::set_boolean(
        database,
        WINDOWS_OPEN_SSH_KEY,
        advanced.uses_windows_open_ssh,
    )?;
    preferences::set_boolean(
        database,
        CREDENTIAL_MANAGER_KEY,
        advanced.uses_credential_manager,
    )
}

fn save_accessibility(
    database: &Database,
    accessibility: AccessibilityPreferences,
) -> Result<(), StorageError> {
    preferences::set_boolean(
        database,
        UNDERLINE_LINKS_KEY,
        accessibility.has_underlined_links,
    )?;
    preferences::set_boolean(
        database,
        DIFF_CHECK_MARKS_KEY,
        accessibility.has_diff_check_marks,
    )?;
    preferences::set_boolean(database, NOTIFICATIONS_KEY, accessibility.has_notifications)
}

fn save_hooks(database: &Database, hooks: HookPreferences) -> Result<(), StorageError> {
    preferences::set_boolean(database, HOOKS_ENABLED_KEY, hooks.is_enabled)?;
    preferences::set_boolean(database, HOOKS_CACHED_KEY, hooks.is_cached)?;
    preferences::set_enum(database, HOOKS_SHELL_KEY, hooks.shell)
}

pub(crate) fn save(
    database: &Database,
    previous: &Preferences,
    next: &Preferences,
) -> Result<(), StorageError> {
    if previous.appearance != next.appearance {
        save_appearance(database, next.appearance)?;
    }
    if previous.formatting != next.formatting {
        save_formatting(database, &next.formatting)?;
    }
    if previous.prompts != next.prompts {
        save_prompts(database, next.prompts)?;
    }
    if previous.advanced != next.advanced {
        save_advanced(database, next.advanced)?;
    }
    if previous.accessibility != next.accessibility {
        save_accessibility(database, next.accessibility)?;
    }
    if previous.hooks != next.hooks {
        save_hooks(database, next.hooks)?;
    }
    Ok(())
}
