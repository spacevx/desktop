use desktop_models::GitHubRepository;

use super::{GitHubRepositoryRecord, get, missing};
use crate::{Database, StorageError, owners};

pub fn load(database: &Database, id: i64) -> Result<Option<GitHubRepository>, StorageError> {
    database.read_transaction(|database| load_within_transaction(database, id))
}

pub(crate) fn load_within_transaction(
    database: &Database,
    id: i64,
) -> Result<Option<GitHubRepository>, StorageError> {
    get(database, id)?
        .map(|record| hydrate(database, record))
        .transpose()
}

pub(crate) fn hydrate(
    database: &Database,
    record: GitHubRepositoryRecord,
) -> Result<GitHubRepository, StorageError> {
    let mut parent = None;
    for ancestor in ancestors(database, &record)?.into_iter().rev() {
        parent = Some(Box::new(to_model(database, ancestor, parent)?));
    }
    to_model(database, record, parent)
}

fn ancestors(
    database: &Database,
    record: &GitHubRepositoryRecord,
) -> Result<Vec<GitHubRepositoryRecord>, StorageError> {
    let mut ancestors: Vec<GitHubRepositoryRecord> = Vec::new();
    let mut next = record.data.parent_id;
    while let Some(id) = next {
        if id == record.id || ancestors.iter().any(|ancestor| ancestor.id == id) {
            return Err(StorageError::ParentCycle(id));
        }
        let ancestor = get(database, id)?.ok_or_else(|| missing(id))?;
        next = ancestor.data.parent_id;
        ancestors.push(ancestor);
    }
    Ok(ancestors)
}

fn to_model(
    database: &Database,
    record: GitHubRepositoryRecord,
    parent: Option<Box<GitHubRepository>>,
) -> Result<GitHubRepository, StorageError> {
    let owner_id = record.data.owner_id;
    let owner = owners::get(database, owner_id)?.ok_or(StorageError::MissingRecord {
        table: owners::TABLE,
        id: owner_id,
    })?;
    Ok(GitHubRepository {
        name: record.data.name,
        owner,
        database_id: record.id,
        is_private: record.data.is_private,
        html_url: record.data.html_url,
        clone_url: record.data.clone_url,
        has_issues_enabled: record.data.has_issues_enabled,
        is_archived: record.data.is_archived,
        permission: record.data.permission,
        parent,
    })
}

#[cfg(test)]
mod tests {
    use desktop_models::{AccountKind, RepositoryPermission};

    use super::load;
    use crate::{
        StorageError,
        github_repositories::{GitHubRepositoryData, get, insert, upsert},
        test_support::{ENDPOINT, OWNER_LOGIN, database, github_repository_data},
    };

    #[test]
    fn returns_nothing_for_an_unknown_id() {
        assert_eq!(load(&database(), 1).unwrap(), None);
    }

    #[test]
    fn builds_the_model_with_its_owner() {
        let database = database();
        let data = GitHubRepositoryData {
            is_private: Some(true),
            html_url: Some("https://github.com/desktop/desktop".to_owned()),
            clone_url: Some("https://github.com/desktop/desktop.git".to_owned()),
            has_issues_enabled: Some(true),
            is_archived: Some(false),
            permission: Some(RepositoryPermission::Write),
            ..github_repository_data(&database, "desktop")
        };
        let id = insert(&database, &data).unwrap();
        let repository = load(&database, id).unwrap().unwrap();
        assert_eq!(repository.database_id, id);
        assert_eq!(repository.name, "desktop");
        assert_eq!(repository.owner.login, OWNER_LOGIN);
        assert_eq!(repository.owner.id, data.owner_id);
        assert_eq!(repository.owner.kind, Some(AccountKind::Organization));
        assert_eq!(repository.endpoint(), ENDPOINT);
        assert_eq!(repository.full_name(), "desktop/desktop");
        assert_eq!(repository.is_private, Some(true));
        assert_eq!(repository.html_url, data.html_url);
        assert_eq!(repository.clone_url, data.clone_url);
        assert_eq!(repository.has_issues_enabled, Some(true));
        assert_eq!(repository.is_archived, Some(false));
        assert_eq!(repository.permission, Some(RepositoryPermission::Write));
        assert!(!repository.is_fork());
    }

    #[test]
    fn builds_the_whole_chain_of_parents() {
        let database = database();
        let root = insert(&database, &github_repository_data(&database, "root")).unwrap();
        let mut data = github_repository_data(&database, "middle");
        data.parent_id = Some(root);
        let middle = insert(&database, &data).unwrap();
        let mut data = github_repository_data(&database, "fork");
        data.parent_id = Some(middle);
        let fork = insert(&database, &data).unwrap();

        let repository = load(&database, fork).unwrap().unwrap();
        let parent = repository.parent.as_deref().unwrap();
        let grandparent = parent.parent.as_deref().unwrap();
        assert!(repository.is_fork());
        assert_eq!(parent.database_id, middle);
        assert_eq!(grandparent.database_id, root);
        assert_eq!(grandparent.parent, None);
    }

    #[test]
    fn reports_a_cycle_of_parents() {
        let database = database();
        let mut first = github_repository_data(&database, "first");
        let first_id = insert(&database, &first).unwrap();
        let mut second = github_repository_data(&database, "second");
        second.parent_id = Some(first_id);
        let second_id = insert(&database, &second).unwrap();
        first.parent_id = Some(second_id);
        upsert(&database, &first).unwrap();

        assert!(get(&database, first_id).unwrap().is_some());
        assert!(matches!(
            load(&database, first_id),
            Err(StorageError::ParentCycle(_))
        ));
    }
}
