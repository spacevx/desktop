use std::mem;

use super::model::{Direction, Menu, adjacent_menu, find_menu_by_access_key};
use crate::actions::Command;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum InitialSelection {
    FirstItem,
    Nothing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HeldModifiers {
    Nothing,
    AltOnly,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MenuKey<'a> {
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    Activate,
    Escape,
    Character(&'a str),
}

impl<'a> MenuKey<'a> {
    pub(crate) fn from_key(key: &'a str) -> Option<Self> {
        match key {
            "up" => Some(Self::Up),
            "down" => Some(Self::Down),
            "left" => Some(Self::Left),
            "right" => Some(Self::Right),
            "home" => Some(Self::Home),
            "end" => Some(Self::End),
            "enter" | "space" => Some(Self::Activate),
            "escape" => Some(Self::Escape),
            character if character.chars().count() == 1 => Some(Self::Character(character)),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Activity {
    #[default]
    Inactive,
    Focused {
        button: usize,
    },
    Open {
        menu: usize,
        selected: Option<usize>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum KeyOutcome {
    Ignored,
    Handled,
    Execute(Command),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Navigation {
    activity: Activity,
    has_access_keys: bool,
    is_alt_held: bool,
    ignores_alt_release: bool,
}

impl Navigation {
    #[cfg(test)]
    pub(crate) const fn activity(&self) -> Activity {
        self.activity
    }

    pub(crate) const fn is_active(&self) -> bool {
        match self.activity {
            Activity::Inactive => false,
            Activity::Focused { .. } | Activity::Open { .. } => true,
        }
    }

    pub(crate) const fn open_menu(&self) -> Option<usize> {
        match self.activity {
            Activity::Open { menu, .. } => Some(menu),
            Activity::Inactive | Activity::Focused { .. } => None,
        }
    }

    pub(crate) const fn selected_item(&self) -> Option<usize> {
        match self.activity {
            Activity::Open { selected, .. } => selected,
            Activity::Inactive | Activity::Focused { .. } => None,
        }
    }

    pub(crate) const fn focused_button(&self) -> Option<usize> {
        match self.activity {
            Activity::Focused { button } => Some(button),
            Activity::Inactive | Activity::Open { .. } => None,
        }
    }

    pub(crate) const fn is_access_key_navigation(&self) -> bool {
        self.has_access_keys
    }

    pub(crate) fn highlights_button_access_key(&self, button: usize) -> bool {
        self.is_alt_held || (self.has_access_keys && self.open_menu() != Some(button))
    }

    pub(crate) const fn deactivate(&mut self) {
        self.activity = Activity::Inactive;
        self.has_access_keys = false;
    }

    pub(crate) const fn activate_from_keyboard(&mut self) {
        if !self.is_active() {
            self.activity = Activity::Focused { button: 0 };
            self.has_access_keys = true;
        }
    }

    fn open(&mut self, menu: usize, initial: InitialSelection, menus: &[Menu]) {
        let selected = match initial {
            InitialSelection::FirstItem => menus.get(menu).and_then(Menu::first_selectable),
            InitialSelection::Nothing => None,
        };
        self.activity = Activity::Open { menu, selected };
    }

    fn execute(&mut self, menu: usize, item: usize, menus: &[Menu]) -> Option<Command> {
        let menu = menus.get(menu)?;
        if !menu.is_selectable(item) {
            return None;
        }
        let command = menu.item(item)?.command;
        self.deactivate();
        Some(command)
    }

    pub(crate) fn button_clicked(&mut self, button: usize, menus: &[Menu]) {
        if self.open_menu() == Some(button) {
            self.deactivate();
        } else {
            self.open(button, InitialSelection::FirstItem, menus);
        }
    }

    pub(crate) fn button_hovered(&mut self, button: usize, menus: &[Menu]) {
        match self.activity {
            Activity::Inactive => {}
            Activity::Focused { .. } => self.activity = Activity::Focused { button },
            Activity::Open { menu, .. } => {
                if menu != button {
                    self.open(button, InitialSelection::Nothing, menus);
                }
            }
        }
    }

    pub(crate) fn item_hovered(&mut self, item: usize, menus: &[Menu]) {
        if let Activity::Open { menu, .. } = self.activity
            && menus.get(menu).is_some_and(|open| open.is_selectable(item))
        {
            self.activity = Activity::Open {
                menu,
                selected: Some(item),
            };
        }
    }

    pub(crate) fn item_unhovered(&mut self, item: usize) {
        if let Activity::Open { menu, selected } = self.activity
            && selected == Some(item)
        {
            self.activity = Activity::Open {
                menu,
                selected: None,
            };
        }
    }

    pub(crate) fn item_clicked(&mut self, item: usize, menus: &[Menu]) -> Option<Command> {
        let menu = self.open_menu()?;
        self.execute(menu, item, menus)
    }

    pub(crate) const fn modifiers_changed(&mut self, held: HeldModifiers) {
        match held {
            HeldModifiers::AltOnly => {
                if !self.is_alt_held {
                    self.is_alt_held = true;
                    if self.open_menu().is_some() {
                        self.deactivate();
                        self.ignores_alt_release = true;
                    }
                }
            }
            HeldModifiers::Nothing | HeldModifiers::Other => self.is_alt_held = false,
        }
    }

    pub(crate) const fn alt_released(&mut self) {
        self.is_alt_held = false;
        if mem::replace(&mut self.ignores_alt_release, false) {
            return;
        }
        if self.is_active() {
            self.deactivate();
        } else {
            self.activate_from_keyboard();
        }
    }

    pub(crate) const fn cancel_alt(&mut self) {
        self.is_alt_held = false;
        self.ignores_alt_release = false;
    }

    pub(crate) const fn other_key_pressed(&mut self) {
        self.ignores_alt_release = false;
    }

    pub(crate) const fn window_deactivated(&mut self) {
        self.cancel_alt();
        self.deactivate();
    }

    pub(crate) fn open_by_access_key(&mut self, key: &str, menus: &[Menu]) -> bool {
        let Some(menu) = find_menu_by_access_key(menus, key) else {
            return false;
        };
        if !menus.get(menu).is_some_and(|found| found.is_enabled) {
            return false;
        }
        self.open(menu, InitialSelection::FirstItem, menus);
        self.has_access_keys = true;
        true
    }

    pub(crate) fn key_pressed(&mut self, key: MenuKey<'_>, menus: &[Menu]) -> KeyOutcome {
        match self.activity {
            Activity::Inactive => KeyOutcome::Ignored,
            Activity::Focused { button } => self.key_on_button(button, key, menus),
            Activity::Open { menu, selected } => self.key_in_menu(menu, selected, key, menus),
        }
    }

    fn key_on_button(&mut self, button: usize, key: MenuKey<'_>, menus: &[Menu]) -> KeyOutcome {
        match key {
            MenuKey::Escape => self.deactivate(),
            MenuKey::Left => self.focus_adjacent(button, Direction::Previous, menus),
            MenuKey::Right => self.focus_adjacent(button, Direction::Next, menus),
            MenuKey::Down | MenuKey::Activate => {
                self.open(button, InitialSelection::FirstItem, menus);
            }
            MenuKey::Character(character) => return self.top_level_access_key(character, menus),
            MenuKey::Up | MenuKey::Home | MenuKey::End => return KeyOutcome::Ignored,
        }
        KeyOutcome::Handled
    }

    fn focus_adjacent(&mut self, button: usize, direction: Direction, menus: &[Menu]) {
        self.activity = Activity::Focused {
            button: adjacent_menu(menus, button, direction),
        };
    }

    fn top_level_access_key(&mut self, character: &str, menus: &[Menu]) -> KeyOutcome {
        if self.has_access_keys && self.open_by_access_key(character, menus) {
            KeyOutcome::Handled
        } else {
            KeyOutcome::Ignored
        }
    }

    fn key_in_menu(
        &mut self,
        menu: usize,
        selected: Option<usize>,
        key: MenuKey<'_>,
        menus: &[Menu],
    ) -> KeyOutcome {
        let Some(open) = menus.get(menu) else {
            return KeyOutcome::Ignored;
        };
        let moved = match key {
            MenuKey::Up => open.next_selectable(selected, Direction::Previous),
            MenuKey::Down => open.next_selectable(selected, Direction::Next),
            MenuKey::Home => open.first_selectable(),
            MenuKey::End => open.last_selectable(),
            MenuKey::Activate => return self.activate_selected(menu, selected, menus),
            MenuKey::Escape => {
                self.activity = Activity::Focused { button: menu };
                return KeyOutcome::Handled;
            }
            MenuKey::Left => return self.open_adjacent(menu, Direction::Previous, menus),
            MenuKey::Right => return self.open_adjacent(menu, Direction::Next, menus),
            MenuKey::Character(character) => {
                return self.access_key_in_menu(menu, character, menus);
            }
        };
        if let Some(item) = moved {
            self.activity = Activity::Open {
                menu,
                selected: Some(item),
            };
        }
        KeyOutcome::Handled
    }

    fn activate_selected(
        &mut self,
        menu: usize,
        selected: Option<usize>,
        menus: &[Menu],
    ) -> KeyOutcome {
        selected
            .and_then(|item| self.execute(menu, item, menus))
            .map_or(KeyOutcome::Handled, KeyOutcome::Execute)
    }

    fn open_adjacent(&mut self, menu: usize, direction: Direction, menus: &[Menu]) -> KeyOutcome {
        let adjacent = adjacent_menu(menus, menu, direction);
        self.open(adjacent, InitialSelection::FirstItem, menus);
        KeyOutcome::Handled
    }

    fn access_key_in_menu(&mut self, menu: usize, character: &str, menus: &[Menu]) -> KeyOutcome {
        if !self.has_access_keys {
            return KeyOutcome::Ignored;
        }
        let executed = menus
            .get(menu)
            .and_then(|open| open.find_by_access_key(character))
            .and_then(|item| self.execute(menu, item, menus));
        match executed {
            Some(command) => KeyOutcome::Execute(command),
            None => self.top_level_access_key(character, menus),
        }
    }
}

#[cfg(test)]
mod tests;
