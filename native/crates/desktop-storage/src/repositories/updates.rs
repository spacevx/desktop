use std::{
    path::{Path, PathBuf},
    time::SystemTime,
};

use desktop_models::{RepositoryPath, WorkflowPreferences};
use rusqlite::{Row, params};

use super::TABLE;
use crate::{Database, StorageError, columns, query};

const UPDATE_MISSING: &str = "UPDATE repositories SET is_missing = ?2 WHERE id = ?1";
const UPDATE_GIT_DIR: &str = "UPDATE repositories SET git_dir = ?2 WHERE id = ?1";
const UPDATE_ALIAS: &str = "UPDATE repositories SET alias = ?2 WHERE id = ?1";
const UPDATE_WORKFLOW_PREFERENCES: &str =
    "UPDATE repositories SET fork_contribution_target = ?2 WHERE id = ?1";
const UPDATE_LOCATION: &str = "UPDATE repositories
    SET path = ?2, git_dir = ?3, main_worktree_path = ?4, is_missing = ?5 WHERE id = ?1";
const UPDATE_ASSOCIATION: &str = "UPDATE repositories
    SET github_repository_id = ?2, login = ?3, account_endpoint = ?4 WHERE id = ?1";
const MARK_AS_TUTORIAL: &str = "UPDATE repositories SET is_tutorial_repository = 1 WHERE id = ?1";
const UPDATE_LAST_STASH_CHECK_DATE: &str =
    "UPDATE repositories SET last_stash_check_date = ?2 WHERE id = ?1";
const SELECT_LAST_STASH_CHECK_DATE: &str =
    "SELECT last_stash_check_date FROM repositories WHERE id = ?1";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RepositoryLocation {
    pub path: RepositoryPath,
    pub git_dir: Option<PathBuf>,
    pub main_worktree_path: Option<PathBuf>,
    pub is_missing: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RepositoryAssociation {
    pub github_repository_id: Option<i64>,
    pub login: Option<String>,
    pub account_endpoint: Option<String>,
}

fn optional_path_text(path: Option<&Path>) -> Result<Option<&str>, StorageError> {
    path.map(columns::path_text).transpose()
}

pub fn update_missing(
    database: &Database,
    id: i64,
    is_missing: bool,
) -> Result<bool, StorageError> {
    Ok(query::execute(database, UPDATE_MISSING, params![id, is_missing])? > 0)
}

pub fn update_git_dir(
    database: &Database,
    id: i64,
    git_dir: Option<&Path>,
) -> Result<bool, StorageError> {
    let parameters = params![id, optional_path_text(git_dir)?];
    Ok(query::execute(database, UPDATE_GIT_DIR, parameters)? > 0)
}

pub fn update_alias(
    database: &Database,
    id: i64,
    alias: Option<&str>,
) -> Result<bool, StorageError> {
    Ok(query::execute(database, UPDATE_ALIAS, params![id, alias])? > 0)
}

pub fn update_workflow_preferences(
    database: &Database,
    id: i64,
    preferences: WorkflowPreferences,
) -> Result<bool, StorageError> {
    let target = preferences
        .fork_contribution_target
        .map(columns::fork_contribution_target_text);
    let parameters = params![id, target];
    Ok(query::execute(database, UPDATE_WORKFLOW_PREFERENCES, parameters)? > 0)
}

pub fn update_location(
    database: &Database,
    id: i64,
    location: &RepositoryLocation,
) -> Result<bool, StorageError> {
    let parameters = params![
        id,
        columns::path_text(location.path.as_path())?,
        optional_path_text(location.git_dir.as_deref())?,
        optional_path_text(location.main_worktree_path.as_deref())?,
        location.is_missing,
    ];
    Ok(query::execute(database, UPDATE_LOCATION, parameters)? > 0)
}

pub fn update_association(
    database: &Database,
    id: i64,
    association: &RepositoryAssociation,
) -> Result<bool, StorageError> {
    let parameters = params![
        id,
        association.github_repository_id,
        association.login,
        association.account_endpoint,
    ];
    Ok(query::execute(database, UPDATE_ASSOCIATION, parameters)? > 0)
}

pub fn mark_as_tutorial(database: &Database, id: i64) -> Result<bool, StorageError> {
    Ok(query::execute(database, MARK_AS_TUTORIAL, [id])? > 0)
}

pub fn update_last_stash_check_date(
    database: &Database,
    id: i64,
    date: SystemTime,
) -> Result<bool, StorageError> {
    let parameters = params![id, columns::milliseconds(date)?];
    Ok(query::execute(database, UPDATE_LAST_STASH_CHECK_DATE, parameters)? > 0)
}

pub fn last_stash_check_date(
    database: &Database,
    id: i64,
) -> Result<Option<SystemTime>, StorageError> {
    let read = |row: &Row<'_>| Ok(row.get::<_, Option<i64>>("last_stash_check_date")?);
    query::first(database, SELECT_LAST_STASH_CHECK_DATE, [id], read)?
        .ok_or(StorageError::MissingRecord { table: TABLE, id })?
        .map(columns::time)
        .transpose()
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use desktop_models::{ForkContributionTarget, Repository, RepositoryPath, WorkflowPreferences};

    use super::{
        RepositoryAssociation, RepositoryLocation, last_stash_check_date, mark_as_tutorial,
        update_alias, update_association, update_git_dir, update_last_stash_check_date,
        update_location, update_missing, update_workflow_preferences,
    };
    use crate::{
        Database, StorageError,
        repositories::{NewRepository, get, insert},
        test_support::{ENDPOINT, database, github_repository, time},
    };

    const MISSING_ID: i64 = 404;

    fn added(database: &Database, path: &str) -> Repository {
        let mut repository = NewRepository::new(RepositoryPath::new(path).unwrap());
        repository.git_dir = Some(Path::new(path).join(".git"));
        insert(database, &repository).unwrap()
    }

    fn reloaded(database: &Database, id: i64) -> Repository {
        get(database, id).unwrap().unwrap()
    }

    #[test]
    fn updates_the_missing_flag() {
        let database = database();
        let repository = added(&database, r"C:\repo");
        assert!(update_missing(&database, repository.id, true).unwrap());
        assert!(reloaded(&database, repository.id).is_missing);
        assert!(update_missing(&database, repository.id, false).unwrap());
        assert!(!reloaded(&database, repository.id).is_missing);
        assert!(!update_missing(&database, MISSING_ID, true).unwrap());
    }

    #[test]
    fn updates_the_git_directory() {
        let database = database();
        let repository = added(&database, r"C:\repo");
        let git_dir = Path::new(r"C:\elsewhere\.git");
        assert!(update_git_dir(&database, repository.id, Some(git_dir)).unwrap());
        assert_eq!(
            reloaded(&database, repository.id).git_dir.as_deref(),
            Some(git_dir)
        );
        assert!(update_git_dir(&database, repository.id, None).unwrap());
        assert_eq!(reloaded(&database, repository.id).git_dir, None);
    }

    #[test]
    fn updates_and_clears_the_alias() {
        let database = database();
        let repository = added(&database, r"C:\repo");
        assert!(update_alias(&database, repository.id, Some("Synthetic")).unwrap());
        assert_eq!(
            reloaded(&database, repository.id).alias.as_deref(),
            Some("Synthetic")
        );
        assert!(update_alias(&database, repository.id, None).unwrap());
        assert_eq!(reloaded(&database, repository.id).alias, None);
    }

    #[test]
    fn updates_the_workflow_preferences() {
        let database = database();
        let repository = added(&database, r"C:\repo");
        for target in [
            Some(ForkContributionTarget::Own),
            Some(ForkContributionTarget::Parent),
            None,
        ] {
            let preferences = WorkflowPreferences {
                fork_contribution_target: target,
            };
            assert!(update_workflow_preferences(&database, repository.id, preferences).unwrap());
            assert_eq!(
                reloaded(&database, repository.id).workflow_preferences,
                preferences
            );
        }
    }

    #[test]
    fn persists_the_main_worktree_path_when_switching_worktrees() {
        let database = database();
        let repository = added(&database, r"C:\repo");
        let location = RepositoryLocation {
            path: RepositoryPath::new(r"C:\repo-worktree").unwrap(),
            git_dir: Some(PathBuf::from(r"C:\repo\.git\worktrees\repo-worktree")),
            main_worktree_path: Some(PathBuf::from(r"C:\repo")),
            is_missing: false,
        };
        assert!(update_location(&database, repository.id, &location).unwrap());
        let switched = reloaded(&database, repository.id);
        assert_eq!(switched.path, location.path);
        assert_eq!(switched.git_dir, location.git_dir);
        assert_eq!(switched.main_worktree_path, location.main_worktree_path);
    }

    #[test]
    fn clears_the_main_worktree_path_when_it_cannot_be_resolved() {
        let database = database();
        let repository = added(&database, r"C:\repo");
        let mut location = RepositoryLocation {
            path: RepositoryPath::new(r"C:\moved").unwrap(),
            git_dir: Some(PathBuf::from(r"C:\moved\.git")),
            main_worktree_path: Some(PathBuf::from(r"C:\main")),
            is_missing: true,
        };
        update_location(&database, repository.id, &location).unwrap();
        assert!(reloaded(&database, repository.id).is_missing);
        location.main_worktree_path = None;
        location.git_dir = None;
        update_location(&database, repository.id, &location).unwrap();
        let moved = reloaded(&database, repository.id);
        assert_eq!(moved.main_worktree_path, None);
        assert_eq!(moved.git_dir, None);
    }

    #[test]
    fn refuses_to_move_a_repository_onto_the_path_of_another() {
        let database = database();
        let first = added(&database, r"C:\first");
        let second = added(&database, r"C:\second");
        let location = RepositoryLocation {
            path: first.path.clone(),
            git_dir: None,
            main_worktree_path: None,
            is_missing: false,
        };
        let error = update_location(&database, second.id, &location).unwrap_err();
        assert!(error.is_constraint_violation());
        assert_eq!(reloaded(&database, second.id), second);
    }

    #[test]
    fn assigns_a_github_repository_and_an_account() {
        let database = database();
        let repository = added(&database, r"C:\repo");
        let association = RepositoryAssociation {
            github_repository_id: Some(github_repository(&database, "desktop")),
            login: Some("alice".to_owned()),
            account_endpoint: None,
        };
        assert!(update_association(&database, repository.id, &association).unwrap());
        let assigned = reloaded(&database, repository.id);
        assert_eq!(assigned.login.as_deref(), Some("alice"));
        assert_eq!(assigned.github_repository.unwrap().name, "desktop");
    }

    #[test]
    fn clears_the_association_without_changing_local_properties() {
        let database = database();
        let repository = added(&database, r"C:\first");
        update_alias(&database, repository.id, Some("First")).unwrap();
        let association = RepositoryAssociation {
            github_repository_id: Some(github_repository(&database, "desktop")),
            login: Some("alice".to_owned()),
            account_endpoint: None,
        };
        update_association(&database, repository.id, &association).unwrap();
        update_association(&database, repository.id, &RepositoryAssociation::default()).unwrap();
        let cleared = reloaded(&database, repository.id);
        assert_eq!(cleared.github_repository, None);
        assert_eq!(cleared.login, None);
        assert_eq!(cleared.account_endpoint, None);
        assert_eq!(cleared.alias.as_deref(), Some("First"));
        assert_eq!(cleared.git_dir, repository.git_dir);
        assert_eq!(cleared.path, repository.path);
    }

    #[test]
    fn keeps_the_account_endpoint_only_for_a_local_assignment() {
        let database = database();
        let repository = added(&database, r"C:\repo");
        let mut association = RepositoryAssociation {
            github_repository_id: None,
            login: Some("alice".to_owned()),
            account_endpoint: Some(ENDPOINT.to_owned()),
        };
        update_association(&database, repository.id, &association).unwrap();
        let local = reloaded(&database, repository.id);
        assert_eq!(local.account_endpoint.as_deref(), Some(ENDPOINT));
        assert_eq!(local.account_identity().unwrap().login, "alice");

        association.login = None;
        update_association(&database, repository.id, &association).unwrap();
        assert_eq!(reloaded(&database, repository.id).account_endpoint, None);

        association.login = Some("alice".to_owned());
        association.github_repository_id = Some(github_repository(&database, "desktop"));
        update_association(&database, repository.id, &association).unwrap();
        assert_eq!(reloaded(&database, repository.id).account_endpoint, None);
    }

    #[test]
    fn marks_an_existing_repository_as_a_tutorial() {
        let database = database();
        let repository = added(&database, r"C:\repo");
        assert!(mark_as_tutorial(&database, repository.id).unwrap());
        assert!(reloaded(&database, repository.id).is_tutorial_repository);
        assert!(!mark_as_tutorial(&database, MISSING_ID).unwrap());
    }

    #[test]
    fn records_the_last_stash_check_date() {
        let database = database();
        let repository = added(&database, r"C:\repo");
        assert_eq!(
            last_stash_check_date(&database, repository.id).unwrap(),
            None
        );
        assert!(update_last_stash_check_date(&database, repository.id, time(12_345)).unwrap());
        assert_eq!(
            last_stash_check_date(&database, repository.id).unwrap(),
            Some(time(12_345))
        );
        assert!(matches!(
            last_stash_check_date(&database, MISSING_ID),
            Err(StorageError::MissingRecord {
                table: "repositories",
                id: MISSING_ID
            })
        ));
    }
}
