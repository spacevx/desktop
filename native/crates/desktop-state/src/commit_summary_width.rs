use desktop_storage::preferences;

use crate::{StateError, Storage};

const COMMIT_SUMMARY_WIDTH_KEY: &str = "commit-summary-width";

pub fn stored_commit_summary_width(storage: &Storage) -> Result<Option<f32>, StateError> {
    let width =
        storage.run(|database| preferences::get_string(database, COMMIT_SUMMARY_WIDTH_KEY))?;
    Ok(width.and_then(|width| width.parse().ok()))
}

pub fn remember_commit_summary_width(storage: &Storage, width: f32) -> Result<(), StateError> {
    storage.run(|database| {
        preferences::set_string(database, COMMIT_SUMMARY_WIDTH_KEY, &width.to_string())
    })
}

pub fn forget_commit_summary_width(storage: &Storage) -> Result<(), StateError> {
    storage.run(|database| preferences::remove(database, COMMIT_SUMMARY_WIDTH_KEY))
}

#[cfg(test)]
mod tests {
    use desktop_storage::Database;

    use super::{
        forget_commit_summary_width, remember_commit_summary_width, stored_commit_summary_width,
    };
    use crate::Storage;

    #[test]
    fn remembers_and_forgets_the_width() {
        let storage = Storage::new(Database::open_in_memory().unwrap());
        assert_eq!(stored_commit_summary_width(&storage).unwrap(), None);
        remember_commit_summary_width(&storage, 320.0).unwrap();
        assert_eq!(stored_commit_summary_width(&storage).unwrap(), Some(320.0));
        forget_commit_summary_width(&storage).unwrap();
        assert_eq!(stored_commit_summary_width(&storage).unwrap(), None);
    }
}
