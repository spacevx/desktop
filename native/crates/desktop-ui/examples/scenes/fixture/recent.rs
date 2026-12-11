use std::path::{Path, PathBuf};

use anyhow::Result;
use desktop_git::Git;

use super::builder;

const BRANCHES: [&str; 6] = [
    "fix/login-crash",
    "docs/readme",
    "feature/autocomplete",
    "release/1.0",
    "experiment/never-checked-out",
    "old-spike",
];
const CHECKOUTS: [&str; 6] = [
    "fix/login-crash",
    "docs/readme",
    "old-spike",
    "main",
    "feature/autocomplete",
    "release/1.0",
];

fn recent_repository(git: &Git, root: &Path) -> Result<PathBuf> {
    let work = builder(git, root, "recent-fixture", &[])?;
    work.write("README.md", "# Recent branches\n")?;
    work.commit("Initial commit")?;
    work.write("CHANGELOG.md", "# Changelog\n\n- First release\n")?;
    work.commit("Add a changelog")?;
    for branch in BRANCHES {
        work.run(&["branch", branch])?;
    }
    for branch in CHECKOUTS {
        work.run(&["checkout", branch])?;
    }
    work.run(&["checkout", "main"])?;
    work.run(&["branch", "-D", "old-spike"])?;
    work.run(&["checkout", "-b", "feature/recent"])?;
    Ok(work.path)
}

pub(super) fn repositories(git: &Git, root: &Path) -> Result<Vec<PathBuf>> {
    Ok(vec![recent_repository(git, root)?])
}
