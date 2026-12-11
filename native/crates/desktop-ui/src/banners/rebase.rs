use desktop_state::MessagePart;

use crate::rich_text::{strong, text};

pub(super) fn successful_rebase_message(
    target_branch: &str,
    base_branch: Option<&str>,
) -> Vec<MessagePart> {
    let mut parts = vec![text("Successfully rebased "), strong(target_branch)];
    if let Some(base_branch) = base_branch {
        parts.push(text(" onto "));
        parts.push(strong(base_branch));
    }
    parts
}
