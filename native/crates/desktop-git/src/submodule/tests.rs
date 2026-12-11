use std::sync::mpsc::channel;

use desktop_models::ProgressStep;

use super::{
    FileProtocol, SubmoduleProgress, SubmoduleUpdate, is_submodule_event,
    update_submodules_after_operation,
};
use crate::test_support::{TestRepository, block_on, git, repository_with_uninitialized_submodule};

const TITLE: &str = "Checking out branch branch-with-submodule";

fn repository_on_branch_with_submodule() -> (TestRepository, TestRepository) {
    let (repository, submodule) = repository_with_uninitialized_submodule();
    repository.git(&["checkout", "branch-with-submodule"]);
    assert!(!repository.path().join("test-submodule/.git").exists());
    (repository, submodule)
}

#[test]
fn counts_clones_and_checkouts_as_submodule_events() {
    assert!(is_submodule_event(
        "Submodule path 'inner': checked out '7ef817d439471ceb56d3c9c2935dd53b58ecddd6'"
    ));
    assert!(is_submodule_event("Cloning into 'C:/repository/inner'..."));
    assert!(!is_submodule_event("Submodule path : checked out 'abc'"));
    assert!(!is_submodule_event(
        "Submodule 'inner' registered for path 'inner'"
    ));
    assert!(!is_submodule_event("remote: Cloning into 'inner'"));
}

#[test]
fn initializes_submodules_without_reporting_progress() {
    let (repository, _submodule) = repository_on_branch_with_submodule();
    let update = SubmoduleUpdate {
        file_protocol: FileProtocol::Allowed,
        ..SubmoduleUpdate::default()
    };

    block_on(update_submodules_after_operation(
        &git(),
        &repository.repository,
        update,
    ))
    .unwrap();

    assert!(repository.path().join("test-submodule/.git").exists());
    assert!(repository.path().join("test-submodule/good-file").exists());
}

#[test]
fn reports_progress_that_slows_down_with_each_submodule_event() {
    let (repository, _submodule) = repository_on_branch_with_submodule();
    let (sender, receiver) = channel();
    let update = SubmoduleUpdate {
        remote: None,
        progress: Some(SubmoduleProgress {
            title: TITLE.to_owned(),
            listener: Box::new(move |step| sender.send(step).unwrap()),
        }),
        file_protocol: FileProtocol::Allowed,
    };

    block_on(update_submodules_after_operation(
        &git(),
        &repository.repository,
        update,
    ))
    .unwrap();

    let steps: Vec<ProgressStep> = receiver.iter().collect();
    let step = |value: f64, description: &str| ProgressStep {
        value,
        title: Some(TITLE.to_owned()),
        description: Some(description.to_owned()),
    };
    assert_eq!(steps.first(), Some(&step(0.0, "Updating submodules")));
    assert_eq!(steps.last(), Some(&step(1.0, "Submodules updated")));
    let output: Vec<_> = steps.get(1..steps.len() - 1).unwrap().iter().collect();
    for step in &output {
        let description = step.description.as_deref().unwrap();
        assert!(description.starts_with("Updating submodules: "));
        assert_eq!(step.title.as_deref(), Some(TITLE));
    }
    let cloning = output
        .iter()
        .find(|step| {
            step.description
                .as_deref()
                .unwrap()
                .contains("Cloning into ")
        })
        .unwrap();
    assert!((cloning.value - (1.0 - (-0.25_f64).exp())).abs() < f64::EPSILON);
    assert!(repository.path().join("test-submodule/.git").exists());
}

#[test]
fn fails_when_the_file_protocol_is_restricted() {
    let (repository, _submodule) = repository_on_branch_with_submodule();

    let error = block_on(update_submodules_after_operation(
        &git(),
        &repository.repository,
        SubmoduleUpdate::default(),
    ))
    .unwrap_err();

    assert!(error.to_string().contains("transport 'file' not allowed"));
}
