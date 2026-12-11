mod branches;
mod cherry_pick;
mod coauthors;
mod commits;
mod compare;
mod diff_samples;
mod diffopts;
mod highlight;
mod history;
mod hooks;
mod image;
mod merge;
mod rebase;
mod recent;
mod release;
mod squash;
mod stash;
mod worktrees;

use std::{
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};
use desktop_git::{Git, GitCommand, GitInstallation};
use futures_lite::future::block_on;
use tempfile::TempDir;

const IDENTITY: [(&str, &str); 4] = [
    ("GIT_AUTHOR_NAME", "Mona Lisa"),
    ("GIT_AUTHOR_EMAIL", "mona@example.com"),
    ("GIT_COMMITTER_NAME", "Mona Lisa"),
    ("GIT_COMMITTER_EMAIL", "mona@example.com"),
];
const README: &str = "# Desktop fixture\n\nA repository used to preview the native app.\n\n## Building\n\nRun `cargo build` from the workspace.\n\n## Testing\n\nRun `cargo test --workspace`.\n\n## License\n\nMIT\n";
const README_CHANGED: &str = "# Desktop fixture\n\nA repository used to preview the native app without touching real data.\n\n## Building\n\nRun `cargo build` from the workspace.\n\n## Testing\n\nRun `cargo test --workspace`.\nRun `cargo clippy --workspace` before pushing.\n\n## License\n\nMIT\n";
const MAIN: &str = "fn main() {\n    let name = \"world\";\n    println!(\"Hello, {name}!\");\n}\n";
const MAIN_CHANGED: &str = "fn main() {\n    let name = std::env::args().nth(1).unwrap_or_else(|| \"world\".to_owned());\n    println!(\"Hello, {name}!\");\n    println!(\"Goodbye, {name}!\");\n}\n";
const LIBRARY: &str = "pub fn add(left: u64, right: u64) -> u64 {\n    left + right\n}\n";
const GUIDE: &str = "# Guide\n\nNothing to see yet.\n";
const LOGO: [u8; 12] = [
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x01, 0x02, 0x03,
];
const LOGO_CHANGED: [u8; 12] = [
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x04, 0x05, 0x06,
];
const DEEP_PATH: &str =
    "crates/desktop-ui/src/changes/a_rather_long_module_name/another_long_directory/file.rs";

const SLOW_PACK_SCRIPT: &str = "#!/bin/sh\nsleep 6\n\"$@\" | { head -c 1024; sleep 14; cat; }\n";

pub(crate) struct Fixture {
    pub(crate) git: Git,
    pub(crate) root: PathBuf,
    pub(crate) repositories: Vec<PathBuf>,
    _directory: TempDir,
}

fn installation() -> Result<GitInstallation> {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(2);
    let vendored = workspace
        .context("no workspace directory")?
        .join("vendor")
        .join("git");
    GitInstallation::locate()
        .or_else(|_| GitInstallation::at(vendored))
        .context("run `cargo xtask fetch-git` first")
}

struct Builder<'a> {
    git: &'a Git,
    path: PathBuf,
}

impl Builder<'_> {
    fn run(&self, arguments: &[&str]) -> Result<()> {
        let command = GitCommand::new("fixture", &self.path).args(arguments);
        block_on(self.git.run(command)).with_context(|| format!("git {arguments:?}"))?;
        Ok(())
    }

    fn write(&self, relative: &str, contents: impl AsRef<[u8]>) -> Result<()> {
        let path = self.path.join(relative);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        Ok(fs::write(path, contents)?)
    }

    fn commit(&self, message: &str) -> Result<()> {
        self.run(&["add", "--all"])?;
        self.run(&["commit", "-m", message])
    }
}

fn builder<'a>(git: &'a Git, root: &Path, name: &str, flags: &[&str]) -> Result<Builder<'a>> {
    let path = root.join(name);
    fs::create_dir_all(&path)?;
    let builder = Builder { git, path };
    let arguments = [&["init", "-b", "main"], flags].concat();
    builder.run(&arguments)?;
    Ok(builder)
}

fn commit_history(work: &Builder<'_>) -> Result<()> {
    work.write("README.md", README)?;
    work.write("src/main.rs", MAIN)?;
    work.write("src/lib.rs", LIBRARY)?;
    work.write("docs/guide.md", GUIDE)?;
    work.write("assets/logo.png", LOGO)?;
    work.write("old_name.txt", "This file gets renamed.\n")?;
    work.write(DEEP_PATH, "pub const ANSWER: u8 = 42;\n")?;
    work.commit("Initial commit")?;
    work.write("CHANGELOG.md", "# Changelog\n\n- First release\n")?;
    work.commit("Add a changelog")
}

fn publish(work: &Builder<'_>, origin: &Builder<'_>) -> Result<()> {
    let url = origin.path.to_string_lossy().into_owned();
    work.run(&["remote", "add", "origin", &url])?;
    work.run(&["push", "-u", "origin", "main"])?;
    work.run(&["branch", "feature/toolbar"])?;
    work.run(&["branch", "fix/typo-in-readme"])?;
    work.run(&["push", "origin", "feature/toolbar", "main:release-1.0"])?;
    work.write(
        "CHANGELOG.md",
        "# Changelog\n\n- First release\n- Second release\n",
    )?;
    work.commit("Describe the second release")?;
    work.run(&["push", "origin", "main"])?;
    work.run(&["reset", "--hard", "HEAD~1"])?;
    work.write(
        "src/lib.rs",
        format!("{LIBRARY}\npub const VERSION: u8 = 2;\n"),
    )?;
    work.commit("Expose the version")
}

fn change_working_directory(work: &Builder<'_>) -> Result<()> {
    work.write("README.md", README_CHANGED)?;
    work.write("src/main.rs", MAIN_CHANGED)?;
    work.write("notes/todo.txt", "- write the toolbar\n- write the diff\n")?;
    work.write("assets/logo.png", LOGO_CHANGED)?;
    work.write(DEEP_PATH, "pub const ANSWER: u8 = 43;\n")?;
    fs::remove_file(work.path.join("docs/guide.md"))?;
    work.run(&["mv", "old_name.txt", "new_name.txt"])
}

fn main_repository(git: &Git, root: &Path) -> Result<PathBuf> {
    let origin = builder(git, root, "origin.git", &["--bare"])?;
    let work = builder(git, root, "desktop-fixture", &[])?;
    commit_history(&work)?;
    publish(&work, &origin)?;
    change_working_directory(&work)?;
    Ok(work.path)
}

fn clean_repository(git: &Git, root: &Path) -> Result<PathBuf> {
    let work = builder(git, root, "clean-notes", &[])?;
    work.write("notes.md", "# Notes\n")?;
    work.commit("Start the notes")?;
    Ok(work.path)
}

fn small_repository(git: &Git, root: &Path) -> Result<PathBuf> {
    let work = builder(git, root, "website", &[])?;
    work.write("index.html", "<h1>Hello</h1>\n")?;
    work.commit("Add the home page")?;
    work.write("index.html", "<h1>Hello, world</h1>\n")?;
    Ok(work.path)
}

fn diverged_repository(git: &Git, root: &Path) -> Result<PathBuf> {
    let origin = builder(git, root, "sync-origin.git", &["--bare"])?;
    let work = builder(git, root, "sync-notes", &[])?;
    work.write("notes.md", "# Notes\n")?;
    work.commit("Start the notes")?;
    let url = origin.path.to_string_lossy().into_owned();
    work.run(&["remote", "add", "origin", &url])?;
    work.run(&["push", "-u", "origin", "main"])?;
    work.write("remote.md", "Written on the remote.\n")?;
    work.commit("Add the remote notes")?;
    work.run(&["push", "origin", "main"])?;
    work.run(&["reset", "--hard", "HEAD~1"])?;
    work.write("local.md", "Written locally.\n")?;
    work.commit("Add the local notes")?;
    work.run(&["branch", "feature/a-rather-long-branch-name-that-overflows"])?;
    Ok(work.path)
}

impl Fixture {
    pub(crate) fn create() -> Result<Self> {
        let directory = tempfile::tempdir()?;
        let root = directory.path().canonicalize()?;
        let root = PathBuf::from(root.to_string_lossy().trim_start_matches(r"\\?\"));
        let config = root.join("gitconfig");
        fs::write(&config, "")?;
        let git = IDENTITY
            .iter()
            .fold(Git::new(installation()?), |git, (key, value)| {
                git.with_variable(*key, *value)
            })
            .with_variable("GIT_CONFIG_GLOBAL", &config)
            .with_variable("GIT_CONFIG_NOSYSTEM", "1");
        let mut repositories = vec![
            main_repository(&git, &root)?,
            clean_repository(&git, &root)?,
            small_repository(&git, &root)?,
            diverged_repository(&git, &root)?,
        ];
        repositories.extend(diff_samples::repositories(&git, &root)?);
        repositories.extend(image::repositories(&git, &root)?);
        repositories.extend(highlight::repositories(&git, &root)?);
        repositories.extend(diffopts::repositories(&git, &root)?);
        repositories.extend(history::repositories(&git, &root)?);
        repositories.extend(stash::repositories(&git, &root)?);
        repositories.extend(commits::repositories(&git, &root)?);
        repositories.extend(hooks::repositories(&git, &root)?);
        repositories.extend(worktrees::repositories(&git, &root)?);
        repositories.extend(branches::repositories(&git, &root)?);
        repositories.extend(merge::repositories(&git, &root)?);
        repositories.extend(compare::repositories(&git, &root)?);
        repositories.extend(cherry_pick::repositories(&git, &root)?);
        repositories.extend(rebase::repositories(&git, &root)?);
        repositories.extend(squash::repositories(&git, &root)?);
        repositories.extend(recent::repositories(&git, &root)?);
        repositories.extend(coauthors::repositories(&git, &root)?);
        repositories.extend(release::repositories(&git, &root)?);
        Ok(Self {
            git,
            root,
            repositories,
            _directory: directory,
        })
    }

    pub(crate) fn slow_origin_url(&self) -> Result<String> {
        let forward = |path: PathBuf| path.to_string_lossy().replace('\\', "/");
        let script = self.root.join("slow-pack.sh");
        fs::write(&script, SLOW_PACK_SCRIPT)?;
        let config = format!(
            "[uploadpack]\n\tpackObjectsHook = sh '{}'\n",
            forward(script)
        );
        fs::write(self.root.join("gitconfig"), config)?;
        Ok(format!("file:///{}", forward(self.root.join("origin.git"))))
    }
}
