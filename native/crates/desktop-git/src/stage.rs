use desktop_models::{
    ConflictedFileStatus, GitStatusEntry, ManualConflictResolution, Repository,
    WorkingDirectoryFileChange,
};

use crate::{Git, GitCommand, GitError, add::add_conflicted_file, rm::remove_conflicted_file};

async fn checkout_conflicted_file(
    git: &Git,
    repository: &Repository,
    file: &WorkingDirectoryFileChange,
    resolution: ManualConflictResolution,
) -> Result<(), GitError> {
    let side = format!("--{}", resolution.as_str());
    let command = GitCommand::new("checkoutConflictedFile", &repository.path).args([
        "--literal-pathspecs",
        "checkout",
        &side,
        "--",
        &file.path,
    ]);
    git.run(command).await.map(drop)
}

pub async fn stage_manual_conflict_resolution(
    git: &Git,
    repository: &Repository,
    file: &WorkingDirectoryFileChange,
    manual_resolution: ManualConflictResolution,
) -> Result<(), GitError> {
    let Some(conflict) = file.status.conflict() else {
        log::error!(
            "tried to manually resolve unconflicted file ({})",
            file.path
        );
        return Ok(());
    };
    let is_already_resolved = matches!(
        conflict,
        ConflictedFileStatus::WithMarkers {
            conflict_marker_count: 0,
            ..
        }
    );
    if is_already_resolved {
        return Ok(());
    }

    let entry = conflict.entry();
    let chosen = match manual_resolution {
        ManualConflictResolution::Theirs => entry.them,
        ManualConflictResolution::Ours => entry.us,
    };
    let is_added_in_both = entry.us == GitStatusEntry::Added && entry.them == GitStatusEntry::Added;
    if chosen == GitStatusEntry::UpdatedButUnmerged || is_added_in_both {
        checkout_conflicted_file(git, repository, file, manual_resolution).await?;
    }

    match chosen {
        GitStatusEntry::Deleted => remove_conflicted_file(git, repository, file).await,
        GitStatusEntry::Added | GitStatusEntry::UpdatedButUnmerged => {
            add_conflicted_file(git, repository, file).await
        }
        GitStatusEntry::Modified
        | GitStatusEntry::Renamed
        | GitStatusEntry::Copied
        | GitStatusEntry::Unchanged
        | GitStatusEntry::Untracked
        | GitStatusEntry::Ignored => Err(GitError::unexpected(
            "stageManualConflictResolution",
            "unaccounted for git status entry possibility",
        )),
    }
}

#[cfg(test)]
mod tests {
    use desktop_models::{AppFileStatusDetail, ManualConflictResolution, UnmergedEntrySummary};

    use super::stage_manual_conflict_resolution;
    use crate::test_support::{
        block_on, conflict_with_markers, conflicted_repository, file_change, git,
    };

    #[test]
    fn leaves_a_file_that_is_not_conflicted_alone() {
        let repository = conflicted_repository();
        let file = file_change("foo", AppFileStatusDetail::Modified);

        block_on(stage_manual_conflict_resolution(
            &git(),
            &repository.repository,
            &file,
            ManualConflictResolution::Theirs,
        ))
        .unwrap();

        assert_eq!(repository.status_entries(), ["UU foo"]);
    }

    #[test]
    fn keeps_a_file_whose_markers_were_resolved_by_hand() {
        let repository = conflicted_repository();
        repository.write("foo", "resolved by hand");
        let file = file_change(
            "foo",
            conflict_with_markers(UnmergedEntrySummary::BothModified, 0),
        );

        block_on(stage_manual_conflict_resolution(
            &git(),
            &repository.repository,
            &file,
            ManualConflictResolution::Theirs,
        ))
        .unwrap();

        assert_eq!(repository.status_entries(), ["UU foo"]);
        let contents = std::fs::read_to_string(repository.path().join("foo")).unwrap();
        assert_eq!(contents, "resolved by hand");
    }

    #[test]
    fn checks_out_and_stages_the_chosen_side_of_a_text_conflict() {
        let repository = conflicted_repository();
        let file = file_change(
            "foo",
            conflict_with_markers(UnmergedEntrySummary::BothModified, 3),
        );

        block_on(stage_manual_conflict_resolution(
            &git(),
            &repository.repository,
            &file,
            ManualConflictResolution::Theirs,
        ))
        .unwrap();

        assert_eq!(repository.status_entries(), ["M  foo"]);
        let contents = std::fs::read_to_string(repository.path().join("foo")).unwrap();
        assert_eq!(contents, "b1");
    }
}
