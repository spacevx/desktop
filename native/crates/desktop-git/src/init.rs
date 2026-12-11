use std::path::Path;

use crate::{Git, GitCommand, GitError, get_default_branch};

pub async fn init_git_repository(git: &Git, path: &Path) -> Result<(), GitError> {
    let default_branch = get_default_branch(git).await?;
    let command = GitCommand::new("initGitRepository", path).args([
        "-c".to_owned(),
        format!("init.defaultBranch={default_branch}"),
        "init".to_owned(),
    ]);
    git.run(command).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use desktop_models::{Repository, RepositoryPath};

    use super::init_git_repository;
    use crate::{
        GitCommand, UntrackedFiles, get_default_branch, get_status,
        test_support::{block_on, git},
    };

    #[test]
    fn creates_a_new_git_repository() {
        let directory = tempfile::tempdir().unwrap();

        block_on(init_git_repository(&git(), directory.path())).unwrap();

        assert!(directory.path().join(".git").is_dir());
    }

    #[test]
    fn creates_a_repository_with_the_default_branch() {
        let directory = tempfile::tempdir().unwrap();
        let git = git();
        block_on(init_git_repository(&git, directory.path())).unwrap();

        let repository = Repository::unsaved(RepositoryPath::new(directory.path()).unwrap());
        let status = block_on(get_status(&git, &repository, UntrackedFiles::All)).unwrap();
        assert!(status.is_some());

        let command =
            GitCommand::new("test", directory.path()).args(["symbolic-ref", "--short", "HEAD"]);
        let head = block_on(git.run(command)).unwrap();
        let default_branch = block_on(get_default_branch(&git)).unwrap();
        assert_eq!(head.stdout_text().trim(), default_branch.as_str());
    }
}
