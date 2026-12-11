use desktop_models::{Diff, LineEndingsChange, RawDiff, Repository, TextDiff};

use crate::{Git, GitError, diff_parser::parse_diff};

use super::{
    file::ChangedFile,
    image::{get_image_diff, is_image_path},
    limits::{is_buffer_too_large, is_diff_too_large, is_valid_buffer},
    submodule::build_submodule_diff,
};

const FIELD_SEPARATOR: u8 = 0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DiffContext<'a> {
    pub newest_commitish: &'a str,
    pub oldest_commitish: &'a str,
    pub line_endings_change: Option<LineEndingsChange>,
}

impl<'a> DiffContext<'a> {
    pub const fn new(newest_commitish: &'a str, oldest_commitish: &'a str) -> Self {
        Self {
            newest_commitish,
            oldest_commitish,
            line_endings_change: None,
        }
    }

    #[must_use]
    pub const fn with_line_endings_change(mut self, change: Option<LineEndingsChange>) -> Self {
        self.line_endings_change = change;
        self
    }
}

pub(super) fn diff_from_raw_diff_output(output: &[u8]) -> Result<RawDiff, GitError> {
    let patch = output
        .rsplit(|byte| *byte == FIELD_SEPARATOR)
        .next()
        .unwrap_or_default();
    parse_diff(&String::from_utf8_lossy(patch))
}

pub(super) fn text_diff(diff: RawDiff, line_endings_change: Option<LineEndingsChange>) -> TextDiff {
    TextDiff {
        text: diff.contents,
        hunks: diff.hunks,
        line_endings_change,
        max_line_number: diff.max_line_number,
        has_hidden_bidi_characters: diff.has_hidden_bidi_characters,
    }
}

pub(super) async fn build_diff(
    git: &Git,
    repository: &Repository,
    file: ChangedFile<'_>,
    buffer: &[u8],
    context: &DiffContext<'_>,
) -> Result<Diff, GitError> {
    if let Some(status) = file.status().submodule_status {
        return build_submodule_diff(git, repository, file, buffer, status).await;
    }
    if !is_valid_buffer(buffer) {
        return Ok(Diff::Unrenderable);
    }
    let diff = diff_from_raw_diff_output(buffer)?;
    if is_buffer_too_large(buffer) || is_diff_too_large(&diff) {
        return Ok(Diff::LargeText(text_diff(
            diff,
            context.line_endings_change,
        )));
    }
    convert_diff(git, repository, file, diff, context).await
}

pub async fn convert_diff(
    git: &Git,
    repository: &Repository,
    file: ChangedFile<'_>,
    diff: RawDiff,
    context: &DiffContext<'_>,
) -> Result<Diff, GitError> {
    if !diff.is_binary {
        return Ok(Diff::Text(text_diff(diff, context.line_endings_change)));
    }
    if !is_image_path(file.path()) {
        return Ok(Diff::Binary);
    }
    let images = get_image_diff(git, repository, file, context).await?;
    Ok(Diff::Image(images))
}
