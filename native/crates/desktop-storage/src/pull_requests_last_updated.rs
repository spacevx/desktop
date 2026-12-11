use std::time::SystemTime;

use rusqlite::{Row, params};

use crate::{Database, StorageError, columns, query};

const SELECT: &str = "SELECT last_updated FROM pull_requests_last_updated WHERE repository_id = ?1";
const PUT: &str = "INSERT INTO pull_requests_last_updated (repository_id, last_updated)
    VALUES (?1, ?2)
    ON CONFLICT (repository_id) DO UPDATE SET last_updated = excluded.last_updated";
const DELETE: &str = "DELETE FROM pull_requests_last_updated WHERE repository_id = ?1";

pub fn get(database: &Database, repository_id: i64) -> Result<Option<SystemTime>, StorageError> {
    let read = |row: &Row<'_>| columns::time(row.get("last_updated")?);
    query::first(database, SELECT, [repository_id], read)
}

pub fn set(
    database: &Database,
    repository_id: i64,
    last_updated: SystemTime,
) -> Result<(), StorageError> {
    let parameters = params![repository_id, columns::milliseconds(last_updated)?];
    query::execute(database, PUT, parameters).map(drop)
}

pub fn clear(database: &Database, repository_id: i64) -> Result<(), StorageError> {
    query::execute(database, DELETE, [repository_id]).map(drop)
}

#[cfg(test)]
mod tests {
    use super::{clear, get, set};
    use crate::test_support::{database, github_repository, time};

    #[test]
    fn has_no_date_before_the_first_refresh() {
        let database = database();
        let repository_id = github_repository(&database, "desktop");
        assert_eq!(get(&database, repository_id).unwrap(), None);
    }

    #[test]
    fn round_trips_and_overwrites_the_date() {
        let database = database();
        let repository_id = github_repository(&database, "desktop");
        set(&database, repository_id, time(1_000)).unwrap();
        assert_eq!(get(&database, repository_id).unwrap(), Some(time(1_000)));
        set(&database, repository_id, time(2_000)).unwrap();
        assert_eq!(get(&database, repository_id).unwrap(), Some(time(2_000)));
    }

    #[test]
    fn clears_the_date_of_one_repository_only() {
        let database = database();
        let first = github_repository(&database, "first");
        let second = github_repository(&database, "second");
        set(&database, first, time(1_000)).unwrap();
        set(&database, second, time(2_000)).unwrap();
        clear(&database, first).unwrap();
        clear(&database, first).unwrap();
        assert_eq!(get(&database, first).unwrap(), None);
        assert_eq!(get(&database, second).unwrap(), Some(time(2_000)));
    }

    #[test]
    fn rejects_a_date_for_a_repository_that_does_not_exist() {
        let database = database();
        assert!(
            set(&database, 404, time(1))
                .unwrap_err()
                .is_constraint_violation()
        );
    }
}
