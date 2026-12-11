use std::path::{Path, PathBuf};

use anyhow::Result;
use desktop_git::Git;

use super::{Builder, builder};

const README: &str = "# Compare notes\n\nA repository for comparing branches.\n";
const CONFIG: &str = "name = \"compare\"\nversion = \"1.0.0\"\n";
const THEME: &str = "pub fn background() -> u32 {\n    0xffffff\n}\n";
const THEME_DARK: &str = "pub fn background() -> u32 {\n    0x24292e\n}\n";
const THEME_HIGH_CONTRAST: &str = "pub fn background() -> u32 {\n    0x000000\n}\n";
const CURRENT_BRANCH: &str = "feature/dark-mode";

fn base(work: &Builder<'_>) -> Result<()> {
    work.write("README.md", README)?;
    work.write("config.toml", CONFIG)?;
    work.write("src/theme.rs", THEME)?;
    work.commit("Start the compare notes")?;
    work.run(&["branch", "up-to-date"])?;
    work.run(&["branch", "feature/high-contrast"])
}

fn default_branch(work: &Builder<'_>) -> Result<()> {
    work.write("CHANGELOG.md", "# Changelog\n")?;
    work.commit("Add a changelog")?;
    work.write("config.toml", "name = \"compare\"\nversion = \"1.1.0\"\n")?;
    work.commit("Bump the version to 1.1.0")?;
    work.write("CHANGELOG.md", "# Changelog\n\n- Version 1.1.0\n")?;
    work.commit("Describe version 1.1.0")
}

fn conflicting_branch(work: &Builder<'_>) -> Result<()> {
    work.run(&["checkout", "feature/high-contrast"])?;
    work.write("src/theme.rs", THEME_HIGH_CONTRAST)?;
    work.commit("Use a high contrast background")
}

fn current_branch(work: &Builder<'_>) -> Result<()> {
    work.run(&["checkout", "-b", CURRENT_BRANCH, "up-to-date"])?;
    work.write("src/theme.rs", THEME_DARK)?;
    work.commit("Add the dark background")?;
    work.write(
        "docs/dark-mode.md",
        "Switch to the dark theme in the settings.\n",
    )?;
    work.commit("Document the dark mode")?;
    work.run(&["branch", "feature/dark-mode-next"])?;
    work.run(&["checkout", "feature/dark-mode-next"])?;
    work.write(
        "docs/dark-mode.md",
        "Switch to the dark theme in Preferences.\n",
    )?;
    work.commit("Point to the preferences")?;
    work.run(&["checkout", CURRENT_BRANCH])
}

fn compare_repository(git: &Git, root: &Path) -> Result<PathBuf> {
    let work = builder(git, root, "compare-fixture", &[])?;
    base(&work)?;
    default_branch(&work)?;
    conflicting_branch(&work)?;
    current_branch(&work)?;
    Ok(work.path)
}

pub(super) fn repositories(git: &Git, root: &Path) -> Result<Vec<PathBuf>> {
    Ok(vec![compare_repository(git, root)?])
}
