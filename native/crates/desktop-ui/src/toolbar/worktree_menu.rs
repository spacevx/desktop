use std::path::PathBuf;

use desktop_models::WorktreeEntry;
use desktop_state::{AppState, Foldout, Popup, WorktreePopup};
use desktop_win::context_menu::{self, Availability, Entry, MenuOwner};
use gpui_kit::{App, ClipboardItem, Window};

const NEW_WORKTREE_LABEL: &str = "New worktree…";
const RENAME_LABEL: &str = "Rename…";
const COPY_NAME_LABEL: &str = "Copy worktree name";
const COPY_PATH_LABEL: &str = "Copy worktree path";
const DELETE_LABEL: &str = "Delete…";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MenuSource {
    Row,
    Button,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum WorktreeAction {
    Create,
    Rename(PathBuf),
    Copy(String),
    Delete(PathBuf),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum MenuEntry {
    Separator,
    Item {
        label: &'static str,
        action: WorktreeAction,
        availability: Availability,
    },
}

impl MenuEntry {
    const fn item(label: &'static str, action: WorktreeAction, is_enabled: bool) -> Self {
        let availability = if is_enabled {
            Availability::Enabled
        } else {
            Availability::Disabled
        };
        Self::Item {
            label,
            action,
            availability,
        }
    }

    fn native(&self) -> Entry {
        match self {
            Self::Separator => Entry::Separator,
            Self::Item {
                label,
                availability,
                ..
            } => Entry::Item {
                label: (*label).to_owned(),
                availability: *availability,
            },
        }
    }
}

pub(super) fn worktree_menu(worktree: &WorktreeEntry, source: MenuSource) -> Vec<MenuEntry> {
    let can_mutate = !worktree.is_main() && !worktree.is_locked;
    let path = worktree.path.clone();
    let mut entries = Vec::new();
    match source {
        MenuSource::Row => {
            entries.push(MenuEntry::item(
                RENAME_LABEL,
                WorktreeAction::Rename(path.clone()),
                can_mutate,
            ));
        }
        MenuSource::Button => {
            entries.push(MenuEntry::item(
                NEW_WORKTREE_LABEL,
                WorktreeAction::Create,
                true,
            ));
            entries.push(MenuEntry::Separator);
        }
    }
    entries.push(MenuEntry::item(
        COPY_NAME_LABEL,
        WorktreeAction::Copy(worktree.display_name()),
        true,
    ));
    entries.push(MenuEntry::item(
        COPY_PATH_LABEL,
        WorktreeAction::Copy(path.to_string_lossy().into_owned()),
        true,
    ));
    entries.push(MenuEntry::Separator);
    let has_delete = source == MenuSource::Row || !worktree.is_main();
    if has_delete {
        entries.push(MenuEntry::item(
            DELETE_LABEL,
            WorktreeAction::Delete(path),
            can_mutate,
        ));
    }
    entries
}

pub(super) fn perform(action: WorktreeAction, cx: &mut App) {
    if let WorktreeAction::Copy(text) = action {
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        return;
    }
    AppState::global(cx).update(cx, |state, cx| {
        state.close_foldout(Foldout::Worktree, cx);
        match action {
            WorktreeAction::Create => {
                let popup = WorktreePopup::Add {
                    initial_branch_name: None,
                };
                state.show_popup(Popup::Worktree(Box::new(popup)), cx);
            }
            WorktreeAction::Rename(path) => {
                let popup = WorktreePopup::Rename { path };
                state.show_popup(Popup::Worktree(Box::new(popup)), cx);
            }
            WorktreeAction::Delete(path) => state.request_delete_worktree(path, None, cx),
            WorktreeAction::Copy(_) => {}
        }
    });
}

pub(super) fn open(worktree: &WorktreeEntry, source: MenuSource, window: &Window, cx: &mut App) {
    let owner = match MenuOwner::of(window) {
        Ok(owner) => owner,
        Err(error) => {
            log::error!("cannot open the worktree context menu: {error}");
            return;
        }
    };
    let entries = worktree_menu(worktree, source);
    cx.spawn(async move |cx| {
        let native: Vec<Entry> = entries.iter().map(MenuEntry::native).collect();
        let chosen = match context_menu::show(owner, &native) {
            Ok(chosen) => chosen,
            Err(error) => {
                log::error!("cannot show the worktree context menu: {error}");
                return;
            }
        };
        let action = chosen
            .and_then(|index| entries.into_iter().nth(index))
            .and_then(|entry| match entry {
                MenuEntry::Item { action, .. } => Some(action),
                MenuEntry::Separator => None,
            });
        if let Some(action) = action {
            cx.update(|cx| perform(action, cx));
        }
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use desktop_models::{WorktreeEntry, WorktreeKind};
    use desktop_win::context_menu::Availability;

    use super::{MenuEntry, MenuSource, WorktreeAction, worktree_menu};

    fn worktree(kind: WorktreeKind, is_locked: bool) -> WorktreeEntry {
        WorktreeEntry {
            path: PathBuf::from(r"C:\work\feature"),
            head: "0123456789abcdef0123456789abcdef01234567".to_owned(),
            branch: Some("refs/heads/feature".to_owned()),
            is_detached: false,
            kind,
            is_locked,
            is_prunable: false,
        }
    }

    fn labels(entries: &[MenuEntry]) -> Vec<&'static str> {
        entries
            .iter()
            .map(|entry| match entry {
                MenuEntry::Separator => "-",
                MenuEntry::Item { label, .. } => label,
            })
            .collect()
    }

    fn availability_of(entries: &[MenuEntry], wanted: &str) -> Availability {
        entries
            .iter()
            .find_map(|entry| match entry {
                MenuEntry::Item {
                    label,
                    availability,
                    ..
                } if *label == wanted => Some(*availability),
                MenuEntry::Item { .. } | MenuEntry::Separator => None,
            })
            .unwrap()
    }

    #[test]
    fn offers_rename_copy_and_delete_on_a_linked_row() {
        let entries = worktree_menu(&worktree(WorktreeKind::Linked, false), MenuSource::Row);
        assert_eq!(
            labels(&entries),
            [
                "Rename…",
                "Copy worktree name",
                "Copy worktree path",
                "-",
                "Delete…"
            ]
        );
        assert_eq!(availability_of(&entries, "Rename…"), Availability::Enabled);
        let MenuEntry::Item { action, .. } = &entries[1] else {
            panic!("expected an item");
        };
        assert_eq!(action, &WorktreeAction::Copy("feature".to_owned()));
    }

    #[test]
    fn disables_mutations_on_the_main_or_a_locked_worktree() {
        for (kind, is_locked) in [(WorktreeKind::Main, false), (WorktreeKind::Linked, true)] {
            let entries = worktree_menu(&worktree(kind, is_locked), MenuSource::Row);
            assert_eq!(availability_of(&entries, "Rename…"), Availability::Disabled);
            assert_eq!(availability_of(&entries, "Delete…"), Availability::Disabled);
        }
    }

    #[test]
    fn leads_the_button_menu_with_new_worktree() {
        let linked = worktree_menu(&worktree(WorktreeKind::Linked, false), MenuSource::Button);
        assert_eq!(
            labels(&linked),
            [
                "New worktree…",
                "-",
                "Copy worktree name",
                "Copy worktree path",
                "-",
                "Delete…"
            ]
        );
        let main = worktree_menu(&worktree(WorktreeKind::Main, false), MenuSource::Button);
        assert!(!labels(&main).contains(&"Delete…"));
    }
}
