use std::fs;

use super::fast_forward::branches_differing_from_upstream;
use crate::{
    TaskOrigin,
    fetch::{fast_forward_branches, fetch},
    test_support::{
        TestRepository, block_on, clone_repository, empty_repository, git, git_text_in,
        remote_named,
    },
};

const FILE_PROTOCOL: &str = "protocol.file.allow=always";

struct SubmoduleFixture {
    child: TestRepository,
    parent: TestRepository,
    repository: TestRepository,
}

fn seed(path: &str, contents: &str) -> TestRepository {
    let repository = empty_repository();
    repository.write(path, contents);
    repository.git(&["add", "--", path]);
    repository.git(&["commit", "-m", "Initial commit"]);
    repository
}

fn branch_of(repository: &TestRepository) -> String {
    let reference = repository.text(&["symbolic-ref", "HEAD"]);
    reference.strip_prefix("refs/heads/").unwrap().to_owned()
}

fn clone_with_submodule(autocrlf: &str) -> SubmoduleFixture {
    let autocrlf = format!("core.autocrlf={autocrlf}");
    let child = seed("child", "before\n");
    let parent = seed("file", "Parent file\n");
    let child_path = child.path_text();
    let options = ["-c", &autocrlf, "-c", FILE_PROTOCOL, "submodule"];
    parent.git(&[options.as_slice(), &["add", "--", &child_path, "module"]].concat());
    parent.git(&["commit", "-m", "Add clean submodule"]);
    let repository = clone_repository(&parent);
    repository.git(&[options.as_slice(), &["update", "--init"]].concat());
    git_text_in(
        &repository.path().join("module"),
        &["config", "--local", "--", "protocol.file.allow", "always"],
    );
    repository.git(&["config", "--local", "--", "fetch.recurseSubmodules", "true"]);
    let upstream = format!("refs/remotes/origin/{}", branch_of(&parent));
    repository.git(&["branch", "--track", "--", "local-behind", &upstream]);
    SubmoduleFixture {
        child,
        parent,
        repository,
    }
}

fn advance_submodule(fixture: &SubmoduleFixture) -> String {
    fixture.child.write("child", "Upstream child\n");
    fixture.child.git(&["add", "--", "child"]);
    fixture.child.git(&["commit", "-m", "Advance submodule"]);
    let latest = fixture.child.tip();
    let link = format!("160000,{latest},module");
    fixture.parent.git(&["update-index", "--cacheinfo", &link]);
    fixture
        .parent
        .git(&["commit", "-m", "Advance submodule link"]);
    latest
}

fn preserves_native_submodule_fetch_behavior(autocrlf: &str) {
    let fixture = clone_with_submodule(autocrlf);
    let repository = &fixture.repository;
    let module = repository.path().join("module");
    let original_working_bytes = fs::read(module.join("child")).unwrap();
    let tracking = format!("refs/remotes/origin/{}", branch_of(&fixture.child));
    let original = fixture.child.tip();
    let latest = advance_submodule(&fixture);
    let remote = remote_named("origin", &fixture.parent.path_text());

    block_on(fetch(
        &git(),
        &repository.repository,
        &remote,
        None,
        TaskOrigin::UserInitiated,
    ))
    .unwrap();
    let branches = branches_differing_from_upstream(repository);
    block_on(fast_forward_branches(
        &git(),
        &repository.repository,
        &branches,
    ))
    .unwrap();

    let module_sha = |reference: &str| git_text_in(&module, &["rev-parse", "--verify", reference]);
    assert_eq!(module_sha(&tracking), latest);
    assert_eq!(module_sha("HEAD"), original);
    assert_eq!(
        fs::read(module.join("child")).unwrap(),
        original_working_bytes
    );
    assert_eq!(
        repository.sha_of("refs/heads/local-behind"),
        fixture.parent.tip()
    );
}

#[test]
fn preserves_native_submodule_fetch_behavior_without_autocrlf() {
    preserves_native_submodule_fetch_behavior("false");
}

#[test]
fn preserves_native_submodule_fetch_behavior_with_autocrlf() {
    preserves_native_submodule_fetch_behavior("true");
}
