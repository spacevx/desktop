use std::{io, path::PathBuf};

use desktop_models::ModelError;
use rusqlite::ErrorCode;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("the APPDATA environment variable is not set")]
    MissingApplicationData,
    #[error("could not create the database directory {}: {source}", path.display())]
    CreateDirectory {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error(
        "the database uses schema version {found}, newer than the supported version {supported}"
    )]
    UnsupportedSchemaVersion { found: u32, supported: u32 },
    #[error(transparent)]
    Sqlite(#[from] rusqlite::Error),
    #[error("no record with the id {id} in `{table}`")]
    MissingRecord { table: &'static str, id: i64 },
    #[error("the GitHub repository {0} is its own ancestor")]
    ParentCycle(i64),
    #[error("the path {} is not valid Unicode", .0.display())]
    NonUnicodePath(PathBuf),
    #[error("`{value}` is not a valid value for `{column}`")]
    InvalidValue { column: &'static str, value: String },
    #[error("the timestamp cannot be stored as Unix milliseconds")]
    TimestampOutOfRange,
    #[error("could not serialize the preference `{key}`: {source}")]
    Serialization {
        key: String,
        #[source]
        source: serde_json::Error,
    },
    #[error(transparent)]
    Model(#[from] ModelError),
}

impl StorageError {
    pub fn is_constraint_violation(&self) -> bool {
        if let Self::Sqlite(rusqlite::Error::SqliteFailure(failure, _)) = self {
            failure.code == ErrorCode::ConstraintViolation
        } else {
            false
        }
    }
}
