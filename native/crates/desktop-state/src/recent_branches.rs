use std::collections::HashMap;

use desktop_git::{Git, get_recent_branches};
use desktop_models::{Branch, BranchKind, BranchName, Repository};

pub const RECENT_BRANCHES_LIMIT: usize = 5;

pub fn select_recent_branches(
    recent_names: &[BranchName],
    all_branches: &[Branch],
    default_branch: Option<&Branch>,
) -> Vec<Branch> {
    let local: HashMap<&BranchName, &Branch> = all_branches
        .iter()
        .filter(|branch| branch.kind == BranchKind::Local)
        .map(|branch| (&branch.name, branch))
        .collect();
    let default_name = default_branch.map(|branch| &branch.name);
    recent_names
        .iter()
        .filter(|name| Some(*name) != default_name)
        .filter_map(|name| local.get(name).copied().cloned())
        .take(RECENT_BRANCHES_LIMIT)
        .collect()
}

pub(crate) async fn load_recent_branches(
    git: &Git,
    repository: &Repository,
    all_branches: &[Branch],
    default_branch: Option<&Branch>,
) -> Vec<Branch> {
    match get_recent_branches(git, repository, RECENT_BRANCHES_LIMIT + 1).await {
        Ok(names) => select_recent_branches(&names, all_branches, default_branch),
        Err(error) => {
            log::warn!("cannot read the recent branches: {error}");
            Vec::new()
        }
    }
}

pub fn without_branch(branches: &[Branch], excluded: Option<&Branch>) -> Vec<Branch> {
    let excluded = excluded.map(|branch| &branch.name);
    branches
        .iter()
        .filter(|branch| Some(&branch.name) != excluded)
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use desktop_models::{Branch, BranchKind, BranchName, CommitSha};

    use super::{RECENT_BRANCHES_LIMIT, select_recent_branches, without_branch};

    fn branch(name: &str, kind: BranchKind) -> Branch {
        let prefix = match kind {
            BranchKind::Local => "refs/heads",
            BranchKind::Remote => "refs/remotes",
        };
        Branch {
            name: BranchName::new(name).unwrap(),
            upstream: None,
            tip: CommitSha::new("0123456789abcdef0123456789abcdef01234567").unwrap(),
            kind,
            reference: format!("{prefix}/{name}"),
        }
    }

    fn names(values: &[&str]) -> Vec<BranchName> {
        values
            .iter()
            .map(|value| BranchName::new(value).unwrap())
            .collect()
    }

    fn shown(branches: &[Branch]) -> Vec<&str> {
        branches.iter().map(|branch| branch.name.as_str()).collect()
    }

    #[test]
    fn keeps_the_reflog_order_and_skips_the_default_and_missing_branches() {
        let all = [
            branch("main", BranchKind::Local),
            branch("feature", BranchKind::Local),
            branch("fix", BranchKind::Local),
        ];
        let recent = names(&["fix", "main", "deleted", "feature"]);
        let selected = select_recent_branches(&recent, &all, Some(&all[0]));
        assert_eq!(shown(&selected), ["fix", "feature"]);
    }

    #[test]
    fn ignores_remote_branches_with_the_same_name() {
        let all = [branch("origin/topic", BranchKind::Remote)];
        let recent = names(&["origin/topic"]);
        assert_eq!(select_recent_branches(&recent, &all, None), Vec::new());
    }

    #[test]
    fn stops_at_the_limit() {
        let all: Vec<Branch> = (0..8)
            .map(|index| branch(&format!("branch-{index}"), BranchKind::Local))
            .collect();
        let recent: Vec<BranchName> = all.iter().map(|branch| branch.name.clone()).collect();
        let selected = select_recent_branches(&recent, &all, None);
        assert_eq!(selected.len(), RECENT_BRANCHES_LIMIT);
        assert_eq!(
            selected.first().map(|branch| branch.name.as_str()),
            Some("branch-0")
        );
    }

    #[test]
    fn removes_one_branch_by_name() {
        let all = [
            branch("main", BranchKind::Local),
            branch("fix", BranchKind::Local),
        ];
        assert_eq!(shown(&without_branch(&all, Some(&all[0]))), ["fix"]);
        assert_eq!(shown(&without_branch(&all, None)), ["main", "fix"]);
    }
}
