use desktop_state::{DiffRangeType, discard_label};
use desktop_win::context_menu::{self, Availability, Entry, MenuOwner};
use gpui_kit::{App, Window};

const COPY_LABEL: &str = "Copy";
const SELECT_ALL_LABEL: &str = "Select all";
const EXPAND_WHOLE_FILE_LABEL: &str = "Expand whole file";
const COLLAPSE_EXPANDED_LINES_LABEL: &str = "Collapse expanded lines";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MenuAction {
    ExpandWholeFile,
    CollapseExpandedLines,
    Discard { from: usize, length: usize },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum MenuEntry {
    Separator,
    Item {
        label: String,
        action: Option<MenuAction>,
    },
}

impl MenuEntry {
    fn disabled(label: impl Into<String>) -> Self {
        Self::Item {
            label: label.into(),
            action: None,
        }
    }

    fn native(&self) -> Entry {
        match self {
            Self::Separator => Entry::Separator,
            Self::Item { label, action } => Entry::Item {
                label: label.clone(),
                availability: match action {
                    Some(_) => Availability::Enabled,
                    None => Availability::Disabled,
                },
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ExpandMenu {
    Unavailable,
    Expandable { can_expand_whole: bool },
    Expanded,
}

fn expand_entry(menu: ExpandMenu) -> Option<MenuEntry> {
    match menu {
        ExpandMenu::Unavailable => None,
        ExpandMenu::Expandable { can_expand_whole } => Some(MenuEntry::Item {
            label: EXPAND_WHOLE_FILE_LABEL.to_owned(),
            action: can_expand_whole.then_some(MenuAction::ExpandWholeFile),
        }),
        ExpandMenu::Expanded => Some(MenuEntry::Item {
            label: COLLAPSE_EXPANDED_LINES_LABEL.to_owned(),
            action: Some(MenuAction::CollapseExpandedLines),
        }),
    }
}

pub(super) fn discard_entries(
    range_type: DiffRangeType,
    from: usize,
    length: usize,
) -> Vec<MenuEntry> {
    vec![MenuEntry::Item {
        label: discard_label(range_type, length),
        action: Some(MenuAction::Discard { from, length }),
    }]
}

pub(super) fn text_entries(menu: ExpandMenu) -> Vec<MenuEntry> {
    let mut entries = vec![
        MenuEntry::disabled(COPY_LABEL),
        MenuEntry::disabled(SELECT_ALL_LABEL),
    ];
    if let Some(entry) = expand_entry(menu) {
        entries.push(MenuEntry::Separator);
        entries.push(entry);
    }
    entries
}

pub(super) fn expansion_entries(menu: ExpandMenu) -> Vec<MenuEntry> {
    expand_entry(menu).into_iter().collect()
}

pub(super) fn show(
    entries: Vec<MenuEntry>,
    on_action: impl FnOnce(MenuAction, &mut App) + 'static,
    window: &Window,
    cx: &mut App,
) {
    if entries.is_empty() {
        return;
    }
    let owner = match MenuOwner::of(window) {
        Ok(owner) => owner,
        Err(error) => {
            log::error!("cannot open the diff context menu: {error}");
            return;
        }
    };
    let native: Vec<Entry> = entries.iter().map(MenuEntry::native).collect();
    cx.spawn(async move |cx| {
        let chosen = match context_menu::show(owner, &native) {
            Ok(chosen) => chosen,
            Err(error) => {
                log::error!("cannot show the diff context menu: {error}");
                return;
            }
        };
        let action = chosen.and_then(|index| match entries.get(index) {
            Some(MenuEntry::Item { action, .. }) => *action,
            Some(MenuEntry::Separator) | None => None,
        });
        if let Some(action) = action {
            cx.update(|cx| on_action(action, cx));
        }
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use desktop_state::DiffRangeType;

    use super::{ExpandMenu, MenuAction, MenuEntry, discard_entries, text_entries};

    #[test]
    fn discards_the_clicked_range() {
        let entries = discard_entries(DiffRangeType::Mixed, 4, 3);
        assert_eq!(
            entries,
            [MenuEntry::Item {
                label: "Discard modified lines…".to_owned(),
                action: Some(MenuAction::Discard { from: 4, length: 3 }),
            }]
        );
    }

    #[test]
    fn offers_to_expand_or_collapse_the_whole_file() {
        assert_eq!(text_entries(ExpandMenu::Unavailable).len(), 2);
        let expandable = text_entries(ExpandMenu::Expandable {
            can_expand_whole: false,
        });
        assert_eq!(
            expandable.last(),
            Some(&MenuEntry::Item {
                label: "Expand whole file".to_owned(),
                action: None,
            })
        );
        let expanded = text_entries(ExpandMenu::Expanded);
        assert_eq!(
            expanded.last(),
            Some(&MenuEntry::Item {
                label: "Collapse expanded lines".to_owned(),
                action: Some(MenuAction::CollapseExpandedLines),
            })
        );
    }
}
