use std::{
    fmt::Write as _,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, Result};
use desktop_git::{Git, GitCommand};
use futures_lite::future::block_on;

use super::{Builder, builder};

const COMMIT_COUNT: u64 = 240;
const UNPUSHED_COUNT: u64 = 3;
const SPACING_SECONDS: u64 = 5 * 60 * 60;
const MODULE_COUNT: u64 = 7;
const AUTHORS: [&str; 4] = [
    "Mona Lisa <mona@example.com>",
    "Hubot <hubot@example.com>",
    "Octocat <octocat@example.com>",
    "Jane Doe <jane@example.com>",
];
const SUMMARIES: [&str; 6] = [
    "Tidy the module layout",
    "Handle an empty configuration file",
    "Speed up the start of the app",
    "Fix a typo in the guide",
    "Add tests for the parser",
    "Rename the internal helpers",
];
const LONG_SUMMARY: &str = "Explain in great detail why the commit list loads its history in batches of one hundred commits";
const NEWEST_SUMMARY: &str = "Show the commit history with paging";
const NEWEST_BODY: &str = "The history tab now lists every commit of the current branch.\n\nCommits are loaded one hundred at a time while scrolling, and a range\nof consecutive commits shows the combined diff.\n\nCo-authored-by: Octocat <octocat@example.com>\nCo-authored-by: Jane Doe <jane@example.com>";
const NEWEST_COMMITTER: &str = "Hubot <hubot@example.com>";
const LIGHTWEIGHT_TAGS: [(&str, u64); 3] = [("v0.1.0", 20), ("v0.2.0", 120), ("latest", 236)];
const ANNOTATED_TAG: (&str, u64) = ("v1.0.0", 236);

fn now() -> Result<u64> {
    Ok(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs())
}

fn module_contents(index: u64) -> String {
    let module = index % MODULE_COUNT;
    let mut contents = format!("pub mod module_{module} {{\n");
    for line in (module..=index).step_by(usize::try_from(MODULE_COUNT).unwrap_or(1)) {
        let _ = writeln!(contents, "    pub const VALUE_{line}: u64 = {line};");
    }
    contents.push_str("}\n");
    contents
}

fn message(index: u64) -> String {
    match COMMIT_COUNT - index {
        0 => format!("{NEWEST_SUMMARY}\n\n{NEWEST_BODY}"),
        1 => LONG_SUMMARY.to_owned(),
        4 => String::new(),
        _ => {
            let summary = SUMMARIES
                .get(usize::try_from(index).unwrap_or_default() % SUMMARIES.len())
                .copied()
                .unwrap_or_default();
            format!("{summary} ({index})")
        }
    }
}

fn data(stream: &mut String, text: &str) {
    let _ = write!(stream, "data {}\n{text}\n", text.len());
}

fn commit_block(stream: &mut String, index: u64, start: u64) {
    let time = start + index * SPACING_SECONDS;
    let author = AUTHORS
        .get(usize::try_from(index).unwrap_or_default() % AUTHORS.len())
        .copied()
        .unwrap_or_default();
    let committer = if index == COMMIT_COUNT {
        NEWEST_COMMITTER
    } else {
        author
    };
    let _ = write!(
        stream,
        "commit refs/heads/main\nmark :{index}\nauthor {author} {time} +0000\ncommitter {committer} {time} +0000\n"
    );
    data(stream, &message(index));
    let path = format!("src/module_{}.rs", index % MODULE_COUNT);
    let _ = writeln!(stream, "M 100644 inline {path}");
    data(stream, &module_contents(index));
    if index.is_multiple_of(25) {
        let _ = writeln!(stream, "M 100644 inline CHANGELOG.md");
        data(
            stream,
            &format!("# Changelog\n\n- Release {}\n", index / 25),
        );
    }
}

fn tag_blocks(stream: &mut String, start: u64) {
    for (name, mark) in LIGHTWEIGHT_TAGS {
        let _ = write!(stream, "reset refs/tags/{name}\nfrom :{mark}\n\n");
    }
    let (name, mark) = ANNOTATED_TAG;
    let time = start + mark * SPACING_SECONDS;
    let _ = write!(
        stream,
        "tag {name}\nfrom :{mark}\ntagger Mona Lisa <mona@example.com> {time} +0000\n"
    );
    data(stream, "The first stable release");
}

fn import_stream() -> Result<String> {
    let start = now()? - (COMMIT_COUNT + 1) * SPACING_SECONDS;
    let mut stream = String::new();
    for index in 1..=COMMIT_COUNT {
        commit_block(&mut stream, index, start);
    }
    tag_blocks(&mut stream, start);
    Ok(stream)
}

fn import(git: &Git, work: &Builder<'_>) -> Result<()> {
    let command = GitCommand::new("fixture", &work.path)
        .args(["fast-import", "--quiet"])
        .stdin(import_stream()?.into_bytes());
    block_on(git.run(command)).context("git fast-import")?;
    work.run(&["reset", "--hard", "main"])
}

fn samples_repository(git: &Git, root: &Path) -> Result<PathBuf> {
    let origin = builder(git, root, "history-origin.git", &["--bare"])?;
    let work = builder(git, root, "history-samples", &[])?;
    import(git, &work)?;
    let url = origin.path.to_string_lossy().into_owned();
    work.run(&["remote", "add", "origin", &url])?;
    let pushed = format!("main~{UNPUSHED_COUNT}:refs/heads/main");
    work.run(&["push", "origin", &pushed])?;
    work.run(&["branch", "--set-upstream-to=origin/main", "main"])?;
    Ok(work.path)
}

pub(super) fn repositories(git: &Git, root: &Path) -> Result<Vec<PathBuf>> {
    let unborn = builder(git, root, "history-unborn", &[])?;
    Ok(vec![samples_repository(git, root)?, unborn.path])
}
