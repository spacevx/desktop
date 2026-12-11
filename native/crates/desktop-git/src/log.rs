use std::borrow::Cow;

use desktop_models::{Commit, CommitData, CommitIdentity, CommitSha, Repository};

use crate::{
    Git, GitCommand, GitError, delimiter_parser::LogFormat,
    interpret_trailers::parse_raw_unfolded_trailers,
};

const UNBORN_HEAD_EXIT_CODE: i32 = 128;
const MAXIMUM_MESSAGE_BYTES: usize = 100 * 1024;
const EXCLUSION_TOGGLE: &str = "--not";
const REF_SEPARATOR: &str = ", ";
const TAG_PREFIX: &str = "tag: ";
const PARENT_SEPARATOR: char = ' ';
const TRAILER_SEPARATORS: &str = ":";
const AUTHOR_SEPARATOR: char = '\0';
const SHA_SEPARATOR: &str = "\n";
const COMMIT_FORMAT: LogFormat<9> = LogFormat::new([
    "%H",
    "%h",
    "%s",
    "%b",
    "%an <%ae> %ad",
    "%cn <%ce> %cd",
    "%P",
    "%(trailers:unfold,only)",
    "%D",
]);

#[derive(Clone, Copy, Debug, Default)]
pub struct LogOptions<'a> {
    pub revision_range: Option<&'a str>,
    pub limit: Option<usize>,
    pub skip: Option<usize>,
    pub additional_arguments: &'a [&'a str],
}

pub async fn get_commits(
    git: &Git,
    repository: &Repository,
    options: LogOptions<'_>,
) -> Result<Vec<Commit>, GitError> {
    let mut command = GitCommand::new("getCommits", &repository.path).args(["log", "--date=raw"]);
    if let Some(limit) = options.limit {
        command = command.arg(format!("--max-count={limit}"));
    }
    if let Some(skip) = options.skip {
        command = command.arg(format!("--skip={skip}"));
    }
    command = command
        .args(COMMIT_FORMAT.arguments())
        .args(["--no-show-signature", "--no-color"])
        .args(options.additional_arguments);
    if let Some(revision_range) = options.revision_range {
        if is_excluding_revisions(options.additional_arguments) {
            command = command.arg(EXCLUSION_TOGGLE);
        }
        command = command.args(["--end-of-options", revision_range]);
    }
    let command = command
        .arg("--")
        .success_exit_codes(&[0, UNBORN_HEAD_EXIT_CODE]);
    let output = git.run(command).await?;
    if output.exit_code == UNBORN_HEAD_EXIT_CODE {
        return Ok(Vec::new());
    }
    COMMIT_FORMAT
        .parse_bytes(&output.stdout)
        .into_iter()
        .map(parse_commit)
        .collect()
}

fn is_excluding_revisions(additional_arguments: &[&str]) -> bool {
    let toggles = additional_arguments
        .iter()
        .filter(|argument| **argument == EXCLUSION_TOGGLE)
        .count();
    !toggles.is_multiple_of(2)
}

fn text(bytes: &[u8]) -> Cow<'_, str> {
    String::from_utf8_lossy(bytes)
}

fn message_text(bytes: &[u8]) -> String {
    text(bytes.get(..MAXIMUM_MESSAGE_BYTES).unwrap_or(bytes)).into_owned()
}

fn parse_commit(record: [&[u8]; 9]) -> Result<Commit, GitError> {
    let [
        sha,
        short_sha,
        summary,
        body,
        author,
        committer,
        parents,
        trailers,
        refs,
    ] = record;
    let parents = text(parents);
    let parent_shas = if parents.is_empty() {
        Vec::new()
    } else {
        parents
            .split(PARENT_SEPARATOR)
            .map(CommitSha::new)
            .collect::<Result<_, _>>()?
    };
    let tags = text(refs)
        .split(REF_SEPARATOR)
        .filter_map(|reference| reference.strip_prefix(TAG_PREFIX))
        .map(str::to_owned)
        .collect();
    Ok(Commit::from(CommitData {
        sha: CommitSha::new(&text(sha))?,
        short_sha: text(short_sha).into_owned(),
        summary: message_text(summary),
        body: message_text(body),
        author: CommitIdentity::parse(&text(author))?,
        committer: CommitIdentity::parse(&text(committer))?,
        parent_shas,
        trailers: parse_raw_unfolded_trailers(&text(trailers), TRAILER_SEPARATORS),
        tags,
    }))
}

pub async fn get_commit(
    git: &Git,
    repository: &Repository,
    reference: &str,
) -> Result<Option<Commit>, GitError> {
    let options = LogOptions {
        revision_range: Some(reference),
        limit: Some(1),
        ..LogOptions::default()
    };
    let commits = get_commits(git, repository, options).await?;
    Ok(commits.into_iter().next())
}

pub async fn get_authors(
    git: &Git,
    repository: &Repository,
    shas: &[CommitSha],
) -> Result<Vec<CommitIdentity>, GitError> {
    if shas.is_empty() {
        return Ok(Vec::new());
    }
    let input = shas
        .iter()
        .map(CommitSha::as_str)
        .collect::<Vec<_>>()
        .join(SHA_SEPARATOR);
    let command = GitCommand::new("getAuthors", &repository.path)
        .args([
            "log",
            "--format=format:%an <%ae> %ad",
            "--no-walk=unsorted",
            "--date=raw",
            "-z",
            "--stdin",
        ])
        .stdin(input);
    let output = git.run(command).await?;
    let authors = output
        .stdout_text()
        .split(AUTHOR_SEPARATOR)
        .map(CommitIdentity::parse)
        .collect::<Result<Vec<_>, _>>()?;
    if authors.len() == shas.len() {
        Ok(authors)
    } else {
        Err(GitError::unexpected(
            "getAuthors",
            "Commit to author mismatch",
        ))
    }
}

#[cfg(test)]
mod tests;
