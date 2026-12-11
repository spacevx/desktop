use super::{Activity, HeldModifiers, KeyOutcome, MenuKey, Navigation};
use crate::{
    actions::Command,
    app_menu::model::{AccessText, Menu, MenuEntry, MenuItem},
};

const FILE: usize = 0;
const EDIT: usize = 1;
const REPOSITORY: usize = 2;
const HELP: usize = 3;

fn item(label: &str, command: Command, is_enabled: bool) -> MenuEntry {
    MenuEntry::Item(MenuItem {
        label: AccessText::parse(label),
        command,
        accelerator: None,
        is_enabled,
    })
}

fn menu(label: &str, is_enabled: bool, entries: Vec<MenuEntry>) -> Menu {
    Menu {
        label: AccessText::parse(label),
        entries,
        is_enabled,
    }
}

fn menus() -> Vec<Menu> {
    vec![
        menu(
            "&File",
            true,
            vec![
                item("&New", Command::NewRepository, true),
                MenuEntry::Separator,
                item("&Options", Command::ShowPreferences, false),
                item("E&xit", Command::Quit, true),
            ],
        ),
        menu(
            "&Edit",
            true,
            vec![
                item("&Undo", Command::Undo, false),
                item("&Copy", Command::Copy, false),
            ],
        ),
        menu(
            "&Repository",
            false,
            vec![item("P&ush", Command::Push, false)],
        ),
        menu(
            "&Help",
            true,
            vec![
                item("Report issue", Command::ReportIssue, true),
                item("&About", Command::ShowAbout, false),
            ],
        ),
    ]
}

fn open(menu: usize, selected: Option<usize>) -> Activity {
    Activity::Open { menu, selected }
}

fn opened_with_keyboard(key: &str) -> Navigation {
    let mut navigation = Navigation::default();
    assert!(navigation.open_by_access_key(key, &menus()));
    navigation
}

fn opened_with_pointer(menu: usize) -> Navigation {
    let mut navigation = Navigation::default();
    navigation.button_clicked(menu, &menus());
    navigation
}

fn press(navigation: &mut Navigation, keys: &[MenuKey<'_>]) -> KeyOutcome {
    let menus = menus();
    keys.iter().fold(KeyOutcome::Ignored, |_, key| {
        navigation.key_pressed(*key, &menus)
    })
}

#[test]
fn recognises_the_navigation_keys() {
    assert_eq!(MenuKey::from_key("up"), Some(MenuKey::Up));
    assert_eq!(MenuKey::from_key("down"), Some(MenuKey::Down));
    assert_eq!(MenuKey::from_key("left"), Some(MenuKey::Left));
    assert_eq!(MenuKey::from_key("right"), Some(MenuKey::Right));
    assert_eq!(MenuKey::from_key("home"), Some(MenuKey::Home));
    assert_eq!(MenuKey::from_key("end"), Some(MenuKey::End));
    assert_eq!(MenuKey::from_key("enter"), Some(MenuKey::Activate));
    assert_eq!(MenuKey::from_key("space"), Some(MenuKey::Activate));
    assert_eq!(MenuKey::from_key("escape"), Some(MenuKey::Escape));
    assert_eq!(MenuKey::from_key("f"), Some(MenuKey::Character("f")));
    assert_eq!(MenuKey::from_key("tab"), None);
    assert_eq!(MenuKey::from_key("f11"), None);
}

#[test]
fn tapping_alt_focuses_the_bar_and_tapping_again_leaves_it() {
    let mut navigation = Navigation::default();
    navigation.alt_released();
    assert_eq!(navigation.activity(), Activity::Focused { button: FILE });
    assert!(navigation.is_access_key_navigation());
    assert!(navigation.highlights_button_access_key(FILE));
    assert!(navigation.highlights_button_access_key(HELP));

    navigation.alt_released();
    assert_eq!(navigation.activity(), Activity::Inactive);
    assert!(!navigation.is_access_key_navigation());
    assert!(!navigation.highlights_button_access_key(FILE));
}

#[test]
fn holding_alt_highlights_the_access_keys_until_it_is_released() {
    let mut navigation = Navigation::default();
    navigation.modifiers_changed(HeldModifiers::AltOnly);
    assert!(navigation.highlights_button_access_key(EDIT));
    assert!(!navigation.is_active());

    navigation.modifiers_changed(HeldModifiers::Other);
    assert!(!navigation.highlights_button_access_key(EDIT));

    navigation.modifiers_changed(HeldModifiers::AltOnly);
    navigation.modifiers_changed(HeldModifiers::Nothing);
    assert!(!navigation.highlights_button_access_key(EDIT));
    assert!(!navigation.is_active());
}

#[test]
fn pressing_alt_closes_an_open_menu_and_its_release_does_not_reopen_the_bar() {
    let mut navigation = opened_with_pointer(FILE);
    navigation.modifiers_changed(HeldModifiers::AltOnly);
    assert_eq!(navigation.activity(), Activity::Inactive);

    navigation.alt_released();
    assert_eq!(navigation.activity(), Activity::Inactive);

    navigation.alt_released();
    assert_eq!(navigation.activity(), Activity::Focused { button: FILE });
}

#[test]
fn another_key_cancels_the_swallowed_alt_release() {
    let mut navigation = opened_with_pointer(FILE);
    navigation.modifiers_changed(HeldModifiers::AltOnly);
    navigation.other_key_pressed();
    navigation.modifiers_changed(HeldModifiers::Nothing);

    navigation.alt_released();
    assert_eq!(navigation.activity(), Activity::Focused { button: FILE });
}

#[test]
fn alt_and_a_letter_opens_the_matching_menu_on_its_first_enabled_item() {
    let navigation = opened_with_keyboard("h");
    assert_eq!(navigation.activity(), open(HELP, Some(0)));
    assert!(navigation.is_access_key_navigation());
    assert!(!navigation.highlights_button_access_key(HELP));
    assert!(navigation.highlights_button_access_key(FILE));

    assert_eq!(opened_with_keyboard("E").activity(), open(EDIT, None));
}

#[test]
fn alt_and_a_letter_ignores_disabled_and_unknown_menus() {
    let mut navigation = Navigation::default();
    assert!(!navigation.open_by_access_key("r", &menus()));
    assert!(!navigation.open_by_access_key("z", &menus()));
    assert_eq!(navigation.activity(), Activity::Inactive);
    assert!(!navigation.is_access_key_navigation());
}

#[test]
fn clicking_a_button_toggles_its_menu() {
    let menus = menus();
    let mut navigation = opened_with_pointer(FILE);
    assert_eq!(navigation.activity(), open(FILE, Some(0)));
    assert!(!navigation.is_access_key_navigation());
    assert!(!navigation.highlights_button_access_key(EDIT));

    navigation.button_clicked(REPOSITORY, &menus);
    assert_eq!(navigation.activity(), open(REPOSITORY, None));

    navigation.button_clicked(REPOSITORY, &menus);
    assert_eq!(navigation.activity(), Activity::Inactive);
}

#[test]
fn hovering_another_button_switches_menus_only_while_one_is_open() {
    let menus = menus();
    let mut navigation = Navigation::default();
    navigation.button_hovered(HELP, &menus);
    assert_eq!(navigation.activity(), Activity::Inactive);

    navigation.button_clicked(FILE, &menus);
    navigation.button_hovered(FILE, &menus);
    assert_eq!(navigation.activity(), open(FILE, Some(0)));
    navigation.button_hovered(HELP, &menus);
    assert_eq!(navigation.activity(), open(HELP, None));

    let mut focused = Navigation::default();
    focused.alt_released();
    focused.button_hovered(EDIT, &menus);
    assert_eq!(focused.activity(), Activity::Focused { button: EDIT });
}

#[test]
fn arrows_move_between_buttons_and_wrap_around() {
    let mut navigation = Navigation::default();
    navigation.alt_released();
    assert_eq!(
        press(&mut navigation, &[MenuKey::Left]),
        KeyOutcome::Handled
    );
    assert_eq!(navigation.activity(), Activity::Focused { button: HELP });
    press(&mut navigation, &[MenuKey::Right, MenuKey::Right]);
    assert_eq!(navigation.activity(), Activity::Focused { button: EDIT });
    press(&mut navigation, &[MenuKey::Right]);
    assert_eq!(
        navigation.activity(),
        Activity::Focused { button: REPOSITORY }
    );
    assert_eq!(press(&mut navigation, &[MenuKey::Up]), KeyOutcome::Ignored);
}

#[test]
fn a_focused_button_opens_with_down_enter_or_an_access_key() {
    for key in [MenuKey::Down, MenuKey::Activate, MenuKey::Character("F")] {
        let mut navigation = Navigation::default();
        navigation.alt_released();
        assert_eq!(press(&mut navigation, &[key]), KeyOutcome::Handled);
        assert_eq!(navigation.activity(), open(FILE, Some(0)));
    }
    let mut navigation = Navigation::default();
    navigation.alt_released();
    let unknown = [MenuKey::Character("r"), MenuKey::Character("z")];
    assert_eq!(press(&mut navigation, &unknown), KeyOutcome::Ignored);
    assert_eq!(
        press(&mut navigation, &[MenuKey::Escape]),
        KeyOutcome::Handled
    );
    assert_eq!(navigation.activity(), Activity::Inactive);
}

#[test]
fn arrows_move_between_enabled_items_and_wrap_around() {
    let mut navigation = opened_with_pointer(FILE);
    press(&mut navigation, &[MenuKey::Down]);
    assert_eq!(navigation.selected_item(), Some(3));
    press(&mut navigation, &[MenuKey::Down]);
    assert_eq!(navigation.selected_item(), Some(0));
    press(&mut navigation, &[MenuKey::Up]);
    assert_eq!(navigation.selected_item(), Some(3));
    press(&mut navigation, &[MenuKey::Up]);
    assert_eq!(navigation.selected_item(), Some(0));
    press(&mut navigation, &[MenuKey::End]);
    assert_eq!(navigation.selected_item(), Some(3));
    press(&mut navigation, &[MenuKey::Home]);
    assert_eq!(navigation.selected_item(), Some(0));
}

#[test]
fn arrows_pick_an_end_when_nothing_is_selected() {
    let menus = menus();
    let mut navigation = opened_with_pointer(HELP);
    navigation.button_hovered(FILE, &menus);
    assert_eq!(navigation.activity(), open(FILE, None));
    press(&mut navigation, &[MenuKey::Up]);
    assert_eq!(navigation.selected_item(), Some(3));

    navigation.button_hovered(HELP, &menus);
    navigation.button_hovered(FILE, &menus);
    press(&mut navigation, &[MenuKey::Down]);
    assert_eq!(navigation.selected_item(), Some(0));

    navigation.button_hovered(EDIT, &menus);
    assert_eq!(
        press(&mut navigation, &[MenuKey::Down]),
        KeyOutcome::Handled
    );
    assert_eq!(navigation.activity(), open(EDIT, None));
}

#[test]
fn enter_runs_the_selected_item_and_closes_the_menu() {
    let mut navigation = opened_with_pointer(FILE);
    let outcome = press(&mut navigation, &[MenuKey::Down, MenuKey::Activate]);
    assert_eq!(outcome, KeyOutcome::Execute(Command::Quit));
    assert_eq!(navigation.activity(), Activity::Inactive);

    let mut empty = opened_with_pointer(EDIT);
    assert_eq!(press(&mut empty, &[MenuKey::Activate]), KeyOutcome::Handled);
    assert_eq!(empty.activity(), open(EDIT, None));
}

#[test]
fn escape_closes_one_level_at_a_time() {
    let mut navigation = opened_with_keyboard("h");
    assert_eq!(
        press(&mut navigation, &[MenuKey::Escape]),
        KeyOutcome::Handled
    );
    assert_eq!(navigation.activity(), Activity::Focused { button: HELP });
    assert!(navigation.highlights_button_access_key(HELP));
    press(&mut navigation, &[MenuKey::Escape]);
    assert_eq!(navigation.activity(), Activity::Inactive);
}

#[test]
fn left_and_right_open_the_neighbouring_menu() {
    let mut navigation = opened_with_pointer(FILE);
    press(&mut navigation, &[MenuKey::Left]);
    assert_eq!(navigation.activity(), open(HELP, Some(0)));
    press(&mut navigation, &[MenuKey::Right]);
    assert_eq!(navigation.activity(), open(FILE, Some(0)));
    press(&mut navigation, &[MenuKey::Right]);
    assert_eq!(navigation.activity(), open(EDIT, None));
    press(&mut navigation, &[MenuKey::Right]);
    assert_eq!(navigation.activity(), open(REPOSITORY, None));
}

#[test]
fn access_keys_run_enabled_items_of_a_menu_opened_from_the_keyboard() {
    let mut navigation = opened_with_keyboard("f");
    let outcome = press(&mut navigation, &[MenuKey::Character("X")]);
    assert_eq!(outcome, KeyOutcome::Execute(Command::Quit));
    assert_eq!(navigation.activity(), Activity::Inactive);

    let mut navigation = opened_with_keyboard("f");
    let disabled = [MenuKey::Character("o"), MenuKey::Character("r")];
    assert_eq!(press(&mut navigation, &disabled), KeyOutcome::Ignored);
    assert_eq!(navigation.activity(), open(FILE, Some(0)));
    assert_eq!(
        press(&mut navigation, &[MenuKey::Character("h")]),
        KeyOutcome::Handled
    );
    assert_eq!(navigation.activity(), open(HELP, Some(0)));
}

#[test]
fn access_keys_are_ignored_in_a_menu_opened_with_the_pointer() {
    let mut navigation = opened_with_pointer(FILE);
    let keys = [MenuKey::Character("x"), MenuKey::Character("h")];
    assert_eq!(press(&mut navigation, &keys), KeyOutcome::Ignored);
    assert_eq!(navigation.activity(), open(FILE, Some(0)));

    press(&mut navigation, &[MenuKey::Escape]);
    assert_eq!(press(&mut navigation, &keys), KeyOutcome::Ignored);
    assert_eq!(navigation.activity(), Activity::Focused { button: FILE });
}

#[test]
fn the_pointer_selects_and_runs_enabled_items_only() {
    let menus = menus();
    let mut navigation = opened_with_pointer(FILE);
    navigation.item_hovered(3, &menus);
    assert_eq!(navigation.selected_item(), Some(3));
    navigation.item_hovered(2, &menus);
    navigation.item_hovered(1, &menus);
    assert_eq!(navigation.selected_item(), Some(3));
    navigation.item_unhovered(0);
    assert_eq!(navigation.selected_item(), Some(3));
    navigation.item_unhovered(3);
    assert_eq!(navigation.selected_item(), None);

    assert_eq!(navigation.item_clicked(2, &menus), None);
    assert_eq!(navigation.item_clicked(1, &menus), None);
    assert_eq!(navigation.activity(), open(FILE, None));
    assert_eq!(
        navigation.item_clicked(0, &menus),
        Some(Command::NewRepository)
    );
    assert_eq!(navigation.activity(), Activity::Inactive);
    assert_eq!(navigation.item_clicked(0, &menus), None);
}

#[test]
fn losing_the_window_resets_everything() {
    let mut navigation = opened_with_keyboard("f");
    navigation.modifiers_changed(HeldModifiers::AltOnly);
    navigation.window_deactivated();
    assert_eq!(navigation, Navigation::default());
    assert_eq!(
        press(&mut navigation, &[MenuKey::Down]),
        KeyOutcome::Ignored
    );
}
