mod branch_counts;

use std::time::Duration;

use desktop_git::{GitError, MergeMethod};
use desktop_models::{Branch, BranchName, CompareResult};
use gpui_kit::{AppContext, Context, Task};

use super::{RepositorySection, RepositoryState};
use crate::{
    AheadBehindCache, BranchComparison, BranchListVisibility, CompareBranches, CompareForm,
    CompareState, ComparisonMode, MergePreview, OperationDetail, load_comparison,
    load_comparison_merge_status,
};

const MINIMUM_MERGE_STATUS_DELAY: Duration = Duration::from_millis(500);

#[derive(Default)]
pub(super) struct CompareSlot {
    state: CompareState,
    base: Option<BranchName>,
    compare_task: Option<Task<()>>,
    merge_task: Option<Task<()>>,
    counts: AheadBehindCache,
    count_task: Option<Task<()>>,
}

impl CompareSlot {
    pub(super) const fn shows_comparison(&self) -> bool {
        self.compare_task.is_some() || matches!(self.state.form, CompareForm::Branch(_))
    }

    pub(super) fn hide_branch_list(&mut self) {
        self.state.branch_list = BranchListVisibility::Hidden;
        self.counts.discard_pending();
    }

    fn reset(&mut self) {
        self.compare_task = None;
        self.merge_task = None;
        self.base = None;
        self.state.form = CompareForm::History;
        self.state.filter_text.clear();
        self.state.merge_status = None;
        self.hide_branch_list();
    }
}

struct CompareRequest {
    base: Branch,
    branch: Branch,
    mode: ComparisonMode,
}

impl RepositoryState {
    pub const fn compare(&self) -> &CompareState {
        &self.compare.state
    }

    pub fn compare_branches(&self) -> CompareBranches {
        CompareBranches::new(
            self.tip.branch(),
            &self.branches,
            self.default_branch.as_ref(),
        )
        .with_recent(&self.recent_branches, self.tip.branch())
    }

    pub fn set_compare_filter_text(&mut self, text: &str, cx: &mut Context<'_, Self>) {
        if self.compare.state.filter_text != text {
            text.clone_into(&mut self.compare.state.filter_text);
            cx.notify();
        }
    }

    pub fn set_compare_branch_list(
        &mut self,
        visibility: BranchListVisibility,
        cx: &mut Context<'_, Self>,
    ) {
        if self.compare.state.branch_list == visibility {
            return;
        }
        match visibility {
            BranchListVisibility::Shown => self.compare.state.branch_list = visibility,
            BranchListVisibility::Hidden => self.compare.hide_branch_list(),
        }
        cx.notify();
    }

    pub fn show_compare_branch_list(&mut self, cx: &mut Context<'_, Self>) {
        if self.compare.shows_comparison() {
            self.view_history(cx);
        }
        self.select_section(RepositorySection::History, cx);
        self.set_compare_filter_text("", cx);
        self.set_compare_branch_list(BranchListVisibility::Shown, cx);
    }

    pub fn view_history(&mut self, cx: &mut Context<'_, Self>) {
        self.compare.reset();
        self.refresh_history(cx);
        cx.notify();
    }

    pub fn compare_to_branch(
        &mut self,
        branch: Branch,
        mode: ComparisonMode,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(base) = self.tip.branch().cloned() else {
            return;
        };
        let git = self.services.git.clone();
        let repository = self.repository.clone();
        let request = CompareRequest { base, branch, mode };
        let base = request.base.clone();
        let compared = request.branch.clone();
        let load = cx.background_spawn(async move {
            load_comparison(&git, &repository, &base, &compared, mode).await
        });
        self.compare.compare_task = Some(cx.spawn(async move |this, cx| {
            let result = load.await;
            this.update(cx, |this, cx| this.finish_comparison(request, result, cx))
                .ok();
        }));
    }

    fn finish_comparison(
        &mut self,
        request: CompareRequest,
        result: Result<Option<CompareResult>, GitError>,
        cx: &mut Context<'_, Self>,
    ) {
        self.compare.compare_task = None;
        let compared = match result {
            Ok(Some(compared)) => compared,
            Ok(None) => return cx.notify(),
            Err(error) => return Self::report(error, cx),
        };
        let CompareRequest { base, branch, mode } = request;
        let ahead_behind = compared.ahead_behind;
        self.compare.base = Some(base.name.clone());
        branch
            .name
            .as_str()
            .clone_into(&mut self.compare.state.filter_text);
        self.compare.state.form = CompareForm::Branch(BranchComparison {
            branch: branch.clone(),
            mode,
            ahead_behind,
        });
        self.show_compared_commits(compared.commits, cx);
        self.load_merge_status(base, branch, ahead_behind.behind, cx);
    }

    fn load_merge_status(
        &mut self,
        current: Branch,
        branch: Branch,
        behind: u32,
        cx: &mut Context<'_, Self>,
    ) {
        if behind == 0 {
            self.compare.merge_task = None;
            self.compare.state.merge_status = None;
            return cx.notify();
        }
        self.compare.state.merge_status = Some(MergePreview::Loading);
        let git = self.services.git.clone();
        let repository = self.repository.clone();
        let timer = cx.background_executor().timer(MINIMUM_MERGE_STATUS_DELAY);
        let work = cx.background_spawn(async move {
            load_comparison_merge_status(&git, &repository, &current, &branch).await
        });
        self.compare.merge_task = Some(cx.spawn(async move |this, cx| {
            let status = work.await;
            timer.await;
            this.update(cx, |this, cx| {
                this.compare.merge_task = None;
                this.compare.state.merge_status = status.map(|result| MergePreview::Ready {
                    result,
                    commit_count: behind,
                });
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    pub(super) fn refresh_comparison(&mut self, cx: &mut Context<'_, Self>) {
        let CompareForm::Branch(comparison) = &self.compare.state.form else {
            return;
        };
        let mode = comparison.mode;
        let current = self.tip.branch().map(|branch| &branch.name);
        let is_same_base = current.is_some() && current == self.compare.base.as_ref();
        let branch = self
            .branches
            .iter()
            .find(|branch| branch.reference == comparison.branch.reference)
            .filter(|_| is_same_base)
            .cloned();
        match branch {
            Some(branch) => self.compare_to_branch(branch, mode, cx),
            None => self.compare.reset(),
        }
    }

    pub fn merge_compared_branch(&mut self, method: MergeMethod, cx: &mut Context<'_, Self>) {
        let Some(comparison) = self.compare.state.form.comparison() else {
            return;
        };
        let branch = comparison.branch.clone();
        let Some(current) = self.tip.branch().cloned() else {
            return;
        };
        let detail = OperationDetail::Merge {
            method,
            source_branch: Some(branch.clone()),
        };
        self.initialize_operation(detail, Some(current), cx);
        self.merge_branch(branch, method, cx);
        self.view_history(cx);
    }

    pub fn rebase_compared_branch(&mut self, cx: &mut Context<'_, Self>) {
        let Some(comparison) = self.compare.state.form.comparison() else {
            return;
        };
        let branch = comparison.branch.clone();
        self.start_rebase_operation(Some(branch), cx);
        self.view_history(cx);
    }

    pub fn update_from_default_branch(&mut self, cx: &mut Context<'_, Self>) {
        let Some(default_branch) = self.default_branch.clone() else {
            return;
        };
        let Some(current) = self.tip.branch().cloned() else {
            return;
        };
        if current.name == default_branch.name {
            return;
        }
        let method = MergeMethod::MergeCommit;
        let detail = OperationDetail::Merge {
            method,
            source_branch: Some(default_branch.clone()),
        };
        self.initialize_operation(detail, Some(current), cx);
        self.merge_branch(default_branch, method, cx);
    }
}
