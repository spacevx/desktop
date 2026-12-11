use rusqlite::{Params, Row};

use crate::{Database, StorageError};

pub(crate) fn execute(
    database: &Database,
    sql: &str,
    parameters: impl Params,
) -> Result<usize, StorageError> {
    let mut statement = database.connection().prepare_cached(sql)?;
    Ok(statement.execute(parameters)?)
}

pub(crate) fn insert(
    database: &Database,
    sql: &str,
    parameters: impl Params,
) -> Result<i64, StorageError> {
    let mut statement = database.connection().prepare_cached(sql)?;
    Ok(statement.insert(parameters)?)
}

pub(crate) fn all<T>(
    database: &Database,
    sql: &str,
    parameters: impl Params,
    read: impl Fn(&Row<'_>) -> Result<T, StorageError>,
) -> Result<Vec<T>, StorageError> {
    let mut statement = database.connection().prepare_cached(sql)?;
    let mut rows = statement.query(parameters)?;
    let mut records = Vec::new();
    while let Some(row) = rows.next()? {
        records.push(read(row)?);
    }
    Ok(records)
}

pub(crate) fn first<T>(
    database: &Database,
    sql: &str,
    parameters: impl Params,
    read: impl FnOnce(&Row<'_>) -> Result<T, StorageError>,
) -> Result<Option<T>, StorageError> {
    let mut statement = database.connection().prepare_cached(sql)?;
    let mut rows = statement.query(parameters)?;
    rows.next()?.map(read).transpose()
}
