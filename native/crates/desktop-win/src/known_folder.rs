use std::path::PathBuf;

use thiserror::Error;
use windows::{
    Win32::{
        System::Com::CoTaskMemFree,
        UI::Shell::{
            FOLDERID_Desktop, FOLDERID_LocalAppData, FOLDERID_Programs, FOLDERID_RoamingAppData,
            KF_FLAG_DEFAULT, SHGetKnownFolderPath,
        },
    },
    core::{GUID, PWSTR},
};

#[derive(Debug, Error)]
pub enum KnownFolderError {
    #[error("cannot locate the folder: {0}")]
    Shell(#[from] windows::core::Error),
    #[error("the folder path is not valid UTF-16")]
    InvalidPath,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KnownFolder {
    LocalAppData,
    RoamingAppData,
    Programs,
    Desktop,
}

impl KnownFolder {
    const fn identifier(self) -> GUID {
        match self {
            Self::LocalAppData => FOLDERID_LocalAppData,
            Self::RoamingAppData => FOLDERID_RoamingAppData,
            Self::Programs => FOLDERID_Programs,
            Self::Desktop => FOLDERID_Desktop,
        }
    }
}

struct TaskString(PWSTR);

impl Drop for TaskString {
    #[expect(
        unsafe_code,
        reason = "the string was allocated by SHGetKnownFolderPath with the COM task allocator and is freed once"
    )]
    fn drop(&mut self) {
        unsafe { CoTaskMemFree(Some(self.0.0.cast_const().cast())) };
    }
}

impl TaskString {
    #[expect(
        unsafe_code,
        reason = "the pointer is a null-terminated wide string owned by this guard until it drops"
    )]
    fn to_path(&self) -> Result<PathBuf, KnownFolderError> {
        let text = unsafe { self.0.to_string() }.map_err(|_| KnownFolderError::InvalidPath)?;
        Ok(PathBuf::from(text))
    }
}

#[expect(
    unsafe_code,
    reason = "the identifier points at a constant GUID and no token is passed, so the current user is used"
)]
fn folder_path(identifier: &GUID) -> Result<TaskString, KnownFolderError> {
    let path = unsafe { SHGetKnownFolderPath(identifier, KF_FLAG_DEFAULT, None) }?;
    Ok(TaskString(path))
}

pub fn known_folder(folder: KnownFolder) -> Result<PathBuf, KnownFolderError> {
    folder_path(&folder.identifier())?.to_path()
}

#[cfg(test)]
mod tests {
    use super::{KnownFolder, known_folder};

    #[test]
    fn locates_the_folders_of_the_current_user() {
        for folder in [
            KnownFolder::LocalAppData,
            KnownFolder::RoamingAppData,
            KnownFolder::Programs,
            KnownFolder::Desktop,
        ] {
            let path = known_folder(folder).unwrap();
            assert!(path.is_absolute(), "{folder:?} -> {}", path.display());
        }
    }
}
