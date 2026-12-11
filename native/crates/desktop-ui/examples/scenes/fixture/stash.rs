use std::path::{Path, PathBuf};

use anyhow::Result;
use desktop_git::Git;

use super::builder;

const NOTES: &str = "# Release notes\n\n- Stash the work in progress\n- Restore it later\n";
const NOTES_STASHED: &str =
    "# Release notes\n\n- Stash the work in progress\n- Restore it later\n- Discard it if needed\n";
const SCRIPT: &str = "fn main() {\n    println!(\"stash\");\n}\n";
const SCRIPT_STASHED: &str =
    "fn main() {\n    println!(\"stash\");\n    println!(\"restore\");\n}\n";
const STASH_MESSAGE: &str = "!!GitHub_Desktop<main>";

fn stash_repository(git: &Git, root: &Path) -> Result<PathBuf> {
    let work = builder(git, root, "stash-fixture", &[])?;
    work.write("NOTES.md", NOTES)?;
    work.write("src/main.rs", SCRIPT)?;
    work.commit("Start the release notes")?;
    work.run(&["branch", "feature/stash"])?;
    work.write("NOTES.md", NOTES_STASHED)?;
    work.write("src/main.rs", SCRIPT_STASHED)?;
    work.write("docs/stashed.md", "Kept aside for later.\n")?;
    work.run(&["add", "--all"])?;
    work.run(&["stash", "push", "-m", STASH_MESSAGE])?;
    work.write("NOTES.md", format!("{NOTES}- Work on the next release\n"))?;
    work.write("scratch.txt", "Not ready yet.\n")?;
    Ok(work.path)
}

pub(super) fn repositories(git: &Git, root: &Path) -> Result<Vec<PathBuf>> {
    Ok(vec![stash_repository(git, root)?])
}
