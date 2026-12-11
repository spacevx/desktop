use desktop_git::StashEntry;
use desktop_models::{DiffSelection, WorkingDirectoryFileChange};
use gpui_kit::{Context, Entity, Task};

use super::AppState;
use crate::{
    Confirmation, ConfirmationSetting, Confirmations, DiscardMode, DiscardRequest, DiscardScope,
    Popup, RecycleFailure, RepositoryState, SelectionConfirmation, save_confirmation,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiscardOrigin {
    SingleFile,
    SeveralFiles,
}

impl AppState {
    pub const fn confirmations(&self) -> Confirmations {
        self.confirmations
    }

    pub fn set_confirmation(
        &mut self,
        confirmation: Confirmation,
        is_asking: bool,
        cx: &mut Context<'_, Self>,
    ) {
        if self.confirmations.is_asking(confirmation) == is_asking {
            return;
        }
        self.confirmations.set(confirmation, is_asking);
        self.persist(cx, move |storage| {
            save_confirmation(storage, confirmation, is_asking)
        });
        cx.notify();
    }

    pub const fn discard_mode(&self) -> DiscardMode {
        if self.confirmations.discard_changes_permanently {
            DiscardMode::MoveToRecycleBin(RecycleFailure::Ask)
        } else {
            DiscardMode::MoveToRecycleBin(RecycleFailure::DeletePermanently)
        }
    }

    pub fn request_discard(
        &mut self,
        repository: &Entity<RepositoryState>,
        files: Vec<WorkingDirectoryFileChange>,
        origin: DiscardOrigin,
        cx: &mut Context<'_, Self>,
    ) {
        if files.is_empty() {
            return;
        }
        let total = repository
            .read(cx)
            .changes()
            .working_directory()
            .files()
            .len();
        let request = match origin {
            DiscardOrigin::SingleFile if !self.confirmations.discard_changes => {
                let mode = self.discard_mode();
                repository
                    .update(cx, |repository, cx| {
                        repository.discard_changes(files, mode, cx)
                    })
                    .detach();
                return;
            }
            DiscardOrigin::SingleFile => DiscardRequest {
                files,
                scope: DiscardScope::Selected,
                setting: ConfirmationSetting::Shown,
            },
            DiscardOrigin::SeveralFiles => DiscardRequest {
                scope: if files.len() == total {
                    DiscardScope::All
                } else {
                    DiscardScope::Selected
                },
                files,
                setting: ConfirmationSetting::Hidden,
            },
        };
        self.show_popup(Popup::ConfirmDiscardChanges(Box::new(request)), cx);
    }

    pub fn request_discard_stash(
        &mut self,
        repository: &Entity<RepositoryState>,
        stash: StashEntry,
        cx: &mut Context<'_, Self>,
    ) -> Option<Task<()>> {
        if self.confirmations.discard_stash {
            let stash = Box::new(stash);
            self.show_popup(Popup::ConfirmDiscardStash { stash }, cx);
            return None;
        }
        Some(repository.update(cx, |repository, cx| repository.discard_stash(&stash, cx)))
    }

    pub fn request_discard_selection(
        &self,
        repository: &Entity<RepositoryState>,
        file_id: &str,
        selection: DiffSelection,
        cx: &mut Context<'_, Self>,
    ) -> Task<()> {
        let confirmation = if self.confirmations.discard_changes {
            SelectionConfirmation::AskFirst
        } else {
            SelectionConfirmation::Confirmed
        };
        repository.update(cx, |repository, cx| {
            repository.request_discard_selection(file_id, selection, confirmation, cx)
        })
    }
}
