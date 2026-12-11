use std::path::Path;

use desktop_storage::{Database, preferences};

use super::{
    ApplicationTheme, DATE_FORMATS, HookShell, NUMBER_FORMATS, Preferences, TIME_FORMATS,
    author_name_problem, config_lock_file_path, is_valid_git_author_name, stored,
};
use crate::{UncommittedChangesStrategy, WorktreeDropdownVisibility};

fn database() -> Database {
    Database::open_in_memory().unwrap()
}

#[test]
fn rejects_names_made_only_of_disallowed_characters() {
    assert!(is_valid_git_author_name(""));
    assert!(is_valid_git_author_name("Mona Lisa"));
    assert!(is_valid_git_author_name(" .a, "));
    assert!(!is_valid_git_author_name(" .,:;<>\"\\'"));
    assert_eq!(
        author_name_problem("..."),
        Some("Name is invalid, it consists only of disallowed characters.")
    );
    assert_eq!(author_name_problem("Mona"), None);
}

#[test]
fn finds_the_config_lock_file_in_the_error() {
    let stderr = "error: could not lock config file C:/Users/mona/.gitconfig: File exists\n";
    assert_eq!(
        config_lock_file_path(stderr, Path::new(r"C:\Git")),
        Some(Path::new(r"C:\Users\mona\.gitconfig.lock").to_path_buf())
    );
    assert_eq!(
        config_lock_file_path("fatal: nope", Path::new("C:\\")),
        None
    );
}

#[test]
fn formats_the_number_examples_like_desktop() {
    let examples: Vec<String> = NUMBER_FORMATS
        .iter()
        .map(super::formats::NumberFormat::example)
        .collect();
    assert_eq!(
        examples,
        [
            "1234567.89",
            "1234567,89",
            "1,234,567.89",
            "1.234.567,89",
            "1 234 567.89",
            "1 234 567,89"
        ]
    );
}

#[test]
fn labels_the_formats_with_their_pattern() {
    assert_eq!(DATE_FORMATS.len(), 16);
    assert_eq!(TIME_FORMATS.len(), 8);
    assert_eq!(
        DATE_FORMATS.first().map(super::FormatOption::label),
        Some("Oct 19, 2017 (MMM d, yyyy)".to_owned())
    );
}

#[test]
fn uses_desktop_defaults_when_nothing_is_stored() {
    let preferences = stored::load(&database()).unwrap();
    assert_eq!(preferences, Preferences::default());
    assert_eq!(preferences.appearance.theme, ApplicationTheme::System);
    assert_eq!(preferences.appearance.tab_size, 4);
    assert_eq!(preferences.formatting.time_format, "h:mm aaa");
    assert!(preferences.prompts.is_confirming_repository_removal);
    assert!(!preferences.prompts.shows_commit_length_warning);
    assert!(preferences.accessibility.has_underlined_links);
}

#[test]
fn reads_the_values_desktop_stores() {
    let database = database();
    preferences::set_string(&database, "theme", "dark").unwrap();
    preferences::set_string(&database, "tab-size", "8").unwrap();
    preferences::set_string(&database, "always-show-worktree-list", "true").unwrap();
    preferences::set_string(
        &database,
        "uncommittedChangesStrategyKind",
        "MoveToNewBranch",
    )
    .unwrap();
    preferences::set_string(&database, "git-hook-env-shell", "pwsh").unwrap();
    preferences::set_string(&database, "numberFormat", ",|.").unwrap();
    preferences::set_string(&database, "dateFormat", "bogus").unwrap();
    let loaded = stored::load(&database).unwrap();
    assert_eq!(loaded.appearance.theme, ApplicationTheme::Dark);
    assert_eq!(loaded.appearance.tab_size, 8);
    assert_eq!(
        loaded.appearance.worktree_list,
        WorktreeDropdownVisibility::Always
    );
    assert_eq!(
        loaded.prompts.uncommitted_changes,
        UncommittedChangesStrategy::MoveToNewBranch
    );
    assert_eq!(loaded.hooks.shell, HookShell::PowerShellCore);
    assert_eq!(loaded.formatting.number_format, ",|.");
    assert_eq!(loaded.formatting.date_format, "MMM d, yyyy");
}

#[test]
fn ignores_tab_sizes_desktop_does_not_offer() {
    let database = database();
    preferences::set_string(&database, "tab-size", "7").unwrap();
    assert_eq!(stored::load(&database).unwrap().appearance.tab_size, 4);
}

#[test]
fn saves_only_the_groups_that_changed() {
    let database = database();
    let previous = Preferences::default();
    let mut next = previous;
    next.prompts.shows_commit_length_warning = true;
    next.formatting.prefers_absolute_dates = true;
    stored::save(&database, &previous, &next).unwrap();
    assert_eq!(
        preferences::get_string(&database, "showCommitLengthWarning").unwrap(),
        Some("1".to_owned())
    );
    assert_eq!(
        preferences::get_string(&database, "preferAbsoluteDates").unwrap(),
        Some("1".to_owned())
    );
    assert_eq!(preferences::get_string(&database, "theme").unwrap(), None);
    assert_eq!(stored::load(&database).unwrap(), next);
}
