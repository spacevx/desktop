use std::{
    collections::{HashMap, HashSet},
    time::SystemTime,
};

use desktop_git::{Git, GitError, get_authors};
use desktop_models::{Branch, CommitSha, Repository};

pub type BranchTipDates = HashMap<CommitSha, SystemTime>;

pub fn unique_tips(branches: &[Branch]) -> Vec<CommitSha> {
    let mut seen = HashSet::new();
    branches
        .iter()
        .filter(|branch| seen.insert(&branch.tip))
        .map(|branch| branch.tip.clone())
        .collect()
}

pub async fn load_branch_tip_dates(
    git: &Git,
    repository: &Repository,
    tips: &[CommitSha],
) -> Result<BranchTipDates, GitError> {
    let authors = get_authors(git, repository, tips).await?;
    Ok(tips
        .iter()
        .cloned()
        .zip(authors.into_iter().map(|author| author.date))
        .collect())
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, SystemTime};

    use desktop_git::get_branches;
    use futures_lite::future::block_on;

    use super::{load_branch_tip_dates, unique_tips};
    use crate::test_support::TestRepository;

    #[test]
    fn dates_every_distinct_branch_tip() {
        let test = TestRepository::empty();
        test.write("README.md", "# Notes\n");
        test.commit_all("Initial commit");
        test.run(&["branch", "same-tip"]);
        test.run(&["switch", "-c", "topic"]);
        test.write("topic.txt", "topic\n");
        test.commit_all("Add the topic");

        let branches = block_on(get_branches(&test.git, &test.repository, &[])).unwrap();
        assert_eq!(branches.len(), 3);
        let tips = unique_tips(&branches);
        assert_eq!(tips.len(), 2);

        let dates = block_on(load_branch_tip_dates(&test.git, &test.repository, &tips)).unwrap();
        assert_eq!(dates.len(), 2);
        let day = Duration::from_hours(24);
        for tip in &tips {
            let age = SystemTime::now().duration_since(dates[tip]).unwrap();
            assert!(age < day);
        }
    }

    #[test]
    fn an_empty_list_needs_no_git_call() {
        let test = TestRepository::empty();
        let dates = block_on(load_branch_tip_dates(&test.git, &test.repository, &[])).unwrap();
        assert!(dates.is_empty());
    }
}
