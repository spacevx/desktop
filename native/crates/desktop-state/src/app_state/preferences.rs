use desktop_models::Repository;
use gpui_kit::Context;

use super::{AppState, worktrees::is_asking_before_removal};
use crate::{Popup, PreferencesTab, Settings};

impl AppState {
    pub fn is_confirming_worktree_removal(&self) -> bool {
        is_asking_before_removal(&self.services.storage)
    }

    pub fn show_preferences(&mut self, tab: PreferencesTab, cx: &mut Context<'_, Self>) {
        self.show_popup(Popup::Preferences(tab), cx);
    }

    pub fn request_remove_repository(
        &mut self,
        repository: Repository,
        cx: &mut Context<'_, Self>,
    ) {
        let is_confirming = Settings::try_global(cx).is_none_or(|settings| {
            settings
                .read(cx)
                .preferences()
                .prompts
                .is_confirming_repository_removal
        });
        if is_confirming {
            let repository = Box::new(repository);
            self.show_popup(Popup::RemoveRepository { repository }, cx);
        } else {
            self.remove_repository(repository.id, cx);
        }
    }
}
