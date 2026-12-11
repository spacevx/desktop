use desktop_models::{AppFileStatusDetail, Diff, DiffType};

use super::support::{status, working_directory_change, working_directory_diff};
use crate::{
    ChangedFile, DiffContext,
    diff::{
        build::build_diff,
        limits::{
            MAX_CHARACTERS_PER_LINE, MAX_DIFF_BUFFER_SIZE, MAX_REASONABLE_DIFF_SIZE,
            is_buffer_too_large, is_valid_buffer,
        },
    },
    test_support::{block_on, empty_repository, git},
};

fn built_kind(buffer: &[u8]) -> DiffType {
    let repository = empty_repository();
    let status = status(AppFileStatusDetail::Modified);
    let diff = block_on(build_diff(
        &git(),
        &repository.repository,
        ChangedFile::new("file.txt", &status),
        buffer,
        &DiffContext::new("HEAD", "HEAD"),
    ));
    diff.unwrap().kind()
}

fn untracked_line_kind(length: usize) -> DiffType {
    let repository = empty_repository();
    repository.write("file.txt", &format!("{}\n", "a".repeat(length)));
    let file = working_directory_change("file.txt", status(AppFileStatusDetail::Untracked));
    working_directory_diff(&repository, &file).kind()
}

#[test]
fn keeps_the_size_limits_of_desktop() {
    assert_eq!(MAX_DIFF_BUFFER_SIZE, 70_000_000);
    assert_eq!(MAX_REASONABLE_DIFF_SIZE, 4_375_000);
    assert_eq!(MAX_CHARACTERS_PER_LINE, 5000);
}

#[test]
fn refuses_to_render_buffers_over_the_hard_limit() {
    let mut buffer = vec![b'a'; MAX_DIFF_BUFFER_SIZE];
    assert!(is_valid_buffer(&buffer));
    buffer.push(b'a');
    assert!(!is_valid_buffer(&buffer));
    assert_eq!(built_kind(&buffer), DiffType::Unrenderable);
}

#[test]
fn treats_buffers_at_the_reasonable_limit_as_large_text() {
    let mut buffer = vec![b'a'; MAX_REASONABLE_DIFF_SIZE - 1];
    assert!(!is_buffer_too_large(&buffer));
    assert_eq!(built_kind(&buffer), DiffType::Text);
    buffer.push(b'a');
    assert!(is_buffer_too_large(&buffer));
    assert_eq!(built_kind(&buffer), DiffType::LargeText);
}

#[test]
fn treats_diffs_with_very_long_lines_as_large_text() {
    assert_eq!(
        untracked_line_kind(MAX_CHARACTERS_PER_LINE - 1),
        DiffType::Text
    );
    assert_eq!(
        untracked_line_kind(MAX_CHARACTERS_PER_LINE),
        DiffType::LargeText
    );
}

#[test]
fn counts_line_length_in_utf16_code_units() {
    let repository = empty_repository();
    repository.write(
        "file.txt",
        &format!("{}\n", "é".repeat(MAX_CHARACTERS_PER_LINE - 1)),
    );
    let file = working_directory_change("file.txt", status(AppFileStatusDetail::Untracked));
    let diff = working_directory_diff(&repository, &file);
    assert!(matches!(diff, Diff::Text(_)), "{:?}", diff.kind());
}
