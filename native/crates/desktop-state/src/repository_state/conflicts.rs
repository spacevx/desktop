use desktop_git::{MergeMethod, get_branches_pointed_at};
use desktop_models::StatusResult;
use gpui_kit::{AppContext, Context};

use super::RepositoryState;
use crate::{
    ConflictKind, ConflictState, ConflictsStep, MultiCommitOperationState, OperationDetail,
};

const MERGE_HEAD: &str = "MERGE_HEAD";

fn single_branch(branches: Option<Vec<String>>) -> Option<String> {
    let mut branches = branches?.into_iter();
    let first = branches.next()?;
    branches.next().is_none().then_some(first)
}

fn source_branch_name(state: &MultiCommitOperationState) -> Option<String> {
    state
        .detail
        .source_branch()
        .map(|branch| branch.name.as_str().to_owned())
}

pub(super) fn conflicts_step(
    state: &MultiCommitOperationState,
    conflict: &ConflictState,
) -> ConflictsStep {
    match &conflict.kind {
        ConflictKind::Merge { current_branch, .. } => ConflictsStep {
            our_branch: Some(current_branch.clone()),
            their_branch: source_branch_name(state),
        },
        ConflictKind::Rebase { target_branch, .. } => ConflictsStep {
            our_branch: source_branch_name(state),
            their_branch: Some(target_branch.clone()),
        },
        ConflictKind::CherryPick { target_branch_name } => ConflictsStep {
            our_branch: Some(target_branch_name.clone()),
            their_branch: source_branch_name(state),
        },
    }
}

impl RepositoryState {
    pub(super) fn is_lookup_needed(&self, state: &MultiCommitOperationState) -> bool {
        let is_merge = matches!(
            self.operation
                .conflict
                .as_ref()
                .map(|conflict| &conflict.kind),
            Some(ConflictKind::Merge { .. })
        );
        is_merge && state.detail.merge_method() == Some(MergeMethod::MergeCommit)
    }

    pub(super) fn look_up_merge_head_branch(&mut self, cx: &mut Context<'_, Self>) {
        let git = self.services.git.clone();
        let repository = self.repository.clone();
        let lookup = cx.background_spawn(async move {
            get_branches_pointed_at(&git, &repository, MERGE_HEAD).await
        });
        self.operation.task = Some(cx.spawn(async move |this, cx| {
            let branches = lookup.await.ok().flatten();
            let Some(their_branch) = single_branch(branches) else {
                return;
            };
            this.update(cx, |this, cx| this.set_their_branch(their_branch, cx))
                .ok();
        }));
    }

    pub(super) fn initialize_operation_from_conflicts(
        &mut self,
        status: &StatusResult,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(conflict) = &self.operation.conflict else {
            return;
        };
        let target_branch = self.valid_branch().cloned();
        let detail = match &conflict.kind {
            ConflictKind::Merge { .. } => {
                let method = if status.is_squash_message_found {
                    MergeMethod::Squash
                } else {
                    MergeMethod::MergeCommit
                };
                OperationDetail::Merge {
                    method,
                    source_branch: None,
                }
            }
            ConflictKind::CherryPick { .. } => {
                self.initialize_cherry_pick_from_conflicts(cx);
                return;
            }
            ConflictKind::Rebase { .. } => {
                self.initialize_rebase_from_conflicts(cx);
                return;
            }
        };
        self.initialize_operation(detail, target_branch, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::single_branch;

    #[test]
    fn names_the_only_branch_at_merge_head() {
        assert_eq!(
            single_branch(Some(vec!["feature".to_owned()])).as_deref(),
            Some("feature")
        );
        assert_eq!(
            single_branch(Some(vec!["one".to_owned(), "two".to_owned()])),
            None
        );
        assert_eq!(single_branch(Some(Vec::new())), None);
        assert_eq!(single_branch(None), None);
    }
}
