use std::collections::HashSet;

use gpui_kit::{Keystroke, OperatingSystem};

use super::{EntryDefinition, MENUS, MenuDefinition, MenuScope, item_for, items};
use crate::{
    actions::Command,
    app_menu::{availability::Rule, model::AccessText},
};

const SEPARATOR: &str = "---";

fn outline(menu: &MenuDefinition) -> Vec<String> {
    menu.entries
        .iter()
        .map(|entry| match entry {
            EntryDefinition::Separator => SEPARATOR.to_owned(),
            EntryDefinition::Item(item) => match item.accelerator {
                Some(accelerator) => format!("{} | {}", item.label, accelerator.display_text()),
                None => item.label.to_owned(),
            },
        })
        .collect()
}

fn menu(label: &str) -> &'static MenuDefinition {
    MENUS.iter().find(|menu| menu.label == label).unwrap()
}

#[test]
fn lists_the_top_level_menus_of_the_windows_application() {
    let labels: Vec<&str> = MENUS.iter().map(|menu| menu.label).collect();
    assert_eq!(
        labels,
        ["&File", "&Edit", "&View", "&Repository", "&Branch", "&Help"]
    );
    let repository_scoped: Vec<&str> = MENUS
        .iter()
        .filter(|menu| menu.scope == MenuScope::Repository)
        .map(|menu| menu.label)
        .collect();
    assert_eq!(repository_scoped, ["&Repository", "&Branch"]);
}

#[test]
fn file_menu_matches_the_windows_application() {
    let expected = [
        "New &repository… | Ctrl+N",
        SEPARATOR,
        "Add &local repository… | Ctrl+O",
        "Clo&ne repository… | Ctrl+Shift+O",
        SEPARATOR,
        "&Options… | Ctrl+,",
        SEPARATOR,
        "E&xit | Alt+F4",
    ];
    assert_eq!(outline(menu("&File")), expected);
}

#[test]
fn edit_menu_matches_the_windows_application() {
    let expected = [
        "&Undo | Ctrl+Z",
        "&Redo | Ctrl+Y",
        SEPARATOR,
        "Cu&t | Ctrl+X",
        "&Copy | Ctrl+C",
        "&Paste | Ctrl+V",
        "Select &all | Ctrl+A",
        SEPARATOR,
        "&Find | Ctrl+F",
    ];
    assert_eq!(outline(menu("&Edit")), expected);
}

#[test]
fn view_menu_matches_the_windows_application() {
    let expected = [
        "&Changes | Ctrl+1",
        "&History | Ctrl+2",
        "Repository &list | Ctrl+T",
        "&Branches list | Ctrl+B",
        "Wor&ktrees list | Ctrl+Alt+W",
        SEPARATOR,
        "Go to &Summary | Ctrl+G",
        "Sho&w stashed changes | Ctrl+H",
        "Hide Toggle Chan&ges Filter | Ctrl+L",
        "Toggle &full screen | F11",
        SEPARATOR,
        "Reset zoom | Ctrl+0",
        "Zoom in | Ctrl+=",
        "Zoom out | Ctrl+-",
        "Expand active resizable | Ctrl+9",
        "Contract active resizable | Ctrl+8",
    ];
    assert_eq!(outline(menu("&View")), expected);
}

#[test]
fn repository_menu_matches_the_windows_application() {
    let expected = [
        "P&ush | Ctrl+P",
        "Pu&ll | Ctrl+Shift+P",
        "&Fetch | Ctrl+Shift+T",
        "&Remove… | Ctrl+Backspace",
        SEPARATOR,
        "&View on GitHub | Ctrl+Shift+G",
        "O&pen in shell | Ctrl+`",
        "Show in E&xplorer | Ctrl+Shift+F",
        "&Open in external editor | Ctrl+Shift+A",
        "Open &with… | Ctrl+Shift+Alt+A",
        SEPARATOR,
        "Create &issue on GitHub | Ctrl+I",
        SEPARATOR,
        "New work&tree… | Ctrl+Shift+W",
        SEPARATOR,
        "Repository &settings…",
    ];
    assert_eq!(outline(menu("&Repository")), expected);
}

#[test]
fn branch_menu_matches_the_windows_application() {
    let expected = [
        "New &branch… | Ctrl+Shift+N",
        "&Rename… | Ctrl+Shift+R",
        "&Delete… | Ctrl+Shift+D",
        SEPARATOR,
        "Discard all changes… | Ctrl+Shift+Backspace",
        "&Stash all changes… | Ctrl+Shift+S",
        SEPARATOR,
        "&Update from default branch | Ctrl+Shift+U",
        "&Compare to branch | Ctrl+Shift+B",
        "&Merge into current branch… | Ctrl+Shift+M",
        "Squas&h and merge into current branch… | Ctrl+Shift+H",
        "R&ebase current branch… | Ctrl+Shift+E",
        SEPARATOR,
        "Compare on &GitHub | Ctrl+Shift+C",
        "View branch on GitHub | Ctrl+Alt+B",
        "Preview pull request | Ctrl+Alt+P",
        "Create &pull request | Ctrl+R",
    ];
    assert_eq!(outline(menu("&Branch")), expected);
}

#[test]
fn help_menu_matches_the_windows_application() {
    let expected = [
        "Report issue…",
        "&Contact GitHub support…",
        "Show User Guides",
        "Show keyboard shortcuts",
        "S&how logs in Explorer",
        SEPARATOR,
        "&About GitHub Desktop",
    ];
    assert_eq!(outline(menu("&Help")), expected);
}

#[test]
fn leaves_out_copilot_updates_and_development_items() {
    let excluded = ["copilot", "check for updates", "reload", "developer tools"];
    for item in items() {
        let label = item.label.to_lowercase();
        assert!(
            !excluded.iter().any(|text| label.contains(text)),
            "{} must not be in the menu",
            item.label
        );
    }
}

#[test]
fn every_command_appears_once() {
    let mut seen = HashSet::new();
    for item in items() {
        assert!(
            seen.insert(item.command),
            "{:?} is listed twice",
            item.command
        );
        assert_eq!(item_for(item.command), Some(item));
    }
    assert_eq!(seen.len(), 58);
}

fn parse(keystroke: &str) -> Result<Keystroke, gpui_kit::InvalidKeystrokeError> {
    Keystroke::parse_with_os(keystroke, OperatingSystem::Windows)
}

#[test]
fn punctuation_accelerators_keep_their_key() {
    let key = |command| {
        let accelerator = item_for(command).unwrap().accelerator.unwrap();
        let keystroke = parse(&accelerator.keystroke()).unwrap();
        assert!(keystroke.modifiers.control);
        assert!(!keystroke.modifiers.shift);
        keystroke.key
    };
    assert_eq!(key(Command::ZoomOut), "-");
    assert_eq!(key(Command::ZoomIn), "=");
    assert_eq!(key(Command::ShowPreferences), ",");
    assert_eq!(key(Command::OpenInShell), "`");
    assert_eq!(key(Command::RemoveRepository), "backspace");
    assert_eq!(key(Command::Push), "p");
}

#[test]
fn every_accelerator_is_unique_and_parses_as_a_keystroke() {
    let mut seen = HashSet::new();
    for accelerator in items().filter_map(|item| item.accelerator) {
        let keystroke = accelerator.keystroke();
        assert!(parse(&keystroke).is_ok(), "{keystroke}");
        assert!(seen.insert(keystroke.clone()), "{keystroke} is bound twice");
    }
    assert_eq!(seen.len(), 51);
}

#[test]
fn access_keys_are_unique_within_each_menu() {
    let top_level: HashSet<char> = MENUS
        .iter()
        .filter_map(|menu| AccessText::parse(menu.label).access_key)
        .map(|key| key.character.to_ascii_lowercase())
        .collect();
    assert_eq!(top_level.len(), MENUS.len());

    for menu in &MENUS {
        let keys: Vec<char> = menu
            .entries
            .iter()
            .filter_map(|entry| match entry {
                EntryDefinition::Item(item) => AccessText::parse(item.label).access_key,
                EntryDefinition::Separator => None,
            })
            .map(|key| key.character.to_ascii_lowercase())
            .collect();
        let unique: HashSet<char> = keys.iter().copied().collect();
        assert_eq!(unique.len(), keys.len(), "{}", menu.label);
    }
}

#[test]
fn text_commands_are_the_only_forwarded_ones() {
    for item in items() {
        assert_eq!(
            item.rule == Rule::TextInput,
            item.command.is_forwarded(),
            "{}",
            item.label
        );
    }
}
