use std::path::Path;

use crate::{
    PullOptions, pull,
    test_support::{
        TestRepository, block_on, clone_repository, empty_repository, git, git_text_in,
        make_commit, remote_named,
    },
};

const FILE_PROTOCOL: &str = "protocol.file.allow=always";
const SUBMODULE: &str = "test-submodule";

fn setup_repository_with_submodule() -> (TestRepository, TestRepository) {
    let parent = empty_repository();
    let submodule = empty_repository();
    make_commit(
        &submodule,
        &[("submodule-file.txt", "hello from submodule")],
        "Initial commit in submodule",
    );
    make_commit(
        &submodule,
        &[("submodule-file.txt", "updated content")],
        "Second commit in submodule",
    );
    make_commit(
        &parent,
        &[("README.md", "# Parent repo")],
        "Initial commit in parent",
    );
    parent.git(&[
        "-c",
        FILE_PROTOCOL,
        "submodule",
        "add",
        &submodule.path_text(),
        SUBMODULE,
    ]);
    parent.git(&["commit", "-m", "Add submodule"]);
    (parent, submodule)
}

fn cloned_with_submodules(parent: &TestRepository) -> TestRepository {
    let cloned = clone_repository(parent);
    cloned.git(&["-c", FILE_PROTOCOL, "submodule", "update", "--init"]);
    cloned
}

fn commit_count(path: &Path) -> usize {
    git_text_in(path, &["log", "--oneline"]).lines().count()
}

fn pull_from(cloned: &TestRepository, parent: &TestRepository) {
    let remote = remote_named("origin", &parent.path_text());
    block_on(pull(
        &git(),
        &cloned.repository,
        &remote,
        PullOptions::default(),
    ))
    .unwrap();
}

#[test]
fn updates_submodule_references_after_pulling_changes() {
    let (parent, submodule) = setup_repository_with_submodule();
    let cloned = cloned_with_submodules(&parent);
    let submodule_path = cloned.path().join(SUBMODULE);
    assert_eq!(commit_count(&submodule_path), 2);

    make_commit(
        &submodule,
        &[("another-file.txt", "more content")],
        "Third commit in submodule",
    );
    parent.git(&["-c", FILE_PROTOCOL, "submodule", "update", "--remote"]);
    parent.git(&["add", SUBMODULE]);
    parent.git(&["commit", "-m", "Update submodule reference"]);

    pull_from(&cloned, &parent);

    assert_eq!(commit_count(&submodule_path), 3);
}

#[test]
fn handles_a_pull_without_submodule_changes() {
    let (parent, _submodule) = setup_repository_with_submodule();
    let cloned = cloned_with_submodules(&parent);
    make_commit(
        &parent,
        &[("README.md", "# Another update")],
        "Update README again",
    );
    let submodule_path = cloned.path().join(SUBMODULE);
    let before_count = commit_count(&submodule_path);

    pull_from(&cloned, &parent);

    assert_eq!(commit_count(&submodule_path), before_count);
}
