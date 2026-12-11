use std::path::{Path, PathBuf};

use anyhow::Result;
use desktop_git::Git;

use super::{Builder, builder};

const GUIDE: &str = "# Guide\n";
const NOTES: [&str; 3] = ["one\n", "two\n", "three\n"];

fn guide_history(work: &Builder<'_>) -> Result<()> {
    work.write("GUIDE.md", GUIDE)?;
    work.commit("Start the guide")?;
    work.write("GUIDE.md", format!("{GUIDE}\n## Install\n"))?;
    work.commit("Add the install section")?;
    work.write("GUIDE.md", format!("{GUIDE}\n## Installation\n"))?;
    work.commit("Fix a typo in the install section")?;
    work.write("USAGE.md", "# Usage\n")?;
    work.commit("Add the usage section")?;
    work.write("USAGE.md", "# Usage\n\nRun the app.\n")?;
    work.commit("Polish the usage section")
}

fn squash_repository(git: &Git, root: &Path) -> Result<PathBuf> {
    let work = builder(git, root, "squash-fixture", &[])?;
    guide_history(&work)?;
    Ok(work.path)
}

fn pushed_repository(git: &Git, root: &Path) -> Result<PathBuf> {
    let origin = builder(git, root, "squash-origin.git", &["--bare"])?;
    let work = builder(git, root, "squash-pushed", &[])?;
    guide_history(&work)?;
    let url = origin.path.to_string_lossy().into_owned();
    work.run(&["remote", "add", "origin", &url])?;
    work.run(&["push", "-u", "origin", "main"])?;
    Ok(work.path)
}

fn conflict_repository(git: &Git, root: &Path) -> Result<PathBuf> {
    let work = builder(git, root, "squash-conflict", &[])?;
    work.write("README.md", "# Counting\n")?;
    work.commit("Start counting")?;
    for (index, notes) in NOTES.iter().enumerate() {
        work.write("notes.txt", notes)?;
        work.commit(&format!("Count to {}", index + 1))?;
    }
    Ok(work.path)
}

pub(super) fn repositories(git: &Git, root: &Path) -> Result<Vec<PathBuf>> {
    Ok(vec![
        squash_repository(git, root)?,
        pushed_repository(git, root)?,
        conflict_repository(git, root)?,
    ])
}
