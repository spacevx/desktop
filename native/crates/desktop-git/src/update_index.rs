use desktop_models::{
    AppFileStatusDetail, DiffSelectionType, Repository, WorkingDirectoryFileChange,
};

use crate::{Git, GitCommand, GitError};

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

fn apply_patch_to_index(_file: &WorkingDirectoryFileChange) -> Result<(), GitError> {
    Err(GitError::unexpected(
        "stageFiles",
        "partial selections are not supported yet",
    ))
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
            DiffSelectionType::Partial => partial.push(file),
            DiffSelectionType::None => {}
        }
    }

    update_index(git, repository, &old_renamed, IndexUpdate::ForceRemove).await?;
    update_index(git, repository, &normal, IndexUpdate::MatchWorkingDirectory).await?;
    update_index(git, repository, &deleted_files, IndexUpdate::ForceRemove).await?;

    for file in partial {
        apply_patch_to_index(file)?;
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
    fn skips_files_without_any_selected_line() {
        let repository = empty_repository();
        repository.write("selected", "selected\n");
        repository.write("unselected", "unselected\n");
        let none = DiffSelection::from_initial_selection(InitialSelection::None);
        let files = [
            file_change("selected", AppFileStatusDetail::Untracked),
            file_change("unselected", AppFileStatusDetail::Untracked).with_selection(none),
        ];

        block_on(stage_files(&git(), &repository.repository, &files)).unwrap();

        assert_eq!(
            repository.status_entries(),
            ["A  selected", "?? unselected"]
        );
    }

    #[test]
    fn rejects_partial_selections() {
        let repository = empty_repository();
        repository.write("partial", "first\nsecond\n");
        let file = file_change("partial", AppFileStatusDetail::Untracked);
        let selection = file.selection.with_line_selection(1, false);
        let files = [file.with_selection(selection)];

        let error = block_on(stage_files(&git(), &repository.repository, &files)).unwrap_err();

        assert!(matches!(
            error,
            GitError::UnexpectedOutput {
                name: "stageFiles",
                ..
            }
        ));
    }
}
