use desktop_models::{
    AheadBehind, Branch, BranchKind, BranchName, CommitSha, ProgressStep, Remote, RemoteName,
};

use super::{
    PushPullButtonState, PushPullDescription, PushPullIcon, PushPullInput, RepositoryHost,
    last_fetched_text, push_pull_button_state,
};
use crate::{ForcePushBranchState, NetworkActivity, NetworkOperation, Tip};

const SHA: &str = "0123456789abcdef0123456789abcdef01234567";

fn remote() -> Remote {
    Remote {
        name: RemoteName::new("origin").unwrap(),
        url: "https://example.com/origin.git".to_owned(),
    }
}

fn tip(name: &str, upstream: Option<&str>) -> Tip {
    Tip::Valid(Branch {
        name: BranchName::new(name).unwrap(),
        upstream: upstream.map(|upstream| BranchName::new(upstream).unwrap()),
        tip: CommitSha::new(SHA).unwrap(),
        kind: BranchKind::Local,
        reference: format!("refs/heads/{name}"),
    })
}

fn state(tip: &Tip, remote: Option<&Remote>, counts: Option<(u32, u32)>) -> PushPullButtonState {
    push_pull_button_state(&PushPullInput {
        tip,
        remote,
        ahead_behind: counts.map(|(ahead, behind)| AheadBehind { ahead, behind }),
        activity: None,
        host: RepositoryHost::Other,
        force_push: ForcePushBranchState::NotAvailable,
        is_rebase_in_progress: false,
    })
}

#[test]
fn offers_to_publish_a_repository_without_a_remote() {
    let state = state(&tip("main", None), None, None);
    assert_eq!(state, PushPullButtonState::PublishRepository);
    assert_eq!(state.title(), "Publish repository");
    assert_eq!(state.operation(), None);
    assert_eq!(state.icon(), PushPullIcon::Upload);
}

#[test]
fn fetches_when_the_branch_is_up_to_date() {
    let state = state(
        &tip("main", Some("origin/main")),
        Some(&remote()),
        Some((0, 0)),
    );
    assert_eq!(state.title(), "Fetch origin");
    assert_eq!(state.description(), PushPullDescription::LastFetched);
    assert_eq!(state.operation(), Some(NetworkOperation::Fetch));
    assert_eq!(state.icon(), PushPullIcon::Sync);
    assert_eq!(state.ahead_behind(), None);
}

#[test]
fn pulls_when_behind_even_if_also_ahead() {
    let tip = tip("main", Some("origin/main"));
    let behind = state(&tip, Some(&remote()), Some((0, 3)));
    assert_eq!(behind.title(), "Pull origin");
    assert_eq!(behind.operation(), Some(NetworkOperation::Pull));
    assert_eq!(behind.icon(), PushPullIcon::ArrowDown);
    let diverged = state(&tip, Some(&remote()), Some((2, 1)));
    assert_eq!(diverged.title(), "Pull origin");
    assert_eq!(
        diverged.ahead_behind(),
        Some(AheadBehind {
            ahead: 2,
            behind: 1
        })
    );
}

#[test]
fn pushes_when_only_ahead() {
    let state = state(
        &tip("main", Some("origin/main")),
        Some(&remote()),
        Some((4, 0)),
    );
    assert_eq!(state.title(), "Push origin");
    assert_eq!(state.operation(), Some(NetworkOperation::Push));
    assert_eq!(state.icon(), PushPullIcon::ArrowUp);
}

#[test]
fn publishes_a_branch_without_an_upstream() {
    let tip = tip("topic", None);
    let state = state(&tip, Some(&remote()), None);
    assert_eq!(state.title(), "Publish branch");
    assert_eq!(
        state.description(),
        PushPullDescription::Text("Publish this branch to the remote".to_owned())
    );
    assert_eq!(state.operation(), Some(NetworkOperation::Push));
    let on_github = push_pull_button_state(&PushPullInput {
        tip: &tip,
        remote: Some(&remote()),
        ahead_behind: None,
        activity: None,
        host: RepositoryHost::GitHub,
        force_push: ForcePushBranchState::NotAvailable,
        is_rebase_in_progress: false,
    });
    assert_eq!(
        on_github.description(),
        PushPullDescription::Text("Publish this branch to GitHub".to_owned())
    );
}

#[test]
fn names_the_upstream_when_it_differs_from_the_branch() {
    let state = state(
        &tip("topic", Some("fork/feature")),
        Some(&remote()),
        Some((1, 0)),
    );
    assert_eq!(state.title(), "Push fork/feature");
    let same_name = state_for_fork();
    assert_eq!(same_name.title(), "Fetch fork");
}

fn state_for_fork() -> PushPullButtonState {
    state(
        &tip("topic", Some("fork/topic")),
        Some(&remote()),
        Some((0, 0)),
    )
}

#[test]
fn disables_publishing_from_a_detached_head() {
    let detached = Tip::Detached {
        sha: CommitSha::new(SHA).unwrap(),
    };
    let state = state(&detached, Some(&remote()), None);
    assert_eq!(state, PushPullButtonState::DetachedHead);
    assert_eq!(state.title(), "Publish branch");
    assert_eq!(
        state.description(),
        PushPullDescription::Text("Cannot publish detached HEAD".to_owned())
    );
    assert_eq!(state.operation(), None);
}

#[test]
fn fetches_on_an_unborn_branch() {
    let unborn = Tip::Unborn {
        reference: "main".to_owned(),
    };
    let state = state(&unborn, Some(&remote()), None);
    assert_eq!(state.title(), "Fetch origin");
    assert_eq!(state.operation(), Some(NetworkOperation::Fetch));
}

#[test]
fn shows_progress_while_an_operation_runs() {
    let tip = tip("main", Some("origin/main"));
    let mut activity = NetworkActivity {
        operation: NetworkOperation::Push,
        remote: remote(),
        progress: None,
    };
    let input = |activity: &NetworkActivity| {
        push_pull_button_state(&PushPullInput {
            tip: &tip,
            remote: Some(&remote()),
            ahead_behind: Some(AheadBehind {
                ahead: 1,
                behind: 0,
            }),
            activity: Some(activity),
            host: RepositoryHost::Other,
            force_push: ForcePushBranchState::NotAvailable,
            is_rebase_in_progress: false,
        })
    };
    let starting = input(&activity);
    assert_eq!(starting.title(), "Pushing to origin");
    assert_eq!(
        starting.description(),
        PushPullDescription::Text("Hang on…".to_owned())
    );
    assert_eq!(starting.progress(), Some(0.0));
    assert_eq!(starting.operation(), None);
    assert_eq!(starting.tooltip(), None);

    activity.progress = Some(ProgressStep {
        value: 1.4,
        title: Some("Pushing to origin".to_owned()),
        description: Some("Writing objects: 50% (1/2)".to_owned()),
    });
    let running = input(&activity);
    assert_eq!(running.progress(), Some(1.0));
    assert_eq!(running.tooltip(), Some("Writing objects: 50% (1/2)"));
    assert_eq!(running.icon(), PushPullIcon::Sync);
}

#[test]
fn describes_the_last_fetch() {
    assert_eq!(last_fetched_text(None), "Never fetched");
    assert_eq!(
        last_fetched_text(Some("2 minutes ago")),
        "Last fetched 2 minutes ago"
    );
}

#[test]
fn recommends_a_force_push_after_rewriting_published_commits() {
    let tip = tip("feature", Some("origin/feature"));
    let input = |force_push| {
        push_pull_button_state(&PushPullInput {
            tip: &tip,
            remote: Some(&remote()),
            ahead_behind: Some(AheadBehind {
                ahead: 2,
                behind: 1,
            }),
            activity: None,
            host: RepositoryHost::Other,
            force_push,
            is_rebase_in_progress: false,
        })
    };
    let recommended = input(ForcePushBranchState::Recommended);
    assert_eq!(recommended.title(), "Force push origin");
    assert_eq!(recommended.icon(), PushPullIcon::ForcePush);
    assert_eq!(recommended.operation(), Some(NetworkOperation::Push));
    assert!(recommended.is_force_push());
    let available = input(ForcePushBranchState::Available);
    assert_eq!(available.title(), "Pull origin");
    assert!(!available.is_force_push());
}

#[test]
fn explains_a_detached_head_during_a_rebase() {
    let tip = Tip::Detached {
        sha: CommitSha::new(SHA).unwrap(),
    };
    let state = push_pull_button_state(&PushPullInput {
        tip: &tip,
        remote: Some(&remote()),
        ahead_behind: None,
        activity: None,
        host: RepositoryHost::Other,
        force_push: ForcePushBranchState::NotAvailable,
        is_rebase_in_progress: true,
    });
    assert_eq!(state.title(), "Publish branch");
    assert_eq!(
        state.description(),
        PushPullDescription::Text("Rebase in progress".to_owned())
    );
    assert_eq!(state.operation(), None);
}
