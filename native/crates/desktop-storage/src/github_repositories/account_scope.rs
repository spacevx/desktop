use desktop_models::GitHubRepository;

use super::{
    GitHubRepositoryData, GitHubRepositoryRecord, find, get, hydration::hydrate, insert, missing,
    normalized_account_login,
};
use crate::{Database, StorageError};

pub fn for_account(
    database: &Database,
    id: i64,
    login: Option<&str>,
) -> Result<GitHubRepository, StorageError> {
    let account_login = login.map_or_default(normalized_account_login);
    database.transaction(|database| {
        let scoped_id = scoped_id(database, id, &account_login)?;
        let record = get(database, scoped_id)?.ok_or_else(|| missing(scoped_id))?;
        hydrate(database, record)
    })
}

fn scoped_id(database: &Database, id: i64, account_login: &str) -> Result<i64, StorageError> {
    let mut unscoped: Vec<GitHubRepositoryRecord> = Vec::new();
    let mut scoped_ancestor = None;
    let mut next = Some(id);
    while let Some(current) = next {
        if unscoped.iter().any(|record| record.id == current) {
            return Err(StorageError::ParentCycle(current));
        }
        let record = get(database, current)?.ok_or_else(|| missing(current))?;
        scoped_ancestor = existing_scope(database, &record, account_login)?;
        if scoped_ancestor.is_some() {
            break;
        }
        next = record.data.parent_id;
        unscoped.push(record);
    }
    for record in unscoped.into_iter().rev() {
        let data = GitHubRepositoryData {
            account_login: account_login.to_owned(),
            parent_id: scoped_ancestor,
            permission: None,
            last_prune_date: None,
            ..record.data
        };
        scoped_ancestor = Some(insert(database, &data)?);
    }
    scoped_ancestor.ok_or_else(|| missing(id))
}

fn existing_scope(
    database: &Database,
    record: &GitHubRepositoryRecord,
    account_login: &str,
) -> Result<Option<i64>, StorageError> {
    if record.data.account_login == account_login {
        return Ok(Some(record.id));
    }
    let existing = find(
        database,
        record.data.owner_id,
        &record.data.name,
        account_login,
    )?;
    Ok(existing.map(|existing| existing.id))
}

#[cfg(test)]
mod tests {
    use desktop_models::RepositoryPermission;

    use super::for_account;
    use crate::{
        Database, StorageError,
        github_repositories::{GitHubRepositoryData, get, insert},
        test_support::{database, github_repository_data, time},
    };

    fn assigned(database: &Database, name: &str, login: &str) -> GitHubRepositoryData {
        GitHubRepositoryData {
            account_login: login.to_owned(),
            permission: Some(RepositoryPermission::Admin),
            last_prune_date: Some(time(9_000)),
            is_private: Some(true),
            ..github_repository_data(database, name)
        }
    }

    fn count(database: &Database) -> i64 {
        database
            .connection()
            .query_row("SELECT COUNT(*) FROM github_repositories", [], |row| {
                row.get(0)
            })
            .unwrap()
    }

    #[test]
    fn returns_the_record_itself_when_it_already_belongs_to_the_account() {
        let database = database();
        let id = insert(&database, &assigned(&database, "repo", "alice")).unwrap();
        let repository = for_account(&database, id, Some("ALICE")).unwrap();
        assert_eq!(repository.database_id, id);
        assert_eq!(repository.permission, Some(RepositoryPermission::Admin));
        assert_eq!(count(&database), 1);
    }

    #[test]
    fn treats_no_login_as_the_unassigned_scope() {
        let database = database();
        let id = insert(&database, &github_repository_data(&database, "repo")).unwrap();
        assert_eq!(for_account(&database, id, None).unwrap().database_id, id);
        assert_eq!(count(&database), 1);
    }

    #[test]
    fn creates_a_copy_without_permissions_or_prune_date_for_another_account() {
        let database = database();
        let alice = insert(&database, &assigned(&database, "repo", "alice")).unwrap();
        let repository = for_account(&database, alice, Some("bob")).unwrap();
        assert_ne!(repository.database_id, alice);
        assert_eq!(repository.permission, None);
        assert_eq!(repository.is_private, Some(true));

        let record = get(&database, repository.database_id).unwrap().unwrap();
        assert_eq!(record.data.account_login, "bob");
        assert_eq!(record.data.last_prune_date, None);
        let original = get(&database, alice).unwrap().unwrap();
        assert_eq!(original.data.permission, Some(RepositoryPermission::Admin));
        assert_eq!(original.data.last_prune_date, Some(time(9_000)));
    }

    #[test]
    fn reuses_the_copy_that_already_exists_for_the_account() {
        let database = database();
        let alice = insert(&database, &assigned(&database, "repo", "alice")).unwrap();
        let bob = for_account(&database, alice, Some("bob")).unwrap();
        let again = for_account(&database, alice, Some("Bob")).unwrap();
        let back = for_account(&database, bob.database_id, Some("alice")).unwrap();
        assert_eq!(again.database_id, bob.database_id);
        assert_eq!(back.database_id, alice);
        assert_eq!(back.permission, Some(RepositoryPermission::Admin));
        assert_eq!(count(&database), 2);
    }

    #[test]
    fn scopes_the_parents_to_the_same_account() {
        let database = database();
        let parent = insert(&database, &assigned(&database, "parent", "alice")).unwrap();
        let mut fork = assigned(&database, "fork", "alice");
        fork.parent_id = Some(parent);
        let fork = insert(&database, &fork).unwrap();

        let scoped = for_account(&database, fork, Some("bob")).unwrap();
        let scoped_parent = scoped.parent.as_deref().unwrap();
        assert_ne!(scoped_parent.database_id, parent);
        assert_eq!(scoped_parent.name, "parent");
        assert_eq!(scoped_parent.permission, None);
        let record = get(&database, scoped_parent.database_id).unwrap().unwrap();
        assert_eq!(record.data.account_login, "bob");
        assert_eq!(count(&database), 4);
    }

    #[test]
    fn attaches_the_copy_to_a_parent_already_scoped_to_the_account() {
        let database = database();
        let parent = insert(&database, &assigned(&database, "parent", "alice")).unwrap();
        let bob_parent = insert(&database, &assigned(&database, "parent", "bob")).unwrap();
        let mut fork = assigned(&database, "fork", "alice");
        fork.parent_id = Some(parent);
        let fork = insert(&database, &fork).unwrap();

        let scoped = for_account(&database, fork, Some("bob")).unwrap();
        assert_eq!(scoped.parent.as_deref().unwrap().database_id, bob_parent);
        assert_eq!(count(&database), 4);
    }

    #[test]
    fn reports_an_unknown_repository() {
        assert!(matches!(
            for_account(&database(), 5, Some("alice")),
            Err(StorageError::MissingRecord { id: 5, .. })
        ));
    }
}
