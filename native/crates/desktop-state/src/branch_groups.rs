use std::collections::HashSet;

use desktop_models::Branch;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BranchGroupKind {
    Default,
    Recent,
    Other,
}

impl BranchGroupKind {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Default => "Default branch",
            Self::Recent => "Recent branches",
            Self::Other => "Other branches",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BranchGroup {
    pub kind: BranchGroupKind,
    pub branches: Vec<Branch>,
}

pub fn group_branches(
    default_branch: Option<&Branch>,
    all_branches: &[Branch],
    recent_branches: &[Branch],
) -> Vec<BranchGroup> {
    let mut groups = Vec::new();
    if let Some(default_branch) = default_branch {
        groups.push(BranchGroup {
            kind: BranchGroupKind::Default,
            branches: vec![default_branch.clone()],
        });
    }
    let default_name = default_branch.map(|branch| &branch.name);
    let recent: Vec<Branch> = recent_branches
        .iter()
        .filter(|branch| Some(&branch.name) != default_name)
        .cloned()
        .collect();
    let recent_names: HashSet<_> = recent.iter().map(|branch| branch.name.clone()).collect();
    if !recent.is_empty() {
        groups.push(BranchGroup {
            kind: BranchGroupKind::Recent,
            branches: recent,
        });
    }
    let remaining = all_branches
        .iter()
        .filter(|branch| {
            Some(&branch.name) != default_name
                && !recent_names.contains(&branch.name)
                && !branch.is_desktop_fork_remote_branch()
        })
        .cloned()
        .collect();
    groups.push(BranchGroup {
        kind: BranchGroupKind::Other,
        branches: remaining,
    });
    groups
}

#[cfg(test)]
mod tests {
    use desktop_models::{Branch, BranchKind, BranchName, CommitSha};

    use super::{BranchGroupKind, group_branches};

    const SHA: &str = "0123456789abcdef0123456789abcdef01234567";

    fn branch(name: &str, kind: BranchKind) -> Branch {
        let prefix = match kind {
            BranchKind::Local => "refs/heads",
            BranchKind::Remote => "refs/remotes",
        };
        Branch {
            name: BranchName::new(name).unwrap(),
            upstream: None,
            tip: CommitSha::new(SHA).unwrap(),
            kind,
            reference: format!("{prefix}/{name}"),
        }
    }

    fn names(branches: &[Branch]) -> Vec<&str> {
        branches.iter().map(|branch| branch.name.as_str()).collect()
    }

    #[test]
    fn puts_the_default_branch_first_and_the_rest_in_other() {
        let all = [
            branch("feature/toolbar", BranchKind::Local),
            branch("main", BranchKind::Local),
            branch("origin/release-1.0", BranchKind::Remote),
        ];
        let groups = group_branches(Some(&all[1]), &all, &[]);
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].kind, BranchGroupKind::Default);
        assert_eq!(names(&groups[0].branches), vec!["main"]);
        assert_eq!(groups[1].kind, BranchGroupKind::Other);
        assert_eq!(
            names(&groups[1].branches),
            vec!["feature/toolbar", "origin/release-1.0"]
        );
    }

    #[test]
    fn lists_recent_branches_once_and_without_the_default() {
        let all = [
            branch("main", BranchKind::Local),
            branch("fix", BranchKind::Local),
            branch("topic", BranchKind::Local),
        ];
        let recent = [all[1].clone(), all[0].clone()];
        let groups = group_branches(Some(&all[0]), &all, &recent);
        assert_eq!(groups[1].kind, BranchGroupKind::Recent);
        assert_eq!(names(&groups[1].branches), vec!["fix"]);
        assert_eq!(names(&groups[2].branches), vec!["topic"]);
    }

    #[test]
    fn hides_fork_remote_branches_and_keeps_an_empty_other_group() {
        let all = [
            branch("main", BranchKind::Local),
            branch("github-desktop-contributor/patch", BranchKind::Remote),
        ];
        let groups = group_branches(Some(&all[0]), &all, &[]);
        assert_eq!(groups[1].kind, BranchGroupKind::Other);
        assert_eq!(groups[1].branches, Vec::new());
        let without_default = group_branches(None, &all, &[]);
        assert_eq!(without_default.len(), 1);
        assert_eq!(names(&without_default[0].branches), vec!["main"]);
    }

    #[test]
    fn labels_each_group() {
        assert_eq!(BranchGroupKind::Default.label(), "Default branch");
        assert_eq!(BranchGroupKind::Recent.label(), "Recent branches");
        assert_eq!(BranchGroupKind::Other.label(), "Other branches");
    }
}
