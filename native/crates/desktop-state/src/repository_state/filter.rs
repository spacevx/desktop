use gpui_kit::Context;

use super::RepositoryState;
use crate::{FileFilterOption, FileListFilter};

impl RepositoryState {
    pub const fn file_list_filter(&self) -> &FileListFilter {
        &self.file_list_filter
    }

    pub fn set_changes_filter_text(&mut self, text: &str, cx: &mut Context<'_, Self>) {
        if self.file_list_filter.set_text(text) {
            cx.notify();
        }
    }

    pub fn toggle_changes_filter_option(
        &mut self,
        option: FileFilterOption,
        cx: &mut Context<'_, Self>,
    ) {
        self.file_list_filter.toggle(option);
        cx.notify();
    }

    pub fn clear_changes_filters(&mut self, cx: &mut Context<'_, Self>) {
        if self.file_list_filter.has_active_filters() {
            self.file_list_filter.clear();
            cx.notify();
        }
    }

    pub fn show_files_to_be_committed(&mut self, cx: &mut Context<'_, Self>) {
        self.file_list_filter.show_only_included_files();
        cx.notify();
    }

    pub fn set_files_included(
        &mut self,
        ids: &[String],
        is_included: bool,
        cx: &mut Context<'_, Self>,
    ) {
        if self.is_committing {
            return;
        }
        let mut is_changed = false;
        for id in ids {
            is_changed |= self.changes.set_file_included(id, is_included);
        }
        if is_changed {
            cx.notify();
        }
    }
}
