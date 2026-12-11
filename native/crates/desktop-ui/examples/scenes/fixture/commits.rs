use std::path::{Path, PathBuf};

use anyhow::Result;
use desktop_git::Git;

use super::{Builder, builder};

const APP: &str = "fn main() {\n    println!(\"commits\");\n}\n";
const APP_WITH_ARGUMENTS: &str = "fn main() {\n    let name = std::env::args().nth(1);\n    println!(\"commits {name:?}\");\n}\n";

fn commit_with_body(work: &Builder<'_>, summary: &str, body: &str) -> Result<()> {
    work.run(&["add", "--all"])?;
    work.run(&["commit", "-m", summary, "-m", body])
}

fn commits_repository(git: &Git, root: &Path) -> Result<PathBuf> {
    let origin = builder(git, root, "commits-origin.git", &["--bare"])?;
    let work = builder(git, root, "commits-fixture", &[])?;
    work.write("README.md", "# Commits\n")?;
    work.commit("Start the commits fixture")?;
    work.write("src/main.rs", APP)?;
    work.commit("Add the application entry point")?;
    let url = origin.path.to_string_lossy().into_owned();
    work.run(&["remote", "add", "origin", &url])?;
    work.run(&["push", "-u", "origin", "main"])?;
    work.write("src/main.rs", APP_WITH_ARGUMENTS)?;
    work.commit("Read the name from the command line")?;
    work.write("CHANGELOG.md", "# Changelog\n\n- Greet by name\n")?;
    commit_with_body(
        &work,
        "Describe the release",
        "List the fixes and the new features of the release.",
    )?;
    work.write("notes.txt", "Work in progress.\n")?;
    Ok(work.path)
}

fn detached_repository(git: &Git, root: &Path) -> Result<PathBuf> {
    let work = builder(git, root, "commits-detached", &[])?;
    work.write("README.md", "# Detached\n")?;
    work.commit("Start the detached fixture")?;
    work.write("README.md", "# Detached\n\nA second line.\n")?;
    work.commit("Add a second line")?;
    work.write("README.md", "# Detached\n\nA second line.\nA third line.\n")?;
    work.commit("Add a third line")?;
    Ok(work.path)
}

pub(super) fn repositories(git: &Git, root: &Path) -> Result<Vec<PathBuf>> {
    Ok(vec![
        commits_repository(git, root)?,
        detached_repository(git, root)?,
    ])
}
