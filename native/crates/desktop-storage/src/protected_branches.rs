use desktop_models::BranchName;
use rusqlite::{Row, params};

use crate::{Database, StorageError, query};

const SELECT_FOR_REPOSITORY: &str =
    "SELECT name FROM protected_branches WHERE repository_id = ?1 ORDER BY name";
const EXISTS_FOR_REPOSITORY: &str =
    "SELECT EXISTS (SELECT 1 FROM protected_branches WHERE repository_id = ?1)";
const EXISTS: &str =
    "SELECT EXISTS (SELECT 1 FROM protected_branches WHERE repository_id = ?1 AND name = ?2)";
const DELETE_FOR_REPOSITORY: &str = "DELETE FROM protected_branches WHERE repository_id = ?1";
const INSERT: &str = "INSERT INTO protected_branches (repository_id, name) VALUES (?1, ?2)";

fn read_name(row: &Row<'_>) -> Result<BranchName, StorageError> {
    let name: String = row.get("name")?;
    Ok(BranchName::new(&name)?)
}

fn read_flag(row: &Row<'_>) -> Result<bool, StorageError> {
    Ok(row.get(0)?)
}

pub fn for_repository(
    database: &Database,
    repository_id: i64,
) -> Result<Vec<BranchName>, StorageError> {
    query::all(database, SELECT_FOR_REPOSITORY, [repository_id], read_name)
}

pub fn has_any(database: &Database, repository_id: i64) -> Result<bool, StorageError> {
    let found = query::first(database, EXISTS_FOR_REPOSITORY, [repository_id], read_flag)?;
    Ok(found.unwrap_or_default())
}

pub fn is_protected(
    database: &Database,
    repository_id: i64,
    name: &BranchName,
) -> Result<bool, StorageError> {
    let parameters = params![repository_id, name.as_str()];
    let found = query::first(database, EXISTS, parameters, read_flag)?;
    Ok(found.unwrap_or_default())
}

pub fn replace(
    database: &Database,
    repository_id: i64,
    names: &[BranchName],
) -> Result<(), StorageError> {
    database.transaction(|database| {
        query::execute(database, DELETE_FOR_REPOSITORY, [repository_id])?;
        for name in names {
            query::execute(database, INSERT, params![repository_id, name.as_str()])?;
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use desktop_models::BranchName;

    use super::{for_repository, has_any, is_protected, replace};
    use crate::test_support::{database, github_repository};

    fn branches(names: &[&str]) -> Vec<BranchName> {
        names
            .iter()
            .map(|name| BranchName::new(name).unwrap())
            .collect()
    }

    #[test]
    fn has_no_protected_branch_for_an_unknown_repository() {
        let database = database();
        assert!(!has_any(&database, 1).unwrap());
        assert_eq!(for_repository(&database, 1).unwrap().len(), 0);
    }

    #[test]
    fn round_trips_the_protected_branches_of_a_repository() {
        let database = database();
        let repository_id = github_repository(&database, "desktop");
        replace(
            &database,
            repository_id,
            &branches(&["main", "development"]),
        )
        .unwrap();
        assert!(has_any(&database, repository_id).unwrap());
        assert_eq!(
            for_repository(&database, repository_id).unwrap(),
            branches(&["development", "main"])
        );
        let main = BranchName::new("main").unwrap();
        let other = BranchName::new("feature").unwrap();
        assert!(is_protected(&database, repository_id, &main).unwrap());
        assert!(!is_protected(&database, repository_id, &other).unwrap());
    }

    #[test]
    fn replaces_the_previous_branches() {
        let database = database();
        let repository_id = github_repository(&database, "desktop");
        replace(&database, repository_id, &branches(&["main", "release"])).unwrap();
        replace(&database, repository_id, &branches(&["development"])).unwrap();
        assert_eq!(
            for_repository(&database, repository_id).unwrap(),
            branches(&["development"])
        );
        replace(&database, repository_id, &[]).unwrap();
        assert!(!has_any(&database, repository_id).unwrap());
    }

    #[test]
    fn isolates_the_branches_of_each_repository() {
        let database = database();
        let alice = github_repository(&database, "alice");
        let bob = github_repository(&database, "bob");
        replace(&database, alice, &branches(&["main"])).unwrap();
        replace(&database, bob, &[]).unwrap();
        assert!(has_any(&database, alice).unwrap());
        assert!(!has_any(&database, bob).unwrap());
    }

    #[test]
    fn keeps_the_previous_branches_when_the_replacement_fails() {
        let database = database();
        let repository_id = github_repository(&database, "desktop");
        replace(&database, repository_id, &branches(&["main"])).unwrap();
        let error = replace(&database, repository_id, &branches(&["next", "next"])).unwrap_err();
        assert!(error.is_constraint_violation());
        assert_eq!(
            for_repository(&database, repository_id).unwrap(),
            branches(&["main"])
        );
    }

    #[test]
    fn rejects_branches_of_a_repository_that_does_not_exist() {
        let database = database();
        let error = replace(&database, 404, &branches(&["main"])).unwrap_err();
        assert!(error.is_constraint_violation());
    }

    #[test]
    fn removes_the_branches_with_their_repository() {
        let database = database();
        let repository_id = github_repository(&database, "desktop");
        replace(&database, repository_id, &branches(&["main"])).unwrap();
        database
            .connection()
            .execute("DELETE FROM github_repositories", [])
            .unwrap();
        assert!(!has_any(&database, repository_id).unwrap());
    }
}
