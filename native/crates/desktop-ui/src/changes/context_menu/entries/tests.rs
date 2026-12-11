use desktop_models::AppFileStatusKind;
use desktop_state::DEFAULT_EDITOR_LABEL;

use super::{
    DiscardPrompt, HeaderContext, MenuAction, MenuEntry, MenuFile, file_menu, header_menu,
};

fn file(path: &str, kind: AppFileStatusKind) -> MenuFile {
    MenuFile {
        path: path.to_owned(),
        kind,
    }
}

fn labels(entries: &[MenuEntry]) -> Vec<String> {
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
fn lists_the_entries_of_a_single_file_in_order() {
    let clicked = file("src/ui/app.rs", AppFileStatusKind::Modified);
    let entries = file_menu(
        &clicked,
        std::slice::from_ref(&clicked),
        DiscardPrompt::Ask,
        DEFAULT_EDITOR_LABEL,
    );
    assert_eq!(
        labels(&entries),
        [
            "Discard changes…",
            "---",
            "(Ignore file (add to .gitignore))",
            "(Ignore folder (add to .gitignore))",
            "(Ignore all .rs files (add to .gitignore))",
            "---",
            "Copy file path",
            "Copy relative file path",
            "---",
            "Show in Explorer",
            "Open in external editor",
            "Open with default program",
        ]
    );
}

#[test]
fn leaves_out_the_folder_and_extension_entries_that_do_not_apply() {
    let clicked = file("LICENSE", AppFileStatusKind::Untracked);
    let entries = file_menu(
        &clicked,
        std::slice::from_ref(&clicked),
        DiscardPrompt::Ask,
        DEFAULT_EDITOR_LABEL,
    );
    assert_eq!(
        labels(&entries).get(2..5),
        Some(
            [
                "(Ignore file (add to .gitignore))".to_owned(),
                "---".to_owned(),
                "Copy file path".to_owned(),
            ]
            .as_slice()
        )
    );
    let hidden = file(".gitignore", AppFileStatusKind::Modified);
    assert_eq!(hidden.extension(), None);
}

#[test]
fn a_deleted_file_cannot_be_revealed_or_opened() {
    let clicked = file("docs/guide.md", AppFileStatusKind::Deleted);
    let entries = file_menu(
        &clicked,
        std::slice::from_ref(&clicked),
        DiscardPrompt::Ask,
        DEFAULT_EDITOR_LABEL,
    );
    let tail: Vec<String> = labels(&entries).into_iter().rev().take(3).collect();
    assert_eq!(
        tail,
        [
            "(Open with default program)",
            "(Open in external editor)",
            "(Show in Explorer)",
        ]
    );
}

#[test]
fn executables_are_not_opened_with_the_default_program() {
    let clicked = file("tools/build.CMD", AppFileStatusKind::Modified);
    let entries = file_menu(
        &clicked,
        std::slice::from_ref(&clicked),
        DiscardPrompt::Ask,
        DEFAULT_EDITOR_LABEL,
    );
    assert_eq!(
        entries.last(),
        Some(&MenuEntry::disabled("Open with default program"))
    );
    assert!(entries.contains(&MenuEntry::enabled(
        "Show in Explorer",
        MenuAction::RevealInExplorer
    )));
}

#[test]
fn lists_the_entries_of_several_files_in_order() {
    let files = [
        file("src/a.rs", AppFileStatusKind::Modified),
        file("src/b.rs", AppFileStatusKind::New),
        file("README.md", AppFileStatusKind::Modified),
    ];
    let entries = file_menu(
        files.first().unwrap(),
        &files,
        DiscardPrompt::Ask,
        DEFAULT_EDITOR_LABEL,
    );
    assert_eq!(
        labels(&entries),
        [
            "Discard 3 selected changes…",
            "---",
            "(Ignore 3 selected files (add to .gitignore))",
            "(Ignore all .rs files (add to .gitignore))",
            "(Ignore all .md files (add to .gitignore))",
            "---",
            "Include selected files",
            "Exclude selected files",
            "---",
            "Copy paths",
            "Copy relative paths",
            "---",
            "Show in Explorer",
            "Open in external editor",
            "Open with default program",
        ]
    );
}

#[test]
fn offers_at_most_five_extensions() {
    let files: Vec<MenuFile> = ["a.1", "a.2", "a.3", "a.4", "a.5", "a.6"]
        .into_iter()
        .map(|path| file(path, AppFileStatusKind::Modified))
        .collect();
    let entries = file_menu(
        files.first().unwrap(),
        &files,
        DiscardPrompt::Ask,
        DEFAULT_EDITOR_LABEL,
    );
    let extension_entries = labels(&entries)
        .iter()
        .filter(|label| label.starts_with("(Ignore all"))
        .count();
    assert_eq!(extension_entries, 5);
}

#[test]
fn the_discard_entry_drops_its_ellipsis_without_confirmation() {
    let clicked = file("a.txt", AppFileStatusKind::Modified);
    let entries = file_menu(
        &clicked,
        std::slice::from_ref(&clicked),
        DiscardPrompt::Skip,
        DEFAULT_EDITOR_LABEL,
    );
    assert_eq!(
        entries.first(),
        Some(&MenuEntry::enabled(
            "Discard changes",
            MenuAction::DiscardSelected
        ))
    );
}

#[test]
fn the_header_menu_follows_the_changes_and_the_stash() {
    let idle = HeaderContext {
        has_changes: false,
        can_stash: false,
        has_stash: false,
    };
    assert_eq!(
        labels(&header_menu(idle)),
        ["(Discard all changes…)", "(Stash all changes)"]
    );
    let busy = HeaderContext {
        has_changes: true,
        can_stash: true,
        has_stash: true,
    };
    assert_eq!(
        labels(&header_menu(busy)),
        ["Discard all changes…", "Stash all changes…"]
    );
}
