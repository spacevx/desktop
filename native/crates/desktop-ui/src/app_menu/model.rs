use std::ops::Range;

use gpui_kit::SharedString;

use super::{
    availability::MenuContext,
    definition::{EntryDefinition, MENUS, MenuDefinition, MenuScope},
    labels,
};
use crate::actions::Command;

const ACCESS_KEY_MARKER: char = '&';

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Direction {
    Previous,
    Next,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct AccessKey {
    pub(crate) character: char,
    pub(crate) range: Range<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct AccessText {
    pub(crate) text: SharedString,
    pub(crate) access_key: Option<AccessKey>,
}

impl AccessText {
    pub(crate) fn parse(label: &str) -> Self {
        let mut text = String::with_capacity(label.len());
        let mut access_key = None;
        let mut characters = label.chars();
        while let Some(character) = characters.next() {
            if character != ACCESS_KEY_MARKER {
                text.push(character);
                continue;
            }
            match characters.next() {
                Some(key) if key != ACCESS_KEY_MARKER && access_key.is_none() => {
                    let start = text.len();
                    text.push(key);
                    access_key = Some(AccessKey {
                        character: key,
                        range: start..text.len(),
                    });
                }
                Some(ACCESS_KEY_MARKER) | None => text.push(ACCESS_KEY_MARKER),
                Some(other) => {
                    text.push(ACCESS_KEY_MARKER);
                    text.push(other);
                }
            }
        }
        Self {
            text: SharedString::from(text),
            access_key,
        }
    }

    pub(crate) fn has_access_key(&self, key: &str) -> bool {
        self.access_key.as_ref().is_some_and(|access_key| {
            access_key
                .character
                .to_lowercase()
                .eq(key.chars().flat_map(char::to_lowercase))
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MenuItem {
    pub(crate) label: AccessText,
    pub(crate) command: Command,
    pub(crate) accelerator: Option<SharedString>,
    pub(crate) is_enabled: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum MenuEntry {
    Item(MenuItem),
    Separator,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Menu {
    pub(crate) label: AccessText,
    pub(crate) entries: Vec<MenuEntry>,
    pub(crate) is_enabled: bool,
}

impl Menu {
    fn build(definition: &MenuDefinition, context: &MenuContext) -> Self {
        let entries = definition
            .entries
            .iter()
            .map(|entry| match entry {
                EntryDefinition::Separator => MenuEntry::Separator,
                EntryDefinition::Item(item) => MenuEntry::Item(MenuItem {
                    label: AccessText::parse(&labels::item_label(item, context)),
                    command: item.command,
                    accelerator: item
                        .accelerator
                        .map(|accelerator| SharedString::from(accelerator.display_text())),
                    is_enabled: context.allows(item.rule, item.command),
                }),
            })
            .collect();
        Self {
            label: AccessText::parse(definition.label),
            entries,
            is_enabled: match definition.scope {
                MenuScope::Application => true,
                MenuScope::Repository => context.has_active_repository(),
            },
        }
    }

    pub(crate) fn item(&self, index: usize) -> Option<&MenuItem> {
        match self.entries.get(index)? {
            MenuEntry::Item(item) => Some(item),
            MenuEntry::Separator => None,
        }
    }

    pub(crate) fn is_selectable(&self, index: usize) -> bool {
        self.item(index).is_some_and(|item| item.is_enabled)
    }

    pub(crate) fn first_selectable(&self) -> Option<usize> {
        (0..self.entries.len()).find(|index| self.is_selectable(*index))
    }

    pub(crate) fn last_selectable(&self) -> Option<usize> {
        (0..self.entries.len())
            .rev()
            .find(|index| self.is_selectable(*index))
    }

    pub(crate) fn next_selectable(
        &self,
        current: Option<usize>,
        direction: Direction,
    ) -> Option<usize> {
        let count = self.entries.len();
        let last = count.checked_sub(1)?;
        let start = current.unwrap_or(match direction {
            Direction::Next => last,
            Direction::Previous => 0,
        });
        (1..=count)
            .map(|step| match direction {
                Direction::Next => (start + step) % count,
                Direction::Previous => (start + count - step) % count,
            })
            .find(|candidate| Some(*candidate) != current && self.is_selectable(*candidate))
    }

    pub(crate) fn find_by_access_key(&self, key: &str) -> Option<usize> {
        (0..self.entries.len()).find(|index| {
            self.item(*index)
                .is_some_and(|item| item.label.has_access_key(key))
        })
    }
}

pub(crate) fn build_menus(context: &MenuContext) -> Vec<Menu> {
    MENUS
        .iter()
        .map(|definition| Menu::build(definition, context))
        .collect()
}

pub(crate) fn find_menu_by_access_key(menus: &[Menu], key: &str) -> Option<usize> {
    menus.iter().position(|menu| menu.label.has_access_key(key))
}

pub(crate) fn adjacent_menu(menus: &[Menu], current: usize, direction: Direction) -> usize {
    let count = menus.len().max(1);
    match direction {
        Direction::Next => (current + 1) % count,
        Direction::Previous => (current + count - 1) % count,
    }
}

#[cfg(test)]
mod tests;
