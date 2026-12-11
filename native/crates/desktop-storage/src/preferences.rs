mod number_parsing;

use rusqlite::{Row, params};
use serde::{Serialize, de::DeserializeOwned};

use self::number_parsing::{format_float, parse_float, parse_integer};
use crate::{Database, StorageError, query};

const SELECT: &str = "SELECT value FROM preferences WHERE key = ?1";
const PUT: &str = "INSERT INTO preferences (key, value) VALUES (?1, ?2)
    ON CONFLICT (key) DO UPDATE SET value = excluded.value";
const DELETE: &str = "DELETE FROM preferences WHERE key = ?1";
const TRUE: &str = "1";
const FALSE: &str = "0";
const LEGACY_TRUE: &str = "true";
const LEGACY_FALSE: &str = "false";
const NUMBER_LIST_DELIMITER: &str = ",";

pub trait PreferenceEnum: Copy + 'static {
    const VARIANTS: &'static [Self];

    fn stored_value(self) -> &'static str;
}

fn serialization_error(key: &str, source: serde_json::Error) -> StorageError {
    StorageError::Serialization {
        key: key.to_owned(),
        source,
    }
}

pub fn get_string(database: &Database, key: &str) -> Result<Option<String>, StorageError> {
    let read = |row: &Row<'_>| Ok(row.get("value")?);
    query::first(database, SELECT, [key], read)
}

pub fn set_string(database: &Database, key: &str, value: &str) -> Result<(), StorageError> {
    query::execute(database, PUT, params![key, value]).map(drop)
}

pub fn remove(database: &Database, key: &str) -> Result<(), StorageError> {
    query::execute(database, DELETE, [key]).map(drop)
}

pub fn get_boolean(database: &Database, key: &str) -> Result<Option<bool>, StorageError> {
    let value = get_string(database, key)?;
    Ok(match value.as_deref() {
        Some(TRUE | LEGACY_TRUE) => Some(true),
        Some(FALSE | LEGACY_FALSE) => Some(false),
        Some(_) | None => None,
    })
}

pub fn set_boolean(database: &Database, key: &str, value: bool) -> Result<(), StorageError> {
    set_string(database, key, if value { TRUE } else { FALSE })
}

pub fn get_integer(database: &Database, key: &str) -> Result<Option<i64>, StorageError> {
    let value = get_string(database, key)?;
    Ok(value.as_deref().and_then(parse_integer))
}

pub fn set_integer(database: &Database, key: &str, value: i64) -> Result<(), StorageError> {
    set_string(database, key, &value.to_string())
}

pub fn get_float(database: &Database, key: &str) -> Result<Option<f64>, StorageError> {
    let value = get_string(database, key)?;
    Ok(value.as_deref().and_then(parse_float))
}

pub fn set_float(database: &Database, key: &str, value: f64) -> Result<(), StorageError> {
    set_string(database, key, &format_float(value))
}

pub fn get_number_list(database: &Database, key: &str) -> Result<Vec<f64>, StorageError> {
    let value = get_string(database, key)?.unwrap_or_default();
    Ok(value
        .split(NUMBER_LIST_DELIMITER)
        .filter_map(parse_float)
        .collect())
}

pub fn set_number_list(database: &Database, key: &str, values: &[f64]) -> Result<(), StorageError> {
    let formatted: Vec<String> = values.iter().copied().map(format_float).collect();
    set_string(database, key, &formatted.join(NUMBER_LIST_DELIMITER))
}

pub fn get_string_list(database: &Database, key: &str) -> Result<Vec<String>, StorageError> {
    Ok(get_object(database, key)?.unwrap_or_default())
}

pub fn set_string_list<S: AsRef<str>>(
    database: &Database,
    key: &str,
    values: &[S],
) -> Result<(), StorageError> {
    let values: Vec<&str> = values.iter().map(AsRef::as_ref).collect();
    set_object(database, key, &values)
}

pub fn get_enum<T: PreferenceEnum>(
    database: &Database,
    key: &str,
) -> Result<Option<T>, StorageError> {
    let value = get_string(database, key)?;
    Ok(value.and_then(|value| {
        T::VARIANTS
            .iter()
            .copied()
            .find(|variant| variant.stored_value() == value)
    }))
}

pub fn set_enum<T: PreferenceEnum>(
    database: &Database,
    key: &str,
    value: T,
) -> Result<(), StorageError> {
    set_string(database, key, value.stored_value())
}

pub fn get_object<T: DeserializeOwned>(
    database: &Database,
    key: &str,
) -> Result<Option<T>, StorageError> {
    let value = get_string(database, key)?;
    Ok(value.and_then(|value| serde_json::from_str(&value).ok()))
}

pub fn set_object<T: Serialize + ?Sized>(
    database: &Database,
    key: &str,
    value: &T,
) -> Result<(), StorageError> {
    let serialized =
        serde_json::to_string(value).map_err(|source| serialization_error(key, source))?;
    set_string(database, key, &serialized)
}

#[cfg(test)]
mod tests;
