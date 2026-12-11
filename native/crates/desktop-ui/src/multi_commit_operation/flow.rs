use desktop_state::{AppState, OperationStep, Popup, RepositoryState};
use gpui_kit::{
    AnyElement, App, AppContext, Context, Entity, IntoElement, ParentElement, Render, Subscription,
    Window, div,
};

use super::{
    choose_branch::MergeChooseBranchDialog, confirm_abort::ConfirmAbortDialog,
    conflicts_dialog::ConflictsDialog,
};
use crate::popups::{focus_default, mark_closed};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StepKey {
    ChooseBranch,
    Conflicts,
    ConfirmAbort,
    Hidden,
}

impl StepKey {
    const fn of(step: Option<&OperationStep>) -> Self {
        match step {
            Some(OperationStep::ChooseBranch(_)) => Self::ChooseBranch,
            Some(OperationStep::ShowConflicts(_)) => Self::Conflicts,
            Some(OperationStep::ConfirmAbort(_)) => Self::ConfirmAbort,
            Some(OperationStep::ShowProgress | OperationStep::HideConflicts(_)) | None => {
                Self::Hidden
            }
        }
    }
}

enum StepView {
    ChooseBranch(Entity<MergeChooseBranchDialog>),
    Conflicts(Entity<ConflictsDialog>),
    ConfirmAbort(Entity<ConfirmAbortDialog>),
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
        let key = StepKey::of(step.as_ref());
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
            OperationStep::ChooseBranch(choose) => StepView::ChooseBranch(
                cx.new(|cx| MergeChooseBranchDialog::new(popup, repository, *choose, window, cx)),
            ),
            OperationStep::ShowConflicts(_) => {
                StepView::Conflicts(cx.new(|cx| ConflictsDialog::new(popup, repository, cx)))
            }
            OperationStep::ConfirmAbort(_) => {
                StepView::ConfirmAbort(cx.new(|cx| ConfirmAbortDialog::new(popup, repository, cx)))
            }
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
            StepView::Conflicts(view) => focus_default(view, window, cx),
            StepView::ConfirmAbort(view) => focus_default(view, window, cx),
            StepView::Hidden => {}
        }
    }

    pub(crate) fn mark_closed(&self, cx: &mut App) {
        self.leave_step(cx);
        match &self.view {
            StepView::ChooseBranch(view) => mark_closed(view, cx),
            StepView::Conflicts(view) => mark_closed(view, cx),
            StepView::ConfirmAbort(view) => mark_closed(view, cx),
            StepView::Hidden => {}
        }
    }

    fn element(&self) -> AnyElement {
        match &self.view {
            StepView::ChooseBranch(view) => view.clone().into_any_element(),
            StepView::Conflicts(view) => view.clone().into_any_element(),
            StepView::ConfirmAbort(view) => view.clone().into_any_element(),
            StepView::Hidden => div().into_any_element(),
        }
    }
}

impl Render for MultiCommitOperationPopup {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<'_, Self>) -> impl IntoElement {
        div().child(self.element())
    }
}
