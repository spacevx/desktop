use rusqlite::{Row, params};

use crate::{
    Database, StorageError,
    mentionable_cache::{self, MentionableCacheEntry},
    query,
};

const SELECT_FOR_REPOSITORY: &str =
    "SELECT * FROM mentionables WHERE github_repository_id = ?1 ORDER BY login";
const DELETE_FOR_REPOSITORY: &str = "DELETE FROM mentionables WHERE github_repository_id = ?1";
const INSERT: &str =
    "INSERT INTO mentionables (github_repository_id, login, name, email, avatar_url)
    VALUES (?1, ?2, ?3, ?4, ?5)";

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct MentionableUser {
    pub login: String,
    pub name: Option<String>,
    pub email: String,
    pub avatar_url: String,
}

fn read(row: &Row<'_>) -> Result<MentionableUser, StorageError> {
    Ok(MentionableUser {
        login: row.get("login")?,
        name: row.get("name")?,
        email: row.get("email")?,
        avatar_url: row.get("avatar_url")?,
    })
}

pub fn for_repository(
    database: &Database,
    github_repository_id: i64,
) -> Result<Vec<MentionableUser>, StorageError> {
    query::all(
        database,
        SELECT_FOR_REPOSITORY,
        [github_repository_id],
        read,
    )
}

pub fn replace_for_repository(
    database: &Database,
    cache_entry: &MentionableCacheEntry,
    users: &[MentionableUser],
) -> Result<(), StorageError> {
    let github_repository_id = cache_entry.github_repository_id;
    database.transaction(|database| {
        query::execute(database, DELETE_FOR_REPOSITORY, [github_repository_id])?;
        mentionable_cache::put(database, cache_entry)?;
        for user in users {
            let parameters = params![
                github_repository_id,
                user.login,
                user.name,
                user.email,
                user.avatar_url,
            ];
            query::execute(database, INSERT, parameters)?;
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::{MentionableUser, for_repository, replace_for_repository};
    use crate::{
        Database,
        mentionable_cache::{self, MentionableCacheEntry},
        test_support::{database, github_repository, time},
    };

    fn user(login: &str, name: Option<&str>) -> MentionableUser {
        MentionableUser {
            login: login.to_owned(),
            name: name.map(str::to_owned),
            email: format!("{login}@users.noreply.github.com"),
            avatar_url: format!("https://avatars.githubusercontent.com/{login}"),
        }
    }

    fn entry(
        github_repository_id: i64,
        milliseconds: u64,
        etag: Option<&str>,
    ) -> MentionableCacheEntry {
        MentionableCacheEntry {
            github_repository_id,
            last_updated: time(milliseconds),
            etag: etag.map(str::to_owned),
        }
    }

    fn logins(database: &Database, github_repository_id: i64) -> Vec<String> {
        for_repository(database, github_repository_id)
            .unwrap()
            .into_iter()
            .map(|user| user.login)
            .collect()
    }

    #[test]
    fn has_no_mentionable_user_before_the_first_fetch() {
        let database = database();
        assert_eq!(for_repository(&database, 1).unwrap().len(), 0);
    }

    #[test]
    fn round_trips_users_with_and_without_a_name() {
        let database = database();
        let repository_id = github_repository(&database, "desktop");
        let users = [user("alice", Some("Alice")), user("bob", None)];
        replace_for_repository(
            &database,
            &entry(repository_id, 1_000, Some("etag")),
            &users,
        )
        .unwrap();
        assert_eq!(for_repository(&database, repository_id).unwrap(), users);
    }

    #[test]
    fn returns_users_ordered_by_login() {
        let database = database();
        let repository_id = github_repository(&database, "desktop");
        let users = [user("zoe", None), user("Bob", None), user("alice", None)];
        replace_for_repository(&database, &entry(repository_id, 1_000, None), &users).unwrap();
        assert_eq!(logins(&database, repository_id), ["Bob", "alice", "zoe"]);
    }

    #[test]
    fn replaces_the_users_and_the_cache_entry_together() {
        let database = database();
        let repository_id = github_repository(&database, "desktop");
        let first = entry(repository_id, 1_000, Some("first"));
        replace_for_repository(&database, &first, &[user("alice", None), user("bob", None)])
            .unwrap();
        let second = entry(repository_id, 2_000, Some("second"));
        replace_for_repository(&database, &second, &[user("carol", None)]).unwrap();
        assert_eq!(logins(&database, repository_id), ["carol"]);
        assert_eq!(
            mentionable_cache::get(&database, repository_id).unwrap(),
            Some(second)
        );
    }

    #[test]
    fn isolates_the_users_of_each_repository() {
        let database = database();
        let first = github_repository(&database, "first");
        let second = github_repository(&database, "second");
        replace_for_repository(
            &database,
            &entry(first, 1_000, None),
            &[user("alice", None)],
        )
        .unwrap();
        replace_for_repository(
            &database,
            &entry(second, 1_000, None),
            &[user("alice", None)],
        )
        .unwrap();
        replace_for_repository(&database, &entry(first, 2_000, None), &[]).unwrap();
        assert_eq!(logins(&database, first).len(), 0);
        assert_eq!(logins(&database, second), ["alice"]);
    }

    #[test]
    fn keeps_the_previous_users_and_cache_entry_when_the_replacement_fails() {
        let database = database();
        let repository_id = github_repository(&database, "desktop");
        let first = entry(repository_id, 1_000, Some("first"));
        replace_for_repository(&database, &first, &[user("alice", None)]).unwrap();
        let duplicated = [user("bob", None), user("bob", None)];
        let error =
            replace_for_repository(&database, &entry(repository_id, 2_000, None), &duplicated)
                .unwrap_err();
        assert!(error.is_constraint_violation());
        assert_eq!(logins(&database, repository_id), ["alice"]);
        assert_eq!(
            mentionable_cache::get(&database, repository_id).unwrap(),
            Some(first)
        );
    }
}
