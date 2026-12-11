use std::{
    hash::{BuildHasher, Hasher, RandomState},
    path::{Path, PathBuf},
};

use desktop_models::{Diff, Repository};
use futures_lite::AsyncWriteExt;

use crate::{Git, GitCommand, GitError, show::get_blob_contents};

use super::{
    build::{diff_from_raw_diff_output, text_diff},
    file::WhitespaceChanges,
    limits::{is_diff_too_large, is_valid_buffer},
};

const BASE_FILE_NAME: &str = "resolution-diff-base";
const TARGET_FILE_NAME: &str = "resolution-diff-target";
const CHANGES_FOUND_EXIT_CODE: i32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ResolutionStage {
    Ours,
    Theirs,
}

impl ResolutionStage {
    const fn revision(self) -> &'static str {
        match self {
            Self::Ours => ":2",
            Self::Theirs => ":3",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ResolutionTarget<'a> {
    Content(&'a str),
    Stage(ResolutionStage),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolutionDiff {
    pub diff: Diff,
    pub old_contents: String,
    pub new_contents: String,
}

fn temp_file_path(name: &str) -> PathBuf {
    let suffix = RandomState::new().build_hasher().finish();
    std::env::temp_dir().join(format!("{name}-{suffix:016x}"))
}

async fn write_temp_file(path: &Path, contents: &str) -> Result<(), GitError> {
    let write = async {
        let mut file = async_fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .await?;
        file.write_all(contents.as_bytes()).await?;
        file.close().await
    };
    write.await.map_err(|source| GitError::Io {
        context: "writing a temporary file for the resolution diff",
        source,
    })
}

async fn target_contents(
    git: &Git,
    repository: &Repository,
    file_path: &str,
    target: ResolutionTarget<'_>,
) -> String {
    match target {
        ResolutionTarget::Content(content) => content.to_owned(),
        ResolutionTarget::Stage(stage) => {
            get_blob_contents(git, repository, stage.revision(), file_path)
                .await
                .map_or_default(|buffer| String::from_utf8_lossy(&buffer).into_owned())
        }
    }
}

async fn diff_files(
    git: &Git,
    repository: &Repository,
    files: (&Path, &Path),
    whitespace: WhitespaceChanges,
) -> Result<Diff, GitError> {
    let (base, target) = files;
    let command = GitCommand::new("getResolutionDiff", &repository.path)
        .arg("diff")
        .args(whitespace.flag())
        .args([
            "--no-ext-diff",
            "--patch-with-raw",
            "-z",
            "--no-color",
            "--no-index",
            "--",
        ])
        .args([base, target])
        .success_exit_codes(&[0, CHANGES_FOUND_EXIT_CODE]);
    let output = git.run(command).await?;
    if !is_valid_buffer(&output.stdout) {
        return Ok(Diff::Unrenderable);
    }
    let diff = diff_from_raw_diff_output(&output.stdout)?;
    if is_diff_too_large(&diff) {
        Ok(Diff::LargeText(text_diff(diff, None)))
    } else {
        Ok(Diff::Text(text_diff(diff, None)))
    }
}

async fn diff_contents(
    git: &Git,
    repository: &Repository,
    contents: (&str, &str),
    whitespace: WhitespaceChanges,
) -> Result<Diff, GitError> {
    let (base_contents, target_contents) = contents;
    let base = temp_file_path(BASE_FILE_NAME);
    let target = temp_file_path(TARGET_FILE_NAME);
    let result = async {
        write_temp_file(&base, base_contents).await?;
        write_temp_file(&target, target_contents).await?;
        diff_files(git, repository, (&base, &target), whitespace).await
    }
    .await;
    async_fs::remove_file(&base).await.ok();
    async_fs::remove_file(&target).await.ok();
    result
}

pub async fn get_resolution_diff(
    git: &Git,
    repository: &Repository,
    file_path: &str,
    target: ResolutionTarget<'_>,
    whitespace: WhitespaceChanges,
) -> Result<ResolutionDiff, GitError> {
    let base = async_fs::read(repository.path.join(file_path))
        .await
        .map_err(|source| GitError::Io {
            context: "reading the conflicted file from the working directory",
            source,
        })?;
    let old_contents = String::from_utf8_lossy(&base).into_owned();
    let new_contents = target_contents(git, repository, file_path, target).await;
    let contents = (old_contents.as_str(), new_contents.as_str());
    let diff = diff_contents(git, repository, contents, whitespace).await?;
    Ok(ResolutionDiff {
        diff,
        old_contents,
        new_contents,
    })
}
