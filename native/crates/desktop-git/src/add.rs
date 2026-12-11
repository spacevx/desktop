use desktop_models::{Repository, WorkingDirectoryFileChange};

use crate::{Git, GitCommand, GitError};

pub async fn add_conflicted_file(
    git: &Git,
    repository: &Repository,
    file: &WorkingDirectoryFileChange,
) -> Result<(), GitError> {
    let command = GitCommand::new("addConflictedFile", &repository.path).args([
        "--literal-pathspecs",
        "add",
        "--",
        &file.path,
    ]);
    git.run(command).await.map(drop)
}

#[cfg(test)]
mod tests {
    use desktop_models::UnmergedEntrySummary;

    use super::add_conflicted_file;
    use crate::test_support::{
        block_on, conflict_with_markers, conflicted_repository, file_change, git,
    };

    #[test]
    fn stages_a_conflicted_file_after_manual_resolution() {
        let repository = conflicted_repository();
        assert_eq!(repository.status_entries(), ["UU foo"]);
        let file = file_change(
            "foo",
            conflict_with_markers(UnmergedEntrySummary::BothModified, 3),
        );
        repository.write("foo", "resolved content\n");

        block_on(add_conflicted_file(&git(), &repository.repository, &file)).unwrap();

        assert_eq!(repository.status_entries(), ["M  foo"]);
    }
}
