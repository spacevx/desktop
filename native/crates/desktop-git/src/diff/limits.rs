use desktop_models::RawDiff;

pub(super) const MAX_DIFF_BUFFER_SIZE: usize = 70_000_000;
pub(super) const MAX_REASONABLE_DIFF_SIZE: usize = MAX_DIFF_BUFFER_SIZE / 16;
pub(super) const MAX_CHARACTERS_PER_LINE: usize = 5000;

pub(super) const fn is_valid_buffer(buffer: &[u8]) -> bool {
    buffer.len() <= MAX_DIFF_BUFFER_SIZE
}

pub(super) const fn is_buffer_too_large(buffer: &[u8]) -> bool {
    buffer.len() >= MAX_REASONABLE_DIFF_SIZE
}

fn is_line_too_long(text: &str) -> bool {
    text.len() > MAX_CHARACTERS_PER_LINE && text.encode_utf16().count() > MAX_CHARACTERS_PER_LINE
}

pub(super) fn is_diff_too_large(diff: &RawDiff) -> bool {
    diff.hunks
        .iter()
        .flat_map(|hunk| hunk.lines.iter())
        .any(|line| is_line_too_long(&line.text))
}
