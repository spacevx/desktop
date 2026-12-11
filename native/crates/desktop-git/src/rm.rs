use desktop_models::{Repository, WorkingDirectoryFileChange};

use crate::{Git, GitCommand, GitError};

pub async fn unstage_all_files(git: &Git, repository: &Repository) -> Result<(), GitError> {
    let command = GitCommand::new("unstageAllFiles", &repository.path)
        .args(["rm", "--cached", "-r", "-f", "."]);
    git.run(command).await.map(drop)
}

pub async fn remove_conflicted_file(
    git: &Git,
    repository: &Repository,
    file: &WorkingDirectoryFileChange,
) -> Result<(), GitError> {
    let command = GitCommand::new("removeConflictedFile", &repository.path).args([
        "--literal-pathspecs",
        "rm",
        "--",
        &file.path,
    ]);
    git.run(command).await.map(drop)
}

#[cfg(test)]
mod tests {
    use super::unstage_all_files;
    use crate::test_support::{block_on, empty_repository, git};

    #[test]
    fn removes_every_file_from_the_index_and_keeps_the_working_directory() {
        let repository = empty_repository();
        repository.write("first", "line1\n");
        repository.write("nested/second", "line2\n");
        repository.commit_all("Initial commit");

        block_on(unstage_all_files(&git(), &repository.repository)).unwrap();

        assert_eq!(
            repository.status_entries(),
            [
                "D  first",
                "D  nested/second",
                "?? first",
                "?? nested/second"
            ]
        );
    }
}
