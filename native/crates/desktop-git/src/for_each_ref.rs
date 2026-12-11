use std::collections::HashMap;

use desktop_models::{Branch, BranchKind, BranchName, CommitSha, Repository, TrackingBranch};

use crate::{ForEachRefFormat, Git, GitCommand, GitError, GitErrorKind, GitOutput};

const LOCAL_PREFIX: &str = "refs/heads";
const REMOTE_PREFIX: &str = "refs/remotes";
const DEFAULT_PREFIXES: [&str; 2] = [LOCAL_PREFIX, REMOTE_PREFIX];
const CURRENT_BRANCH_MARKER: &str = "*";
const GET_BRANCHES: &str = "getBranches";
const GET_BRANCHES_DIFFERING_FROM_UPSTREAM: &str = "getBranchesDifferingFromUpstream";

const BRANCH_FORMAT: ForEachRefFormat<5> = ForEachRefFormat::new([
    "%(refname)",
    "%(refname:short)",
    "%(upstream:short)",
    "%(objectname)",
    "%(symref)",
]);

const TRACKING_FORMAT: ForEachRefFormat<5> = ForEachRefFormat::new([
    "%(refname)",
    "%(objectname)",
    "%(upstream)",
    "%(symref)",
    "%(HEAD)",
]);

async fn list_refs(
    git: &Git,
    repository: &Repository,
    name: &'static str,
    arguments: Vec<String>,
) -> Result<Option<GitOutput>, GitError> {
    let command = GitCommand::new(name, &repository.path)
        .arg("for-each-ref")
        .args(arguments)
        .expected_errors(&[GitErrorKind::NotAGitRepository]);
    let output = git.run(command).await?;
    let is_repository = output.error != Some(GitErrorKind::NotAGitRepository);
    Ok(is_repository.then_some(output))
}

fn arguments_for(format: String, prefixes: &[&str]) -> Vec<String> {
    let prefixes = if prefixes.is_empty() {
        DEFAULT_PREFIXES.as_slice()
    } else {
        prefixes
    };
    std::iter::once(format)
        .chain(prefixes.iter().map(|prefix| (*prefix).to_owned()))
        .collect()
}

fn branch_name(name: &str, reference: &str) -> Option<BranchName> {
    BranchName::new(name)
        .inspect_err(|_| log::warn!("Ignoring `{reference}`: `{name}` cannot name a branch"))
        .ok()
}

fn parse_branch(
    [reference, name, upstream, sha, symbolic_reference]: [&str; 5],
) -> Result<Option<Branch>, GitError> {
    if !symbolic_reference.is_empty() {
        return Ok(None);
    }
    let Some(name) = branch_name(name, reference) else {
        return Ok(None);
    };
    let kind = if reference.starts_with(LOCAL_PREFIX) {
        BranchKind::Local
    } else {
        BranchKind::Remote
    };
    let upstream = if upstream.is_empty() {
        None
    } else {
        branch_name(upstream, reference)
    };
    Ok(Some(Branch {
        name,
        upstream,
        tip: CommitSha::new(sha)?,
        kind,
        reference: reference.to_owned(),
    }))
}

pub async fn get_branches(
    git: &Git,
    repository: &Repository,
    prefixes: &[&str],
) -> Result<Vec<Branch>, GitError> {
    let arguments = arguments_for(BRANCH_FORMAT.argument(), prefixes);
    let Some(output) = list_refs(git, repository, GET_BRANCHES, arguments).await? else {
        return Ok(Vec::new());
    };
    let stdout = output.stdout_text();
    let mut branches = Vec::new();
    for record in BRANCH_FORMAT.parse(GET_BRANCHES, &stdout)? {
        branches.extend(parse_branch(record)?);
    }
    Ok(branches)
}

struct LocalBranch<'a> {
    reference: &'a str,
    sha: &'a str,
    upstream: &'a str,
}

fn differing_branches(
    local_branches: &[LocalBranch<'_>],
    remote_shas: &HashMap<&str, &str>,
) -> Result<Vec<TrackingBranch>, GitError> {
    let mut eligible_branches = Vec::new();
    for branch in local_branches {
        let Some(remote_sha) = remote_shas.get(branch.upstream) else {
            continue;
        };
        if *remote_sha != branch.sha {
            eligible_branches.push(TrackingBranch {
                reference: branch.reference.to_owned(),
                sha: CommitSha::new(branch.sha)?,
                upstream_reference: branch.upstream.to_owned(),
                upstream_sha: CommitSha::new(remote_sha)?,
            });
        }
    }
    Ok(eligible_branches)
}

pub async fn get_branches_differing_from_upstream(
    git: &Git,
    repository: &Repository,
) -> Result<Vec<TrackingBranch>, GitError> {
    const NAME: &str = GET_BRANCHES_DIFFERING_FROM_UPSTREAM;
    let arguments = arguments_for(TRACKING_FORMAT.argument(), &[]);
    let Some(output) = list_refs(git, repository, NAME, arguments).await? else {
        return Ok(Vec::new());
    };
    let stdout = output.stdout_text();
    let mut local_branches = Vec::new();
    let mut remote_shas = HashMap::new();
    for [reference, sha, upstream, symbolic_reference, head] in
        TRACKING_FORMAT.parse(NAME, &stdout)?
    {
        if !symbolic_reference.is_empty() || head == CURRENT_BRANCH_MARKER {
            continue;
        }
        if !reference.starts_with(LOCAL_PREFIX) {
            remote_shas.insert(reference, sha);
        } else if !upstream.is_empty() {
            local_branches.push(LocalBranch {
                reference,
                sha,
                upstream,
            });
        }
    }
    differing_branches(&local_branches, &remote_shas)
}

#[cfg(test)]
mod tests;
