use crate::{Database, StorageError};

const USER_VERSION: &str = "user_version";

pub(crate) const MIGRATIONS: &[&str] = &[include_str!("schema/version_1.sql")];

pub(crate) fn current_version(database: &Database) -> Result<u32, StorageError> {
    Ok(database
        .connection()
        .pragma_query_value(None, USER_VERSION, |row| row.get(0))?)
}

pub(crate) fn migrate(database: &Database, migrations: &[&str]) -> Result<(), StorageError> {
    database.transaction(|database| {
        let connection = database.connection();
        let found = current_version(database)?;
        let mut supported = 0_u32;
        for migration in migrations {
            supported = supported.saturating_add(1);
            if supported > found {
                connection.execute_batch(migration)?;
                connection.pragma_update(None, USER_VERSION, supported)?;
            }
        }
        if found > supported {
            return Err(StorageError::UnsupportedSchemaVersion { found, supported });
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use rusqlite::Connection;

    use super::MIGRATIONS;
    use crate::{Database, StorageError};

    const FIRST: &str = "CREATE TABLE items (id INTEGER PRIMARY KEY, name TEXT NOT NULL) STRICT;
        INSERT INTO items (name) VALUES ('kept');";
    const SECOND: &str = "ALTER TABLE items ADD COLUMN status TEXT;
        CREATE INDEX items_status ON items (status);";
    const BROKEN: &str = "CREATE TABLE other (id INTEGER PRIMARY KEY) STRICT;
        INSERT INTO missing_table (id) VALUES (1);";

    fn names(database: &Database, kind: &str) -> Vec<String> {
        let mut statement = database
            .connection()
            .prepare(
                "SELECT name FROM sqlite_schema
                 WHERE type = ?1 AND name NOT LIKE 'sqlite_%' ORDER BY name",
            )
            .unwrap();
        statement
            .query_map([kind], |row| row.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect()
    }

    fn item_count(database: &Database) -> i64 {
        database
            .connection()
            .query_row("SELECT COUNT(*) FROM items", [], |row| row.get(0))
            .unwrap()
    }

    #[test]
    fn creates_every_table_of_the_latest_schema() {
        let database = Database::open_in_memory().unwrap();
        assert_eq!(
            names(&database, "table"),
            [
                "github_repositories",
                "issues",
                "mentionable_cache",
                "mentionables",
                "owners",
                "preferences",
                "protected_branches",
                "pull_requests",
                "pull_requests_last_updated",
                "repositories",
            ]
        );
        assert_eq!(
            names(&database, "index"),
            [
                "github_repositories_parent_id",
                "issues_github_repository_id_updated_at",
                "issues_number",
                "pull_requests_head_repository_id",
                "repositories_github_repository_id",
            ]
        );
    }

    fn unique_columns(database: &Database, table: &str) -> Vec<String> {
        let mut statement = database
            .connection()
            .prepare(
                "SELECT group_concat(columns.name, '+' ORDER BY columns.seqno)
                 FROM pragma_index_list(?1) AS indexes, pragma_index_info(indexes.name) AS columns
                 WHERE indexes.\"unique\" = 1
                 GROUP BY indexes.name
                 ORDER BY 1",
            )
            .unwrap();
        statement
            .query_map([table], |row| row.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect()
    }

    #[test]
    fn keeps_the_uniqueness_constraints_of_the_latest_dexie_schema() {
        let database = Database::open_in_memory().unwrap();
        let expected = [
            ("owners", vec!["key"]),
            ("github_repositories", vec!["owner_id+name+account_login"]),
            ("repositories", vec!["path"]),
            ("protected_branches", vec!["repository_id+name"]),
            ("pull_requests", vec!["base_repository_id+number"]),
            ("mentionables", vec!["github_repository_id+login"]),
            ("issues", vec!["github_repository_id+number"]),
            ("preferences", vec!["key"]),
        ];
        for (table, columns) in expected {
            assert_eq!(unique_columns(&database, table), columns, "{table}");
        }
    }

    #[test]
    fn records_the_number_of_migrations_as_the_user_version() {
        let database = Database::open_in_memory().unwrap();
        let expected = u32::try_from(MIGRATIONS.len()).unwrap();
        assert_eq!(database.schema_version().unwrap(), expected);
    }

    #[test]
    fn applies_only_the_migrations_that_are_missing() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("migrations.sqlite3");

        let first = Database::prepare(Connection::open(&path).unwrap(), &[FIRST]).unwrap();
        assert_eq!(first.schema_version().unwrap(), 1);
        assert_eq!(item_count(&first), 1);
        drop(first);

        let second = Database::prepare(Connection::open(&path).unwrap(), &[FIRST, SECOND]).unwrap();
        assert_eq!(second.schema_version().unwrap(), 2);
        assert_eq!(item_count(&second), 1);
        assert_eq!(names(&second, "index"), ["items_status"]);
        drop(second);

        let third = Database::prepare(Connection::open(&path).unwrap(), &[FIRST, SECOND]).unwrap();
        assert_eq!(third.schema_version().unwrap(), 2);
        assert_eq!(item_count(&third), 1);
    }

    #[test]
    fn opening_the_same_file_twice_does_not_run_the_schema_again() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("desktop.sqlite3");
        let first = Database::open(&path).unwrap();
        let version = first.schema_version().unwrap();
        let tables = names(&first, "table");
        drop(first);
        let second = Database::open(&path).unwrap();
        assert_eq!(second.schema_version().unwrap(), version);
        assert_eq!(names(&second, "table"), tables);
    }

    #[test]
    fn rolls_back_a_migration_that_fails() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("broken.sqlite3");
        let result = Database::prepare(Connection::open(&path).unwrap(), &[FIRST, BROKEN]);
        assert!(matches!(result, Err(StorageError::Sqlite(_))));

        let database = Database::prepare(Connection::open(&path).unwrap(), &[]).unwrap();
        assert_eq!(database.schema_version().unwrap(), 0);
        assert_eq!(names(&database, "table").len(), 0);
    }

    #[test]
    fn refuses_a_database_written_by_a_newer_version() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("newer.sqlite3");
        drop(Database::prepare(Connection::open(&path).unwrap(), &[FIRST, SECOND]).unwrap());

        let result = Database::prepare(Connection::open(&path).unwrap(), &[FIRST]);
        assert!(matches!(
            result,
            Err(StorageError::UnsupportedSchemaVersion {
                found: 2,
                supported: 1
            })
        ));
    }
}
