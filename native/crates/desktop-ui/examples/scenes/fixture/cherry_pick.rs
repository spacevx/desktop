use std::path::{Path, PathBuf};

use anyhow::{Result, bail};
use desktop_git::Git;

use super::{Builder, builder};

const README: &str = "# Cherry-pick notes\n\nA repository for copying commits.\n";
const CHANGELOG: &str = "# Changelog\n";
const CHANGELOG_FIX: &str = "# Changelog\n\n- Fix the crash on start-up\n";
const CHANGELOG_RELEASE: &str = "# Changelog\n\n- Prepare the release\n";
const SOURCE_BRANCH: &str = "feature/fixes";

fn base(work: &Builder<'_>) -> Result<()> {
    work.write("README.md", README)?;
    work.write("CHANGELOG.md", CHANGELOG)?;
    work.commit("Start the cherry-pick notes")?;
    work.run(&["branch", "release"])?;
    work.run(&["branch", "hotfix"])
}

fn source_branch(work: &Builder<'_>) -> Result<()> {
    work.run(&["checkout", "-b", SOURCE_BRANCH])?;
    work.write("src/start.rs", "pub fn start() {}\n")?;
    work.commit("Fix the crash on start-up")?;
    work.write("CHANGELOG.md", CHANGELOG_FIX)?;
    work.commit("Describe the start-up fix")
}

fn cherry_pick_repository(git: &Git, root: &Path) -> Result<PathBuf> {
    let work = builder(git, root, "cherry-pick-fixture", &[])?;
    base(&work)?;
    source_branch(&work)?;
    Ok(work.path)
}

fn conflicted_repository(git: &Git, root: &Path) -> Result<PathBuf> {
    let work = builder(git, root, "cherry-pick-conflicted", &[])?;
    base(&work)?;
    source_branch(&work)?;
    work.run(&["checkout", "release"])?;
    work.write("CHANGELOG.md", CHANGELOG_RELEASE)?;
    work.commit("Prepare the release")?;
    if work
        .run(&["cherry-pick", &format!("{SOURCE_BRANCH}~1"), SOURCE_BRANCH])
        .is_ok()
    {
        bail!("the cherry-pick applied cleanly");
    }
    Ok(work.path)
}

pub(super) fn repositories(git: &Git, root: &Path) -> Result<Vec<PathBuf>> {
    Ok(vec![
        cherry_pick_repository(git, root)?,
        conflicted_repository(git, root)?,
    ])
}
