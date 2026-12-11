use desktop_models::{Repository, RepositoryPath};

use super::{MenuAction, MenuEntry, MenuLabels, menu_entries};

fn repository() -> Repository {
    Repository::new(RepositoryPath::new(std::env::temp_dir()).unwrap(), 1)
}

fn labels() -> MenuLabels {
    MenuLabels {
        shell: "Open in Command Prompt".to_owned(),
        editor: "Open in Visual Studio Code".to_owned(),
    }
}

fn rendered(entries: &[MenuEntry]) -> Vec<String> {
    entries
        .iter()
        .map(|entry| match entry {
            MenuEntry::Separator => "---".to_owned(),
            MenuEntry::Item {
                label,
                action: Some(_),
            } => label.clone(),
            MenuEntry::Item {
                label,
                action: None,
            } => format!("({label})"),
        })
        .collect()
}

#[test]
fn lists_the_entries_desktop_shows_for_a_repository() {
    assert_eq!(
        rendered(&menu_entries(&repository(), labels())),
        [
            "(Create alias)",
            "Show worktrees",
            "New worktree…",
            "(Repository settings…)",
            "Copy repo name",
            "Copy repo path",
            "---",
            "(View on GitHub)",
            "Open in Command Prompt",
            "Show in Explorer",
            "Open in Visual Studio Code",
            "---",
            "Remove…",
        ]
    );
}

#[test]
fn disables_the_integrations_of_a_missing_repository() {
    let mut missing = repository();
    missing.is_missing = true;
    missing.alias = Some("work".to_owned());
    let entries = menu_entries(&missing, labels());
    assert_eq!(
        rendered(&entries).get(..3),
        Some(
            [
                "(Change alias)".to_owned(),
                "(Remove alias)".to_owned(),
                "Show worktrees".to_owned(),
            ]
            .as_slice()
        )
    );
    assert!(entries.contains(&MenuEntry::item("Open in Command Prompt", None)));
    assert!(entries.contains(&MenuEntry::item("Open in Visual Studio Code", None)));
    assert!(!rendered(&entries).contains(&"(Repository settings…)".to_owned()));
    assert!(entries.contains(&MenuEntry::item("Remove…", Some(MenuAction::Remove))));
}
