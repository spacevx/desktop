use std::{
    fs,
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

use crate::InstallError;

const RETRY_INTERVAL: Duration = Duration::from_millis(250);

fn removal_path(root: &Path) -> PathBuf {
    let name = root
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    root.with_file_name(format!("{name}.removing-{}", std::process::id()))
}

fn move_aside(root: &Path, patience: Duration) -> Result<PathBuf, InstallError> {
    let destination = removal_path(root);
    let deadline = Instant::now() + patience;
    loop {
        match fs::rename(root, &destination) {
            Ok(()) => return Ok(destination),
            Err(_) if Instant::now() < deadline => thread::sleep(RETRY_INTERVAL),
            Err(_) => return Err(InstallError::InUse(root.to_path_buf())),
        }
    }
}

pub(crate) fn remove_installation(root: &Path, patience: Duration) -> Result<(), InstallError> {
    if !root.exists() {
        return Ok(());
    }
    let moved = move_aside(root, patience)?;
    fs::remove_dir_all(&moved).map_err(InstallError::io(format!(
        "cannot remove {}",
        moved.display()
    )))
}

pub(crate) fn directory_size(path: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(path) else {
        return 0;
    };
    entries
        .filter_map(Result::ok)
        .map(|entry| match entry.file_type() {
            Ok(kind) if kind.is_dir() => directory_size(&entry.path()),
            Ok(_) => entry.metadata().map_or(0, |metadata| metadata.len()),
            Err(_) => 0,
        })
        .fold(0, u64::saturating_add)
}

pub(crate) fn remove_file_if_present(path: &Path) -> Result<(), InstallError> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(InstallError::io(format!(
            "cannot remove {}",
            path.display()
        ))(error)),
    }
}
