use desktop_git::{Git, get_all_tags};
use desktop_models::Repository;
use desktop_storage::preferences;

use crate::{
    NetworkOperation, NetworkRequest, ProgressSender, StateError, Storage, run_network_operation,
};

fn key(repository_id: i64) -> String {
    format!("tags-to-push-{repository_id}")
}

pub fn stored_tags_to_push(
    storage: &Storage,
    repository_id: i64,
) -> Result<Vec<String>, StateError> {
    storage.run(|database| preferences::get_string_list(database, &key(repository_id)))
}

pub fn store_tags_to_push(
    storage: &Storage,
    repository_id: i64,
    tags: &[String],
) -> Result<(), StateError> {
    let key = key(repository_id);
    storage.run(|database| {
        if tags.is_empty() {
            preferences::remove(database, &key)
        } else {
            preferences::set_string_list(database, &key, tags)
        }
    })
}

pub fn add_tag_to_push(
    storage: &Storage,
    repository_id: i64,
    name: &str,
) -> Result<(), StateError> {
    let mut tags = stored_tags_to_push(storage, repository_id)?;
    tags.push(name.to_owned());
    store_tags_to_push(storage, repository_id, &tags)
}

pub fn remove_tag_to_push(
    storage: &Storage,
    repository_id: i64,
    name: &str,
) -> Result<(), StateError> {
    let mut tags = stored_tags_to_push(storage, repository_id)?;
    tags.retain(|tag| tag != name);
    store_tags_to_push(storage, repository_id, &tags)
}

pub fn clear_tags_to_push(storage: &Storage, repository_id: i64) -> Result<(), StateError> {
    store_tags_to_push(storage, repository_id, &[])
}

async fn existing_tags_to_push(
    git: &Git,
    storage: &Storage,
    repository: &Repository,
) -> Result<Vec<String>, StateError> {
    let stored = stored_tags_to_push(storage, repository.id)?;
    if stored.is_empty() {
        return Ok(stored);
    }
    let local = get_all_tags(git, repository).await?;
    let (kept, missing): (Vec<String>, Vec<String>) =
        stored.into_iter().partition(|tag| local.contains_key(tag));
    if !missing.is_empty() {
        store_tags_to_push(storage, repository.id, &kept)?;
    }
    Ok(kept)
}

pub async fn run_network_operation_with_tags(
    git: &Git,
    storage: &Storage,
    repository: &Repository,
    mut request: NetworkRequest,
    sender: ProgressSender,
) -> Result<(), StateError> {
    let is_push = request.operation == NetworkOperation::Push;
    if is_push {
        request.tags = existing_tags_to_push(git, storage, repository).await?;
    }
    run_network_operation(git, repository, &request, sender).await?;
    if is_push && !request.tags.is_empty() {
        clear_tags_to_push(storage, repository.id)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use desktop_storage::Database;

    use super::{
        add_tag_to_push, clear_tags_to_push, remove_tag_to_push, store_tags_to_push,
        stored_tags_to_push,
    };
    use crate::Storage;

    const NONE: [&str; 0] = [];

    #[test]
    fn remembers_the_tags_of_each_repository() {
        let storage = Storage::new(Database::open_in_memory().unwrap());
        assert_eq!(stored_tags_to_push(&storage, 1).unwrap(), NONE);
        add_tag_to_push(&storage, 1, "v1").unwrap();
        add_tag_to_push(&storage, 1, "v2").unwrap();
        add_tag_to_push(&storage, 2, "other").unwrap();
        assert_eq!(stored_tags_to_push(&storage, 1).unwrap(), ["v1", "v2"]);
        remove_tag_to_push(&storage, 1, "v1").unwrap();
        assert_eq!(stored_tags_to_push(&storage, 1).unwrap(), ["v2"]);
        clear_tags_to_push(&storage, 1).unwrap();
        assert_eq!(stored_tags_to_push(&storage, 1).unwrap(), NONE);
        assert_eq!(stored_tags_to_push(&storage, 2).unwrap(), ["other"]);
    }

    #[test]
    fn forgets_the_key_when_no_tag_is_left() {
        let storage = Storage::new(Database::open_in_memory().unwrap());
        store_tags_to_push(&storage, 3, &["v1".to_owned()]).unwrap();
        store_tags_to_push(&storage, 3, &[]).unwrap();
        let raw = storage
            .run(|database| desktop_storage::preferences::get_string(database, "tags-to-push-3"))
            .unwrap();
        assert_eq!(raw, None);
    }
}
