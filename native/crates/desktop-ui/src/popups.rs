use desktop_state::{AppState, BranchPopup, OperationPopup, Popup};
use gpui_kit::{
    AnyElement, App, AppContext, Context, Entity, FocusHandle, IntoElement, ParentElement, Render,
    Subscription, Window, div,
};

use crate::co_authors::UnknownCoAuthorsDialog;
use crate::dialogs::CredentialPopupView;
use crate::dialogs::{
    AddExistingRepositoryDialog, AppErrorDialog, BranchDialogs, CloneRepositoryDialog,
    CommitOperationDialog, ConfirmCommitFilteredChangesDialog, CreateRepositoryDialog, HooksPopup,
    IntegrationPopupView, PopupDialog, RemoveRepositoryDialog, StashPopup, WorktreePopupView,
};
use crate::multi_commit_operation::OperationPopupView;
use crate::preferences::PreferencesDialog;
use crate::sign_in::SignInDialog;

enum PopupView {
    Add(Entity<AddExistingRepositoryDialog>),
    Create(Entity<CreateRepositoryDialog>),
    Clone(Entity<CloneRepositoryDialog>),
    Remove(Entity<RemoveRepositoryDialog>),
    Error(Entity<AppErrorDialog>),
    CommitFiltered(Entity<ConfirmCommitFilteredChangesDialog>),
    Stash(StashPopup),
    Commit(Entity<CommitOperationDialog>),
    Hooks(HooksPopup),
    Worktree(WorktreePopupView),
    Branches(BranchDialogs),
    Operation(OperationPopupView),
    UnknownCoAuthors(Entity<UnknownCoAuthorsDialog>),
    Integration(IntegrationPopupView),
    Credentials(CredentialPopupView),
    SignIn(Entity<SignInDialog>),
    Preferences(Entity<PreferencesDialog>),
}

pub(crate) fn focus_default<T: PopupDialog>(view: &Entity<T>, window: &mut Window, cx: &mut App) {
    view.update(cx, |dialog, cx| dialog.focus_default(window, cx));
}

pub(crate) fn mark_closed<T: PopupDialog>(view: &Entity<T>, cx: &mut App) {
    view.update(cx, |dialog, cx| {
        dialog.shell_mut().mark_closed();
        cx.notify();
    });
}

impl PopupView {
    fn branches(
        shown: Popup,
        branches: &BranchPopup,
        window: &mut Window,
        cx: &mut Context<'_, PopupLayer>,
    ) -> Self {
        Self::Branches(BranchDialogs::new(shown, branches.clone(), window, cx))
    }

    fn operation(
        shown: Popup,
        operation: &OperationPopup,
        window: &mut Window,
        cx: &mut Context<'_, PopupLayer>,
    ) -> Self {
        Self::Operation(OperationPopupView::new(
            shown,
            operation.clone(),
            window,
            cx,
        ))
    }

    fn new(popup: &Popup, window: &mut Window, cx: &mut Context<'_, PopupLayer>) -> Self {
        let shown = popup.clone();
        match popup {
            Popup::AddExistingRepository { path } => Self::Add(
                cx.new(|cx| AddExistingRepositoryDialog::new(shown, path.as_deref(), window, cx)),
            ),
            Popup::CreateRepository { path } => Self::Create(
                cx.new(|cx| CreateRepositoryDialog::new(shown, path.as_deref(), window, cx)),
            ),
            Popup::CloneRepository { url } => Self::Clone(
                cx.new(|cx| CloneRepositoryDialog::new(shown, url.as_deref(), window, cx)),
            ),
            Popup::RemoveRepository { repository } => Self::Remove(
                cx.new(|cx| RemoveRepositoryDialog::new(shown, repository.as_ref().clone(), cx)),
            ),
            Popup::Error(notice) => {
                Self::Error(cx.new(|cx| AppErrorDialog::new(shown, notice.message.clone(), cx)))
            }
            Popup::ConfirmCommitFilteredChanges => Self::CommitFiltered(
                cx.new(|cx| ConfirmCommitFilteredChangesDialog::new(shown, cx)),
            ),
            Popup::ConfirmDiscardChanges(_)
            | Popup::ConfirmDiscardSelection(_)
            | Popup::DiscardChangesRetry { .. }
            | Popup::ConfirmDiscardStash { .. }
            | Popup::ConfirmOverwriteStash { .. }
            | Popup::StashAndSwitchBranch { .. } => Self::Stash(StashPopup::new(shown, cx)),
            Popup::Commit(commit) => Self::Commit(
                cx.new(|cx| CommitOperationDialog::new(shown, commit.as_ref().clone(), cx)),
            ),
            Popup::CommitProgress(_) | Popup::HookFailed(_) => {
                Self::Hooks(HooksPopup::new(shown, cx))
            }
            Popup::Worktree(popup) => Self::Worktree(WorktreePopupView::new(popup, window, cx)),
            Popup::Branches(branches) => Self::branches(shown, branches, window, cx),
            Popup::Operation(operation) => Self::operation(shown, operation, window, cx),
            Popup::UnknownCoAuthors(request) => Self::UnknownCoAuthors(
                cx.new(|cx| UnknownCoAuthorsDialog::new(shown, request.as_ref().clone(), cx)),
            ),
            Popup::Integration(popup) => {
                Self::Integration(IntegrationPopupView::new(popup, window, cx))
            }
            Popup::Credentials(popup) => {
                Self::Credentials(CredentialPopupView::new(popup, window, cx))
            }
            Popup::SignIn => Self::SignIn(cx.new(|cx| SignInDialog::new(shown, window, cx))),
            Popup::Preferences(tab) => {
                let tab = *tab;
                Self::Preferences(cx.new(|cx| PreferencesDialog::new(shown, tab, window, cx)))
            }
        }
    }

    fn element(&self) -> AnyElement {
        match self {
            Self::Add(view) => view.clone().into_any_element(),
            Self::Create(view) => view.clone().into_any_element(),
            Self::Clone(view) => view.clone().into_any_element(),
            Self::Remove(view) => view.clone().into_any_element(),
            Self::Error(view) => view.clone().into_any_element(),
            Self::CommitFiltered(view) => view.clone().into_any_element(),
            Self::Stash(view) => view.element(),
            Self::Commit(view) => view.clone().into_any_element(),
            Self::Hooks(view) => view.element(),
            Self::Worktree(view) => view.element(),
            Self::Branches(view) => view.element(),
            Self::Operation(view) => view.element(),
            Self::UnknownCoAuthors(view) => view.clone().into_any_element(),
            Self::Integration(view) => view.element(),
            Self::Credentials(view) => view.element(),
            Self::SignIn(view) => view.clone().into_any_element(),
            Self::Preferences(view) => view.clone().into_any_element(),
        }
    }

    fn focus_default(&self, window: &mut Window, cx: &mut App) {
        match self {
            Self::Add(view) => focus_default(view, window, cx),
            Self::Create(view) => focus_default(view, window, cx),
            Self::Clone(view) => focus_default(view, window, cx),
            Self::Remove(view) => focus_default(view, window, cx),
            Self::Error(view) => focus_default(view, window, cx),
            Self::CommitFiltered(view) => focus_default(view, window, cx),
            Self::Stash(view) => view.focus_default(window, cx),
            Self::Commit(view) => focus_default(view, window, cx),
            Self::Hooks(view) => view.focus_default(window, cx),
            Self::Worktree(view) => view.focus_default(window, cx),
            Self::Branches(view) => view.focus_default(window, cx),
            Self::Operation(view) => view.focus_default(window, cx),
            Self::UnknownCoAuthors(view) => focus_default(view, window, cx),
            Self::Integration(view) => view.focus_default(window, cx),
            Self::Credentials(view) => view.focus_default(window, cx),
            Self::SignIn(view) => focus_default(view, window, cx),
            Self::Preferences(view) => focus_default(view, window, cx),
        }
    }

    fn mark_closed(&self, cx: &mut App) {
        match self {
            Self::Add(view) => mark_closed(view, cx),
            Self::Create(view) => mark_closed(view, cx),
            Self::Clone(view) => mark_closed(view, cx),
            Self::Remove(view) => mark_closed(view, cx),
            Self::Error(view) => mark_closed(view, cx),
            Self::CommitFiltered(view) => mark_closed(view, cx),
            Self::Stash(view) => view.mark_closed(cx),
            Self::Commit(view) => mark_closed(view, cx),
            Self::Hooks(view) => view.mark_closed(cx),
            Self::Worktree(view) => view.mark_closed(cx),
            Self::Branches(view) => view.mark_closed(cx),
            Self::Operation(view) => view.mark_closed(cx),
            Self::UnknownCoAuthors(view) => mark_closed(view, cx),
            Self::Integration(view) => view.mark_closed(cx),
            Self::Credentials(view) => view.mark_closed(cx),
            Self::SignIn(view) => mark_closed(view, cx),
            Self::Preferences(view) => mark_closed(view, cx),
        }
    }
}

struct OpenPopup {
    popup: Popup,
    view: PopupView,
}

pub(crate) struct PopupLayer {
    open: Vec<OpenPopup>,
    closing: Option<PopupView>,
    focus_before_popups: Option<FocusHandle>,
    _subscription: Subscription,
}

impl PopupLayer {
    pub(crate) fn new(window: &mut Window, cx: &mut Context<'_, Self>) -> Self {
        let app_state = AppState::global(cx);
        let subscription = cx.observe_in(&app_state, window, |this, _, window, cx| {
            this.synchronize(window, cx);
        });
        let mut this = Self {
            open: Vec::new(),
            closing: None,
            focus_before_popups: None,
            _subscription: subscription,
        };
        this.synchronize(window, cx);
        this
    }

    fn synchronize(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let popups = AppState::global(cx).read(cx).popups().to_vec();
        let previous_top = self.open.last().map(|open| open.popup.clone());
        if previous_top.as_ref() == popups.last() && self.open.len() == popups.len() {
            return;
        }
        if self.open.is_empty() {
            self.focus_before_popups = window.focused(cx);
        }
        let mut previous = std::mem::take(&mut self.open);
        for popup in &popups {
            let view = match previous.iter().position(|open| &open.popup == popup) {
                Some(index) => previous.swap_remove(index).view,
                None => PopupView::new(popup, window, cx),
            };
            self.open.push(OpenPopup {
                popup: popup.clone(),
                view,
            });
        }
        if previous_top.as_ref() != popups.last() {
            self.top_changed(previous_top.as_ref(), previous, window, cx);
        }
        cx.notify();
    }

    fn top_changed(
        &mut self,
        previous_top: Option<&Popup>,
        closed: Vec<OpenPopup>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.closing = closed
            .into_iter()
            .find(|open| Some(&open.popup) == previous_top)
            .map(|open| open.view);
        if let Some(closing) = &self.closing {
            closing.mark_closed(cx);
        }
        match (self.open.last(), self.focus_before_popups.take()) {
            (Some(top), restored) => {
                self.focus_before_popups = restored;
                top.view.focus_default(window, cx);
            }
            (None, Some(restored)) => restored.focus(window, cx),
            (None, None) => window.blur(cx),
        }
    }
}

impl Render for PopupLayer {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<'_, Self>) -> impl IntoElement {
        div()
            .children(self.closing.as_ref().map(PopupView::element))
            .children(self.open.last().map(|open| open.view.element()))
    }
}

pub(crate) const fn init(_cx: &mut App) {}
