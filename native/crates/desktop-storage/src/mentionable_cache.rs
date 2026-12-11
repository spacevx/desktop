use std::time::SystemTime;

use rusqlite::{Row, params};

use crate::{Database, StorageError, columns, query};

const SELECT: &str = "SELECT * FROM mentionable_cache WHERE github_repository_id = ?1";
const PUT: &str = "INSERT INTO mentionable_cache (github_repository_id, last_updated, etag)
    VALUES (?1, ?2, ?3)
    ON CONFLICT (github_repository_id) DO UPDATE SET
        last_updated = excluded.last_updated,
        etag = excluded.etag";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MentionableCacheEntry {
    pub github_repository_id: i64,
    pub last_updated: SystemTime,
    pub etag: Option<String>,
}

fn read(row: &Row<'_>) -> Result<MentionableCacheEntry, StorageError> {
    Ok(MentionableCacheEntry {
        github_repository_id: row.get("github_repository_id")?,
        last_updated: columns::time(row.get("last_updated")?)?,
        etag: row.get("etag")?,
    })
}

pub fn get(
    database: &Database,
    github_repository_id: i64,
) -> Result<Option<MentionableCacheEntry>, StorageError> {
    query::first(database, SELECT, [github_repository_id], read)
}

pub fn put(database: &Database, entry: &MentionableCacheEntry) -> Result<(), StorageError> {
    let parameters = params![
        entry.github_repository_id,
        columns::milliseconds(entry.last_updated)?,
        entry.etag,
    ];
    query::execute(database, PUT, parameters).map(drop)
}

#[cfg(test)]
mod tests {
    use super::{MentionableCacheEntry, get, put};
    use crate::test_support::{database, github_repository, time};

    #[test]
    fn has_no_entry_before_the_first_fetch() {
        let database = database();
        let repository_id = github_repository(&database, "desktop");
        assert_eq!(get(&database, repository_id).unwrap(), None);
    }

    #[test]
    fn round_trips_an_entry_with_and_without_an_etag() {
        let database = database();
        let mut entry = MentionableCacheEntry {
            github_repository_id: github_repository(&database, "desktop"),
            last_updated: time(1_000),
            etag: Some("W/\"abc\"".to_owned()),
        };
        put(&database, &entry).unwrap();
        assert_eq!(
            get(&database, entry.github_repository_id).unwrap(),
            Some(entry.clone())
        );

        entry.last_updated = time(2_000);
        entry.etag = None;
        put(&database, &entry).unwrap();
        assert_eq!(
            get(&database, entry.github_repository_id).unwrap(),
            Some(entry)
        );
    }

    #[test]
    fn rejects_an_entry_for_a_repository_that_does_not_exist() {
        let database = database();
        let entry = MentionableCacheEntry {
            github_repository_id: 404,
            last_updated: time(1),
            etag: None,
        };
        assert!(
            put(&database, &entry)
                .unwrap_err()
                .is_constraint_violation()
        );
    }
}
