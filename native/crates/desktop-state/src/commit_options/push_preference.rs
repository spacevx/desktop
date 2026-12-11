use desktop_models::Repository;
use desktop_storage::preferences;

use super::PushAfterCommit;
use crate::{StateError, Storage};

const KEY_PREFIX: &str = "automatic-commit-push-";

pub fn push_after_commit_key(repository: &Repository) -> Option<String> {
    (repository.id >= 0).then(|| format!("{KEY_PREFIX}{}", repository.id))
}

pub fn load_push_after_commit(
    storage: &Storage,
    repository: &Repository,
) -> Result<PushAfterCommit, StateError> {
    let Some(key) = push_after_commit_key(repository) else {
        return Ok(PushAfterCommit::Disabled);
    };
    let stored = storage.run(|database| preferences::get_boolean(database, &key))?;
    Ok(PushAfterCommit::from_enabled(stored == Some(true)))
}

pub(crate) fn store_push_after_commit(
    storage: &Storage,
    repository: &Repository,
    push: PushAfterCommit,
) -> Result<(), StateError> {
    let Some(key) = push_after_commit_key(repository) else {
        return Ok(());
    };
    storage.run(|database| preferences::set_boolean(database, &key, push.is_enabled()))
}
