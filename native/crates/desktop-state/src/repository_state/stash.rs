use desktop_git::{
    GitError, StashEntry, drop_desktop_stash_entry, get_stashed_files, pop_stash_entry,
};
use desktop_models::{Branch, CommittedFileChange, Diff};
use gpui_kit::{AppContext, Context, Task};

use super::{RepositoryEvent, RepositorySection, RepositoryState};
use crate::{
    CheckoutContext, CheckoutDecision, Popup, Settings, StashFileRequest, StashState,
    StrategicCheckout, Tip, UncommittedChangesStrategy, can_stash_all_changes, checkout_decision,
    load_branch_stash, load_stashed_file_diff, stash_and_drop_previous_entry, untracked_files,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StashOperation {
    Stashing,
    Restoring,
    Discarding,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverwriteConfirmation {
    AskFirst,
    Confirmed,
}

#[derive(Default)]
pub(super) struct StashSlot {
    state: StashState,
    operation: Option<StashOperation>,
    load_task: Option<Task<()>>,
    files_task: Option<Task<()>>,
    diff_task: Option<Task<()>>,
}

pub(super) fn completion(
    cx: &Context<'_, RepositoryState>,
) -> (async_channel::Sender<()>, Task<()>) {
    let (sender, receiver) = async_channel::bounded(1);
    let task = cx.background_spawn(async move {
        receiver.recv().await.ok();
    });
    (sender, task)
}

impl RepositoryState {
    pub const fn stash(&self) -> &StashState {
        &self.stash.state
    }

    pub const fn stash_operation(&self) -> Option<StashOperation> {
        self.stash.operation
    }

    pub(super) fn load_stash(&mut self, cx: &mut Context<'_, Self>) {
        let git = self.services.git.clone();
        let repository = self.repository.clone();
        let tip = self.tip.clone();
        let load =
            cx.background_spawn(async move { load_branch_stash(&git, &repository, &tip).await });
        self.stash.load_task = Some(cx.spawn(async move |this, cx| {
            let result = load.await;
            this.update(cx, |this, cx| this.finish_stash_load(result, cx))
                .ok();
        }));
    }

    fn finish_stash_load(
        &mut self,
        result: Result<Option<StashEntry>, GitError>,
        cx: &mut Context<'_, Self>,
    ) {
        match result {
            Ok(entry) => {
                let was_shown = self.stash.state.is_shown();
                if let Some(stash_sha) = self.stash.state.replace_entry(entry) {
                    self.load_stashed_files(stash_sha, cx);
                }
                if was_shown && !self.stash.state.is_shown() {
                    self.load_selected_diff(cx);
                }
            }
            Err(error) => Self::report(error, cx),
        }
        cx.notify();
    }

    fn load_stashed_files(&mut self, stash_sha: String, cx: &mut Context<'_, Self>) {
        let git = self.services.git.clone();
        let repository = self.repository.clone();
        let load = cx.background_spawn(async move {
            let files = get_stashed_files(&git, &repository, &stash_sha).await;
            (stash_sha, files)
        });
        self.stash.files_task = Some(cx.spawn(async move |this, cx| {
            let (stash_sha, result) = load.await;
            this.update(cx, |this, cx| match result {
                Ok(files) => {
                    if this.stash.state.apply_files(&stash_sha, files) {
                        this.load_stashed_diff(cx);
                    }
                    cx.notify();
                }
                Err(error) => Self::report(error, cx),
            })
            .ok();
        }));
    }

    fn load_stashed_diff(&mut self, cx: &mut Context<'_, Self>) {
        let Some(file) = self.stash.state.selected_file().cloned() else {
            self.stash.diff_task = None;
            return;
        };
        let git = self.services.git.clone();
        let repository = self.repository.clone();
        let load = cx.background_spawn(async move {
            let diff = load_stashed_file_diff(&git, &repository, &file).await;
            (file, diff)
        });
        self.stash.diff_task = Some(cx.spawn(async move |this, cx| {
            let (file, result): (CommittedFileChange, Result<Diff, GitError>) = load.await;
            this.update(cx, |this, cx| match result {
                Ok(diff) => {
                    if this.stash.state.apply_diff(&file.id(), diff) {
                        cx.notify();
                    }
                }
                Err(error) => Self::report(error, cx),
            })
            .ok();
        }));
    }

    fn show_stash_file(&mut self, request: StashFileRequest<'_>, cx: &mut Context<'_, Self>) {
        self.selected_section = RepositorySection::Changes;
        self.stash.state.show(request);
        self.load_stashed_diff(cx);
        cx.notify();
    }

    pub fn show_stash(&mut self, cx: &mut Context<'_, Self>) {
        self.show_stash_file(StashFileRequest::KeepCurrent, cx);
    }

    pub fn select_stashed_file(&mut self, file_id: &str, cx: &mut Context<'_, Self>) {
        self.show_stash_file(StashFileRequest::File(file_id), cx);
    }

    pub fn hide_stash(&mut self, cx: &mut Context<'_, Self>) {
        if self.stash.state.hide() {
            self.load_selected_diff(cx);
            cx.notify();
        }
    }

    pub fn toggle_stash(&mut self, cx: &mut Context<'_, Self>) {
        if self.stash.state.is_shown() {
            self.hide_stash(cx);
        } else if self.stash.state.entry().is_some() {
            self.show_stash(cx);
        }
    }

    pub(super) fn hide_stash_view(&mut self) -> bool {
        self.stash.diff_task = None;
        self.stash.state.hide()
    }

    fn current_branch(&self) -> Option<&Branch> {
        match &self.tip {
            Tip::Valid(branch) => Some(branch),
            Tip::Unknown | Tip::Unborn { .. } | Tip::Detached { .. } => None,
        }
    }

    pub fn can_stash_all_changes(&self) -> bool {
        can_stash_all_changes(&self.tip, self.changes.working_directory().files())
    }

    pub fn stash_all_changes(
        &mut self,
        confirmation: OverwriteConfirmation,
        cx: &mut Context<'_, Self>,
    ) -> Task<()> {
        let (done, task) = completion(cx);
        let branch = self.current_branch().cloned();
        let Some(branch) = branch.filter(|_| self.can_stash_all_changes()) else {
            return task;
        };
        if confirmation == OverwriteConfirmation::AskFirst && self.stash.state.entry().is_some() {
            let popup = Popup::ConfirmOverwriteStash { branch: None };
            cx.emit(RepositoryEvent::ShowPopup(Box::new(popup)));
            return task;
        }
        let untracked = untracked_files(self.changes.working_directory().files());
        let git = self.services.git.clone();
        let repository = self.repository.clone();
        let work = cx.background_spawn(async move {
            let name = branch.name.as_str();
            stash_and_drop_previous_entry(&git, &repository, name, &untracked).await
        });
        self.run_stash_operation(StashOperation::Stashing, work, done, cx);
        task
    }

    fn run_stash_operation<T: 'static>(
        &mut self,
        operation: StashOperation,
        work: Task<Result<T, GitError>>,
        done: async_channel::Sender<()>,
        cx: &mut Context<'_, Self>,
    ) {
        self.stash.operation = Some(operation);
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |this, cx| {
                this.stash.operation = None;
                if let Err(error) = result {
                    Self::report(error, cx);
                }
                this.refresh(cx);
                cx.notify();
            })
            .ok();
            done.try_send(()).ok();
        })
        .detach();
    }

    pub fn restore_stash(&mut self, cx: &mut Context<'_, Self>) -> Task<()> {
        let (done, task) = completion(cx);
        let Some(entry) = self.stash.state.entry().cloned() else {
            return task;
        };
        let git = self.services.git.clone();
        let repository = self.repository.clone();
        let work = cx.background_spawn(async move {
            pop_stash_entry(&git, &repository, &entry.stash_sha).await
        });
        self.run_stash_operation(StashOperation::Restoring, work, done, cx);
        task
    }

    pub fn discard_stash(&mut self, entry: &StashEntry, cx: &mut Context<'_, Self>) -> Task<()> {
        let (done, task) = completion(cx);
        let git = self.services.git.clone();
        let repository = self.repository.clone();
        let stash_sha = entry.stash_sha.clone();
        let work = cx.background_spawn(async move {
            drop_desktop_stash_entry(&git, &repository, &stash_sha).await
        });
        self.run_stash_operation(StashOperation::Discarding, work, done, cx);
        task
    }

    pub fn checkout_branch(&mut self, branch: Branch, cx: &mut Context<'_, Self>) {
        self.checkout_branch_with(branch, None, cx);
    }

    pub fn checkout_branch_with(
        &mut self,
        branch: Branch,
        explicit: Option<UncommittedChangesStrategy>,
        cx: &mut Context<'_, Self>,
    ) {
        if self.redirect_checkout_to_worktree(&branch, explicit, cx) {
            return;
        }
        let files = self.changes.working_directory().files();
        let context = CheckoutContext {
            tip: &self.tip,
            has_changes: !files.is_empty(),
            has_stash: self.stash.state.entry().is_some(),
            explicit,
            default: Settings::current(cx).prompts.uncommitted_changes,
        };
        let strategy = match checkout_decision(&branch, context) {
            CheckoutDecision::AlreadyCheckedOut => return,
            CheckoutDecision::ConfirmOverwriteStash => {
                let branch = Some(Box::new(branch));
                let popup = Popup::ConfirmOverwriteStash { branch };
                cx.emit(RepositoryEvent::ShowPopup(Box::new(popup)));
                return;
            }
            CheckoutDecision::AskWhatToDoWithChanges => {
                let popup = Popup::StashAndSwitchBranch {
                    branch: Box::new(branch),
                };
                cx.emit(RepositoryEvent::ShowPopup(Box::new(popup)));
                return;
            }
            CheckoutDecision::Checkout(strategy) => strategy,
        };
        let checkout = StrategicCheckout {
            untracked: untracked_files(files),
            has_changes: !files.is_empty(),
            tip: self.tip.clone(),
            remote: self.current_remote.clone(),
            branch,
            strategy,
        };
        self.start_checkout(checkout, cx);
    }

    pub(super) fn finish_checkout(&mut self, cx: &mut Context<'_, Self>) {
        if self.hide_stash_view() {
            cx.notify();
        }
    }
}
