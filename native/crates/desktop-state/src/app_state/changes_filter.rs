use desktop_storage::preferences;
use gpui_kit::Context;

use super::AppState;
use crate::{ChangesFilterVisibility, StateError, Storage};

const SHOW_CHANGES_FILTER_KEY: &str = "show-changes-filter";
const CONFIRM_COMMIT_FILTERED_CHANGES_KEY: &str = "confirmCommitFilteredChangesKey";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FilteredCommitConfirmation {
    #[default]
    Ask,
    Skip,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct ChangesFilterPreferences {
    visibility: ChangesFilterVisibility,
    confirmation: FilteredCommitConfirmation,
}

impl ChangesFilterPreferences {
    pub(super) fn load(storage: &Storage) -> Result<Self, StateError> {
        let (is_shown, should_confirm) = storage.run(|database| {
            let is_shown = preferences::get_boolean(database, SHOW_CHANGES_FILTER_KEY)?;
            let should_confirm =
                preferences::get_boolean(database, CONFIRM_COMMIT_FILTERED_CHANGES_KEY)?;
            Ok((is_shown, should_confirm))
        })?;
        Ok(Self {
            visibility: match is_shown {
                Some(false) => ChangesFilterVisibility::Hidden,
                Some(true) | None => ChangesFilterVisibility::Shown,
            },
            confirmation: match should_confirm {
                Some(false) => FilteredCommitConfirmation::Skip,
                Some(true) | None => FilteredCommitConfirmation::Ask,
            },
        })
    }
}

impl AppState {
    pub const fn changes_filter_visibility(&self) -> ChangesFilterVisibility {
        self.changes_filter.visibility
    }

    pub fn toggle_changes_filter(&mut self, cx: &mut Context<'_, Self>) {
        let visibility = self.changes_filter.visibility.toggled();
        self.changes_filter.visibility = visibility;
        cx.notify();
        let is_shown = visibility == ChangesFilterVisibility::Shown;
        self.persist(cx, move |storage| {
            storage.run(|database| {
                preferences::set_boolean(database, SHOW_CHANGES_FILTER_KEY, is_shown)
            })
        });
    }

    pub const fn filtered_commit_confirmation(&self) -> FilteredCommitConfirmation {
        self.changes_filter.confirmation
    }

    pub fn set_filtered_commit_confirmation(
        &mut self,
        confirmation: FilteredCommitConfirmation,
        cx: &mut Context<'_, Self>,
    ) {
        if self.changes_filter.confirmation == confirmation {
            return;
        }
        self.changes_filter.confirmation = confirmation;
        cx.notify();
        let should_confirm = confirmation == FilteredCommitConfirmation::Ask;
        self.persist(cx, move |storage| {
            storage.run(|database| {
                preferences::set_boolean(
                    database,
                    CONFIRM_COMMIT_FILTERED_CHANGES_KEY,
                    should_confirm,
                )
            })
        });
    }
}

#[cfg(test)]
mod tests {
    use desktop_storage::{Database, preferences};

    use super::{
        CONFIRM_COMMIT_FILTERED_CHANGES_KEY, ChangesFilterPreferences, FilteredCommitConfirmation,
        SHOW_CHANGES_FILTER_KEY,
    };
    use crate::{ChangesFilterVisibility, Storage};

    #[test]
    fn shows_the_filter_and_asks_by_default() {
        let storage = Storage::new(Database::open_in_memory().unwrap());
        let loaded = ChangesFilterPreferences::load(&storage).unwrap();
        assert_eq!(loaded.visibility, ChangesFilterVisibility::Shown);
        assert_eq!(loaded.confirmation, FilteredCommitConfirmation::Ask);
    }

    #[test]
    fn reads_the_stored_choices() {
        let storage = Storage::new(Database::open_in_memory().unwrap());
        storage
            .run(|database| {
                preferences::set_boolean(database, SHOW_CHANGES_FILTER_KEY, false)?;
                preferences::set_boolean(database, CONFIRM_COMMIT_FILTERED_CHANGES_KEY, false)
            })
            .unwrap();
        let loaded = ChangesFilterPreferences::load(&storage).unwrap();
        assert_eq!(loaded.visibility, ChangesFilterVisibility::Hidden);
        assert_eq!(loaded.confirmation, FilteredCommitConfirmation::Skip);
    }
}
