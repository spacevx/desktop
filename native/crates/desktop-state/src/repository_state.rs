mod automatic_push;
mod branches;
mod changes;
mod cherry_pick;
mod co_authors;
mod commit_options;
mod commits;
mod compare;
mod conflicts;
mod credentials;
mod diff_options;
mod discard;
mod filter;
mod force_push;
mod history;
mod hooks;
mod merge;
mod network;
mod operation;
mod operation_progress;
mod rebase;
mod rebase_conflicts;
mod recent_branches;
mod rewrite;
mod rewrite_flow;
mod stash;
mod syntax;
mod worktrees;

use std::time::SystemTime;

use desktop_git::GitError;
use desktop_models::{
    AheadBehind, Branch, CheckoutProgress, CommitIdentity, ProgressStep, Remote, Repository,
};
use gpui_kit::{AppContext, Context, EventEmitter, Task};

pub use self::{
    discard::SelectionConfirmation,
    operation::OperationEvent,
    rebase::ForcePushWarning,
    stash::{OverwriteConfirmation, StashOperation},
};

use crate::{
    ChangesState, ErrorNotice, NetworkOperation, PartialSelections, Popup, RepositorySnapshot,
    Services, Tip, load_snapshot,
};
use crate::{CommitOptions, FileListFilter};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RepositoryEvent {
    Error(ErrorNotice),
    Committed,
    ShowPopup(Box<Popup>),
    Operation(OperationEvent),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PendingFocus {
    CommitMessage,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum RepositorySection {
    #[default]
    Changes,
    History,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CommitMessage {
    pub summary: String,
    pub description: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct NetworkActivity {
    pub operation: NetworkOperation,
    pub remote: Remote,
    pub progress: Option<ProgressStep>,
}

pub struct RepositoryState {
    repository: Repository,
    services: Services,
    is_missing: bool,
    has_loaded: bool,
    tip: Tip,
    branches: Vec<Branch>,
    default_branch: Option<Branch>,
    recent_branches: Vec<Branch>,
    remotes: Vec<Remote>,
    current_remote: Option<Remote>,
    ahead_behind: Option<AheadBehind>,
    last_fetched: Option<SystemTime>,
    commit_author: Option<CommitIdentity>,
    changes: ChangesState,
    file_list_filter: FileListFilter,
    commit_message: CommitMessage,
    selected_section: RepositorySection,
    pending_focus: Option<PendingFocus>,
    is_committing: bool,
    network_activity: Option<NetworkActivity>,
    checkout_progress: Option<CheckoutProgress>,
    refresh_task: Option<Task<()>>,
    diff_task: Option<Task<()>>,
    syntax_task: Option<Task<()>>,
    history: history::HistoryWork,
    stash: stash::StashSlot,
    commits: commits::CommitWork,
    hooks: hooks::HookSlot,
    worktrees: worktrees::WorktreeSlot,
    operation: operation::OperationSlot,
    compare: compare::CompareSlot,
    force_push: force_push::ForcePushSlot,
    co_authors: co_authors::CoAuthorSlot,
    commit_options: CommitOptions,
}

impl EventEmitter<RepositoryEvent> for RepositoryState {}

impl RepositoryState {
    pub fn new(repository: Repository, services: Services) -> Self {
        let commit_options = commit_options::stored_commit_options(&repository, &services);
        Self {
            repository,
            services,
            is_missing: false,
            has_loaded: false,
            tip: Tip::Unknown,
            branches: Vec::new(),
            default_branch: None,
            recent_branches: Vec::new(),
            remotes: Vec::new(),
            current_remote: None,
            ahead_behind: None,
            last_fetched: None,
            commit_author: None,
            changes: ChangesState::default(),
            file_list_filter: FileListFilter::default(),
            commit_message: CommitMessage::default(),
            selected_section: RepositorySection::default(),
            pending_focus: None,
            is_committing: false,
            network_activity: None,
            checkout_progress: None,
            refresh_task: None,
            diff_task: None,
            syntax_task: None,
            history: history::HistoryWork::default(),
            stash: stash::StashSlot::default(),
            commits: commits::CommitWork::default(),
            hooks: hooks::HookSlot::default(),
            worktrees: worktrees::WorktreeSlot::default(),
            operation: operation::OperationSlot::default(),
            compare: compare::CompareSlot::default(),
            force_push: force_push::ForcePushSlot::default(),
            co_authors: co_authors::CoAuthorSlot::default(),
            commit_options,
        }
    }

    pub const fn repository(&self) -> &Repository {
        &self.repository
    }

    pub const fn is_missing(&self) -> bool {
        self.is_missing
    }

    pub const fn has_loaded(&self) -> bool {
        self.has_loaded
    }

    pub const fn tip(&self) -> &Tip {
        &self.tip
    }

    pub fn branches(&self) -> &[Branch] {
        &self.branches
    }

    pub const fn default_branch(&self) -> Option<&Branch> {
        self.default_branch.as_ref()
    }

    pub fn remotes(&self) -> &[Remote] {
        &self.remotes
    }

    pub const fn current_remote(&self) -> Option<&Remote> {
        self.current_remote.as_ref()
    }

    pub const fn ahead_behind(&self) -> Option<AheadBehind> {
        self.ahead_behind
    }

    pub const fn last_fetched(&self) -> Option<SystemTime> {
        self.last_fetched
    }

    pub const fn commit_author(&self) -> Option<&CommitIdentity> {
        self.commit_author.as_ref()
    }

    pub const fn changes(&self) -> &ChangesState {
        &self.changes
    }

    pub const fn commit_message(&self) -> &CommitMessage {
        &self.commit_message
    }

    pub const fn selected_section(&self) -> RepositorySection {
        self.selected_section
    }

    pub const fn is_committing(&self) -> bool {
        self.is_committing
    }

    pub const fn network_activity(&self) -> Option<&NetworkActivity> {
        self.network_activity.as_ref()
    }

    pub const fn checkout_progress(&self) -> Option<&CheckoutProgress> {
        self.checkout_progress.as_ref()
    }

    pub fn select_section(&mut self, section: RepositorySection, cx: &mut Context<'_, Self>) {
        if self.selected_section != section {
            self.selected_section = section;
            self.compare.hide_branch_list();
            cx.notify();
        }
    }

    pub fn focus_commit_message(&mut self, cx: &mut Context<'_, Self>) {
        self.selected_section = RepositorySection::Changes;
        self.pending_focus = Some(PendingFocus::CommitMessage);
        cx.notify();
    }

    pub const fn take_commit_message_focus_request(&mut self) -> bool {
        matches!(self.pending_focus.take(), Some(PendingFocus::CommitMessage))
    }

    pub fn refresh(&mut self, cx: &mut Context<'_, Self>) {
        self.refresh_with(PartialSelections::Keep, cx);
    }

    fn refresh_with(&mut self, partial_selections: PartialSelections, cx: &mut Context<'_, Self>) {
        let git = self.services.git.clone();
        let repository = self.repository.clone();
        let load = cx.background_spawn(async move { load_snapshot(&git, &repository).await });
        self.refresh_task = Some(cx.spawn(async move |this, cx| {
            let result = load.await;
            this.update(cx, |this, cx| {
                this.finish_refresh(result, partial_selections, cx);
            })
            .ok();
        }));
    }

    fn finish_refresh(
        &mut self,
        result: Result<RepositorySnapshot, GitError>,
        partial_selections: PartialSelections,
        cx: &mut Context<'_, Self>,
    ) {
        match result {
            Ok(snapshot) => {
                let status = snapshot.status.clone();
                self.apply_snapshot(snapshot, partial_selections);
                self.update_conflicts(status.as_ref(), cx);
                self.load_selected_diff(cx);
                self.refresh_comparison(cx);
                self.refresh_history(cx);
                self.load_stash(cx);
                self.refresh_worktrees(cx);
            }
            Err(error) => Self::report(error, cx),
        }
        cx.notify();
    }

    fn apply_snapshot(
        &mut self,
        snapshot: RepositorySnapshot,
        partial_selections: PartialSelections,
    ) {
        self.has_loaded = true;
        self.is_missing = snapshot.status.is_none();
        self.ahead_behind = snapshot
            .status
            .as_ref()
            .and_then(|status| status.branch_ahead_behind);
        if let Some(status) = &snapshot.status {
            self.changes
                .update_from_status(&status.working_directory, partial_selections);
        }
        self.tip = snapshot.tip;
        self.branches = snapshot.branches;
        self.default_branch = snapshot.default_branch;
        self.recent_branches = snapshot.recent_branches;
        self.remotes = snapshot.remotes;
        self.current_remote = snapshot.current_remote;
        self.last_fetched = snapshot.last_fetched;
        self.commit_author = snapshot.commit_author;
    }

    fn report(error: impl Into<ErrorNotice>, cx: &mut Context<'_, Self>) {
        cx.emit(RepositoryEvent::Error(error.into()));
    }
}
