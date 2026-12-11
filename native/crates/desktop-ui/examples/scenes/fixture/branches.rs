use std::path::{Path, PathBuf};

use anyhow::Result;
use desktop_git::Git;

use super::builder;

fn tracked_repository(git: &Git, root: &Path) -> Result<PathBuf> {
    let origin = builder(git, root, "branches-origin.git", &["--bare"])?;
    let work = builder(git, root, "branches-fixture", &[])?;
    work.write("README.md", "# Branches\n")?;
    work.commit("Describe the branches")?;
    work.run(&["tag", "-a", "-m", "", "v1.0"])?;
    let url = origin.path.to_string_lossy().into_owned();
    work.run(&["remote", "add", "origin", &url])?;
    work.run(&["push", "-u", "origin", "main"])?;
    work.run(&["checkout", "-b", "feature/tracked"])?;
    work.write("feature.md", "A published feature.\n")?;
    work.commit("Start the feature")?;
    work.run(&["push", "-u", "origin", "feature/tracked"])?;
    work.run(&["branch", "feature/local"])?;
    Ok(work.path)
}

fn detached_repository(git: &Git, root: &Path) -> Result<PathBuf> {
    let work = builder(git, root, "branches-detached", &[])?;
    work.write("notes.md", "# Notes\n")?;
    work.commit("Start the notes")?;
    work.write("notes.md", "# Notes\n\nMore notes.\n")?;
    work.commit("Add more notes")?;
    work.run(&["checkout", "--detach", "HEAD~1"])?;
    Ok(work.path)
}

pub(super) fn repositories(git: &Git, root: &Path) -> Result<Vec<PathBuf>> {
    Ok(vec![
        tracked_repository(git, root)?,
        detached_repository(git, root)?,
    ])
}
