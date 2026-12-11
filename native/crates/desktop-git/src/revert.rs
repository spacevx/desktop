use desktop_models::{Commit, Remote, Repository};

use crate::{Git, GitCommand, GitError, env_for_remote_operation, fallback_url_for_proxy_resolve};

const MAINLINE_PARENT: &str = "1";

fn revert_arguments(commit: &Commit) -> Vec<String> {
    let mut arguments = vec!["revert".to_owned()];
    if commit.is_merge_commit() {
        arguments.extend(["-m".to_owned(), MAINLINE_PARENT.to_owned()]);
    }
    arguments.push(commit.sha.to_string());
    arguments
}

pub async fn revert_commit(
    git: &Git,
    repository: &Repository,
    commit: &Commit,
    current_remote: Option<&Remote>,
) -> Result<(), GitError> {
    let remote_url = fallback_url_for_proxy_resolve(repository, current_remote);
    let command = GitCommand::new("revert", &repository.path)
        .args(revert_arguments(commit))
        .envs(env_for_remote_operation(git, &remote_url).await);
    git.run(command).await.map(drop)
}

#[cfg(test)]
mod tests;
