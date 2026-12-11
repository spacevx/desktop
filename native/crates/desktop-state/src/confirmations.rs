use desktop_storage::preferences;

use crate::{StateError, Storage};

const DISCARD_CHANGES_KEY: &str = "confirmDiscardChanges";
const DISCARD_CHANGES_PERMANENTLY_KEY: &str = "confirmDiscardChangesPermanentlyKey";
const DISCARD_STASH_KEY: &str = "confirmDiscardStash";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Confirmation {
    DiscardChanges,
    DiscardChangesPermanently,
    DiscardStash,
}

impl Confirmation {
    const fn key(self) -> &'static str {
        match self {
            Self::DiscardChanges => DISCARD_CHANGES_KEY,
            Self::DiscardChangesPermanently => DISCARD_CHANGES_PERMANENTLY_KEY,
            Self::DiscardStash => DISCARD_STASH_KEY,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Confirmations {
    pub discard_changes: bool,
    pub discard_changes_permanently: bool,
    pub discard_stash: bool,
}

impl Default for Confirmations {
    fn default() -> Self {
        Self {
            discard_changes: true,
            discard_changes_permanently: true,
            discard_stash: true,
        }
    }
}

impl Confirmations {
    pub const fn is_asking(&self, confirmation: Confirmation) -> bool {
        match confirmation {
            Confirmation::DiscardChanges => self.discard_changes,
            Confirmation::DiscardChangesPermanently => self.discard_changes_permanently,
            Confirmation::DiscardStash => self.discard_stash,
        }
    }

    pub const fn set(&mut self, confirmation: Confirmation, is_asking: bool) {
        match confirmation {
            Confirmation::DiscardChanges => self.discard_changes = is_asking,
            Confirmation::DiscardChangesPermanently => self.discard_changes_permanently = is_asking,
            Confirmation::DiscardStash => self.discard_stash = is_asking,
        }
    }
}

fn stored(storage: &Storage, confirmation: Confirmation) -> Result<bool, StateError> {
    let value = storage.run(|database| preferences::get_boolean(database, confirmation.key()))?;
    Ok(value.unwrap_or(true))
}

pub fn load_confirmations(storage: &Storage) -> Result<Confirmations, StateError> {
    Ok(Confirmations {
        discard_changes: stored(storage, Confirmation::DiscardChanges)?,
        discard_changes_permanently: stored(storage, Confirmation::DiscardChangesPermanently)?,
        discard_stash: stored(storage, Confirmation::DiscardStash)?,
    })
}

pub fn save_confirmation(
    storage: &Storage,
    confirmation: Confirmation,
    is_asking: bool,
) -> Result<(), StateError> {
    storage.run(|database| preferences::set_boolean(database, confirmation.key(), is_asking))
}

#[cfg(test)]
mod tests {
    use desktop_storage::Database;

    use super::{Confirmation, Confirmations, load_confirmations, save_confirmation};
    use crate::Storage;

    #[test]
    fn every_confirmation_is_asked_until_turned_off() {
        let storage = Storage::new(Database::open_in_memory().unwrap());
        assert_eq!(
            load_confirmations(&storage).unwrap(),
            Confirmations::default()
        );

        save_confirmation(&storage, Confirmation::DiscardStash, false).unwrap();
        save_confirmation(&storage, Confirmation::DiscardChanges, false).unwrap();

        let loaded = load_confirmations(&storage).unwrap();
        assert!(!loaded.is_asking(Confirmation::DiscardStash));
        assert!(!loaded.is_asking(Confirmation::DiscardChanges));
        assert!(loaded.is_asking(Confirmation::DiscardChangesPermanently));
    }

    #[test]
    fn updates_one_confirmation_at_a_time() {
        let mut confirmations = Confirmations::default();
        confirmations.set(Confirmation::DiscardChangesPermanently, false);
        assert!(!confirmations.discard_changes_permanently);
        assert!(confirmations.discard_changes);
    }
}
