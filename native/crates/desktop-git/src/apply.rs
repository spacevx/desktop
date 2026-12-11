use desktop_models::{
    AppFileStatusDetail, Diff, DiffSelection, Repository, TextDiff, WorkingDirectoryFileChange,
};

use crate::{
    Git, GitCommand, GitError,
    diff::{WhitespaceChanges, get_working_directory_diff},
    patch_formatter::{format_patch, format_patch_to_discard_changes},
};

const APPLY_PATCH_TO_INDEX: &str = "applyPatchToIndex";
const DISCARD_CHANGES_FROM_SELECTION: &str = "discardChangesFromSelection";
const TREE_ENTRY_PATH_SEPARATOR: char = '\t';
const TREE_ENTRY_FIELD_SEPARATOR: char = ' ';

struct TreeEntry<'a> {
    mode: &'a str,
    object_id: &'a str,
}

fn parse_tree_entry(listing: &str) -> Option<TreeEntry<'_>> {
    let info = listing.split(TREE_ENTRY_PATH_SEPARATOR).next()?;
    let mut fields = info.split(TREE_ENTRY_FIELD_SEPARATOR);
    let mode = fields.next().filter(|mode| !mode.is_empty())?;
    let object_id = fields.nth(1).filter(|object_id| !object_id.is_empty())?;
    Some(TreeEntry { mode, object_id })
}

async fn recreate_rename_in_index(
    git: &Git,
    repository: &Repository,
    old_path: &str,
    new_path: &str,
) -> Result<(), GitError> {
    let stage_removal = GitCommand::new(APPLY_PATCH_TO_INDEX, &repository.path).args([
        "--literal-pathspecs",
        "add",
        "--update",
        "--",
        old_path,
    ]);
    git.run(stage_removal).await?;

    let list_old_file = GitCommand::new(APPLY_PATCH_TO_INDEX, &repository.path).args([
        "--literal-pathspecs",
        "ls-tree",
        "HEAD",
        "--",
        old_path,
    ]);
    let old_file = git.run(list_old_file).await?;
    let listing = old_file.stdout_text();
    let entry = parse_tree_entry(&listing).ok_or_else(|| {
        GitError::unexpected(
            APPLY_PATCH_TO_INDEX,
            format!("could not find the renamed file in HEAD: {old_path}"),
        )
    })?;

    let add_under_new_name = GitCommand::new(APPLY_PATCH_TO_INDEX, &repository.path).args([
        "update-index",
        "--add",
        "--cacheinfo",
        entry.mode,
        entry.object_id,
        new_path,
    ]);
    git.run(add_under_new_name).await.map(drop)
}

fn partially_committable_diff<'a>(diff: &'a Diff, path: &str) -> Result<&'a TextDiff, GitError> {
    match diff {
        Diff::Text(text) | Diff::LargeText(text) => Ok(text),
        Diff::Binary | Diff::Submodule(_) | Diff::Image(_) => Err(GitError::unexpected(
            APPLY_PATCH_TO_INDEX,
            format!("Can't create partial commit in binary file: {path}"),
        )),
        Diff::Unrenderable => Err(GitError::unexpected(
            APPLY_PATCH_TO_INDEX,
            format!("File diff is too large to generate a partial commit: {path}"),
        )),
    }
}

pub async fn apply_patch_to_index(
    git: &Git,
    repository: &Repository,
    file: &WorkingDirectoryFileChange,
) -> Result<(), GitError> {
    if let AppFileStatusDetail::Renamed { old_path, .. } = &file.status.detail {
        recreate_rename_in_index(git, repository, old_path, &file.path).await?;
    }

    let diff = get_working_directory_diff(git, repository, file, WhitespaceChanges::Shown).await?;
    let text_diff = partially_committable_diff(&diff, &file.path)?;
    let patch = format_patch(file, text_diff)?;
    let command = GitCommand::new(APPLY_PATCH_TO_INDEX, &repository.path)
        .args([
            "apply",
            "--cached",
            "--unidiff-zero",
            "--whitespace=nowarn",
            "-",
        ])
        .stdin(patch);
    git.run(command).await.map(drop)
}

pub async fn discard_changes_from_selection(
    git: &Git,
    repository: &Repository,
    file_path: &str,
    diff: &TextDiff,
    selection: &DiffSelection,
) -> Result<(), GitError> {
    let Some(patch) = format_patch_to_discard_changes(file_path, diff, selection) else {
        return Ok(());
    };
    let command = GitCommand::new(DISCARD_CHANGES_FROM_SELECTION, &repository.path)
        .args(["apply", "--unidiff-zero", "--whitespace=nowarn", "-"])
        .stdin(patch);
    git.run(command).await.map(drop)
}

#[cfg(test)]
mod tests;
