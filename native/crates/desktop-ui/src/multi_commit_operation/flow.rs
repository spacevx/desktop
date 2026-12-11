use desktop_state::{AppState, MultiCommitOperationKind, OperationStep, Popup, RepositoryState};
use gpui_kit::{
    AnyElement, App, AppContext, Context, Entity, IntoElement, ParentElement, Render, Subscription,
    Window, div,
};

use super::{
    cherry_pick::CherryPickChooseBranchDialog, choose_branch::MergeChooseBranchDialog,
    confirm_abort::ConfirmAbortDialog, conflicts_dialog::ConflictsDialog,
    progress_dialog::ProgressDialog, warn_force_push::WarnForcePushDialog,
};
use crate::{
    dialogs::{CreateBranchDialog, CreateBranchPurpose},
    popups::{focus_default, mark_closed},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StepKey {
    ChooseBranch,
    CreateBranch,
    Progress,
    Conflicts,
    ConfirmAbort,
    WarnForcePush,
    Hidden,
}

impl StepKey {
    const fn of(step: Option<&OperationStep>, has_progress: bool) -> Self {
        match step {
            Some(OperationStep::ChooseBranch(_)) => Self::ChooseBranch,
            Some(OperationStep::CreateBranch(_)) => Self::CreateBranch,
            Some(OperationStep::ShowProgress) if has_progress => Self::Progress,
            Some(OperationStep::ShowConflicts(_)) => Self::Conflicts,
            Some(OperationStep::ConfirmAbort(_)) => Self::ConfirmAbort,
            Some(OperationStep::WarnForcePush) => Self::WarnForcePush,
            Some(OperationStep::ShowProgress | OperationStep::HideConflicts(_)) | None => {
                Self::Hidden
            }
        }
    }
}

enum StepView {
    ChooseBranch(Entity<MergeChooseBranchDialog>),
    CherryPickBranch(Entity<CherryPickChooseBranchDialog>),
    CreateBranch(Entity<CreateBranchDialog>),
    Progress(Entity<ProgressDialog>),
    Conflicts(Entity<ConflictsDialog>),
    ConfirmAbort(Entity<ConfirmAbortDialog>),
    WarnForcePush(Entity<WarnForcePushDialog>),
    Hidden,
}

pub(crate) struct MultiCommitOperationPopup {
    popup: Popup,
    repository: Option<Entity<RepositoryState>>,
    key: StepKey,
    view: StepView,
    _subscription: Option<Subscription>,
}

fn step_of(repository: Option<&Entity<RepositoryState>>, cx: &App) -> Option<OperationStep> {
    let state = repository?.read(cx).multi_commit_operation()?;
    Some(state.step.clone())
}

fn has_progress(repository: Option<&Entity<RepositoryState>>, cx: &App) -> bool {
    repository.is_some_and(|repository| repository.read(cx).operation_progress().is_some())
}

fn is_cherry_pick(repository: &Entity<RepositoryState>, cx: &App) -> bool {
    repository
        .read(cx)
        .multi_commit_operation()
        .is_some_and(|state| state.kind() == MultiCommitOperationKind::CherryPick)
}

impl MultiCommitOperationPopup {
    pub(crate) fn new(popup: Popup, window: &mut Window, cx: &mut Context<'_, Self>) -> Self {
        let repository = AppState::global(cx).read(cx).selected_repository().cloned();
        let subscription = repository.as_ref().map(|repository| {
            cx.observe_in(repository, window, |this, _, window, cx| {
                this.synchronize(window, cx);
            })
        });
        let mut this = Self {
            popup,
            repository,
            key: StepKey::Hidden,
            view: StepView::Hidden,
            _subscription: subscription,
        };
        this.synchronize(window, cx);
        this
    }

    fn synchronize(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let step = step_of(self.repository.as_ref(), cx);
        let key = StepKey::of(step.as_ref(), has_progress(self.repository.as_ref(), cx));
        if key == self.key {
            return;
        }
        self.leave_step(cx);
        self.key = key;
        self.view = self.build(step, window, cx);
        self.focus_default(window, cx);
        cx.notify();
    }

    fn build(
        &self,
        step: Option<OperationStep>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> StepView {
        let (Some(repository), Some(step)) = (self.repository.clone(), step) else {
            return StepView::Hidden;
        };
        let popup = self.popup.clone();
        match step {
            OperationStep::ChooseBranch(choose) if is_cherry_pick(&repository, cx) => {
                StepView::CherryPickBranch(cx.new(|cx| {
                    CherryPickChooseBranchDialog::new(popup, repository, *choose, window, cx)
                }))
            }
            OperationStep::ChooseBranch(choose) => StepView::ChooseBranch(
                cx.new(|cx| MergeChooseBranchDialog::new(popup, repository, *choose, window, cx)),
            ),
            OperationStep::CreateBranch(create) => StepView::CreateBranch(cx.new(|cx| {
                CreateBranchDialog::new(popup, &create.initial_name, None, window, cx)
                    .with_purpose(CreateBranchPurpose::CherryPick)
            })),
            OperationStep::ShowProgress if self.key == StepKey::Progress => {
                StepView::Progress(cx.new(|cx| ProgressDialog::new(popup, repository, cx)))
            }
            OperationStep::ShowConflicts(_) => {
                StepView::Conflicts(cx.new(|cx| ConflictsDialog::new(popup, repository, cx)))
            }
            OperationStep::ConfirmAbort(_) => {
                StepView::ConfirmAbort(cx.new(|cx| ConfirmAbortDialog::new(popup, repository, cx)))
            }
            OperationStep::WarnForcePush => StepView::WarnForcePush(
                cx.new(|cx| WarnForcePushDialog::new(popup, repository, cx)),
            ),
            OperationStep::ShowProgress | OperationStep::HideConflicts(_) => StepView::Hidden,
        }
    }

    fn leave_step(&self, cx: &mut App) {
        let (StepView::Conflicts(_), Some(repository)) = (&self.view, &self.repository) else {
            return;
        };
        if repository.read(cx).resolved_file_count() > 0 {
            repository.update(cx, RepositoryState::mark_conflicts_resolved);
        }
    }

    pub(crate) fn focus_default(&self, window: &mut Window, cx: &mut App) {
        match &self.view {
            StepView::ChooseBranch(view) => focus_default(view, window, cx),
            StepView::CherryPickBranch(view) => focus_default(view, window, cx),
            StepView::CreateBranch(view) => focus_default(view, window, cx),
            StepView::Progress(view) => focus_default(view, window, cx),
            StepView::Conflicts(view) => focus_default(view, window, cx),
            StepView::ConfirmAbort(view) => focus_default(view, window, cx),
            StepView::WarnForcePush(view) => focus_default(view, window, cx),
            StepView::Hidden => {}
        }
    }

    pub(crate) fn mark_closed(&self, cx: &mut App) {
        self.leave_step(cx);
        match &self.view {
            StepView::ChooseBranch(view) => mark_closed(view, cx),
            StepView::CherryPickBranch(view) => mark_closed(view, cx),
            StepView::CreateBranch(view) => mark_closed(view, cx),
            StepView::Progress(view) => mark_closed(view, cx),
            StepView::Conflicts(view) => mark_closed(view, cx),
            StepView::ConfirmAbort(view) => mark_closed(view, cx),
            StepView::WarnForcePush(view) => mark_closed(view, cx),
            StepView::Hidden => {}
        }
    }

    fn element(&self) -> AnyElement {
        match &self.view {
            StepView::ChooseBranch(view) => view.clone().into_any_element(),
            StepView::CherryPickBranch(view) => view.clone().into_any_element(),
            StepView::CreateBranch(view) => view.clone().into_any_element(),
            StepView::Progress(view) => view.clone().into_any_element(),
            StepView::Conflicts(view) => view.clone().into_any_element(),
            StepView::ConfirmAbort(view) => view.clone().into_any_element(),
            StepView::WarnForcePush(view) => view.clone().into_any_element(),
            StepView::Hidden => div().into_any_element(),
        }
    }
}

impl Render for MultiCommitOperationPopup {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<'_, Self>) -> impl IntoElement {
        div().child(self.element())
    }
}
