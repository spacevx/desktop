use std::path::{Path, PathBuf};

use anyhow::Result;
use desktop_git::Git;

use super::{Builder, builder};

const REMOTE: &str = "https://github.com/desktop/coauthors-fixture.git";
const HUBOT: &str = "Hubot <hubot@users.noreply.github.com>";
const OCTOCAT: &str = "Octo Cat <583231+octocat@users.noreply.github.com>";
const MARGARET: &str = "Margaret Hamilton <margaret@example.com>";
const GRACE: &str = "Grace Hopper <59017+grace@users.noreply.github.com>";
const FAILING_HOOK: &str = "#!/bin/sh\necho 'The pre-commit hook rejects every commit.'\nexit 1\n";

fn commit_as(work: &Builder<'_>, author: &str, message: &str) -> Result<()> {
    work.run(&["add", "--all"])?;
    work.run(&["commit", "-m", message, "--author", author])
}

fn authored_history(work: &Builder<'_>) -> Result<()> {
    work.write("GUIDE.md", "# Guide\n")?;
    commit_as(work, HUBOT, "Start the guide")?;
    work.write("GUIDE.md", "# Guide\n\n## Install\n")?;
    commit_as(work, OCTOCAT, "Add the install section")?;
    work.write("USAGE.md", "# Usage\n")?;
    commit_as(work, MARGARET, "Add the usage section")?;
    work.write("USAGE.md", "# Usage\n\nRun the app.\n")?;
    commit_as(work, GRACE, "Explain how to run the app")?;
    work.write("GUIDE.md", "# Guide\n\n## Installation\n")?;
    work.commit(&format!(
        "Fix a typo in the install section\n\nThe heading now reads Installation.\n\nCo-Authored-By: {HUBOT}"
    ))?;
    work.write("USAGE.md", "# Usage\n\nRun the app from the menu.\n")?;
    work.commit(&format!(
        "Polish the usage section\n\nCo-Authored-By: {OCTOCAT}\nCo-Authored-By: {MARGARET}"
    ))
}

fn coauthors_repository(git: &Git, root: &Path) -> Result<PathBuf> {
    let work = builder(git, root, "coauthors-fixture", &[])?;
    authored_history(&work)?;
    work.run(&["remote", "add", "origin", REMOTE])?;
    work.write(".git/hooks/pre-commit", FAILING_HOOK)?;
    work.write(
        "GUIDE.md",
        "# Guide\n\n## Installation\n\nRun the installer.\n",
    )?;
    Ok(work.path)
}

pub(super) fn repositories(git: &Git, root: &Path) -> Result<Vec<PathBuf>> {
    Ok(vec![coauthors_repository(git, root)?])
}
