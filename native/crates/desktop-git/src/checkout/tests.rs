mod branches;
mod paths;
mod submodules;

use std::sync::mpsc::{Receiver, channel};

use desktop_models::{Branch, CheckoutProgress};

use crate::{
    CheckoutOptions, GitError, checkout_branch, get_branches,
    test_support::{TestRepository, block_on, git},
};

fn checkout(repository: &TestRepository, branch: &Branch) -> Result<(), GitError> {
    checkout_with(repository, branch, CheckoutOptions::default())
}

fn checkout_with(
    repository: &TestRepository,
    branch: &Branch,
    options: CheckoutOptions<'_>,
) -> Result<(), GitError> {
    block_on(checkout_branch(
        &git(),
        &repository.repository,
        branch,
        options,
    ))
}

fn recording_options() -> (CheckoutOptions<'static>, Receiver<CheckoutProgress>) {
    let (sender, receiver) = channel();
    let options = CheckoutOptions::default().on_progress(move |progress| {
        sender.send(progress).unwrap();
    });
    (options, receiver)
}

fn all_branches(repository: &TestRepository) -> Vec<Branch> {
    block_on(get_branches(&git(), &repository.repository, &[])).unwrap()
}

fn branch_named(repository: &TestRepository, name: &str) -> Branch {
    all_branches(repository)
        .into_iter()
        .find(|branch| branch.name.as_str() == name)
        .unwrap()
}

fn branch_at(repository: &TestRepository, reference: &str) -> Branch {
    block_on(get_branches(&git(), &repository.repository, &[reference]))
        .unwrap()
        .remove(0)
}

fn output_of(repository: &TestRepository, arguments: &[&str]) -> String {
    repository.git(arguments).stdout_text().trim().to_owned()
}

fn head(repository: &TestRepository) -> String {
    output_of(repository, &["symbolic-ref", "HEAD"])
}

fn read(repository: &TestRepository, relative: &str) -> String {
    std::fs::read_to_string(repository.path().join(relative))
        .unwrap()
        .replace("\r\n", "\n")
}

fn assert_progress_covers_the_checkout(events: &[CheckoutProgress], title: &str, target: &str) {
    let first = events.first().unwrap();
    assert!(first.step.value.abs() < f64::EPSILON);
    let last = events.last().unwrap();
    assert!((last.step.value - 1.0).abs() < f64::EPSILON);
    assert_eq!(last.step.description.as_deref(), Some("Submodules updated"));
    let submodules_started = events
        .iter()
        .find(|event| event.step.description.as_deref() == Some("Updating submodules"))
        .unwrap();
    assert!((submodules_started.step.value - 0.9).abs() < f64::EPSILON);
    for pair in events.windows(2) {
        assert!(pair[0].step.value <= pair[1].step.value);
    }
    for event in events {
        assert_eq!(event.step.title.as_deref(), Some(title));
        assert_eq!(event.target, target);
    }
}
