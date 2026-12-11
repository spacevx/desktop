use std::{
    collections::HashMap,
    time::{Duration, SystemTime},
};

use desktop_models::BranchName;

use super::{
    get_branch_checkouts, get_recent_branches, parse_branch_checkouts, parse_recent_branches,
};
use crate::test_support::{TestRepository, block_on, fixture_repository, git};

const HOUR: Duration = Duration::from_hours(1);
const DAY: Duration = Duration::from_hours(24);

fn create_and_checkout(repository: &TestRepository, name: &str) {
    repository.git(&["branch", name]);
    repository.git(&["checkout", name]);
}

fn recent(repository: &TestRepository, limit: usize) -> Vec<String> {
    block_on(get_recent_branches(&git(), &repository.repository, limit))
        .unwrap()
        .iter()
        .map(|name| name.as_str().to_owned())
        .collect()
}

#[test]
fn returns_the_recently_checked_out_branches() {
    let repository = fixture_repository("test-repo");
    create_and_checkout(&repository, "branch-1");
    create_and_checkout(&repository, "branch-2");
    let branches = recent(&repository, 10);
    assert!(branches.contains(&"branch-1".to_owned()));
    assert!(branches.contains(&"branch-2".to_owned()));
}

#[test]
fn works_after_renaming_a_branch() {
    let repository = fixture_repository("test-repo");
    create_and_checkout(&repository, "branch-1");
    create_and_checkout(&repository, "branch-2");
    repository.git(&["branch", "-m", "branch-2", "branch-2-test"]);
    let branches = recent(&repository, 10);
    assert!(!branches.contains(&"branch-2".to_owned()));
    assert!(branches.contains(&"branch-1".to_owned()));
    assert!(branches.contains(&"branch-2-test".to_owned()));
}

#[test]
fn returns_a_limited_number_of_branches() {
    let repository = fixture_repository("test-repo");
    for name in ["branch-1", "branch-2", "branch-3", "branch-4"] {
        create_and_checkout(&repository, name);
    }
    let branches = recent(&repository, 2);
    assert_eq!(branches, ["branch-4", "branch-3"]);
}

#[test]
fn returns_nothing_for_an_unborn_branch() {
    let repository = crate::test_support::empty_repository();
    assert_eq!(recent(&repository, 5), Vec::<String>::new());
}

#[test]
fn parses_checkouts_and_renames_from_the_newest_entry() {
    let output = "\
1111111111111111111111111111111111111111 HEAD@{0}: checkout: moving from topic to main
2222222222222222222222222222222222222222 HEAD@{1}: Branch: renamed refs/heads/draft to refs/heads/topic
3333333333333333333333333333333333333333 HEAD@{2}: checkout: moving from main to draft
4444444444444444444444444444444444444444 HEAD@{3}: commit: Add a file
5555555555555555555555555555555555555555 HEAD@{4}: checkout: moving from main to fix
";
    assert_eq!(parse_recent_branches(output, 10), ["main", "topic", "fix"]);
    assert_eq!(parse_recent_branches(output, 1), ["main"]);
}

#[test]
fn does_not_return_checkouts_made_before_the_date() {
    let repository = fixture_repository("test-repo");
    create_and_checkout(&repository, "branch-1");
    create_and_checkout(&repository, "branch-2");
    let after = SystemTime::now() + DAY;
    let checkouts = block_on(get_branch_checkouts(&git(), &repository.repository, after)).unwrap();
    assert_eq!(checkouts, HashMap::new());
}

#[test]
fn returns_every_branch_checked_out_after_the_date() {
    let repository = fixture_repository("test-repo");
    repository.git(&["branch", "never-checked-out"]);
    create_and_checkout(&repository, "branch-1");
    create_and_checkout(&repository, "branch-2");
    let after = SystemTime::now() - HOUR;
    let checkouts = block_on(get_branch_checkouts(&git(), &repository.repository, after)).unwrap();
    let mut names: Vec<&str> = checkouts.keys().map(BranchName::as_str).collect();
    names.sort_unstable();
    assert_eq!(names, ["branch-1", "branch-2"]);
    assert!(checkouts.values().all(|date| *date >= after));
}

#[test]
fn returns_no_checkouts_on_an_orphan_branch() {
    let repository = fixture_repository("test-repo");
    repository.git(&["checkout", "--orphan", "orphan-branch"]);
    let after = SystemTime::now() - HOUR;
    let checkouts = block_on(get_branch_checkouts(&git(), &repository.repository, after)).unwrap();
    assert_eq!(checkouts, HashMap::new());
}

#[test]
fn keeps_the_newest_checkout_of_each_branch() {
    let output = "\
1111111111111111111111111111111111111111 HEAD@{1700000200} checkout: moving from main to topic
2222222222222222222222222222222222222222 HEAD@{1700000100} checkout: moving from topic to main
3333333333333333333333333333333333333333 HEAD@{1700000000} checkout: moving from main to topic
not a reflog line
";
    let checkouts = parse_branch_checkouts(output);
    assert_eq!(checkouts.len(), 2);
    let topic = checkouts
        .iter()
        .find(|(name, _)| name.as_str() == "topic")
        .map(|(_, date)| *date)
        .unwrap();
    assert_eq!(
        topic,
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_200)
    );
}
