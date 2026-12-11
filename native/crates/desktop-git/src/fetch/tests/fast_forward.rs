use std::fs;

use desktop_models::{CommitSha, TrackingBranch};

use crate::{
    ForEachRefFormat,
    fetch::fast_forward_branches,
    test_support::{TestRepository, block_on, empty_repository, fixture_repository, git},
};

pub(super) fn branches_differing_from_upstream(repository: &TestRepository) -> Vec<TrackingBranch> {
    let format = ForEachRefFormat::new([
        "%(refname)",
        "%(objectname)",
        "%(upstream)",
        "%(symref)",
        "%(HEAD)",
    ]);
    let output = repository.git(&[
        "for-each-ref",
        &format.argument(),
        "refs/heads",
        "refs/remotes",
    ]);
    let stdout = output.stdout_text();
    let references = format.parse("test", &stdout).unwrap();
    let candidates = references
        .iter()
        .filter(|[_, _, _, symbolic_reference, head]| {
            symbolic_reference.is_empty() && *head != "*"
        });
    let sha_of_remote = |upstream: &str| {
        candidates
            .clone()
            .find(|[name, ..]| *name == upstream && !name.starts_with("refs/heads"))
            .map(|[_, sha, ..]| *sha)
    };
    candidates
        .clone()
        .filter(|[name, _, upstream, ..]| name.starts_with("refs/heads") && !upstream.is_empty())
        .filter_map(|[name, sha, upstream, ..]| {
            let upstream_sha = sha_of_remote(upstream).filter(|remote_sha| remote_sha != sha)?;
            Some(TrackingBranch {
                reference: (*name).to_owned(),
                sha: CommitSha::new(sha).unwrap(),
                upstream_reference: (*upstream).to_owned(),
                upstream_sha: CommitSha::new(upstream_sha).unwrap(),
            })
        })
        .collect()
}

fn upstream_of(repository: &TestRepository, branch: &str) -> String {
    repository.text(&[
        "rev-parse",
        "--symbolic-full-name",
        &format!("{branch}@{{upstream}}"),
    ])
}

fn is_matching_upstream(repository: &TestRepository, branch: &str) -> bool {
    let upstream = upstream_of(repository, branch);
    repository.sha_of(&format!("refs/heads/{branch}")) == repository.sha_of(&upstream)
}

#[test]
fn fast_forwards_branches_using_fetch() {
    let repository = fixture_repository("repo-with-non-updated-branches");
    let eligible_branches = branches_differing_from_upstream(&repository);
    assert!(!is_matching_upstream(&repository, "branch-behind"));

    block_on(fast_forward_branches(
        &git(),
        &repository.repository,
        &eligible_branches,
    ))
    .unwrap();

    assert!(is_matching_upstream(&repository, "branch-behind"));
    assert!(!is_matching_upstream(&repository, "branch-ahead"));
    assert!(!is_matching_upstream(
        &repository,
        "branch-ahead-and-behind"
    ));
    assert!(!is_matching_upstream(&repository, "main"));
    assert!(is_matching_upstream(&repository, "branch-up-to-date"));
}

#[test]
fn does_not_change_fetch_head_after_fast_forwarding_branches_with_fetch() {
    let repository = fixture_repository("repo-with-non-updated-branches");
    let eligible_branches = branches_differing_from_upstream(&repository);
    let fetch_head = repository.path().join(".git").join("FETCH_HEAD");
    let previous_fetch_head = fs::read_to_string(&fetch_head).unwrap();

    block_on(fast_forward_branches(
        &git(),
        &repository.repository,
        &eligible_branches,
    ))
    .unwrap();

    assert_eq!(
        fs::read_to_string(&fetch_head).unwrap(),
        previous_fetch_head
    );
}

#[test]
fn does_nothing_without_branches_to_fast_forward() {
    let repository = empty_repository();
    block_on(fast_forward_branches(&git(), &repository.repository, &[])).unwrap();
}
