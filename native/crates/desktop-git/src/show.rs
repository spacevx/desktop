use desktop_models::Repository;

use crate::{Git, GitCommand, GitError, GitErrorKind};

const OPTION_PREFIX: char = '-';
const MISSING_BLOB_EXIT_CODE: i32 = 1;

async fn resolve_blob_revision(
    git: &Git,
    repository: &Repository,
    commitish: &str,
) -> Result<String, GitError> {
    if !commitish.starts_with(OPTION_PREFIX) {
        return Ok(commitish.to_owned());
    }
    let command = GitCommand::new("resolveBlobRevision", &repository.path).args([
        "rev-parse",
        "--verify",
        "--end-of-options",
        commitish,
    ]);
    let output = git.run(command).await?;
    Ok(output.stdout_text().trim().to_owned())
}

pub async fn get_blob_contents(
    git: &Git,
    repository: &Repository,
    commitish: &str,
    path: &str,
) -> Result<Vec<u8>, GitError> {
    let revision = resolve_blob_revision(git, repository, commitish).await?;
    let command = GitCommand::new("getBlobContents", &repository.path)
        .args(["show", &format!("{revision}:{path}")])
        .success_exit_codes(&[0, MISSING_BLOB_EXIT_CODE]);
    Ok(git.run(command).await?.stdout)
}

pub async fn get_partial_blob_contents(
    git: &Git,
    repository: &Repository,
    commitish: &str,
    path: &str,
    length: usize,
) -> Result<Option<Vec<u8>>, GitError> {
    get_partial_blob_contents_catch_path_not_in_ref(git, repository, commitish, path, length).await
}

pub async fn get_partial_blob_contents_catch_path_not_in_ref(
    git: &Git,
    repository: &Repository,
    commitish: &str,
    path: &str,
    length: usize,
) -> Result<Option<Vec<u8>>, GitError> {
    let revision = resolve_blob_revision(git, repository, commitish).await?;
    let command = GitCommand::new("getPartialBlobContentsCatchPathNotInRef", &repository.path)
        .args(["show", &format!("{revision}:{path}")])
        .expected_errors(&[GitErrorKind::PathExistsButNotInRef]);
    let output = git.run(command).await?;
    if output.error == Some(GitErrorKind::PathExistsButNotInRef) {
        return Ok(None);
    }
    let mut contents = output.stdout;
    contents.truncate(length);
    Ok(Some(contents))
}

#[cfg(test)]
mod tests;
