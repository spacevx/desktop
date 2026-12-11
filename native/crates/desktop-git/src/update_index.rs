use desktop_models::{
    AppFileStatusDetail, DiffSelectionType, Repository, WorkingDirectoryFileChange,
};

use crate::{Git, GitCommand, GitError, apply::apply_patch_to_index};

const PATH_SEPARATOR: &str = "\0";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum IndexUpdate {
    MatchWorkingDirectory,
    ForceRemove,
}

impl IndexUpdate {
    const fn arguments(self) -> &'static [&'static str] {
        match self {
            Self::MatchWorkingDirectory => &["--add", "--remove", "--replace"],
            Self::ForceRemove => &["--add", "--remove", "--force-remove", "--replace"],
        }
    }
}

async fn update_index(
    git: &Git,
    repository: &Repository,
    paths: &[&str],
    update: IndexUpdate,
) -> Result<(), GitError> {
    if paths.is_empty() {
        return Ok(());
    }
    let command = GitCommand::new("updateIndex", &repository.path)
        .arg("update-index")
        .args(update.arguments())
        .args(["-z", "--stdin"])
        .stdin(paths.join(PATH_SEPARATOR));
    git.run(command).await.map(drop)
}

pub async fn stage_files<'a>(
    git: &Git,
    repository: &Repository,
    files: impl IntoIterator<Item = &'a WorkingDirectoryFileChange>,
) -> Result<(), GitError> {
    let mut normal = Vec::new();
    let mut old_renamed = Vec::new();
    let mut partial = Vec::new();
    let mut deleted_files = Vec::new();

    for file in files {
        match file.selection.selection_type() {
            DiffSelectionType::All => {
                normal.push(file.path.as_str());
                match &file.status.detail {
                    AppFileStatusDetail::Renamed { old_path, .. } => {
                        old_renamed.push(old_path.as_str());
                    }
                    AppFileStatusDetail::Deleted => deleted_files.push(file.path.as_str()),
                    AppFileStatusDetail::New
                    | AppFileStatusDetail::Modified
                    | AppFileStatusDetail::Copied { .. }
                    | AppFileStatusDetail::Conflicted(_)
                    | AppFileStatusDetail::Untracked => {}
                }
            }
            DiffSelectionType::Partial | DiffSelectionType::None => partial.push(file),
        }
    }

    update_index(git, repository, &old_renamed, IndexUpdate::ForceRemove).await?;
    update_index(git, repository, &normal, IndexUpdate::MatchWorkingDirectory).await?;
    update_index(git, repository, &deleted_files, IndexUpdate::ForceRemove).await?;

    for file in partial {
        apply_patch_to_index(git, repository, file).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use desktop_models::{AppFileStatusDetail, DiffSelection, InitialSelection};

    use super::stage_files;
    use crate::{
        GitError,
        test_support::{block_on, empty_repository, file_change, git},
    };

    #[test]
    fn stages_whole_files_and_recreates_renames_and_deletions() {
        let repository = empty_repository();
        repository.write("old", "old\n");
        repository.write("removed", "removed\n");
        repository.write("kept", "kept\n");
        repository.commit_all("Initial commit");
        repository.git(&["mv", "old", "new"]);
        repository.git(&["reset", "--", "."]);
        repository.write("old", "a new file in the old place\n");
        repository.write("kept", "modified\n");
        std::fs::remove_file(repository.path().join("removed")).unwrap();
        let renamed = AppFileStatusDetail::Renamed {
            old_path: "old".to_owned(),
            includes_modifications: false,
        };
        let files = [
            file_change("new", renamed),
            file_change("removed", AppFileStatusDetail::Deleted),
            file_change("kept", AppFileStatusDetail::Modified),
        ];

        block_on(stage_files(&git(), &repository.repository, &files)).unwrap();

        assert_eq!(
            repository.status_entries(),
            ["M  kept", "R  new", "old", "D  removed", "?? old"]
        );
    }

    #[test]
    fn rejects_files_without_any_selected_line_after_staging_whole_files() {
        let repository = empty_repository();
        repository.write("selected", "selected\n");
        repository.write("unselected", "unselected\n");
        let none = DiffSelection::from_initial_selection(InitialSelection::None);
        let files = [
            file_change("unselected", AppFileStatusDetail::Untracked).with_selection(none),
            file_change("selected", AppFileStatusDetail::Untracked),
        ];

        let error = block_on(stage_files(&git(), &repository.repository, &files)).unwrap_err();

        assert!(matches!(
            &error,
            GitError::UnexpectedOutput {
                name: "formatPatch",
                detail,
            } if detail == "Could not generate a patch, no changes"
        ));
        assert_eq!(
            repository.status_entries(),
            ["A  selected", "?? unselected"]
        );
    }

    #[test]
    fn stages_only_the_selected_lines_of_a_partial_selection() {
        let repository = empty_repository();
        repository.write("partial", "first\nsecond\n");
        let file = file_change("partial", AppFileStatusDetail::Untracked);
        let selection = file.selection.with_line_selection(1, false);
        let files = [file.with_selection(selection)];

        block_on(stage_files(&git(), &repository.repository, &files)).unwrap();

        assert_eq!(repository.status_entries(), ["AM partial"]);
        let staged = repository.git(&["show", ":partial"]);
        assert_eq!(staged.stdout_text(), "second\n");
    }

    #[test]
    fn rejects_a_partial_selection_in_a_binary_file() {
        let repository = empty_repository();
        repository.write("partial.bin", "first\0\nsecond\n");
        let file = file_change("partial.bin", AppFileStatusDetail::Untracked);
        let selection = file.selection.with_line_selection(1, false);
        let files = [file.with_selection(selection)];

        let error = block_on(stage_files(&git(), &repository.repository, &files)).unwrap_err();

        assert!(matches!(
            &error,
            GitError::UnexpectedOutput {
                name: "applyPatchToIndex",
                detail,
            } if detail == "Can't create partial commit in binary file: partial.bin"
        ));
        assert_eq!(repository.status_entries(), ["?? partial.bin"]);
    }
}
