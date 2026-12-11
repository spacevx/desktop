use std::path::{Path, PathBuf};

use anyhow::{Result, bail};
use desktop_git::Git;

use super::{Builder, builder};

const README: &str = "# Rebase notes\n\nA repository for trying out rebases.\n";
const CONFIG: &str = "name = \"rebase\"\nversion = \"1.0.0\"\nchannel = \"stable\"\n";
const CONFIG_MAIN: &str = "name = \"rebase\"\nversion = \"1.1.0\"\nchannel = \"beta\"\n";
const CONFIG_FEATURE: &str = "name = \"rebase\"\nversion = \"2.0.0\"\nchannel = \"nightly\"\n";
const BASE_BRANCH: &str = "upstream-work";
const FEATURE_BRANCH: &str = "feature/conflict";

fn base(work: &Builder<'_>) -> Result<()> {
    work.write("README.md", README)?;
    work.write("config.toml", CONFIG)?;
    work.commit("Start the rebase notes")
}

fn base_branch(work: &Builder<'_>) -> Result<()> {
    work.run(&["checkout", "-b", BASE_BRANCH])?;
    work.write("docs/upstream.md", "Written upstream.\n")?;
    work.commit("Document the upstream work")?;
    work.write("docs/upstream.md", "Written upstream.\n\nAnd reviewed.\n")?;
    work.commit("Review the upstream work")?;
    work.run(&["checkout", "-b", "conflicting-work", "main"])?;
    work.write("CHANGELOG.md", "# Release notes\n")?;
    work.commit("Start the release notes")?;
    work.run(&["checkout", "main"])
}

fn local_commits(work: &Builder<'_>) -> Result<()> {
    work.write("CHANGELOG.md", "# Changelog\n")?;
    work.commit("Add a changelog")?;
    work.write("CHANGELOG.md", "# Changelog\n\n- Rebase support\n")?;
    work.commit("Describe the rebase support")?;
    work.run(&["checkout", "-b", "ahead-of-main"])?;
    work.write("NOTES.md", "Ahead of main.\n")?;
    work.commit("Write ahead of main")?;
    work.run(&["checkout", "main"])
}

fn unrelated_branch(work: &Builder<'_>) -> Result<()> {
    work.run(&["checkout", "--orphan", "unrelated"])?;
    work.run(&["rm", "-r", "--cached", "--quiet", "."])?;
    work.write("UNRELATED.md", "Nothing in common.\n")?;
    work.run(&["add", "UNRELATED.md"])?;
    work.run(&["commit", "-m", "Start an unrelated history"])?;
    work.run(&["checkout", "--force", "main"])?;
    work.run(&["clean", "-fdq"])
}

fn publish(work: &Builder<'_>, origin: &Builder<'_>) -> Result<()> {
    let url = origin.path.to_string_lossy().into_owned();
    work.run(&["remote", "add", "origin", &url])?;
    work.run(&["push", "--quiet", "-u", "origin", "main", BASE_BRANCH])
}

fn rebase_repository(git: &Git, root: &Path) -> Result<PathBuf> {
    let origin = builder(git, root, "rebase-origin.git", &["--bare"])?;
    let work = builder(git, root, "rebase-fixture", &[])?;
    base(&work)?;
    work.run(&["branch", "already-based"])?;
    base_branch(&work)?;
    local_commits(&work)?;
    unrelated_branch(&work)?;
    publish(&work, &origin)?;
    Ok(work.path)
}

fn conflicted_repository(git: &Git, root: &Path) -> Result<PathBuf> {
    let work = builder(git, root, "rebase-conflicted", &[])?;
    base(&work)?;
    work.run(&["checkout", "-b", FEATURE_BRANCH])?;
    work.write("config.toml", CONFIG_FEATURE)?;
    work.commit("Prepare the next major version")?;
    work.write("docs/feature.md", "Written on the feature branch.\n")?;
    work.commit("Document the feature")?;
    work.run(&["checkout", "main"])?;
    work.write("config.toml", CONFIG_MAIN)?;
    work.commit("Prepare the beta")?;
    work.run(&["checkout", FEATURE_BRANCH])?;
    if work.run(&["rebase", "main"]).is_ok() {
        bail!("the feature branch rebased cleanly");
    }
    Ok(work.path)
}

pub(super) fn repositories(git: &Git, root: &Path) -> Result<Vec<PathBuf>> {
    Ok(vec![
        rebase_repository(git, root)?,
        conflicted_repository(git, root)?,
    ])
}
