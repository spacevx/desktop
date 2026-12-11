use desktop_storage::preferences;

use crate::{StateError, Storage};

const DISCARD_CHANGES_KEY: &str = "confirmDiscardChanges";
const DISCARD_CHANGES_PERMANENTLY_KEY: &str = "confirmDiscardChangesPermanentlyKey";
const DISCARD_STASH_KEY: &str = "confirmDiscardStash";
const UNDO_COMMIT_KEY: &str = "confirmUndoCommit";
const CHECKOUT_COMMIT_KEY: &str = "confirmCheckoutCommit";
const FORCE_PUSH_KEY: &str = "confirmForcePush";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Confirmation {
    DiscardChanges,
    DiscardChangesPermanently,
    DiscardStash,
    UndoCommit,
    CheckoutCommit,
    ForcePush,
}

impl Confirmation {
    const fn key(self) -> &'static str {
        match self {
            Self::DiscardChanges => DISCARD_CHANGES_KEY,
            Self::DiscardChangesPermanently => DISCARD_CHANGES_PERMANENTLY_KEY,
            Self::DiscardStash => DISCARD_STASH_KEY,
            Self::UndoCommit => UNDO_COMMIT_KEY,
            Self::CheckoutCommit => CHECKOUT_COMMIT_KEY,
            Self::ForcePush => FORCE_PUSH_KEY,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Confirmations {
    pub discard_changes: bool,
    pub discard_changes_permanently: bool,
    pub discard_stash: bool,
    pub commit_operations: CommitConfirmations,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CommitConfirmations {
    pub undo_commit: bool,
    pub checkout_commit: bool,
    pub force_push: bool,
}

impl Default for CommitConfirmations {
    fn default() -> Self {
        Self {
            undo_commit: true,
            checkout_commit: true,
            force_push: true,
        }
    }
}

impl Default for Confirmations {
    fn default() -> Self {
        Self {
            discard_changes: true,
            discard_changes_permanently: true,
            discard_stash: true,
            commit_operations: CommitConfirmations::default(),
        }
    }
}

impl Confirmations {
    pub const fn is_asking(&self, confirmation: Confirmation) -> bool {
        match confirmation {
            Confirmation::DiscardChanges => self.discard_changes,
            Confirmation::DiscardChangesPermanently => self.discard_changes_permanently,
            Confirmation::DiscardStash => self.discard_stash,
            Confirmation::UndoCommit => self.commit_operations.undo_commit,
            Confirmation::CheckoutCommit => self.commit_operations.checkout_commit,
            Confirmation::ForcePush => self.commit_operations.force_push,
        }
    }

    pub const fn set(&mut self, confirmation: Confirmation, is_asking: bool) {
        match confirmation {
            Confirmation::DiscardChanges => self.discard_changes = is_asking,
            Confirmation::DiscardChangesPermanently => self.discard_changes_permanently = is_asking,
            Confirmation::DiscardStash => self.discard_stash = is_asking,
            Confirmation::UndoCommit => self.commit_operations.undo_commit = is_asking,
            Confirmation::CheckoutCommit => self.commit_operations.checkout_commit = is_asking,
            Confirmation::ForcePush => self.commit_operations.force_push = is_asking,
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
        commit_operations: CommitConfirmations {
            undo_commit: stored(storage, Confirmation::UndoCommit)?,
            checkout_commit: stored(storage, Confirmation::CheckoutCommit)?,
            force_push: stored(storage, Confirmation::ForcePush)?,
        },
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
        assert!(loaded.is_asking(Confirmation::UndoCommit));
    }

    #[test]
    fn remembers_the_commit_operation_confirmations() {
        let storage = Storage::new(Database::open_in_memory().unwrap());
        save_confirmation(&storage, Confirmation::CheckoutCommit, false).unwrap();
        save_confirmation(&storage, Confirmation::ForcePush, false).unwrap();

        let loaded = load_confirmations(&storage).unwrap();
        assert!(loaded.is_asking(Confirmation::UndoCommit));
        assert!(!loaded.is_asking(Confirmation::CheckoutCommit));
        assert!(!loaded.is_asking(Confirmation::ForcePush));
        assert!(!loaded.commit_operations.force_push);
    }

    #[test]
    fn updates_one_confirmation_at_a_time() {
        let mut confirmations = Confirmations::default();
        confirmations.set(Confirmation::DiscardChangesPermanently, false);
        assert!(!confirmations.discard_changes_permanently);
        assert!(confirmations.discard_changes);
    }
}
