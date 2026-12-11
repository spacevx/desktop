use std::{
    fmt::Write as _,
    path::{Path, PathBuf},
};

use anyhow::Result;
use desktop_git::Git;

use super::{Builder, builder};

const LONG_FILE_LINES: usize = 240;
const WIDE_WORDS: usize = 60;
const HUGE_LINE_LENGTH: usize = 6000;
const BINARY: [u8; 8] = [0x00, 0x01, 0x02, 0x03, 0xff, 0xfe, 0x00, 0x10];
const BINARY_CHANGED: [u8; 8] = [0x00, 0x01, 0x02, 0x04, 0xff, 0xfe, 0x00, 0x11];
const TABS: &str = "package main\n\nfunc main() {\n\tname := \"world\"\n\tif name != \"\" {\n\t\tprintln(\"Hello\",\tname)\n\t}\n}\n";
const TABS_CHANGED: &str = "package main\n\nfunc main() {\n\tname := \"there\"\n\tif name != \"\" {\n\t\tprintln(\"Hello\",\tname)\n\t\tprintln(\"a\tb\tc\")\n\t}\n}\n";

fn long_file(changed: bool) -> String {
    let mut text = String::new();
    for index in 1..=LONG_FILE_LINES {
        let is_rewritten = changed && (index % 20 == 7 || (100..112).contains(&index));
        if changed && index == 180 {
            for extra in 1..=60 {
                let _ = writeln!(text, "    register(\"feature-{extra:02}\", {extra});");
            }
        }
        if changed && (140..146).contains(&index) {
            continue;
        }
        if is_rewritten {
            let _ = writeln!(
                text,
                "    let value_{index} = compute_again({index}, {index});"
            );
        } else {
            let _ = writeln!(text, "    let value_{index} = compute({index});");
        }
    }
    text
}

fn wide_line(word: &str) -> String {
    let mut line = String::new();
    for index in 0..WIDE_WORDS {
        let _ = write!(line, "{word}{index} ");
    }
    line
}

fn wide_file(changed: bool) -> String {
    let unbroken = "0123456789".repeat(40);
    let tail = if changed { "changed" } else { "original" };
    format!(
        "short line\n{} {tail}\n{unbroken}{tail}\nlast line\n",
        wide_line("lorem")
    )
}

fn huge_file(marker: &str) -> String {
    format!("{}{marker}\nsecond line\n", "x".repeat(HUGE_LINE_LENGTH))
}

fn commit_samples(work: &Builder<'_>) -> Result<()> {
    work.write("src/long.rs", long_file(false))?;
    work.write("wide.txt", wide_file(false))?;
    work.write("no_newline.txt", "first line\nsecond line")?;
    work.write("tabs.go", TABS)?;
    work.write("bidi.txt", "plain text\n")?;
    work.write("huge.txt", huge_file("a"))?;
    work.write("data.bin", BINARY)?;
    work.write("moved_from.txt", "one\ntwo\nthree\nfour\nfive\n")?;
    work.write(".gitattributes", "endings.txt text eol=crlf\n")?;
    work.write("endings.txt", "alpha\r\nbeta\r\n")?;
    work.commit("Add the diff samples")
}

fn change_samples(work: &Builder<'_>) -> Result<()> {
    work.write("src/long.rs", long_file(true))?;
    work.write("wide.txt", wide_file(true))?;
    work.write("no_newline.txt", "first line\nsecond line changed")?;
    work.write("tabs.go", TABS_CHANGED)?;
    work.write(
        "bidi.txt",
        "plain text\naccess \u{202e}level\u{202c} check\n",
    )?;
    work.write("huge.txt", huge_file("b"))?;
    work.write("data.bin", BINARY_CHANGED)?;
    work.write("empty.txt", "")?;
    work.write("endings.txt", "alpha\nbeta\ngamma\n")?;
    work.run(&["mv", "moved_from.txt", "moved_to.txt"])?;
    work.write("moved_to.txt", "one\ntwo\nthree\nfour\nfive\nsix\n")
}

fn samples(git: &Git, root: &Path) -> Result<PathBuf> {
    let work = builder(git, root, "diff-samples", &[])?;
    commit_samples(&work)?;
    change_samples(&work)?;
    Ok(work.path)
}

fn published<'a>(git: &'a Git, root: &Path, name: &str) -> Result<Builder<'a>> {
    let origin = builder(git, root, &format!("{name}-origin.git"), &["--bare"])?;
    let work = builder(git, root, name, &[])?;
    work.write("notes.md", "# Notes\n")?;
    work.commit("Start the notes")?;
    let url = origin.path.to_string_lossy().into_owned();
    work.run(&["remote", "add", "origin", &url])?;
    Ok(work)
}

fn ahead(git: &Git, root: &Path) -> Result<PathBuf> {
    let work = published(git, root, "clean-ahead")?;
    work.run(&["push", "-u", "origin", "main"])?;
    work.write("notes.md", "# Notes\n\n- one\n")?;
    work.commit("Add a note")?;
    work.write("notes.md", "# Notes\n\n- one\n- two\n")?;
    work.commit("Add another note")?;
    Ok(work.path)
}

fn behind(git: &Git, root: &Path) -> Result<PathBuf> {
    let work = published(git, root, "clean-behind")?;
    work.write("notes.md", "# Notes\n\n- one\n")?;
    work.commit("Add a note")?;
    work.run(&["push", "-u", "origin", "main"])?;
    work.run(&["reset", "--hard", "HEAD~1"])?;
    Ok(work.path)
}

fn unpublished(git: &Git, root: &Path) -> Result<PathBuf> {
    Ok(published(git, root, "clean-unpublished")?.path)
}

pub(super) fn repositories(git: &Git, root: &Path) -> Result<Vec<PathBuf>> {
    Ok(vec![
        samples(git, root)?,
        ahead(git, root)?,
        behind(git, root)?,
        unpublished(git, root)?,
    ])
}
