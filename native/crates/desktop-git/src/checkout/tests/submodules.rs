use super::{all_branches, branch_named, checkout, checkout_with, output_of};
use crate::{
    CheckoutOptions, FileProtocol, GitCommand,
    test_support::{block_on, fixture_repository, git, repository_with_uninitialized_submodule},
};

#[test]
fn updates_a_changed_submodule_reference() {
    let repository = fixture_repository("test-submodule-checkouts");
    repository.git(&["checkout", "master", "-f", "--recurse-submodules"]);
    let dev_branch = branch_named(&repository, "dev");

    checkout(&repository, &dev_branch).unwrap();

    assert_eq!(output_of(&repository, &["status", "--porcelain"]), "");
}

#[test]
fn initializes_an_uninitialized_submodule_when_checking_out_a_branch() {
    let (repository, _submodule) = repository_with_uninitialized_submodule();
    let branch_with_submodule = all_branches(&repository)
        .into_iter()
        .find(|branch| branch.name.as_str() != "master")
        .unwrap();
    let options = CheckoutOptions::default().with_file_protocol(FileProtocol::Allowed);

    checkout_with(&repository, &branch_with_submodule, options).unwrap();

    let status = output_of(&repository, &["status"]);
    assert!(status.contains(&format!("On branch {}", branch_with_submodule.name)));
    let submodule_path = repository.path().join("test-submodule");
    assert!(submodule_path.join(".git").exists());
    let log = GitCommand::new("test", &submodule_path).args(["log", "--oneline"]);
    let log = block_on(git().run(log)).unwrap();
    assert_eq!(log.stdout_text().trim().lines().count(), 2);
}

#[test]
fn leaves_the_submodule_uninitialized_when_the_file_protocol_is_restricted() {
    let (repository, _submodule) = repository_with_uninitialized_submodule();
    let branch_with_submodule = all_branches(&repository)
        .into_iter()
        .find(|branch| branch.name.as_str() != "master")
        .unwrap();

    let error = checkout(&repository, &branch_with_submodule).unwrap_err();

    assert!(error.to_string().contains("transport 'file' not allowed"));
    assert!(output_of(&repository, &["status"]).contains("On branch branch-with-submodule"));
}
