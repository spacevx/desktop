use desktop_models::{
    Branch, ManualConflictResolution, MultiCommitOperationProgress, StatusResult,
};
use gpui_kit::{Context, Task};

use super::{RepositoryEvent, RepositoryState, conflicts::conflicts_step};
use crate::{
    Banner, ConflictResolutionHistory, ConflictState, ManualResolutions, MultiCommitOperationKind,
    MultiCommitOperationState, OperationDescription, OperationDetail, OperationPopup,
    OperationStep, Popup, Tip, resolved_files,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OperationEvent {
    ConflictsFound,
    ConflictsCleared,
    ShowBanner(Banner),
    CloseOperationPopup,
}

#[derive(Default)]
pub(super) struct OperationSlot {
    pub(super) state: Option<MultiCommitOperationState>,
    pub(super) conflict: Option<ConflictState>,
    pub(super) task: Option<Task<()>>,
    pub(super) progress: Option<MultiCommitOperationProgress>,
}

pub(super) fn conflicts_description(state: &MultiCommitOperationState) -> OperationDescription {
    let prefix = match state.kind() {
        MultiCommitOperationKind::Merge => "merge into",
        MultiCommitOperationKind::Rebase => "rebasing",
        MultiCommitOperationKind::CherryPick => "cherry-picking onto",
        MultiCommitOperationKind::Squash => "squashing commits on",
        MultiCommitOperationKind::Reorder => "reordering commits on",
    };
    OperationDescription {
        operation: state.kind(),
        prefix,
        branch: state
            .target_branch
            .as_ref()
            .map(|branch| branch.name.as_str().to_owned()),
    }
}

impl RepositoryState {
    pub const fn multi_commit_operation(&self) -> Option<&MultiCommitOperationState> {
        self.operation.state.as_ref()
    }

    pub const fn conflict_state(&self) -> Option<&ConflictState> {
        self.operation.conflict.as_ref()
    }

    pub(super) fn valid_branch(&self) -> Option<&Branch> {
        match &self.tip {
            Tip::Valid(branch) => Some(branch),
            Tip::Unknown | Tip::Unborn { .. } | Tip::Detached { .. } => None,
        }
    }

    pub(super) fn emit_operation(event: OperationEvent, cx: &mut Context<'_, Self>) {
        cx.emit(RepositoryEvent::Operation(event));
    }

    pub(super) fn show_operation_popup(cx: &mut Context<'_, Self>) {
        let popup = Popup::Operation(Box::new(OperationPopup::MultiCommitOperation));
        cx.emit(RepositoryEvent::ShowPopup(Box::new(popup)));
    }

    pub fn initialize_operation(
        &mut self,
        detail: OperationDetail,
        target_branch: Option<Branch>,
        cx: &mut Context<'_, Self>,
    ) {
        let original_tip = target_branch.as_ref().map(|branch| branch.tip.clone());
        self.operation.progress = None;
        self.operation.state = Some(MultiCommitOperationState::new(
            detail,
            target_branch,
            original_tip,
        ));
        cx.notify();
    }

    pub fn set_operation_step(&mut self, step: OperationStep, cx: &mut Context<'_, Self>) {
        if let Some(state) = &mut self.operation.state {
            state.step = step;
            cx.notify();
        }
    }

    pub fn end_operation(&mut self, cx: &mut Context<'_, Self>) {
        self.operation.task = None;
        self.operation.progress = None;
        if self.operation.state.take().is_some() {
            cx.notify();
        }
    }

    pub fn end_operation_flow(&mut self, cx: &mut Context<'_, Self>) {
        Self::emit_operation(OperationEvent::CloseOperationPopup, cx);
        self.end_operation(cx);
    }

    pub fn set_manual_resolution(
        &mut self,
        path: &str,
        resolution: Option<ManualConflictResolution>,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(conflict) = &mut self.operation.conflict else {
            return;
        };
        match resolution {
            Some(resolution) => conflict
                .manual_resolutions
                .insert(path.to_owned(), resolution),
            None => conflict.manual_resolutions.remove(path),
        };
        cx.notify();
    }

    pub fn resolved_file_count(&self) -> usize {
        self.operation.conflict.as_ref().map_or(0, |conflict| {
            resolved_files(
                self.changes.working_directory().files(),
                &conflict.manual_resolutions,
            )
            .len()
        })
    }

    pub fn mark_conflicts_resolved(&mut self, cx: &mut Context<'_, Self>) {
        if let Some(state) = &mut self.operation.state {
            state.resolution_history = ConflictResolutionHistory::Resolved;
            cx.notify();
        }
    }

    pub fn hide_conflicts(&mut self, cx: &mut Context<'_, Self>) {
        let Some(state) = &mut self.operation.state else {
            return;
        };
        let OperationStep::ShowConflicts(step) = &state.step else {
            self.end_operation_flow(cx);
            return;
        };
        state.step = OperationStep::HideConflicts(step.clone());
        let banner = Banner::ConflictsFound(conflicts_description(state));
        Self::emit_operation(OperationEvent::CloseOperationPopup, cx);
        Self::emit_operation(OperationEvent::ShowBanner(banner), cx);
        cx.notify();
    }

    pub fn reopen_conflicts(&mut self, cx: &mut Context<'_, Self>) {
        let Some(state) = &mut self.operation.state else {
            return;
        };
        let Some(step) = state.step.conflicts().cloned() else {
            return;
        };
        state.step = OperationStep::ShowConflicts(step);
        Self::show_operation_popup(cx);
        cx.notify();
    }

    pub fn request_abort(&mut self, cx: &mut Context<'_, Self>) {
        let Some(state) = &mut self.operation.state else {
            return;
        };
        let OperationStep::ShowConflicts(step) = &state.step else {
            self.end_operation_flow(cx);
            return;
        };
        let has_resolved = state.has_user_resolved_conflicts();
        let step = step.clone();
        if has_resolved || self.resolved_file_count() > 0 {
            self.set_operation_step(OperationStep::ConfirmAbort(step), cx);
            return;
        }
        self.abort_operation(cx);
    }

    pub fn return_to_conflicts(&mut self, cx: &mut Context<'_, Self>) {
        let step = self
            .operation
            .state
            .as_ref()
            .and_then(|state| state.step.conflicts().cloned());
        match step {
            Some(step) => self.set_operation_step(OperationStep::ShowConflicts(step), cx),
            None => self.end_operation_flow(cx),
        }
    }

    pub fn abort_operation(&mut self, cx: &mut Context<'_, Self>) {
        let Some(detail) = self
            .operation
            .state
            .as_ref()
            .map(|state| state.detail.clone())
        else {
            return;
        };
        self.end_operation_flow(cx);
        match detail {
            OperationDetail::Merge { method, .. } => self.abort_merge_with(method, cx),
            OperationDetail::CherryPick { source_branch, .. } => {
                self.abort_cherry_pick_operation(source_branch, cx);
            }
            OperationDetail::Rebase { .. } => self.abort_rebase_with(cx),
            OperationDetail::Squash { .. } | OperationDetail::Reorder { .. } => {
                log::error!("Aborting a {} is not supported yet", detail.kind().label());
            }
        }
    }

    pub fn continue_operation(&mut self, cx: &mut Context<'_, Self>) {
        let Some(state) = self.operation.state.as_ref() else {
            return;
        };
        let their_branch = state
            .step
            .conflicts()
            .and_then(|step| step.their_branch.clone());
        match state.detail.clone() {
            OperationDetail::Merge { method, .. } => {
                self.finish_conflicted_merge(method, their_branch, cx);
            }
            OperationDetail::CherryPick { .. } => self.continue_cherry_pick_operation(cx),
            OperationDetail::Rebase { .. } => self.continue_rebase_operation(cx),
            detail @ (OperationDetail::Squash { .. } | OperationDetail::Reorder { .. }) => {
                log::error!(
                    "Continuing a {} is not supported yet",
                    detail.kind().label()
                );
                self.end_operation_flow(cx);
            }
        }
    }

    pub(super) fn update_conflicts(
        &mut self,
        status: Option<&StatusResult>,
        cx: &mut Context<'_, Self>,
    ) {
        let resolutions = self
            .operation
            .conflict
            .take()
            .map_or_else(ManualResolutions::new, |conflict| {
                conflict.manual_resolutions
            });
        self.operation.conflict =
            status.and_then(|status| ConflictState::from_status(status, resolutions));
        let Some(status) = status.filter(|_| self.operation.conflict.is_some()) else {
            Self::emit_operation(OperationEvent::ConflictsCleared, cx);
            return;
        };
        if self.operation.state.is_none() {
            self.initialize_operation_from_conflicts(status, cx);
        }
        Self::emit_operation(OperationEvent::ConflictsFound, cx);
    }

    pub fn show_conflicts(&mut self, cx: &mut Context<'_, Self>) {
        let Some(state) = &self.operation.state else {
            return;
        };
        let Some(conflict) = &self.operation.conflict else {
            return;
        };
        let step = conflicts_step(state, conflict);
        let needs_lookup = step.their_branch.is_none() && self.is_lookup_needed(state);
        self.set_operation_step(OperationStep::ShowConflicts(step), cx);
        Self::show_operation_popup(cx);
        if needs_lookup {
            self.look_up_merge_head_branch(cx);
        }
    }

    pub(super) fn conflict_resolutions(&self) -> ManualResolutions {
        self.operation
            .conflict
            .as_ref()
            .map_or_else(ManualResolutions::new, |conflict| {
                conflict.manual_resolutions.clone()
            })
    }

    pub(super) fn set_their_branch(&mut self, their_branch: String, cx: &mut Context<'_, Self>) {
        let Some(state) = &mut self.operation.state else {
            return;
        };
        if let OperationStep::ShowConflicts(step) | OperationStep::HideConflicts(step) =
            &mut state.step
        {
            step.their_branch = Some(their_branch);
            cx.notify();
        }
    }
}
