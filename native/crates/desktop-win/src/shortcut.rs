use std::path::Path;

use thiserror::Error;
use windows::{
    Win32::{
        System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, IPersistFile},
        UI::Shell::{IShellLinkW, ShellLink},
    },
    core::{HSTRING, Interface, Result as ComResult},
};

use crate::com::enter_apartment;

#[derive(Debug, Error)]
pub enum ShortcutError {
    #[error("cannot create the shortcut: {0}")]
    Shell(#[from] windows::core::Error),
}

#[derive(Clone, Copy, Debug)]
pub struct Shortcut<'a> {
    pub path: &'a Path,
    pub target: &'a Path,
    pub working_directory: &'a Path,
    pub description: &'a str,
    pub icon: &'a Path,
}

#[expect(
    unsafe_code,
    reason = "the class identifier is a valid constant and COM is initialized on this thread"
)]
fn create_link() -> ComResult<IShellLinkW> {
    unsafe { CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER) }
}

#[expect(
    unsafe_code,
    reason = "the link is a live COM object and the path is a null-terminated wide string"
)]
fn set_target(link: &IShellLinkW, target: &HSTRING) -> ComResult<()> {
    unsafe { link.SetPath(target) }
}

#[expect(
    unsafe_code,
    reason = "the link is a live COM object and the directory is a null-terminated wide string"
)]
fn set_working_directory(link: &IShellLinkW, directory: &HSTRING) -> ComResult<()> {
    unsafe { link.SetWorkingDirectory(directory) }
}

#[expect(
    unsafe_code,
    reason = "the link is a live COM object and the description is a null-terminated wide string"
)]
fn set_description(link: &IShellLinkW, description: &HSTRING) -> ComResult<()> {
    unsafe { link.SetDescription(description) }
}

#[expect(
    unsafe_code,
    reason = "the link is a live COM object and the icon path is a null-terminated wide string"
)]
fn set_icon(link: &IShellLinkW, icon: &HSTRING) -> ComResult<()> {
    unsafe { link.SetIconLocation(icon, 0) }
}

#[expect(
    unsafe_code,
    reason = "the file is the persistence interface of a live link and the path is a null-terminated wide string"
)]
fn save(file: &IPersistFile, path: &HSTRING) -> ComResult<()> {
    unsafe { file.Save(path, true) }
}

pub fn create_shortcut(shortcut: &Shortcut<'_>) -> Result<(), ShortcutError> {
    let _apartment = enter_apartment()?;
    let link = create_link()?;
    set_target(&link, &HSTRING::from(shortcut.target))?;
    set_working_directory(&link, &HSTRING::from(shortcut.working_directory))?;
    set_description(&link, &HSTRING::from(shortcut.description))?;
    set_icon(&link, &HSTRING::from(shortcut.icon))?;
    let file: IPersistFile = link.cast()?;
    save(&file, &HSTRING::from(shortcut.path))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{Shortcut, create_shortcut};

    #[test]
    fn writes_a_shortcut_file() {
        let directory = tempfile::tempdir().unwrap();
        let target = std::env::current_exe().unwrap();
        let path = directory.path().join("Test.lnk");
        create_shortcut(&Shortcut {
            path: &path,
            target: &target,
            working_directory: directory.path(),
            description: "Test shortcut",
            icon: &target,
        })
        .unwrap();
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(bytes.get(..4), Some([0x4c, 0, 0, 0].as_slice()));
    }
}
