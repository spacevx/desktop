use gpui_kit::Context;

use super::RepositoryState;
use crate::{DiffOptions, PartialSelections, WhitespaceVisibility};

impl RepositoryState {
    pub fn set_whitespace_visibility(
        &mut self,
        whitespace: WhitespaceVisibility,
        cx: &mut Context<'_, Self>,
    ) {
        if DiffOptions::get(cx).whitespace == whitespace {
            return;
        }
        DiffOptions::set_whitespace(whitespace, cx);
        self.refresh_with(PartialSelections::Clear, cx);
    }
}
