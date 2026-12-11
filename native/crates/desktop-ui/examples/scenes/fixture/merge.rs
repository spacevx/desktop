use std::path::{Path, PathBuf};

use anyhow::{Result, bail};
use desktop_git::Git;

use super::{Builder, builder};

const README: &str = "# Merge notes\n\nA repository for trying out merges.\n";
const CONFIG: &str = "name = \"merge\"\nversion = \"1.0.0\"\nchannel = \"stable\"\n";
const CONFIG_OURS: &str = "name = \"merge\"\nversion = \"1.1.0\"\nchannel = \"beta\"\n";
const CONFIG_THEIRS: &str = "name = \"merge\"\nversion = \"2.0.0\"\nchannel = \"nightly\"\n";
const SCRIPT: &str = "fn main() {\n    println!(\"merge\");\n}\n\nfn helper() -> u32 {\n    1\n}\n";
const SCRIPT_OURS: &str =
    "fn main() {\n    println!(\"merge on main\");\n}\n\nfn helper() -> u32 {\n    2\n}\n";
const SCRIPT_THEIRS: &str =
    "fn main() {\n    println!(\"merge on feature\");\n}\n\nfn helper() -> u32 {\n    3\n}\n";
const GUIDE: &str = "Read the guide before merging.\n";
const CONFLICT_BRANCH: &str = "feature/conflict";

fn base(work: &Builder<'_>) -> Result<()> {
    work.write("README.md", README)?;
    work.write("config.toml", CONFIG)?;
    work.write("src/main.rs", SCRIPT)?;
    work.write("docs/guide.md", GUIDE)?;
    work.commit("Start the merge notes")
}

fn conflicting_branch(work: &Builder<'_>) -> Result<()> {
    work.run(&["checkout", "-b", CONFLICT_BRANCH])?;
    work.write("config.toml", CONFIG_THEIRS)?;
    work.write("src/main.rs", SCRIPT_THEIRS)?;
    work.write(
        "docs/guide.md",
        format!("{GUIDE}Updated on the feature branch.\n"),
    )?;
    work.commit("Prepare the next major version")?;
    work.run(&["checkout", "main"])?;
    work.write("config.toml", CONFIG_OURS)?;
    work.write("src/main.rs", SCRIPT_OURS)?;
    work.run(&["rm", "--quiet", "docs/guide.md"])?;
    work.commit("Prepare the beta")
}

fn clean_branch(work: &Builder<'_>) -> Result<()> {
    work.run(&["checkout", "-b", "feature/clean"])?;
    work.write("CHANGELOG.md", "# Changelog\n")?;
    work.commit("Add a changelog")?;
    work.write("CHANGELOG.md", "# Changelog\n\n- Merge support\n")?;
    work.commit("Describe the merge support")?;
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

fn merge_repository(git: &Git, root: &Path) -> Result<PathBuf> {
    let work = builder(git, root, "merge-fixture", &[])?;
    base(&work)?;
    work.run(&["branch", "already-merged"])?;
    conflicting_branch(&work)?;
    clean_branch(&work)?;
    unrelated_branch(&work)?;
    Ok(work.path)
}

fn conflicted_repository(git: &Git, root: &Path) -> Result<PathBuf> {
    let work = builder(git, root, "merge-conflicted", &[])?;
    base(&work)?;
    conflicting_branch(&work)?;
    if work.run(&["merge", "--no-edit", CONFLICT_BRANCH]).is_ok() {
        bail!("the conflicting branch merged cleanly");
    }
    Ok(work.path)
}

pub(super) fn repositories(git: &Git, root: &Path) -> Result<Vec<PathBuf>> {
    Ok(vec![
        merge_repository(git, root)?,
        conflicted_repository(git, root)?,
    ])
}
