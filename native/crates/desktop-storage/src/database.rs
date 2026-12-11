use std::{
    env, fs,
    path::{Path, PathBuf},
    time::Duration,
};

use rusqlite::{Connection, Transaction, TransactionBehavior};

use crate::{StorageError, schema};

const APPLICATION_DATA_VARIABLE: &str = "APPDATA";
const APPLICATION_DIRECTORY: &str = "GitHub Desktop Native";
const DATABASE_FILE_NAME: &str = "desktop.sqlite3";
const BUSY_TIMEOUT: Duration = Duration::from_secs(5);
const STATEMENT_CACHE_CAPACITY: usize = 128;
const BEGIN_NESTED: &str = "SAVEPOINT nested_transaction";
const COMMIT_NESTED: &str = "RELEASE nested_transaction";
const ROLLBACK_NESTED: &str = "ROLLBACK TO nested_transaction; RELEASE nested_transaction";

#[derive(Debug)]
pub struct Database {
    connection: Connection,
}

impl Database {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, StorageError> {
        let path = path.as_ref();
        if let Some(directory) = path.parent() {
            fs::create_dir_all(directory).map_err(|source| StorageError::CreateDirectory {
                path: directory.to_path_buf(),
                source,
            })?;
        }
        Self::prepare(Connection::open(path)?, schema::MIGRATIONS)
    }

    pub fn open_in_memory() -> Result<Self, StorageError> {
        Self::prepare(Connection::open_in_memory()?, schema::MIGRATIONS)
    }

    pub(crate) fn prepare(
        connection: Connection,
        migrations: &[&str],
    ) -> Result<Self, StorageError> {
        connection.busy_timeout(BUSY_TIMEOUT)?;
        connection.set_prepared_statement_cache_capacity(STATEMENT_CACHE_CAPACITY);
        connection.pragma_update(None, "journal_mode", "WAL")?;
        connection.pragma_update(None, "synchronous", "NORMAL")?;
        connection.pragma_update(None, "foreign_keys", true)?;
        let database = Self { connection };
        schema::migrate(&database, migrations)?;
        Ok(database)
    }

    pub fn schema_version(&self) -> Result<u32, StorageError> {
        schema::current_version(self)
    }

    pub fn transaction<T>(
        &self,
        work: impl FnOnce(&Self) -> Result<T, StorageError>,
    ) -> Result<T, StorageError> {
        self.run(TransactionBehavior::Immediate, work)
    }

    pub fn read_transaction<T>(
        &self,
        work: impl FnOnce(&Self) -> Result<T, StorageError>,
    ) -> Result<T, StorageError> {
        self.run(TransactionBehavior::Deferred, work)
    }

    fn run<T>(
        &self,
        behavior: TransactionBehavior,
        work: impl FnOnce(&Self) -> Result<T, StorageError>,
    ) -> Result<T, StorageError> {
        if !self.connection.is_autocommit() {
            return self.nested_transaction(work);
        }
        let transaction = Transaction::new_unchecked(&self.connection, behavior)?;
        let value = work(self)?;
        transaction.commit()?;
        Ok(value)
    }

    fn nested_transaction<T>(
        &self,
        work: impl FnOnce(&Self) -> Result<T, StorageError>,
    ) -> Result<T, StorageError> {
        self.connection.execute_batch(BEGIN_NESTED)?;
        match work(self) {
            Ok(value) => {
                self.connection.execute_batch(COMMIT_NESTED)?;
                Ok(value)
            }
            Err(error) => {
                self.connection.execute_batch(ROLLBACK_NESTED)?;
                Err(error)
            }
        }
    }

    pub(crate) const fn connection(&self) -> &Connection {
        &self.connection
    }
}

pub fn default_database_path() -> Result<PathBuf, StorageError> {
    env::var_os(APPLICATION_DATA_VARIABLE)
        .filter(|directory| !directory.is_empty())
        .map(|directory| database_path_in(Path::new(&directory)))
        .ok_or(StorageError::MissingApplicationData)
}

fn database_path_in(application_data: &Path) -> PathBuf {
    application_data
        .join(APPLICATION_DIRECTORY)
        .join(DATABASE_FILE_NAME)
}

#[cfg(test)]
mod tests {
    use std::{env, path::Path};

    use super::{Database, database_path_in, default_database_path};
    use crate::{StorageError, preferences};

    fn journal_mode(database: &Database) -> String {
        database
            .connection()
            .pragma_query_value(None, "journal_mode", |row| row.get(0))
            .unwrap()
    }

    fn has_foreign_keys(database: &Database) -> bool {
        database
            .connection()
            .pragma_query_value(None, "foreign_keys", |row| row.get(0))
            .unwrap()
    }

    #[test]
    fn builds_the_default_path_under_the_native_application_folder() {
        let path = database_path_in(Path::new(r"C:\Users\someone\AppData\Roaming"));
        assert_eq!(
            path,
            Path::new(r"C:\Users\someone\AppData\Roaming\GitHub Desktop Native\desktop.sqlite3")
        );
    }

    #[test]
    fn reads_the_default_path_from_the_environment() {
        match env::var_os("APPDATA").filter(|directory| !directory.is_empty()) {
            Some(directory) => assert_eq!(
                default_database_path().unwrap(),
                database_path_in(Path::new(&directory))
            ),
            None => assert!(matches!(
                default_database_path(),
                Err(StorageError::MissingApplicationData)
            )),
        }
    }

    #[test]
    fn opens_a_file_database_with_write_ahead_logging_and_foreign_keys() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("nested").join("desktop.sqlite3");
        let database = Database::open(&path).unwrap();
        assert!(path.is_file());
        assert_eq!(journal_mode(&database), "wal");
        assert!(has_foreign_keys(&database));
    }

    #[test]
    fn opens_an_in_memory_database_with_foreign_keys() {
        let database = Database::open_in_memory().unwrap();
        assert!(has_foreign_keys(&database));
        assert!(database.schema_version().unwrap() >= 1);
    }

    #[test]
    fn keeps_data_between_two_openings_of_the_same_file() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("desktop.sqlite3");
        let first = Database::open(&path).unwrap();
        let version = first.schema_version().unwrap();
        preferences::set_string(&first, "key", "value").unwrap();
        drop(first);
        let second = Database::open(&path).unwrap();
        assert_eq!(second.schema_version().unwrap(), version);
        assert_eq!(
            preferences::get_string(&second, "key").unwrap().as_deref(),
            Some("value")
        );
    }

    #[test]
    fn shares_committed_data_between_two_connections_to_the_same_file() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("desktop.sqlite3");
        let writer = Database::open(&path).unwrap();
        let reader = Database::open(&path).unwrap();
        preferences::set_string(&writer, "key", "value").unwrap();
        assert_eq!(
            preferences::get_string(&reader, "key").unwrap().as_deref(),
            Some("value")
        );
    }

    #[test]
    fn reads_while_another_connection_holds_the_write_lock() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("desktop.sqlite3");
        let writer = Database::open(&path).unwrap();
        let reader = Database::open(&path).unwrap();
        preferences::set_string(&writer, "key", "committed").unwrap();
        writer
            .transaction(|writer| {
                preferences::set_string(writer, "key", "pending")?;
                let seen =
                    reader.read_transaction(|reader| preferences::get_string(reader, "key"))?;
                assert_eq!(seen.as_deref(), Some("committed"));
                Ok(())
            })
            .unwrap();
        assert_eq!(
            preferences::get_string(&reader, "key").unwrap().as_deref(),
            Some("pending")
        );
    }

    #[test]
    fn reports_a_directory_that_cannot_be_created() {
        let directory = tempfile::tempdir().unwrap();
        let file = directory.path().join("not-a-directory");
        std::fs::write(&file, b"").unwrap();
        let result = Database::open(file.join("desktop.sqlite3"));
        assert!(matches!(
            result,
            Err(StorageError::CreateDirectory { path, .. }) if path == file
        ));
    }

    #[test]
    fn reports_a_file_that_is_not_a_database() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("desktop.sqlite3");
        std::fs::write(&path, b"this is not an SQLite database, only some text").unwrap();
        assert!(matches!(
            Database::open(&path),
            Err(StorageError::Sqlite(_))
        ));
    }

    #[test]
    fn can_move_to_a_background_thread() {
        let database = Database::open_in_memory().unwrap();
        let value = std::thread::spawn(move || {
            preferences::set_string(&database, "key", "value")?;
            preferences::get_string(&database, "key")
        })
        .join()
        .unwrap()
        .unwrap();
        assert_eq!(value.as_deref(), Some("value"));
    }

    #[test]
    fn commits_a_successful_transaction() {
        let database = Database::open_in_memory().unwrap();
        let value = database
            .transaction(|database| {
                preferences::set_string(database, "key", "value")?;
                Ok(7)
            })
            .unwrap();
        assert_eq!(value, 7);
        assert!(preferences::get_string(&database, "key").unwrap().is_some());
    }

    #[test]
    fn rolls_back_a_failed_transaction() {
        let database = Database::open_in_memory().unwrap();
        let result: Result<(), StorageError> = database.transaction(|database| {
            preferences::set_string(database, "key", "value")?;
            Err(StorageError::TimestampOutOfRange)
        });
        assert!(matches!(result, Err(StorageError::TimestampOutOfRange)));
        assert!(preferences::get_string(&database, "key").unwrap().is_none());
    }

    #[test]
    fn rolls_back_only_the_failed_nested_transaction() {
        let database = Database::open_in_memory().unwrap();
        database
            .transaction(|database| {
                preferences::set_string(database, "outer", "kept")?;
                let nested: Result<(), StorageError> = database.transaction(|database| {
                    preferences::set_string(database, "inner", "dropped")?;
                    Err(StorageError::TimestampOutOfRange)
                });
                assert!(nested.is_err());
                database.transaction(|database| preferences::set_string(database, "second", "kept"))
            })
            .unwrap();
        assert!(
            preferences::get_string(&database, "outer")
                .unwrap()
                .is_some()
        );
        assert!(
            preferences::get_string(&database, "inner")
                .unwrap()
                .is_none()
        );
        assert!(
            preferences::get_string(&database, "second")
                .unwrap()
                .is_some()
        );
    }

    #[test]
    fn rolls_back_nested_work_when_the_outer_transaction_fails() {
        let database = Database::open_in_memory().unwrap();
        let result: Result<(), StorageError> = database.transaction(|database| {
            database.transaction(|database| preferences::set_string(database, "inner", "value"))?;
            Err(StorageError::TimestampOutOfRange)
        });
        assert!(result.is_err());
        assert!(
            preferences::get_string(&database, "inner")
                .unwrap()
                .is_none()
        );
    }
}
