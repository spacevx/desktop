use gpui_kit::Context;

use super::{RepositoryEvent, RepositoryState};
use crate::{Popup, StateError, credential_popup_for_error};

impl RepositoryState {
    pub(super) fn report_network_error(&self, error: StateError, cx: &mut Context<'_, Self>) {
        let popup = match &error {
            StateError::Git(git_error) => credential_popup_for_error(git_error, &self.repository),
            StateError::Storage(_) | StateError::Model(_) | StateError::Message(_) => None,
        };
        match popup {
            Some(popup) => cx.emit(RepositoryEvent::ShowPopup(Box::new(Popup::Credentials(
                Box::new(popup),
            )))),
            None => Self::report(error, cx),
        }
    }
}
