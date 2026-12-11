use std::collections::BTreeMap;

use desktop_models::{CommitSha, Remote, Repository};

use crate::{Git, GitCommand, GitError, env_for_remote_operation};

const TAG_REFERENCE_PREFIX: &str = "refs/tags/";
const PEELED_SUFFIX: &str = "^{}";
const NO_TAGS_EXIT_CODE: i32 = 1;
const PUSH_REJECTED_EXIT_CODE: i32 = 1;
const PORCELAIN_DONE: &str = "Done";
const NEW_TAG_FLAG: &str = "*";
const NEW_TAG_SUMMARY: &str = "[new tag]";

pub async fn create_tag(
    git: &Git,
    repository: &Repository,
    name: &str,
    target_commit_sha: &str,
) -> Result<(), GitError> {
    let command = GitCommand::new("createTag", &repository.path).args([
        "tag",
        "-a",
        "-m",
        "",
        name,
        target_commit_sha,
    ]);
    git.run(command).await.map(drop)
}

pub async fn delete_tag(git: &Git, repository: &Repository, name: &str) -> Result<(), GitError> {
    let command = GitCommand::new("deleteTag", &repository.path).args(["tag", "-d", name]);
    git.run(command).await.map(drop)
}

fn tag_name(reference: &str) -> &str {
    let name = reference
        .strip_prefix(TAG_REFERENCE_PREFIX)
        .unwrap_or(reference);
    name.strip_suffix(PEELED_SUFFIX).unwrap_or(name)
}

pub(crate) fn parse_show_ref_tags(output: &str) -> BTreeMap<String, CommitSha> {
    output
        .lines()
        .filter(|line| !line.is_empty())
        .filter_map(|line| {
            let (sha, reference) = line.split_once(' ')?;
            let sha = CommitSha::new(sha).ok()?;
            Some((tag_name(reference).to_owned(), sha))
        })
        .collect()
}

pub async fn get_all_tags(
    git: &Git,
    repository: &Repository,
) -> Result<BTreeMap<String, CommitSha>, GitError> {
    let command = GitCommand::new("getAllTags", &repository.path)
        .args(["show-ref", "--tags", "-d"])
        .success_exit_codes(&[0, NO_TAGS_EXIT_CODE]);
    let output = git.run(command).await?;
    Ok(parse_show_ref_tags(&output.stdout_text()))
}

pub(crate) fn parse_tags_to_push(output: &str) -> Vec<String> {
    output
        .split('\n')
        .skip(1)
        .take_while(|line| *line != PORCELAIN_DONE)
        .filter_map(|line| {
            let mut parts = line.split('\t');
            let flag = parts.next()?;
            let refspec = parts.next()?;
            let summary = parts.next()?;
            if flag != NEW_TAG_FLAG || summary != NEW_TAG_SUMMARY {
                return None;
            }
            let source = refspec
                .split_once(':')
                .map_or(refspec, |(source, _)| source);
            let name = source.strip_prefix(TAG_REFERENCE_PREFIX).unwrap_or(source);
            Some(name.to_owned())
        })
        .collect()
}

pub async fn fetch_tags_to_push(
    git: &Git,
    repository: &Repository,
    remote: &Remote,
    branch_name: &str,
) -> Result<Vec<String>, GitError> {
    let command = GitCommand::new("fetchTagsToPush", &repository.path)
        .args([
            "push",
            "--follow-tags",
            "--dry-run",
            "--no-verify",
            "--porcelain",
            "--",
            remote.name.as_str(),
            branch_name,
        ])
        .envs(env_for_remote_operation(git, &remote.url).await)
        .success_exit_codes(&[0, PUSH_REJECTED_EXIT_CODE]);
    let output = git.run(command).await?;
    Ok(parse_tags_to_push(&output.stdout_text()))
}

#[cfg(test)]
mod tests;
