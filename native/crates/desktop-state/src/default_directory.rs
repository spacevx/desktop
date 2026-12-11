use std::{
    env,
    path::{Path, PathBuf},
};

use desktop_storage::preferences;

use crate::{StateError, Storage};

const LAST_CLONE_LOCATION_KEY: &str = "last-clone-location";
const HOME_VARIABLE: &str = "USERPROFILE";
const DOCUMENTS_DIRECTORY: &str = "Documents";
const DEFAULT_DIRECTORY_NAME: &str = "GitHub";

fn default_directory_in(home: &Path) -> PathBuf {
    home.join(DOCUMENTS_DIRECTORY).join(DEFAULT_DIRECTORY_NAME)
}

pub fn default_directory(storage: &Storage) -> Result<PathBuf, StateError> {
    let remembered =
        storage.run(|database| preferences::get_string(database, LAST_CLONE_LOCATION_KEY))?;
    if let Some(remembered) = remembered.filter(|path| !path.is_empty()) {
        return Ok(PathBuf::from(remembered));
    }
    let home = env::var_os(HOME_VARIABLE).map(PathBuf::from);
    Ok(default_directory_in(&home.unwrap_or_default()))
}

pub fn remember_default_directory(storage: &Storage, path: &Path) -> Result<(), StateError> {
    let path = path.to_string_lossy();
    storage.run(|database| preferences::set_string(database, LAST_CLONE_LOCATION_KEY, &path))
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use desktop_storage::Database;

    use super::{default_directory, default_directory_in, remember_default_directory};
    use crate::Storage;

    #[test]
    fn defaults_to_the_github_folder_of_the_documents() {
        assert_eq!(
            default_directory_in(Path::new(r"C:\Users\octocat")),
            PathBuf::from(r"C:\Users\octocat\Documents\GitHub")
        );
        let storage = Storage::new(Database::open_in_memory().unwrap());
        let directory = default_directory(&storage).unwrap();
        assert!(directory.ends_with(r"Documents\GitHub"));
    }

    #[test]
    fn returns_the_last_remembered_directory() {
        let storage = Storage::new(Database::open_in_memory().unwrap());
        let chosen = Path::new(r"D:\source");

        remember_default_directory(&storage, chosen).unwrap();

        assert_eq!(default_directory(&storage).unwrap(), chosen);
    }
}
