use gpui_kit::Context;

use super::RepositoryState;
use crate::CommitOptions;

impl RepositoryState {
    pub const fn commit_options(&self) -> CommitOptions {
        self.commit_options
    }

    pub fn set_commit_options(&mut self, options: CommitOptions, cx: &mut Context<'_, Self>) {
        if self.is_committing || self.commit_options == options {
            return;
        }
        self.commit_options = options;
        cx.notify();
    }

    pub fn toggle_skip_commit_hooks(&mut self, cx: &mut Context<'_, Self>) {
        let options = self.commit_options.with_hooks_toggled();
        self.set_commit_options(options, cx);
    }
}
