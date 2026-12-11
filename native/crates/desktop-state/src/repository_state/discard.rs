use desktop_models::{DiffSelection, WorkingDirectoryFileChange};
use desktop_win::recycle_bin::move_to_recycle_bin;
use gpui_kit::{AppContext, Context, Task};

use super::{RepositoryEvent, RepositoryState, stash::completion};
use crate::{
    DiscardMode, DiscardOutcome, DiscardSelectionRequest, Popup, StateError, discard_changes,
    discard_selection,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectionConfirmation {
    AskFirst,
    Confirmed,
}

impl RepositoryState {
    pub fn discard_changes(
        &mut self,
        files: Vec<WorkingDirectoryFileChange>,
        mode: DiscardMode,
        cx: &mut Context<'_, Self>,
    ) -> Task<()> {
        let (done, task) = completion(cx);
        let git = self.services.git.clone();
        let repository = self.repository.clone();
        let work = cx.background_spawn(async move {
            let outcome =
                discard_changes(&git, &repository, &files, mode, move_to_recycle_bin).await;
            (files, outcome)
        });
        cx.spawn(async move |this, cx| {
            let (files, outcome) = work.await;
            this.update(cx, |this, cx| this.finish_discard(files, outcome, cx))
                .ok();
            done.try_send(()).ok();
        })
        .detach();
        task
    }

    fn finish_discard(
        &mut self,
        files: Vec<WorkingDirectoryFileChange>,
        outcome: Result<DiscardOutcome, StateError>,
        cx: &mut Context<'_, Self>,
    ) {
        match outcome {
            Ok(DiscardOutcome::Discarded) => self.refresh(cx),
            Ok(DiscardOutcome::NeedsPermanentDeletion) => {
                let popup = Popup::DiscardChangesRetry { files };
                cx.emit(RepositoryEvent::ShowPopup(Box::new(popup)));
            }
            Err(error) => {
                log::error!("Failed discarding changes: {error}");
                Self::report(error, cx);
            }
        }
    }

    pub fn request_discard_selection(
        &mut self,
        file_id: &str,
        selection: DiffSelection,
        confirmation: SelectionConfirmation,
        cx: &mut Context<'_, Self>,
    ) -> Task<()> {
        let file = self
            .changes
            .selected_file()
            .filter(|file| file.id() == file_id);
        let diff = self.changes.diff().and_then(|diff| diff.as_text());
        let (Some(file), Some(diff)) = (file, diff) else {
            return completion(cx).1;
        };
        let request = DiscardSelectionRequest {
            file: file.clone(),
            diff: diff.clone().into(),
            selection,
        };
        match confirmation {
            SelectionConfirmation::AskFirst => {
                let popup = Popup::ConfirmDiscardSelection(Box::new(request));
                cx.emit(RepositoryEvent::ShowPopup(Box::new(popup)));
                completion(cx).1
            }
            SelectionConfirmation::Confirmed => self.discard_selection(request, cx),
        }
    }

    pub fn discard_selection(
        &mut self,
        request: DiscardSelectionRequest,
        cx: &mut Context<'_, Self>,
    ) -> Task<()> {
        let (done, task) = completion(cx);
        let git = self.services.git.clone();
        let repository = self.repository.clone();
        let work = cx
            .background_spawn(async move { discard_selection(&git, &repository, &request).await });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |this, cx| {
                if let Err(error) = result {
                    Self::report(error, cx);
                }
                this.refresh(cx);
            })
            .ok();
            done.try_send(()).ok();
        })
        .detach();
        task
    }
}
