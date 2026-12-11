use std::path::{Path, PathBuf};

use anyhow::Result;
use desktop_git::Git;

use super::builder;

const NOTES: &str = "# Release notes\n\n- Package the app\n";
const NOTES_CHANGED: &str = "# Release notes\n\n- Package the app\n- Build the installer\n";

fn pushing_repository(git: &Git, root: &Path) -> Result<PathBuf> {
    let origin = builder(git, root, "release-origin.git", &["--bare"])?;
    let work = builder(git, root, "release-fixture", &[])?;
    work.write("NOTES.md", NOTES)?;
    work.commit("Start the release notes")?;
    let url = origin.path.to_string_lossy().into_owned();
    work.run(&["remote", "add", "origin", &url])?;
    work.run(&["push", "-u", "origin", "main"])?;
    work.write("NOTES.md", NOTES_CHANGED)?;
    Ok(work.path)
}

fn clean_repository(git: &Git, root: &Path) -> Result<PathBuf> {
    let work = builder(git, root, "release-clean-fixture", &[])?;
    work.write("NOTES.md", NOTES)?;
    work.commit("Start the release notes")?;
    Ok(work.path)
}

pub(super) fn repositories(git: &Git, root: &Path) -> Result<Vec<PathBuf>> {
    Ok(vec![
        pushing_repository(git, root)?,
        clean_repository(git, root)?,
    ])
}
