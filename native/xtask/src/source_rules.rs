use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, bail};
use ra_ap_rustc_lexer::{FrontmatterAllowed, TokenKind, strip_shebang, tokenize};

use crate::workspace;

const UNSAFE_CRATE: &str = "crates/desktop-win";
const UNSAFE_WORDS: [&str; 2] = ["unsafe", "unsafe_code"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Rule {
    NoComments,
    UnsafeScope,
}

impl Rule {
    const fn finding(self) -> &'static str {
        match self {
            Self::NoComments => "comment found",
            Self::UnsafeScope => "`unsafe` used outside crates/desktop-win",
        }
    }

    fn applies_to(self, relative: &Path) -> bool {
        match self {
            Self::NoComments => true,
            Self::UnsafeScope => !relative.starts_with(UNSAFE_CRATE),
        }
    }

    fn is_violated_by(self, kind: TokenKind, text: &str) -> bool {
        match self {
            Self::NoComments => matches!(
                kind,
                TokenKind::LineComment { .. } | TokenKind::BlockComment { .. }
            ),
            Self::UnsafeScope => kind == TokenKind::Ident && UNSAFE_WORDS.contains(&text),
        }
    }
}

pub(crate) fn no_comments() -> Result<()> {
    check(Rule::NoComments)
}

pub(crate) fn unsafe_scope() -> Result<()> {
    check(Rule::UnsafeScope)
}

fn check(rule: Rule) -> Result<()> {
    let root = workspace::native_root()?;
    let mut sources = Vec::new();
    collect_sources(&root, &mut sources)?;
    sources.sort();

    let mut output = io::stdout().lock();
    let mut checked = 0_usize;
    let mut violations = 0_usize;
    for path in &sources {
        let relative = path.strip_prefix(&root).unwrap_or(path);
        if !rule.applies_to(relative) {
            continue;
        }
        let source =
            fs::read_to_string(path).with_context(|| format!("cannot read {}", path.display()))?;
        for line in violation_lines(rule, &source)? {
            writeln!(output, "{}:{line}: {}", relative.display(), rule.finding())?;
            violations += 1;
        }
        checked += 1;
    }
    if violations > 0 {
        bail!("{violations} violation(s) of native/CODESTYLE.md");
    }
    writeln!(output, "{checked} Rust files checked, nothing found")?;
    Ok(())
}

fn collect_sources(directory: &Path, sources: &mut Vec<PathBuf>) -> Result<()> {
    let entries =
        fs::read_dir(directory).with_context(|| format!("cannot list {}", directory.display()))?;
    for entry in entries {
        let entry = entry?;
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if entry.file_type()?.is_dir() {
            if name != "target" && !name.starts_with('.') {
                collect_sources(&path, sources)?;
            }
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            sources.push(path);
        }
    }
    Ok(())
}

fn violation_lines(rule: Rule, source: &str) -> Result<Vec<usize>> {
    let mut offset = strip_shebang(source).unwrap_or(0);
    let mut line = 1 + newline_count(token_text(source, 0, offset)?);
    let mut lines = Vec::new();
    let body = token_text(source, offset, source.len())?;
    for token in tokenize(body, FrontmatterAllowed::No) {
        let end = offset + usize::try_from(token.len)?;
        let text = token_text(source, offset, end)?;
        if rule.is_violated_by(token.kind, text) {
            lines.push(line);
        }
        line += newline_count(text);
        offset = end;
    }
    Ok(lines)
}

fn token_text(source: &str, start: usize, end: usize) -> Result<&str> {
    source
        .get(start..end)
        .context("token boundary inside a character")
}

fn newline_count(text: &str) -> usize {
    text.matches('\n').count()
}

#[cfg(test)]
mod tests {
    use super::{Rule, violation_lines};

    fn lines(rule: Rule, source: &str) -> Vec<usize> {
        violation_lines(rule, source).unwrap()
    }

    #[test]
    fn accepts_code_without_comments() {
        let source = "fn main() {\n    let url = \"https://example.com\";\n}\n";
        assert_eq!(lines(Rule::NoComments, source), Vec::<usize>::new());
    }

    #[test]
    fn reports_each_comment_kind_with_its_line() {
        let source = [
            "//! inner doc",
            "/// outer doc",
            "fn main() {",
            "    let value = 1; // trailing",
            "    /* block",
            "       spanning */",
            "    let other = 2;",
            "}",
        ]
        .join("\n");
        assert_eq!(lines(Rule::NoComments, &source), vec![1, 2, 4, 5]);
    }

    #[test]
    fn ignores_comment_markers_inside_literals() {
        let source = "const A: &str = \"// no\";\nconst B: &str = r#\"/* no */\"#;\n";
        assert_eq!(lines(Rule::NoComments, source), Vec::<usize>::new());
    }

    #[test]
    fn reports_unsafe_blocks_and_lint_overrides() {
        let source = [
            "#[expect(unsafe_code, reason = \"example\")]",
            "fn read(pointer: *const u8) -> u8 {",
            "    unsafe { *pointer }",
            "}",
            "const TEXT: &str = \"unsafe\";",
            "fn unsafe_looking_name() {}",
        ]
        .join("\n");
        assert_eq!(lines(Rule::UnsafeScope, &source), vec![1, 3]);
    }
}
