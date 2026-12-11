use desktop_models::{AppFileStatusKind, Diff, Repository, WorkingDirectoryFileChange};

use crate::{Git, GitCommand, GitError};

use super::{
    build::{DiffContext, build_diff},
    file::{ChangedFile, WhitespaceChanges, ensure_relative_path},
    line_endings::parse_line_endings_warning,
};

const HEAD: &str = "HEAD";
const NULL_DEVICE: &str = "/dev/null";
const CHANGES_FOUND_EXIT_CODE: i32 = 1;

pub async fn get_working_directory_diff(
    git: &Git,
    repository: &Repository,
    file: &WorkingDirectoryFileChange,
    whitespace: WhitespaceChanges,
) -> Result<Diff, GitError> {
    let command = GitCommand::new("getWorkingDirectoryDiff", &repository.path)
        .arg("diff")
        .args(whitespace.flag())
        .args(["--no-ext-diff", "--patch-with-raw", "-z", "--no-color"]);
    let kind = file.status.kind();
    let is_submodule = file.status.submodule_status.is_some();
    let is_new = matches!(kind, AppFileStatusKind::New | AppFileStatusKind::Untracked);
    let command = if !is_submodule && is_new {
        command
            .success_exit_codes(&[0, CHANGES_FOUND_EXIT_CODE])
            .args(["--no-index", "--", NULL_DEVICE, &file.path])
    } else if kind == AppFileStatusKind::Renamed {
        command.args(["--", &ensure_relative_path(&file.path)])
    } else {
        command.args([HEAD, "--", &ensure_relative_path(&file.path)])
    };
    let output = git.run(command).await?;
    let context = DiffContext::new(HEAD, HEAD)
        .with_line_endings_change(parse_line_endings_warning(&output.stderr));
    build_diff(
        git,
        repository,
        ChangedFile::from(file),
        &output.stdout,
        &context,
    )
    .await
}
