use gpui_kit::{Context, Entity};

use super::AppState;
use crate::{Confirmation, OperationPopup, Popup, RepositoryState, Tip};

impl AppState {
    pub fn confirm_or_force_push(
        &mut self,
        repository: &Entity<RepositoryState>,
        cx: &mut Context<'_, Self>,
    ) {
        let Tip::Valid(branch) = repository.read(cx).tip() else {
            log::warn!("Could not find a branch to perform force push");
            return;
        };
        let Some(upstream) = branch.upstream.as_ref() else {
            log::warn!("Could not find an upstream branch which will be pushed");
            return;
        };
        if self.confirmations.is_asking(Confirmation::ForcePush) {
            let popup = OperationPopup::ConfirmForcePush {
                upstream_branch: upstream.as_str().to_owned(),
            };
            self.show_popup(Popup::Operation(Box::new(popup)), cx);
        } else {
            repository.update(cx, RepositoryState::force_push);
        }
    }
}
