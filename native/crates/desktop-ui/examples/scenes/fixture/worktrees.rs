use std::{
    fs,
    path::{Path, PathBuf},
};

use anyhow::Result;
use desktop_git::Git;

use super::builder;

const MAIN: &str = "worktrees-fixture";
const NOTES: &str = "# Worktrees\n\nWork on several branches at once.\n";
const FEATURE: &str = "feature/worktrees";
const MISSING: &str = "feature/missing";
const LOCKED: &str = "feature/locked";
const DIRTY: &str = "feature/dirty";

fn linked(root: &Path, suffix: &str) -> String {
    root.join(format!("{MAIN}-{suffix}"))
        .to_string_lossy()
        .into_owned()
}

fn worktrees_repository(git: &Git, root: &Path) -> Result<PathBuf> {
    let work = builder(git, root, MAIN, &[])?;
    work.write("NOTES.md", NOTES)?;
    work.commit("Start the worktree notes")?;
    work.write("NOTES.md", format!("{NOTES}\n- Add a linked worktree\n"))?;
    work.commit("Describe linked worktrees")?;
    let feature = linked(root, "feature");
    work.run(&["worktree", "add", "-b", FEATURE, &feature])?;
    work.run(&[
        "worktree",
        "add",
        "--detach",
        &linked(root, "detached"),
        "HEAD~1",
    ])?;
    let missing = linked(root, "missing");
    work.run(&["worktree", "add", "-b", MISSING, &missing])?;
    fs::remove_dir_all(&missing)?;
    let locked = linked(root, "locked");
    work.run(&["worktree", "add", "-b", LOCKED, &locked])?;
    work.run(&["worktree", "lock", &locked])?;
    let dirty = linked(root, "dirty");
    work.run(&["worktree", "add", "-b", DIRTY, &dirty])?;
    fs::write(Path::new(&dirty).join("scratch.txt"), "Not ready yet.\n")?;
    Ok(work.path)
}

pub(super) fn repositories(git: &Git, root: &Path) -> Result<Vec<PathBuf>> {
    Ok(vec![worktrees_repository(git, root)?])
}
