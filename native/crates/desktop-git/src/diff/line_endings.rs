use std::sync::LazyLock;

use desktop_models::{LineEndingsChange, parse_line_ending_text};
use regex::Regex;

const LINE_ENDINGS_CHANGE: &str = "', (CRLF|CR|LF) will be replaced by (CRLF|CR|LF) the .*";

static LINE_ENDINGS_CHANGE_MATCHER: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(LINE_ENDINGS_CHANGE).ok());

pub(super) fn parse_line_endings_warning(error: &[u8]) -> Option<LineEndingsChange> {
    if error.is_empty() {
        return None;
    }
    let text = String::from_utf8_lossy(error);
    let captures = LINE_ENDINGS_CHANGE_MATCHER.as_ref()?.captures(&text)?;
    Some(LineEndingsChange {
        from: parse_line_ending_text(captures.get(1)?.as_str())?,
        to: parse_line_ending_text(captures.get(2)?.as_str())?,
    })
}
