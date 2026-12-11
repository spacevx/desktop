use std::time::SystemTime;

use desktop_models::{BranchName, CommitSha};
use rusqlite::{Row, params};

use crate::{Database, StorageError, columns, pull_requests_last_updated, query};

const SELECT_FOR_REPOSITORY: &str =
    "SELECT * FROM pull_requests WHERE base_repository_id = ?1 ORDER BY number";
const SELECT_BY_KEY: &str =
    "SELECT * FROM pull_requests WHERE base_repository_id = ?1 AND number = ?2";
const DELETE_BY_KEY: &str =
    "DELETE FROM pull_requests WHERE base_repository_id = ?1 AND number = ?2";
const DELETE_FOR_REPOSITORY: &str = "DELETE FROM pull_requests WHERE base_repository_id = ?1";
const PUT: &str = "INSERT OR REPLACE INTO pull_requests (
        base_repository_id, number, title, body, created_at, updated_at, head_repository_id,
        head_ref, head_sha, base_ref, base_sha, author, is_draft
    ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)";

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct PullRequestRefRecord {
    pub repository_id: i64,
    pub name: BranchName,
    pub sha: CommitSha,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct PullRequestRecord {
    pub number: u32,
    pub title: String,
    pub body: String,
    pub created_at: SystemTime,
    pub updated_at: SystemTime,
    pub head: PullRequestRefRecord,
    pub base: PullRequestRefRecord,
    pub author: String,
    pub is_draft: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PullRequestKey {
    pub repository_id: i64,
    pub number: u32,
}

impl PullRequestRecord {
    pub const fn key(&self) -> PullRequestKey {
        PullRequestKey {
            repository_id: self.base.repository_id,
            number: self.number,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct PullRequestChanges<'a> {
    pub repository_id: i64,
    pub deleted: &'a [PullRequestKey],
    pub upserted: &'a [PullRequestRecord],
    pub last_updated: SystemTime,
}

fn read_ref(
    row: &Row<'_>,
    repository: &str,
    name: &str,
    sha: &str,
) -> Result<PullRequestRefRecord, StorageError> {
    let name: String = row.get(name)?;
    let sha: String = row.get(sha)?;
    Ok(PullRequestRefRecord {
        repository_id: row.get(repository)?,
        name: BranchName::new(&name)?,
        sha: CommitSha::new(&sha)?,
    })
}

fn read(row: &Row<'_>) -> Result<PullRequestRecord, StorageError> {
    Ok(PullRequestRecord {
        number: row.get("number")?,
        title: row.get("title")?,
        body: row.get("body")?,
        created_at: columns::time(row.get("created_at")?)?,
        updated_at: columns::time(row.get("updated_at")?)?,
        head: read_ref(row, "head_repository_id", "head_ref", "head_sha")?,
        base: read_ref(row, "base_repository_id", "base_ref", "base_sha")?,
        author: row.get("author")?,
        is_draft: row.get("is_draft")?,
    })
}

pub fn for_repository(
    database: &Database,
    repository_id: i64,
) -> Result<Vec<PullRequestRecord>, StorageError> {
    query::all(database, SELECT_FOR_REPOSITORY, [repository_id], read)
}

pub fn get(
    database: &Database,
    key: PullRequestKey,
) -> Result<Option<PullRequestRecord>, StorageError> {
    let parameters = params![key.repository_id, key.number];
    query::first(database, SELECT_BY_KEY, parameters, read)
}

fn put_one(database: &Database, pull_request: &PullRequestRecord) -> Result<(), StorageError> {
    let parameters = params![
        pull_request.base.repository_id,
        pull_request.number,
        pull_request.title,
        pull_request.body,
        columns::milliseconds(pull_request.created_at)?,
        columns::milliseconds(pull_request.updated_at)?,
        pull_request.head.repository_id,
        pull_request.head.name.as_str(),
        pull_request.head.sha.as_str(),
        pull_request.base.name.as_str(),
        pull_request.base.sha.as_str(),
        pull_request.author,
        pull_request.is_draft,
    ];
    query::execute(database, PUT, parameters).map(drop)
}

pub fn put(database: &Database, pull_requests: &[PullRequestRecord]) -> Result<(), StorageError> {
    database.transaction(|database| {
        pull_requests
            .iter()
            .try_for_each(|pull_request| put_one(database, pull_request))
    })
}

pub fn delete(database: &Database, keys: &[PullRequestKey]) -> Result<(), StorageError> {
    database.transaction(|database| {
        for key in keys {
            let parameters = params![key.repository_id, key.number];
            query::execute(database, DELETE_BY_KEY, parameters)?;
        }
        Ok(())
    })
}

pub fn delete_for_repository(database: &Database, repository_id: i64) -> Result<(), StorageError> {
    database.transaction(|database| {
        pull_requests_last_updated::clear(database, repository_id)?;
        query::execute(database, DELETE_FOR_REPOSITORY, [repository_id]).map(drop)
    })
}

pub fn store(database: &Database, changes: &PullRequestChanges<'_>) -> Result<(), StorageError> {
    database.transaction(|database| {
        delete(database, changes.deleted)?;
        put(database, changes.upserted)?;
        pull_requests_last_updated::set(database, changes.repository_id, changes.last_updated)
    })
}

#[cfg(test)]
mod tests {
    use desktop_models::{BranchName, CommitSha};

    use super::{
        PullRequestChanges, PullRequestKey, PullRequestRecord, PullRequestRefRecord, delete,
        delete_for_repository, for_repository, get, put, store,
    };
    use crate::{
        Database, pull_requests_last_updated,
        test_support::{database, github_repository, time},
    };

    fn reference(repository_id: i64, name: &str) -> PullRequestRefRecord {
        PullRequestRefRecord {
            repository_id,
            name: BranchName::new(name).unwrap(),
            sha: CommitSha::new("0123456789abcdef0123456789abcdef01234567").unwrap(),
        }
    }

    fn pull_request(base: i64, head: i64, number: u32) -> PullRequestRecord {
        PullRequestRecord {
            number,
            title: format!("Pull request {number}"),
            body: "A **markdown** body".to_owned(),
            created_at: time(1_000),
            updated_at: time(2_000),
            head: reference(head, "feature"),
            base: reference(base, "main"),
            author: "alice".to_owned(),
            is_draft: false,
        }
    }

    fn numbers(database: &Database, repository_id: i64) -> Vec<u32> {
        for_repository(database, repository_id)
            .unwrap()
            .into_iter()
            .map(|pull_request| pull_request.number)
            .collect()
    }

    #[test]
    fn round_trips_a_pull_request_between_two_repositories() {
        let database = database();
        let base = github_repository(&database, "desktop");
        let head = github_repository(&database, "fork");
        let mut record = pull_request(base, head, 42);
        record.is_draft = true;
        put(&database, std::slice::from_ref(&record)).unwrap();
        assert_eq!(get(&database, record.key()).unwrap(), Some(record.clone()));
        assert_eq!(for_repository(&database, base).unwrap(), [record]);
        assert_eq!(for_repository(&database, head).unwrap().len(), 0);
    }

    #[test]
    fn returns_nothing_for_an_unknown_key() {
        let database = database();
        let key = PullRequestKey {
            repository_id: 1,
            number: 1,
        };
        assert_eq!(get(&database, key).unwrap(), None);
    }

    #[test]
    fn overwrites_the_pull_request_with_the_same_key() {
        let database = database();
        let base = github_repository(&database, "desktop");
        let mut record = pull_request(base, base, 1);
        put(&database, std::slice::from_ref(&record)).unwrap();
        record.title = "Renamed".to_owned();
        record.updated_at = time(3_000);
        put(&database, std::slice::from_ref(&record)).unwrap();
        assert_eq!(for_repository(&database, base).unwrap(), [record]);
    }

    #[test]
    fn lists_the_pull_requests_of_one_repository_by_number() {
        let database = database();
        let first = github_repository(&database, "first");
        let second = github_repository(&database, "second");
        let records = [
            pull_request(first, first, 12),
            pull_request(second, first, 1),
            pull_request(first, second, 3),
        ];
        put(&database, &records).unwrap();
        assert_eq!(numbers(&database, first), [3, 12]);
        assert_eq!(numbers(&database, second), [1]);
    }

    #[test]
    fn deletes_the_given_keys_only() {
        let database = database();
        let base = github_repository(&database, "desktop");
        let records = [1, 2, 3].map(|number| pull_request(base, base, number));
        put(&database, &records).unwrap();
        let missing = PullRequestKey {
            repository_id: base,
            number: 99,
        };
        delete(&database, &[records[0].key(), records[2].key(), missing]).unwrap();
        assert_eq!(numbers(&database, base), [2]);
    }

    #[test]
    fn deletes_every_pull_request_and_the_refresh_date_of_a_repository() {
        let database = database();
        let first = github_repository(&database, "first");
        let second = github_repository(&database, "second");
        put(
            &database,
            &[
                pull_request(first, first, 1),
                pull_request(second, second, 1),
            ],
        )
        .unwrap();
        pull_requests_last_updated::set(&database, first, time(1_000)).unwrap();
        pull_requests_last_updated::set(&database, second, time(1_000)).unwrap();

        delete_for_repository(&database, first).unwrap();
        assert_eq!(numbers(&database, first).len(), 0);
        assert_eq!(
            pull_requests_last_updated::get(&database, first).unwrap(),
            None
        );
        assert_eq!(numbers(&database, second), [1]);
        assert!(
            pull_requests_last_updated::get(&database, second)
                .unwrap()
                .is_some()
        );
    }

    #[test]
    fn stores_deletions_upserts_and_the_refresh_date_together() {
        let database = database();
        let base = github_repository(&database, "desktop");
        let closed = pull_request(base, base, 1);
        put(&database, std::slice::from_ref(&closed)).unwrap();
        let changes = PullRequestChanges {
            repository_id: base,
            deleted: &[closed.key()],
            upserted: &[pull_request(base, base, 2), pull_request(base, base, 3)],
            last_updated: time(5_000),
        };
        store(&database, &changes).unwrap();
        assert_eq!(numbers(&database, base), [2, 3]);
        assert_eq!(
            pull_requests_last_updated::get(&database, base).unwrap(),
            Some(time(5_000))
        );
    }

    #[test]
    fn stores_nothing_when_one_pull_request_is_invalid() {
        let database = database();
        let base = github_repository(&database, "desktop");
        let closed = pull_request(base, base, 1);
        put(&database, std::slice::from_ref(&closed)).unwrap();
        let changes = PullRequestChanges {
            repository_id: base,
            deleted: &[closed.key()],
            upserted: &[pull_request(base, base, 2), pull_request(base, 404, 3)],
            last_updated: time(5_000),
        };
        assert!(
            store(&database, &changes)
                .unwrap_err()
                .is_constraint_violation()
        );
        assert_eq!(numbers(&database, base), [1]);
        assert_eq!(
            pull_requests_last_updated::get(&database, base).unwrap(),
            None
        );
    }

    #[test]
    fn removes_the_pull_requests_with_their_repositories() {
        let database = database();
        let base = github_repository(&database, "desktop");
        let head = github_repository(&database, "fork");
        put(&database, &[pull_request(base, head, 1)]).unwrap();
        database
            .connection()
            .execute("DELETE FROM github_repositories WHERE id = ?1", [head])
            .unwrap();
        assert_eq!(numbers(&database, base).len(), 0);
    }
}
