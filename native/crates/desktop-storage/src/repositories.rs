mod updates;

use std::path::{Path, PathBuf};

use desktop_models::{Repository, RepositoryPath, WorkflowPreferences};
use rusqlite::{Row, params};

pub use self::updates::{
    RepositoryAssociation, RepositoryLocation, last_stash_check_date, mark_as_tutorial,
    update_alias, update_association, update_git_dir, update_last_stash_check_date,
    update_location, update_missing, update_workflow_preferences,
};
use crate::{Database, StorageError, columns, github_repositories, query};

pub(crate) const TABLE: &str = "repositories";

const SELECT_ALL: &str = "SELECT * FROM repositories ORDER BY id";
const SELECT_BY_ID: &str = "SELECT * FROM repositories WHERE id = ?1";
const SELECT_BY_PATH: &str = "SELECT * FROM repositories WHERE path = ?1";
const DELETE: &str = "DELETE FROM repositories WHERE id = ?1";
const INSERT: &str = "INSERT INTO repositories (
        path, github_repository_id, is_missing, login, git_dir, is_tutorial_repository
    ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewRepository {
    pub path: RepositoryPath,
    pub git_dir: Option<PathBuf>,
    pub is_missing: bool,
    pub github_repository_id: Option<i64>,
    pub login: Option<String>,
    pub is_tutorial_repository: bool,
}

impl NewRepository {
    pub const fn new(path: RepositoryPath) -> Self {
        Self {
            path,
            git_dir: None,
            is_missing: false,
            github_repository_id: None,
            login: None,
            is_tutorial_repository: false,
        }
    }
}

struct RepositoryRecord {
    id: i64,
    path: String,
    github_repository_id: Option<i64>,
    alias: Option<String>,
    is_missing: bool,
    login: Option<String>,
    account_endpoint: Option<String>,
    git_dir: Option<String>,
    main_worktree_path: Option<String>,
    fork_contribution_target: Option<String>,
    is_tutorial_repository: bool,
}

fn read(row: &Row<'_>) -> Result<RepositoryRecord, StorageError> {
    Ok(RepositoryRecord {
        id: row.get("id")?,
        path: row.get("path")?,
        github_repository_id: row.get("github_repository_id")?,
        alias: row.get("alias")?,
        is_missing: row.get("is_missing")?,
        login: row.get("login")?,
        account_endpoint: row.get("account_endpoint")?,
        git_dir: row.get("git_dir")?,
        main_worktree_path: row.get("main_worktree_path")?,
        fork_contribution_target: row.get("fork_contribution_target")?,
        is_tutorial_repository: row.get("is_tutorial_repository")?,
    })
}

fn to_model(database: &Database, record: RepositoryRecord) -> Result<Repository, StorageError> {
    let github_repository = record
        .github_repository_id
        .map(|id| github_repositories::load_within_transaction(database, id))
        .transpose()?
        .flatten();
    let has_local_assignment = record.github_repository_id.is_none() && record.login.is_some();
    let fork_contribution_target = record
        .fork_contribution_target
        .as_deref()
        .map(columns::fork_contribution_target)
        .transpose()?;
    Ok(Repository {
        path: RepositoryPath::new(record.path)?,
        id: record.id,
        github_repository,
        is_missing: record.is_missing,
        alias: record.alias,
        workflow_preferences: WorkflowPreferences {
            fork_contribution_target,
        },
        is_tutorial_repository: record.is_tutorial_repository,
        git_dir: record.git_dir.map(PathBuf::from),
        main_worktree_path: record.main_worktree_path.map(PathBuf::from),
        login: record.login,
        account_endpoint: record.account_endpoint.filter(|_| has_local_assignment),
    })
}

fn to_models(
    database: &Database,
    records: impl IntoIterator<Item = RepositoryRecord>,
) -> Result<Vec<Repository>, StorageError> {
    records
        .into_iter()
        .map(|record| to_model(database, record))
        .collect()
}

pub fn all(database: &Database) -> Result<Vec<Repository>, StorageError> {
    database.read_transaction(|database| {
        let records = query::all(database, SELECT_ALL, [], read)?;
        to_models(database, records)
    })
}

pub fn get(database: &Database, id: i64) -> Result<Option<Repository>, StorageError> {
    database.read_transaction(|database| {
        let record = query::first(database, SELECT_BY_ID, [id], read)?;
        Ok(to_models(database, record)?.pop())
    })
}

pub fn find_by_path(database: &Database, path: &Path) -> Result<Option<Repository>, StorageError> {
    let path = columns::path_text(path)?;
    database.read_transaction(|database| {
        let record = query::first(database, SELECT_BY_PATH, [path], read)?;
        Ok(to_models(database, record)?.pop())
    })
}

pub fn insert(database: &Database, repository: &NewRepository) -> Result<Repository, StorageError> {
    let git_dir = repository
        .git_dir
        .as_deref()
        .map(columns::path_text)
        .transpose()?;
    let parameters = params![
        columns::path_text(repository.path.as_path())?,
        repository.github_repository_id,
        repository.is_missing,
        repository.login,
        git_dir,
        repository.is_tutorial_repository,
    ];
    database.transaction(|database| {
        let id = query::insert(database, INSERT, parameters)?;
        get(database, id)?.ok_or(StorageError::MissingRecord { table: TABLE, id })
    })
}

pub fn delete(database: &Database, id: i64) -> Result<bool, StorageError> {
    Ok(query::execute(database, DELETE, [id])? > 0)
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use desktop_models::{RepositoryPath, WorkflowPreferences};

    use super::{NewRepository, all, delete, find_by_path, get, insert};
    use crate::test_support::{database, github_repository};

    fn new_repository(path: &str) -> NewRepository {
        NewRepository::new(RepositoryPath::new(path).unwrap())
    }

    #[test]
    fn contains_the_added_repository() {
        let database = database();
        let mut repository = new_repository(r"C:\some\cool\path");
        repository.git_dir = Some(PathBuf::from(r"C:\some\cool\path\.git"));
        let added = insert(&database, &repository).unwrap();

        let repositories = all(&database).unwrap();
        assert_eq!(repositories, std::slice::from_ref(&added));
        assert_eq!(added.path.as_path(), Path::new(r"C:\some\cool\path"));
        assert_eq!(added.git_dir, repository.git_dir);
        assert_eq!(added.github_repository, None);
        assert_eq!(added.alias, None);
        assert_eq!(added.login, None);
        assert_eq!(added.account_endpoint, None);
        assert_eq!(added.main_worktree_path, None);
        assert_eq!(added.workflow_preferences, WorkflowPreferences::default());
        assert!(!added.is_missing);
        assert!(!added.is_tutorial_repository);
    }

    #[test]
    fn returns_multiple_repositories_in_insertion_order() {
        let database = database();
        let first = insert(&database, &new_repository(r"C:\some\cool\path")).unwrap();
        let second = insert(&database, &new_repository(r"C:\some\other\path")).unwrap();
        let repositories = all(&database).unwrap();
        assert_eq!(repositories, [first, second]);
    }

    #[test]
    fn stores_the_optional_fields_of_a_new_repository() {
        let database = database();
        let github_repository_id = github_repository(&database, "tutorial");
        let repository = NewRepository {
            git_dir: Some(PathBuf::from(r"C:\tutorial\.git")),
            is_missing: true,
            github_repository_id: Some(github_repository_id),
            login: Some("alice".to_owned()),
            is_tutorial_repository: true,
            ..new_repository(r"C:\tutorial")
        };
        let added = insert(&database, &repository).unwrap();
        assert!(added.is_missing);
        assert!(added.is_tutorial_repository);
        assert_eq!(added.login.as_deref(), Some("alice"));
        let github_repository = added.github_repository.unwrap();
        assert_eq!(github_repository.database_id, github_repository_id);
        assert_eq!(github_repository.name, "tutorial");
    }

    #[test]
    fn finds_a_repository_by_id_and_by_path() {
        let database = database();
        let added = insert(&database, &new_repository(r"C:\some\cool\path")).unwrap();
        assert_eq!(get(&database, added.id).unwrap(), Some(added.clone()));
        assert_eq!(get(&database, added.id + 1).unwrap(), None);
        let path = Path::new(r"C:\some\cool\path");
        assert_eq!(find_by_path(&database, path).unwrap(), Some(added));
        let other = Path::new(r"C:\some\other\path");
        assert_eq!(find_by_path(&database, other).unwrap(), None);
    }

    #[test]
    fn rejects_two_repositories_with_the_same_path() {
        let database = database();
        insert(&database, &new_repository(r"C:\some\cool\path")).unwrap();
        let error = insert(&database, &new_repository(r"C:\some\cool\path")).unwrap_err();
        assert!(error.is_constraint_violation());
        assert_eq!(all(&database).unwrap().len(), 1);
    }

    #[test]
    fn compares_paths_exactly() {
        let database = database();
        insert(&database, &new_repository(r"C:\some\cool\path")).unwrap();
        insert(&database, &new_repository(r"C:\some\cool\Path")).unwrap();
        assert_eq!(all(&database).unwrap().len(), 2);
    }

    #[test]
    fn rejects_a_repository_whose_github_repository_does_not_exist() {
        let database = database();
        let mut repository = new_repository(r"C:\some\cool\path");
        repository.github_repository_id = Some(404);
        assert!(
            insert(&database, &repository)
                .unwrap_err()
                .is_constraint_violation()
        );
    }

    #[test]
    fn removes_a_repository_and_never_reuses_its_id() {
        let database = database();
        let first = insert(&database, &new_repository(r"C:\first")).unwrap();
        assert!(delete(&database, first.id).unwrap());
        assert!(!delete(&database, first.id).unwrap());
        assert_eq!(all(&database).unwrap().len(), 0);
        let second = insert(&database, &new_repository(r"C:\first")).unwrap();
        assert!(second.id > first.id);
    }

    #[test]
    fn detaches_the_repository_when_its_github_repository_is_deleted() {
        let database = database();
        let mut repository = new_repository(r"C:\some\cool\path");
        repository.github_repository_id = Some(github_repository(&database, "desktop"));
        let added = insert(&database, &repository).unwrap();
        database
            .connection()
            .execute("DELETE FROM github_repositories", [])
            .unwrap();
        assert_eq!(
            get(&database, added.id).unwrap().unwrap().github_repository,
            None
        );
    }
}
