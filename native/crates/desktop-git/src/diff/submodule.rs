use std::sync::LazyLock;

use desktop_models::{
    AppFileStatusKind, CommitSha, Diff, Repository, SubmoduleDiff, SubmoduleStatus,
};
use regex::Regex;

use crate::{ConfigScope, Git, GitError, get_config_value, paths::resolve};

use super::file::ChangedFile;

const OLD_SHA: &str = "-Subproject commit ([^-]+)(-dirty)?$";
const NEW_SHA: &str = "\\+Subproject commit ([^-]+)(-dirty)?$";

static OLD_SHA_MATCHER: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(OLD_SHA).ok());
static NEW_SHA_MATCHER: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(NEW_SHA).ok());

fn first_sha(diff: &str, matcher: Option<&Regex>) -> Option<CommitSha> {
    let matcher = matcher?;
    let sha = diff
        .split('\n')
        .find_map(|line| matcher.captures(line)?.get(1))?;
    CommitSha::new(sha.as_str()).ok()
}

fn has_commit_information(file: ChangedFile<'_>, status: SubmoduleStatus) -> bool {
    status.has_commit_changed
        || matches!(
            file.status().kind(),
            AppFileStatusKind::New | AppFileStatusKind::Deleted
        )
}

pub(super) async fn build_submodule_diff(
    git: &Git,
    repository: &Repository,
    file: ChangedFile<'_>,
    buffer: &[u8],
    status: SubmoduleStatus,
) -> Result<Diff, GitError> {
    let path = file.path();
    let scope = ConfigScope::RepositoryLocal(repository);
    let url = get_config_value(git, scope, &format!("submodule.{path}.url")).await?;
    let (old_sha, new_sha) = if has_commit_information(file, status) {
        let diff = String::from_utf8_lossy(buffer);
        (
            first_sha(&diff, OLD_SHA_MATCHER.as_ref()),
            first_sha(&diff, NEW_SHA_MATCHER.as_ref()),
        )
    } else {
        (None, None)
    };
    Ok(Diff::Submodule(SubmoduleDiff {
        full_path: resolve(repository.path.as_path(), path),
        path: path.to_owned(),
        url,
        status,
        old_sha,
        new_sha,
    }))
}
