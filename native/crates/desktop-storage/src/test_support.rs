use std::time::{Duration, SystemTime, UNIX_EPOCH};

use desktop_models::AccountKind;

use crate::{
    Database,
    github_repositories::{self, GitHubRepositoryData},
    owners,
};

pub(crate) const ENDPOINT: &str = "https://api.github.com";
pub(crate) const OWNER_LOGIN: &str = "desktop";

pub(crate) fn database() -> Database {
    Database::open_in_memory().unwrap()
}

pub(crate) fn time(milliseconds: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_millis(milliseconds)
}

pub(crate) fn owner_id(database: &Database) -> i64 {
    owners::put(
        database,
        ENDPOINT,
        OWNER_LOGIN,
        Some(AccountKind::Organization),
    )
    .unwrap()
    .id
}

pub(crate) fn github_repository_data(database: &Database, name: &str) -> GitHubRepositoryData {
    GitHubRepositoryData::skeleton(owner_id(database), name, "")
}

pub(crate) fn github_repository(database: &Database, name: &str) -> i64 {
    github_repositories::insert(database, &github_repository_data(database, name)).unwrap()
}
