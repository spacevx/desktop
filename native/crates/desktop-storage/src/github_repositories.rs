mod account_scope;
mod hydration;

use std::time::SystemTime;

use desktop_models::RepositoryPermission;
use rusqlite::{Row, params};

pub(crate) use self::hydration::load_within_transaction;
pub use self::{account_scope::for_account, hydration::load};
use crate::{Database, StorageError, columns, query};

pub(crate) const TABLE: &str = "github_repositories";

const SELECT_BY_ID: &str = "SELECT * FROM github_repositories WHERE id = ?1";
const SELECT_BY_KEY: &str = "SELECT * FROM github_repositories
    WHERE owner_id = ?1 AND name = ?2 AND account_login = ?3";
const SELECT_LAST_PRUNE_DATE: &str =
    "SELECT last_prune_date FROM github_repositories WHERE id = ?1";
const UPDATE_LAST_PRUNE_DATE: &str =
    "UPDATE github_repositories SET last_prune_date = ?2 WHERE id = ?1";

macro_rules! insert_statement {
    () => {
        "INSERT INTO github_repositories (
            owner_id, name, account_login, is_private, html_url, clone_url, parent_id,
            last_prune_date, has_issues_enabled, is_archived, permission
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)"
    };
}

const INSERT: &str = concat!(insert_statement!(), " RETURNING id");
const UPSERT: &str = concat!(
    insert_statement!(),
    " ON CONFLICT (owner_id, name, account_login) DO UPDATE SET
        is_private = excluded.is_private,
        html_url = excluded.html_url,
        clone_url = excluded.clone_url,
        parent_id = excluded.parent_id,
        last_prune_date = excluded.last_prune_date,
        has_issues_enabled = excluded.has_issues_enabled,
        is_archived = excluded.is_archived,
        permission = excluded.permission
    RETURNING id"
);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitHubRepositoryData {
    pub owner_id: i64,
    pub name: String,
    pub account_login: String,
    pub is_private: Option<bool>,
    pub html_url: Option<String>,
    pub clone_url: Option<String>,
    pub parent_id: Option<i64>,
    pub last_prune_date: Option<SystemTime>,
    pub has_issues_enabled: Option<bool>,
    pub is_archived: Option<bool>,
    pub permission: Option<RepositoryPermission>,
}

impl GitHubRepositoryData {
    pub fn skeleton(owner_id: i64, name: &str, account_login: &str) -> Self {
        Self {
            owner_id,
            name: name.to_owned(),
            account_login: normalized_account_login(account_login),
            is_private: None,
            html_url: None,
            clone_url: None,
            parent_id: None,
            last_prune_date: None,
            has_issues_enabled: None,
            is_archived: None,
            permission: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitHubRepositoryRecord {
    pub id: i64,
    pub data: GitHubRepositoryData,
}

pub(crate) fn normalized_account_login(login: &str) -> String {
    login.to_lowercase()
}

pub(crate) const fn missing(id: i64) -> StorageError {
    StorageError::MissingRecord { table: TABLE, id }
}

fn read(row: &Row<'_>) -> Result<GitHubRepositoryRecord, StorageError> {
    let last_prune_date: Option<i64> = row.get("last_prune_date")?;
    let permission: Option<String> = row.get("permission")?;
    Ok(GitHubRepositoryRecord {
        id: row.get("id")?,
        data: GitHubRepositoryData {
            owner_id: row.get("owner_id")?,
            name: row.get("name")?,
            account_login: row.get("account_login")?,
            is_private: row.get("is_private")?,
            html_url: row.get("html_url")?,
            clone_url: row.get("clone_url")?,
            parent_id: row.get("parent_id")?,
            last_prune_date: last_prune_date.map(columns::time).transpose()?,
            has_issues_enabled: row.get("has_issues_enabled")?,
            is_archived: row.get("is_archived")?,
            permission: permission.as_deref().map(columns::permission).transpose()?,
        },
    })
}

fn write(database: &Database, sql: &str, data: &GitHubRepositoryData) -> Result<i64, StorageError> {
    let last_prune_date = data
        .last_prune_date
        .map(columns::milliseconds)
        .transpose()?;
    let parameters = params![
        data.owner_id,
        data.name,
        normalized_account_login(&data.account_login),
        data.is_private,
        data.html_url,
        data.clone_url,
        data.parent_id,
        last_prune_date,
        data.has_issues_enabled,
        data.is_archived,
        data.permission.map(columns::permission_text),
    ];
    query::first(database, sql, parameters, |row| Ok(row.get("id")?))?
        .ok_or_else(|| StorageError::from(rusqlite::Error::QueryReturnedNoRows))
}

pub fn get(database: &Database, id: i64) -> Result<Option<GitHubRepositoryRecord>, StorageError> {
    query::first(database, SELECT_BY_ID, [id], read)
}

pub fn find(
    database: &Database,
    owner_id: i64,
    name: &str,
    account_login: &str,
) -> Result<Option<GitHubRepositoryRecord>, StorageError> {
    let parameters = params![owner_id, name, normalized_account_login(account_login)];
    query::first(database, SELECT_BY_KEY, parameters, read)
}

pub fn insert(database: &Database, data: &GitHubRepositoryData) -> Result<i64, StorageError> {
    write(database, INSERT, data)
}

pub fn upsert(database: &Database, data: &GitHubRepositoryData) -> Result<i64, StorageError> {
    write(database, UPSERT, data)
}

pub fn update_last_prune_date(
    database: &Database,
    id: i64,
    date: SystemTime,
) -> Result<bool, StorageError> {
    let parameters = params![id, columns::milliseconds(date)?];
    Ok(query::execute(database, UPDATE_LAST_PRUNE_DATE, parameters)? > 0)
}

pub fn last_prune_date(database: &Database, id: i64) -> Result<Option<SystemTime>, StorageError> {
    let read = |row: &Row<'_>| Ok(row.get::<_, Option<i64>>("last_prune_date")?);
    query::first(database, SELECT_LAST_PRUNE_DATE, [id], read)?
        .ok_or_else(|| missing(id))?
        .map(columns::time)
        .transpose()
}

#[cfg(test)]
mod tests {
    use desktop_models::RepositoryPermission;

    use super::{
        GitHubRepositoryData, find, get, insert, last_prune_date, update_last_prune_date, upsert,
    };
    use crate::{
        StorageError,
        test_support::{database, github_repository_data, owner_id, time},
    };

    #[test]
    fn round_trips_every_field() {
        let database = database();
        let parent_id = insert(&database, &github_repository_data(&database, "parent")).unwrap();
        let data = GitHubRepositoryData {
            owner_id: owner_id(&database),
            name: "desktop".to_owned(),
            account_login: "alice".to_owned(),
            is_private: Some(true),
            html_url: Some("https://github.com/desktop/desktop".to_owned()),
            clone_url: Some("https://github.com/desktop/desktop.git".to_owned()),
            parent_id: Some(parent_id),
            last_prune_date: Some(time(54_321)),
            has_issues_enabled: Some(true),
            is_archived: Some(false),
            permission: Some(RepositoryPermission::Admin),
        };
        let id = insert(&database, &data).unwrap();
        let record = get(&database, id).unwrap().unwrap();
        assert_eq!(record.id, id);
        assert_eq!(record.data, data);
    }

    #[test]
    fn round_trips_a_skeleton_with_only_null_fields() {
        let database = database();
        let data = github_repository_data(&database, "skeleton");
        let id = insert(&database, &data).unwrap();
        assert_eq!(get(&database, id).unwrap().unwrap().data, data);
        assert_eq!(get(&database, id + 1).unwrap(), None);
    }

    #[test]
    fn finds_a_record_by_owner_name_and_account() {
        let database = database();
        let owner_id = owner_id(&database);
        let unassigned = insert(
            &database,
            &GitHubRepositoryData::skeleton(owner_id, "repo", ""),
        )
        .unwrap();
        let alice = insert(
            &database,
            &GitHubRepositoryData::skeleton(owner_id, "repo", "alice"),
        )
        .unwrap();
        assert_eq!(
            find(&database, owner_id, "repo", "").unwrap().unwrap().id,
            unassigned
        );
        assert_eq!(
            find(&database, owner_id, "repo", "alice")
                .unwrap()
                .unwrap()
                .id,
            alice
        );
        assert_eq!(find(&database, owner_id, "repo", "bob").unwrap(), None);
        assert_eq!(find(&database, owner_id, "other", "alice").unwrap(), None);
    }

    #[test]
    fn stores_and_finds_the_account_login_in_lower_case() {
        let database = database();
        let owner_id = owner_id(&database);
        let id = insert(
            &database,
            &GitHubRepositoryData::skeleton(owner_id, "repo", "Alice"),
        )
        .unwrap();
        assert_eq!(
            get(&database, id).unwrap().unwrap().data.account_login,
            "alice"
        );
        assert_eq!(
            find(&database, owner_id, "repo", "ALICE")
                .unwrap()
                .unwrap()
                .id,
            id
        );
    }

    #[test]
    fn rejects_a_second_record_for_the_same_owner_name_and_account() {
        let database = database();
        let data = github_repository_data(&database, "repo");
        insert(&database, &data).unwrap();
        let error = insert(&database, &data).unwrap_err();
        assert!(error.is_constraint_violation());
    }

    #[test]
    fn allows_one_record_per_account_for_the_same_repository() {
        let database = database();
        let owner_id = owner_id(&database);
        let alice = insert(
            &database,
            &GitHubRepositoryData::skeleton(owner_id, "repo", "alice"),
        )
        .unwrap();
        let bob = insert(
            &database,
            &GitHubRepositoryData::skeleton(owner_id, "repo", "bob"),
        )
        .unwrap();
        assert_ne!(alice, bob);
    }

    #[test]
    fn rejects_a_record_whose_owner_does_not_exist() {
        let database = database();
        let error = insert(&database, &GitHubRepositoryData::skeleton(99, "repo", "")).unwrap_err();
        assert!(error.is_constraint_violation());
    }

    #[test]
    fn upsert_inserts_then_replaces_the_fields_and_keeps_the_id() {
        let database = database();
        let mut data = github_repository_data(&database, "repo");
        data.permission = Some(RepositoryPermission::Write);
        data.last_prune_date = Some(time(1_000));
        let id = upsert(&database, &data).unwrap();

        data.permission = None;
        data.is_private = Some(false);
        data.last_prune_date = None;
        assert_eq!(upsert(&database, &data).unwrap(), id);
        assert_eq!(get(&database, id).unwrap().unwrap().data, data);
    }

    #[test]
    fn upsert_keeps_the_records_of_other_accounts_apart() {
        let database = database();
        let mut data = github_repository_data(&database, "repo");
        data.account_login = "alice".to_owned();
        data.permission = Some(RepositoryPermission::Admin);
        let alice = upsert(&database, &data).unwrap();
        data.account_login = "bob".to_owned();
        data.permission = Some(RepositoryPermission::Read);
        let bob = upsert(&database, &data).unwrap();
        assert_ne!(alice, bob);
        let stored = get(&database, alice).unwrap().unwrap();
        assert_eq!(stored.data.permission, Some(RepositoryPermission::Admin));
    }

    #[test]
    fn records_the_last_prune_date() {
        let database = database();
        let id = insert(&database, &github_repository_data(&database, "repo")).unwrap();
        assert_eq!(last_prune_date(&database, id).unwrap(), None);
        assert!(update_last_prune_date(&database, id, time(12_345)).unwrap());
        assert_eq!(last_prune_date(&database, id).unwrap(), Some(time(12_345)));
        assert!(!update_last_prune_date(&database, id + 1, time(1)).unwrap());
    }

    #[test]
    fn reports_a_missing_record_when_reading_its_prune_date() {
        let database = database();
        assert!(matches!(
            last_prune_date(&database, 7),
            Err(StorageError::MissingRecord {
                table: "github_repositories",
                id: 7
            })
        ));
    }

    #[test]
    fn clears_the_parent_of_a_fork_when_the_parent_is_deleted() {
        let database = database();
        let parent_id = insert(&database, &github_repository_data(&database, "parent")).unwrap();
        let mut fork = github_repository_data(&database, "fork");
        fork.parent_id = Some(parent_id);
        let fork_id = insert(&database, &fork).unwrap();
        database
            .connection()
            .execute("DELETE FROM github_repositories WHERE id = ?1", [parent_id])
            .unwrap();
        assert_eq!(
            get(&database, fork_id).unwrap().unwrap().data.parent_id,
            None
        );
    }
}
