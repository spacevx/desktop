use std::time::SystemTime;

use rusqlite::{Row, params};

use crate::{Database, StorageError, columns, query};

const SELECT_FOR_REPOSITORY: &str =
    "SELECT * FROM issues WHERE github_repository_id = ?1 ORDER BY id";
const SELECT_BY_NUMBER: &str =
    "SELECT * FROM issues WHERE github_repository_id = ?1 AND number = ?2";
const SELECT_LATEST_UPDATED_AT: &str =
    "SELECT MAX(updated_at) FROM issues WHERE github_repository_id = ?1";
const DELETE_BY_NUMBER: &str = "DELETE FROM issues WHERE github_repository_id = ?1 AND number = ?2";
const UPSERT: &str = "INSERT INTO issues (github_repository_id, number, title, updated_at)
    VALUES (?1, ?2, ?3, ?4)
    ON CONFLICT (github_repository_id, number) DO UPDATE SET
        title = excluded.title,
        updated_at = excluded.updated_at";

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Issue {
    pub number: u32,
    pub title: String,
    pub updated_at: Option<SystemTime>,
}

#[derive(Clone, Copy, Debug)]
pub struct IssueChanges<'a> {
    pub closed_numbers: &'a [u32],
    pub open: &'a [Issue],
}

fn read(row: &Row<'_>) -> Result<Issue, StorageError> {
    let updated_at: Option<i64> = row.get("updated_at")?;
    Ok(Issue {
        number: row.get("number")?,
        title: row.get("title")?,
        updated_at: updated_at.map(columns::time).transpose()?,
    })
}

pub fn for_repository(
    database: &Database,
    github_repository_id: i64,
) -> Result<Vec<Issue>, StorageError> {
    query::all(
        database,
        SELECT_FOR_REPOSITORY,
        [github_repository_id],
        read,
    )
}

pub fn find(
    database: &Database,
    github_repository_id: i64,
    number: u32,
) -> Result<Option<Issue>, StorageError> {
    let parameters = params![github_repository_id, number];
    query::first(database, SELECT_BY_NUMBER, parameters, read)
}

pub fn latest_updated_at(
    database: &Database,
    github_repository_id: i64,
) -> Result<Option<SystemTime>, StorageError> {
    let read = |row: &Row<'_>| Ok(row.get::<_, Option<i64>>(0)?);
    query::first(
        database,
        SELECT_LATEST_UPDATED_AT,
        [github_repository_id],
        read,
    )?
    .flatten()
    .map(columns::time)
    .transpose()
}

pub fn upsert(
    database: &Database,
    github_repository_id: i64,
    issue: &Issue,
) -> Result<(), StorageError> {
    let updated_at = issue.updated_at.map(columns::milliseconds).transpose()?;
    let parameters = params![github_repository_id, issue.number, issue.title, updated_at];
    query::execute(database, UPSERT, parameters).map(drop)
}

pub fn delete(
    database: &Database,
    github_repository_id: i64,
    number: u32,
) -> Result<bool, StorageError> {
    let parameters = params![github_repository_id, number];
    Ok(query::execute(database, DELETE_BY_NUMBER, parameters)? > 0)
}

pub fn store(
    database: &Database,
    github_repository_id: i64,
    changes: &IssueChanges<'_>,
) -> Result<(), StorageError> {
    database.transaction(|database| {
        for number in changes.closed_numbers {
            delete(database, github_repository_id, *number)?;
        }
        changes
            .open
            .iter()
            .try_for_each(|issue| upsert(database, github_repository_id, issue))
    })
}

#[cfg(test)]
mod tests {
    use super::{
        Issue, IssueChanges, delete, find, for_repository, latest_updated_at, store, upsert,
    };
    use crate::{
        Database,
        test_support::{database, github_repository, time},
    };

    fn issue(number: u32, title: &str, updated_at: Option<u64>) -> Issue {
        Issue {
            number,
            title: title.to_owned(),
            updated_at: updated_at.map(time),
        }
    }

    fn row_id(database: &Database, github_repository_id: i64, number: u32) -> i64 {
        database
            .connection()
            .query_row(
                "SELECT id FROM issues WHERE github_repository_id = ?1 AND number = ?2",
                rusqlite::params![github_repository_id, number],
                |row| row.get(0),
            )
            .unwrap()
    }

    #[test]
    fn round_trips_issues_with_and_without_an_update_date() {
        let database = database();
        let repository_id = github_repository(&database, "desktop");
        let dated = issue(1, "Crash on launch", Some(1_000));
        let undated = issue(2, "Add dark theme", None);
        upsert(&database, repository_id, &dated).unwrap();
        upsert(&database, repository_id, &undated).unwrap();
        assert_eq!(
            find(&database, repository_id, 1).unwrap(),
            Some(dated.clone())
        );
        assert_eq!(find(&database, repository_id, 3).unwrap(), None);
        assert_eq!(
            for_repository(&database, repository_id).unwrap(),
            [dated, undated]
        );
    }

    #[test]
    fn updates_an_existing_issue_in_place() {
        let database = database();
        let repository_id = github_repository(&database, "desktop");
        upsert(
            &database,
            repository_id,
            &issue(1, "Old title", Some(1_000)),
        )
        .unwrap();
        upsert(&database, repository_id, &issue(2, "Other", Some(1_000))).unwrap();
        let id = row_id(&database, repository_id, 1);
        let renamed = issue(1, "New title", Some(2_000));
        upsert(&database, repository_id, &renamed).unwrap();
        assert_eq!(row_id(&database, repository_id, 1), id);
        assert_eq!(for_repository(&database, repository_id).unwrap().len(), 2);
        assert_eq!(find(&database, repository_id, 1).unwrap(), Some(renamed));
    }

    #[test]
    fn keeps_the_same_number_apart_in_two_repositories() {
        let database = database();
        let first = github_repository(&database, "first");
        let second = github_repository(&database, "second");
        upsert(&database, first, &issue(1, "First", None)).unwrap();
        upsert(&database, second, &issue(1, "Second", None)).unwrap();
        assert_eq!(find(&database, first, 1).unwrap().unwrap().title, "First");
        assert_eq!(find(&database, second, 1).unwrap().unwrap().title, "Second");
    }

    #[test]
    fn rejects_a_duplicate_number_written_without_upsert() {
        let database = database();
        let repository_id = github_repository(&database, "desktop");
        upsert(&database, repository_id, &issue(1, "First", None)).unwrap();
        let duplicate = database.connection().execute(
            "INSERT INTO issues (github_repository_id, number, title) VALUES (?1, 1, 'Second')",
            [repository_id],
        );
        assert!(duplicate.is_err());
    }

    #[test]
    fn finds_the_latest_update_date_of_a_repository() {
        let database = database();
        let first = github_repository(&database, "first");
        let second = github_repository(&database, "second");
        assert_eq!(latest_updated_at(&database, first).unwrap(), None);
        upsert(&database, first, &issue(1, "Undated", None)).unwrap();
        assert_eq!(latest_updated_at(&database, first).unwrap(), None);
        upsert(&database, first, &issue(2, "Older", Some(1_000))).unwrap();
        upsert(&database, first, &issue(3, "Newer", Some(3_000))).unwrap();
        upsert(&database, second, &issue(1, "Elsewhere", Some(9_000))).unwrap();
        assert_eq!(
            latest_updated_at(&database, first).unwrap(),
            Some(time(3_000))
        );
    }

    #[test]
    fn deletes_an_issue_by_number() {
        let database = database();
        let repository_id = github_repository(&database, "desktop");
        upsert(&database, repository_id, &issue(1, "Closed", None)).unwrap();
        assert!(delete(&database, repository_id, 1).unwrap());
        assert!(!delete(&database, repository_id, 1).unwrap());
        assert_eq!(for_repository(&database, repository_id).unwrap().len(), 0);
    }

    #[test]
    fn stores_closed_and_open_issues_in_one_transaction() {
        let database = database();
        let repository_id = github_repository(&database, "desktop");
        upsert(
            &database,
            repository_id,
            &issue(1, "Will close", Some(1_000)),
        )
        .unwrap();
        upsert(
            &database,
            repository_id,
            &issue(2, "Will change", Some(1_000)),
        )
        .unwrap();
        let open = [
            issue(2, "Changed", Some(2_000)),
            issue(3, "New", Some(2_500)),
        ];
        let changes = IssueChanges {
            closed_numbers: &[1, 99],
            open: &open,
        };
        store(&database, repository_id, &changes).unwrap();
        assert_eq!(for_repository(&database, repository_id).unwrap(), open);
        assert_eq!(
            latest_updated_at(&database, repository_id).unwrap(),
            Some(time(2_500))
        );
    }

    #[test]
    fn stores_nothing_for_a_repository_that_does_not_exist() {
        let database = database();
        let changes = IssueChanges {
            closed_numbers: &[],
            open: &[issue(1, "Orphan", None)],
        };
        assert!(
            store(&database, 404, &changes)
                .unwrap_err()
                .is_constraint_violation()
        );
    }

    #[test]
    fn removes_the_issues_with_their_repository() {
        let database = database();
        let repository_id = github_repository(&database, "desktop");
        upsert(&database, repository_id, &issue(1, "Orphan", None)).unwrap();
        database
            .connection()
            .execute("DELETE FROM github_repositories", [])
            .unwrap();
        assert_eq!(for_repository(&database, repository_id).unwrap().len(), 0);
    }
}
