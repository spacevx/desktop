use std::path::{Path, PathBuf};

use crate::{
    Git, GitCommand, GitError,
    paths::{is_directory, real_path, resolve, with_forward_slashes},
};

const NOT_A_REPOSITORY_EXIT_CODE: i32 = 128;
const OWNERSHIP_DIAGNOSTIC: &str = "\nfatal: detected dubious ownership in repository at ";
const REMOTE_REF_PREFIX: &str = "refs/remotes/";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RepositoryType {
    Bare,
    Regular {
        top_level_working_directory: PathBuf,
        git_dir: PathBuf,
    },
    Missing,
    Unsafe {
        path: String,
    },
}

pub async fn get_repository_type(git: &Git, path: &Path) -> Result<RepositoryType, GitError> {
    if !is_directory(path).await {
        return Ok(RepositoryType::Missing);
    }
    let command = GitCommand::new("getRepositoryType", path)
        .args([
            "rev-parse",
            "--is-bare-repository",
            "--show-cdup",
            "--git-dir",
        ])
        .success_exit_codes(&[0, NOT_A_REPOSITORY_EXIT_CODE]);
    let output = git.run(command).await?;
    if output.exit_code == 0
        && let Some(repository_type) = parse_repository_type(path, &output.stdout_text())
    {
        return Ok(repository_type);
    }
    let stderr = format!("\n{}", output.stderr_text());
    if stderr.contains(OWNERSHIP_DIAGNOSTIC) {
        return unsafe_repository(path, &stderr).await;
    }
    Ok(RepositoryType::Missing)
}

fn parse_repository_type(path: &Path, stdout: &str) -> Option<RepositoryType> {
    if stdout.starts_with("true\n") {
        return Some(RepositoryType::Bare);
    }
    let mut lines = stdout.strip_suffix('\n')?.splitn(3, '\n');
    let is_bare = lines.next()?;
    let cdup = lines.next()?;
    let git_dir = lines.next()?;
    match is_bare {
        "true" => Some(RepositoryType::Bare),
        "false" => Some(RepositoryType::Regular {
            top_level_working_directory: resolve(path, cdup),
            git_dir: resolve(path, git_dir),
        }),
        _ => None,
    }
}

async fn unsafe_repository(path: &Path, stderr: &str) -> Result<RepositoryType, GitError> {
    let canonical = real_path(path).await.map_err(|source| GitError::Io {
        context: "resolving the repository path",
        source,
    })?;
    canonical
        .ancestors()
        .map(with_forward_slashes)
        .find(|candidate| stderr.contains(&format!("{OWNERSHIP_DIAGNOSTIC}'{candidate}'\n")))
        .map(|path| RepositoryType::Unsafe { path })
        .ok_or_else(|| {
            GitError::unexpected(
                "getRepositoryType",
                "Unable to determine the repository directory for the ownership exception.",
            )
        })
}

pub async fn get_upstream_ref_for_ref(
    git: &Git,
    path: &Path,
    reference: Option<&str>,
) -> Result<Option<String>, GitError> {
    let revision = format!("{}@{{upstream}}", reference.unwrap_or_default());
    let command = GitCommand::new("getUpstreamRefForRef", path)
        .args(["rev-parse", "--symbolic-full-name", &revision])
        .success_exit_codes(&[0, NOT_A_REPOSITORY_EXIT_CODE]);
    let output = git.run(command).await?;
    Ok((output.exit_code == 0).then(|| output.stdout_text().trim().to_owned()))
}

pub async fn get_upstream_remote_name_for_ref(
    git: &Git,
    path: &Path,
    reference: Option<&str>,
) -> Result<Option<String>, GitError> {
    let upstream = get_upstream_ref_for_ref(git, path, reference).await?;
    Ok(upstream.and_then(|upstream| {
        let (remote, _) = upstream.strip_prefix(REMOTE_REF_PREFIX)?.split_once('/')?;
        (!remote.is_empty()).then(|| remote.to_owned())
    }))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::{RepositoryType, get_repository_type};
    use crate::{
        paths::with_forward_slashes,
        test_support::{
            block_on, empty_directory, empty_repository, fixture_repository, git,
            git_with_ownership_check,
        },
    };

    fn canonical(path: &std::path::Path) -> std::path::PathBuf {
        dunce::canonicalize(path).unwrap()
    }

    #[test]
    fn returns_absolute_paths_inside_a_working_directory() {
        let repository = fixture_repository("test-repo");
        let nested = repository.path().join("subdir");
        fs::create_dir(&nested).unwrap();
        for path in [repository.path(), nested.as_path()] {
            let RepositoryType::Regular {
                top_level_working_directory,
                git_dir,
            } = block_on(get_repository_type(&git(), path)).unwrap()
            else {
                panic!("expected a regular repository");
            };
            assert_eq!(top_level_working_directory, repository.path());
            assert_eq!(
                canonical(&git_dir),
                canonical(&repository.path().join(".git"))
            );
        }
    }

    #[test]
    fn returns_regular_for_an_initialized_repository() {
        let repository = empty_repository();
        let repository_type = block_on(get_repository_type(&git(), repository.path())).unwrap();
        assert!(matches!(repository_type, RepositoryType::Regular { .. }));
    }

    #[test]
    fn returns_bare_for_a_bare_repository() {
        let directory = empty_directory();
        directory.git(&["init", "--bare"]);
        let repository_type = block_on(get_repository_type(&git(), directory.path())).unwrap();
        assert_eq!(repository_type, RepositoryType::Bare);
    }

    #[test]
    fn returns_missing_for_empty_and_missing_directories() {
        let directory = empty_directory();
        let missing = directory.path().join("missing-folder");
        for path in [directory.path(), missing.as_path()] {
            let repository_type = block_on(get_repository_type(&git(), path)).unwrap();
            assert_eq!(repository_type, RepositoryType::Missing);
        }
    }

    #[test]
    fn returns_unsafe_for_a_repository_owned_by_someone_else() {
        let repository = fixture_repository("test-repo");
        let (git, _home) = git_with_ownership_check();
        let repository_type = block_on(get_repository_type(&git, repository.path())).unwrap();
        assert_eq!(
            repository_type,
            RepositoryType::Unsafe {
                path: with_forward_slashes(&canonical(repository.path())),
            }
        );
    }
}
