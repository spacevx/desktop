use desktop_models::{AccountKind, Owner};
use rusqlite::{Row, params};

use crate::{Database, StorageError, columns, query};

pub(crate) const TABLE: &str = "owners";

const SELECT_BY_ID: &str = "SELECT id, login, endpoint, kind FROM owners WHERE id = ?1";
const SELECT_BY_KEY: &str = "SELECT id, login, endpoint, kind FROM owners WHERE key = ?1";
const UPSERT: &str = "INSERT INTO owners (key, login, endpoint, kind) VALUES (?1, ?2, ?3, ?4)
    ON CONFLICT (key) DO UPDATE SET
        login = excluded.login,
        endpoint = excluded.endpoint,
        kind = COALESCE(excluded.kind, owners.kind)
    RETURNING id, login, endpoint, kind";

pub fn owner_key(endpoint: &str, login: &str) -> String {
    format!("{endpoint}/users/{login}").to_lowercase()
}

fn read(row: &Row<'_>) -> Result<Owner, StorageError> {
    let kind: Option<String> = row.get("kind")?;
    Ok(Owner {
        login: row.get("login")?,
        endpoint: row.get("endpoint")?,
        id: row.get("id")?,
        kind: kind.as_deref().map(columns::account_kind).transpose()?,
    })
}

pub fn get(database: &Database, id: i64) -> Result<Option<Owner>, StorageError> {
    query::first(database, SELECT_BY_ID, [id], read)
}

pub fn find(
    database: &Database,
    endpoint: &str,
    login: &str,
) -> Result<Option<Owner>, StorageError> {
    query::first(database, SELECT_BY_KEY, [owner_key(endpoint, login)], read)
}

pub fn put(
    database: &Database,
    endpoint: &str,
    login: &str,
    kind: Option<AccountKind>,
) -> Result<Owner, StorageError> {
    let parameters = params![
        owner_key(endpoint, login),
        login,
        endpoint,
        kind.map(columns::account_kind_text),
    ];
    query::first(database, UPSERT, parameters, read)?
        .ok_or(rusqlite::Error::QueryReturnedNoRows.into())
}

#[cfg(test)]
mod tests {
    use desktop_models::AccountKind;

    use super::{find, get, owner_key, put};
    use crate::Database;

    const ENDPOINT: &str = "https://api.github.com";

    fn database() -> Database {
        Database::open_in_memory().unwrap()
    }

    #[test]
    fn builds_a_case_insensitive_key_from_the_endpoint_and_login() {
        assert_eq!(
            owner_key("https://API.github.com", "DeskTop"),
            "https://api.github.com/users/desktop"
        );
    }

    #[test]
    fn round_trips_an_owner() {
        let database = database();
        let owner = put(
            &database,
            ENDPOINT,
            "desktop",
            Some(AccountKind::Organization),
        )
        .unwrap();
        assert_eq!(owner.login, "desktop");
        assert_eq!(owner.endpoint, ENDPOINT);
        assert_eq!(owner.kind, Some(AccountKind::Organization));
        assert_eq!(get(&database, owner.id).unwrap(), Some(owner.clone()));
        assert_eq!(find(&database, ENDPOINT, "desktop").unwrap(), Some(owner));
    }

    #[test]
    fn returns_nothing_for_an_unknown_owner() {
        let database = database();
        assert_eq!(get(&database, 42).unwrap(), None);
        assert_eq!(find(&database, ENDPOINT, "nobody").unwrap(), None);
    }

    #[test]
    fn stores_an_owner_without_a_kind() {
        let database = database();
        let owner = put(&database, ENDPOINT, "someone", None).unwrap();
        assert_eq!(get(&database, owner.id).unwrap().unwrap().kind, None);
    }

    #[test]
    fn keeps_one_row_for_logins_that_differ_only_by_case() {
        let database = database();
        let lower = put(&database, ENDPOINT, "desktop", None).unwrap();
        let mixed = put(&database, ENDPOINT, "DeskTop", None).unwrap();
        assert_eq!(lower.id, mixed.id);
        assert_eq!(mixed.login, "DeskTop");
        let stored = find(&database, ENDPOINT, "DESKTOP").unwrap().unwrap();
        assert_eq!(stored.login, "DeskTop");
    }

    #[test]
    fn separates_the_same_login_on_two_endpoints() {
        let database = database();
        let dotcom = put(&database, ENDPOINT, "desktop", None).unwrap();
        let enterprise = put(&database, "https://ghe.example.com/api/v3", "desktop", None).unwrap();
        assert_ne!(dotcom.id, enterprise.id);
    }

    #[test]
    fn fills_in_a_kind_that_was_unknown() {
        let database = database();
        let unknown = put(&database, ENDPOINT, "desktop", None).unwrap();
        let known = put(
            &database,
            ENDPOINT,
            "desktop",
            Some(AccountKind::Organization),
        )
        .unwrap();
        assert_eq!(unknown.id, known.id);
        assert_eq!(known.kind, Some(AccountKind::Organization));
    }

    #[test]
    fn keeps_the_known_kind_when_none_is_given() {
        let database = database();
        let known = put(&database, ENDPOINT, "desktop", Some(AccountKind::User)).unwrap();
        let renamed = put(&database, ENDPOINT, "Desktop", None).unwrap();
        assert_eq!(renamed.kind, Some(AccountKind::User));
        assert_eq!(
            get(&database, known.id).unwrap().unwrap().kind,
            Some(AccountKind::User)
        );
    }

    #[test]
    fn never_reuses_the_id_of_a_deleted_owner() {
        let database = database();
        let first = put(&database, ENDPOINT, "first", None).unwrap();
        database
            .connection()
            .execute("DELETE FROM owners WHERE id = ?1", [first.id])
            .unwrap();
        let second = put(&database, ENDPOINT, "second", None).unwrap();
        assert!(second.id > first.id);
    }
}
