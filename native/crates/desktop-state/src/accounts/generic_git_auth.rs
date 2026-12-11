use desktop_github::{generic_username_key, key_for_endpoint};
use desktop_storage::preferences;

use super::SecureStore;
use crate::{StateError, Storage};

pub fn generic_username(storage: &Storage, endpoint: &str) -> Result<Option<String>, StateError> {
    let key = generic_username_key(endpoint);
    storage.run(|database| preferences::get_string(database, &key))
}

pub fn set_generic_username(
    storage: &Storage,
    endpoint: &str,
    username: &str,
) -> Result<(), StateError> {
    let key = generic_username_key(endpoint);
    storage.run(|database| preferences::set_string(database, &key, username))
}

pub fn set_generic_password(
    secure_store: &dyn SecureStore,
    endpoint: &str,
    username: &str,
    password: &str,
) -> Result<(), StateError> {
    secure_store.set_item(&key_for_endpoint(endpoint), username, password)
}

pub fn set_generic_credential(
    storage: &Storage,
    secure_store: &dyn SecureStore,
    endpoint: &str,
    username: &str,
    password: &str,
) -> Result<(), StateError> {
    set_generic_username(storage, endpoint, username)?;
    set_generic_password(secure_store, endpoint, username, password)
}

pub fn generic_password(
    secure_store: &dyn SecureStore,
    endpoint: &str,
    username: &str,
) -> Result<Option<String>, StateError> {
    secure_store.get_item(&key_for_endpoint(endpoint), username)
}

pub fn delete_generic_credential(
    storage: &Storage,
    secure_store: &dyn SecureStore,
    endpoint: &str,
    username: &str,
) -> Result<(), StateError> {
    let key = generic_username_key(endpoint);
    storage.run(|database| preferences::remove(database, &key))?;
    secure_store.delete_item(&key_for_endpoint(endpoint), username)
}

#[cfg(test)]
mod tests {
    use desktop_storage::Database;

    use super::*;
    use crate::accounts::MemorySecureStore;

    const ENDPOINT: &str = "https://git.example.com";

    #[test]
    fn remembers_the_username_and_password_of_a_host() {
        let storage = Storage::new(Database::open_in_memory().unwrap());
        let store = MemorySecureStore::default();
        set_generic_credential(&storage, &store, ENDPOINT, "mona", "hunter2").unwrap();
        assert_eq!(
            generic_username(&storage, ENDPOINT).unwrap().as_deref(),
            Some("mona")
        );
        assert_eq!(
            generic_password(&store, ENDPOINT, "mona")
                .unwrap()
                .as_deref(),
            Some("hunter2")
        );
        delete_generic_credential(&storage, &store, ENDPOINT, "mona").unwrap();
        assert_eq!(generic_username(&storage, ENDPOINT).unwrap(), None);
        assert_eq!(generic_password(&store, ENDPOINT, "mona").unwrap(), None);
    }
}
