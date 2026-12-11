use super::{
    AccessText, Direction, Menu, MenuEntry, MenuItem, adjacent_menu, build_menus,
    find_menu_by_access_key,
};
use crate::{actions::Command, app_menu::availability::MenuContext};

fn item(label: &str, is_enabled: bool) -> MenuEntry {
    MenuEntry::Item(MenuItem {
        label: AccessText::parse(label),
        command: Command::Quit,
        accelerator: None,
        is_enabled,
    })
}

fn menu(entries: Vec<MenuEntry>) -> Menu {
    Menu {
        label: AccessText::parse("&Test"),
        entries,
        is_enabled: true,
    }
}

fn mixed_menu() -> Menu {
    menu(vec![
        item("&Disabled first", false),
        item("&Alpha", true),
        MenuEntry::Separator,
        item("&Bravo", true),
        item("D&isabled middle", false),
        item("&Charlie", true),
        MenuEntry::Separator,
    ])
}

#[test]
fn parses_the_access_key_and_removes_the_marker() {
    let file = AccessText::parse("&File");
    assert_eq!(file.text.as_ref(), "File");
    let key = file.access_key.unwrap();
    assert_eq!(key.character, 'F');
    assert_eq!(key.range, 0..1);

    let exit = AccessText::parse("E&xit");
    assert_eq!(exit.text.as_ref(), "Exit");
    let key = exit.access_key.unwrap();
    assert_eq!(key.character, 'x');
    assert_eq!(key.range, 1..2);
}

#[test]
fn reports_the_access_key_as_a_byte_range_of_the_displayed_text() {
    let label = AccessText::parse("Caf\u{e9} &menu\u{2026}");
    assert_eq!(label.text.as_ref(), "Caf\u{e9} menu\u{2026}");
    let key = label.access_key.unwrap();
    assert_eq!(key.range, 6..7);
    assert_eq!(label.text.get(key.range), Some("m"));
}

#[test]
fn treats_a_doubled_marker_as_a_literal_ampersand() {
    let label = AccessText::parse("Fish && Chips");
    assert_eq!(label.text.as_ref(), "Fish & Chips");
    assert_eq!(label.access_key, None);
}

#[test]
fn keeps_only_the_first_access_key() {
    let label = AccessText::parse("&Save && &quit");
    assert_eq!(label.text.as_ref(), "Save & &quit");
    assert_eq!(label.access_key.unwrap().character, 'S');
}

#[test]
fn keeps_a_trailing_marker_and_labels_without_one() {
    assert_eq!(AccessText::parse("Odd&").text.as_ref(), "Odd&");
    assert_eq!(AccessText::parse("Odd&").access_key, None);
    let plain = AccessText::parse("Reset zoom");
    assert_eq!(plain.text.as_ref(), "Reset zoom");
    assert_eq!(plain.access_key, None);
}

#[test]
fn matches_access_keys_without_regard_to_case() {
    let label = AccessText::parse("&File");
    assert!(label.has_access_key("f"));
    assert!(label.has_access_key("F"));
    assert!(!label.has_access_key("i"));
    assert!(!label.has_access_key(""));
    assert!(!AccessText::parse("Reset zoom").has_access_key("r"));
}

#[test]
fn finds_the_first_and_last_selectable_items() {
    let menu = mixed_menu();
    assert_eq!(menu.first_selectable(), Some(1));
    assert_eq!(menu.last_selectable(), Some(5));
    assert!(!menu.is_selectable(0));
    assert!(!menu.is_selectable(2));
    assert!(!menu.is_selectable(99));
}

#[test]
fn moves_down_over_separators_and_disabled_items() {
    let menu = mixed_menu();
    assert_eq!(menu.next_selectable(Some(1), Direction::Next), Some(3));
    assert_eq!(menu.next_selectable(Some(3), Direction::Next), Some(5));
}

#[test]
fn moves_up_over_separators_and_disabled_items() {
    let menu = mixed_menu();
    assert_eq!(menu.next_selectable(Some(5), Direction::Previous), Some(3));
    assert_eq!(menu.next_selectable(Some(3), Direction::Previous), Some(1));
}

#[test]
fn wraps_around_at_both_ends() {
    let menu = mixed_menu();
    assert_eq!(menu.next_selectable(Some(5), Direction::Next), Some(1));
    assert_eq!(menu.next_selectable(Some(1), Direction::Previous), Some(5));
}

#[test]
fn starts_from_the_matching_end_without_a_selection() {
    let menu = mixed_menu();
    assert_eq!(menu.next_selectable(None, Direction::Next), Some(1));
    assert_eq!(menu.next_selectable(None, Direction::Previous), Some(5));
}

#[test]
fn keeps_the_selection_when_nothing_else_is_selectable() {
    let single = menu(vec![item("&Only", true), item("&Disabled", false)]);
    assert_eq!(single.next_selectable(Some(0), Direction::Next), None);
    assert_eq!(single.next_selectable(Some(0), Direction::Previous), None);

    let disabled = menu(vec![item("&Disabled", false), MenuEntry::Separator]);
    assert_eq!(disabled.first_selectable(), None);
    assert_eq!(disabled.next_selectable(None, Direction::Next), None);
    assert_eq!(
        menu(Vec::new()).next_selectable(None, Direction::Next),
        None
    );
}

#[test]
fn finds_items_by_access_key() {
    let menu = mixed_menu();
    assert_eq!(menu.find_by_access_key("b"), Some(3));
    assert_eq!(menu.find_by_access_key("C"), Some(5));
    assert_eq!(menu.find_by_access_key("i"), Some(4));
    assert_eq!(menu.find_by_access_key("z"), None);
}

#[test]
fn builds_the_six_windows_menus_in_order() {
    let menus = build_menus(&MenuContext::default());
    let labels: Vec<&str> = menus.iter().map(|menu| menu.label.text.as_ref()).collect();
    assert_eq!(
        labels,
        ["File", "Edit", "View", "Repository", "Branch", "Help"]
    );
    assert_eq!(find_menu_by_access_key(&menus, "v"), Some(2));
    assert_eq!(find_menu_by_access_key(&menus, "H"), Some(5));
    assert_eq!(find_menu_by_access_key(&menus, "x"), None);
}

#[test]
fn moves_between_menus_with_wrap_around() {
    let menus = build_menus(&MenuContext::default());
    assert_eq!(adjacent_menu(&menus, 0, Direction::Next), 1);
    assert_eq!(adjacent_menu(&menus, 5, Direction::Next), 0);
    assert_eq!(adjacent_menu(&menus, 0, Direction::Previous), 5);
    assert_eq!(adjacent_menu(&menus, 3, Direction::Previous), 2);
}
