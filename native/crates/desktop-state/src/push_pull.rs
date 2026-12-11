use desktop_models::{AheadBehind, Branch, ProgressStep, Remote};

use crate::{ForcePushBranchState, NetworkActivity, NetworkOperation, Tip};

const PROGRESS_FALLBACK_DESCRIPTION: &str = "Hang on…";
const PUBLISH_REPOSITORY_TITLE: &str = "Publish repository";
const PUBLISH_REPOSITORY_DESCRIPTION: &str = "Publish this repository to GitHub";
const PUBLISH_BRANCH_TITLE: &str = "Publish branch";
const PUBLISH_TO_GITHUB: &str = "Publish this branch to GitHub";
const PUBLISH_TO_REMOTE: &str = "Publish this branch to the remote";
const DETACHED_HEAD_DESCRIPTION: &str = "Cannot publish detached HEAD";
const REBASE_IN_PROGRESS_DESCRIPTION: &str = "Rebase in progress";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RepositoryHost {
    GitHub,
    Other,
}

#[derive(Clone, Copy, Debug)]
pub struct PushPullInput<'a> {
    pub tip: &'a Tip,
    pub remote: Option<&'a Remote>,
    pub ahead_behind: Option<AheadBehind>,
    pub activity: Option<&'a NetworkActivity>,
    pub host: RepositoryHost,
    pub force_push: ForcePushBranchState,
    pub is_rebase_in_progress: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PushPullIcon {
    Sync,
    Upload,
    ArrowDown,
    ArrowUp,
    ForcePush,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PushPullDescription {
    Text(String),
    LastFetched,
}

#[derive(Clone, Debug, PartialEq)]
pub enum PushPullButtonState {
    Progress {
        title: String,
        description: String,
        value: f64,
        tooltip: Option<String>,
    },
    PublishRepository,
    Fetch {
        remote: String,
    },
    DetachedHead,
    RebaseInProgress,
    PublishBranch {
        host: RepositoryHost,
    },
    Pull {
        remote: String,
        ahead_behind: AheadBehind,
    },
    Push {
        remote: String,
        ahead_behind: AheadBehind,
    },
    ForcePush {
        remote: String,
        ahead_behind: AheadBehind,
    },
}

fn operation_title(operation: NetworkOperation, remote: &Remote) -> String {
    match operation {
        NetworkOperation::Fetch => format!("Fetching {}", remote.name),
        NetworkOperation::Pull => format!("Pulling {}", remote.name),
        NetworkOperation::Push => format!("Pushing to {}", remote.name),
    }
}

fn progress_state(activity: &NetworkActivity) -> PushPullButtonState {
    let fallback_title = || operation_title(activity.operation, &activity.remote);
    let step: Option<&ProgressStep> = activity.progress.as_ref();
    let description = step
        .and_then(|step| step.description.clone())
        .filter(|description| !description.is_empty());
    PushPullButtonState::Progress {
        title: step
            .and_then(|step| step.title.clone())
            .unwrap_or_else(fallback_title),
        description: description
            .clone()
            .unwrap_or_else(|| PROGRESS_FALLBACK_DESCRIPTION.to_owned()),
        value: step.map_or(0.0, |step| step.value.clamp(0.0, 1.0)),
        tooltip: description,
    }
}

fn displayed_remote_name(remote: &Remote, branch: Option<&Branch>) -> String {
    let tracked = branch.and_then(|branch| {
        let remote_name = branch.upstream_remote_name()?;
        let upstream = branch.upstream.as_ref()?;
        if branch.upstream_without_remote() == Some(branch.name.as_str()) {
            Some(remote_name.to_string())
        } else {
            Some(upstream.to_string())
        }
    });
    tracked.unwrap_or_else(|| remote.name.to_string())
}

pub fn push_pull_button_state(input: &PushPullInput<'_>) -> PushPullButtonState {
    if let Some(activity) = input.activity {
        return progress_state(activity);
    }
    let Some(remote) = input.remote else {
        return PushPullButtonState::PublishRepository;
    };
    let remote = displayed_remote_name(remote, input.tip.branch());
    match input.tip {
        Tip::Unborn { .. } => return PushPullButtonState::Fetch { remote },
        Tip::Detached { .. } if input.is_rebase_in_progress => {
            return PushPullButtonState::RebaseInProgress;
        }
        Tip::Detached { .. } => return PushPullButtonState::DetachedHead,
        Tip::Unknown | Tip::Valid(_) => {}
    }
    let Some(ahead_behind) = input.ahead_behind else {
        return PushPullButtonState::PublishBranch { host: input.host };
    };
    if input.force_push == ForcePushBranchState::Recommended {
        return PushPullButtonState::ForcePush {
            remote,
            ahead_behind,
        };
    }
    match (ahead_behind.ahead, ahead_behind.behind) {
        (0, 0) => PushPullButtonState::Fetch { remote },
        (_, 1..) => PushPullButtonState::Pull {
            remote,
            ahead_behind,
        },
        (1.., 0) => PushPullButtonState::Push {
            remote,
            ahead_behind,
        },
    }
}

impl PushPullButtonState {
    pub fn title(&self) -> String {
        match self {
            Self::Progress { title, .. } => title.clone(),
            Self::PublishRepository => PUBLISH_REPOSITORY_TITLE.to_owned(),
            Self::Fetch { remote } => format!("Fetch {remote}"),
            Self::DetachedHead | Self::RebaseInProgress | Self::PublishBranch { .. } => {
                PUBLISH_BRANCH_TITLE.to_owned()
            }
            Self::Pull { remote, .. } => format!("Pull {remote}"),
            Self::Push { remote, .. } => format!("Push {remote}"),
            Self::ForcePush { remote, .. } => format!("Force push {remote}"),
        }
    }

    pub fn description(&self) -> PushPullDescription {
        let text = match self {
            Self::Progress { description, .. } => description.as_str(),
            Self::PublishRepository => PUBLISH_REPOSITORY_DESCRIPTION,
            Self::DetachedHead => DETACHED_HEAD_DESCRIPTION,
            Self::RebaseInProgress => REBASE_IN_PROGRESS_DESCRIPTION,
            Self::PublishBranch {
                host: RepositoryHost::GitHub,
            } => PUBLISH_TO_GITHUB,
            Self::PublishBranch {
                host: RepositoryHost::Other,
            } => PUBLISH_TO_REMOTE,
            Self::Fetch { .. } | Self::Pull { .. } | Self::Push { .. } | Self::ForcePush { .. } => {
                return PushPullDescription::LastFetched;
            }
        };
        PushPullDescription::Text(text.to_owned())
    }

    pub const fn icon(&self) -> PushPullIcon {
        match self {
            Self::Progress { .. } | Self::Fetch { .. } => PushPullIcon::Sync,
            Self::PublishRepository
            | Self::DetachedHead
            | Self::RebaseInProgress
            | Self::PublishBranch { .. } => PushPullIcon::Upload,
            Self::Pull { .. } => PushPullIcon::ArrowDown,
            Self::Push { .. } => PushPullIcon::ArrowUp,
            Self::ForcePush { .. } => PushPullIcon::ForcePush,
        }
    }

    pub const fn operation(&self) -> Option<NetworkOperation> {
        match self {
            Self::Progress { .. }
            | Self::PublishRepository
            | Self::DetachedHead
            | Self::RebaseInProgress => None,
            Self::Fetch { .. } => Some(NetworkOperation::Fetch),
            Self::Pull { .. } => Some(NetworkOperation::Pull),
            Self::PublishBranch { .. } | Self::Push { .. } | Self::ForcePush { .. } => {
                Some(NetworkOperation::Push)
            }
        }
    }

    pub const fn ahead_behind(&self) -> Option<AheadBehind> {
        match self {
            Self::Pull { ahead_behind, .. }
            | Self::Push { ahead_behind, .. }
            | Self::ForcePush { ahead_behind, .. } => Some(*ahead_behind),
            Self::Progress { .. }
            | Self::PublishRepository
            | Self::Fetch { .. }
            | Self::DetachedHead
            | Self::RebaseInProgress
            | Self::PublishBranch { .. } => None,
        }
    }

    pub const fn progress(&self) -> Option<f64> {
        match self {
            Self::Progress { value, .. } => Some(*value),
            Self::PublishRepository
            | Self::Fetch { .. }
            | Self::DetachedHead
            | Self::RebaseInProgress
            | Self::PublishBranch { .. }
            | Self::Pull { .. }
            | Self::Push { .. }
            | Self::ForcePush { .. } => None,
        }
    }

    pub fn tooltip(&self) -> Option<&str> {
        match self {
            Self::Progress { tooltip, .. } => tooltip.as_deref(),
            Self::PublishRepository
            | Self::Fetch { .. }
            | Self::DetachedHead
            | Self::RebaseInProgress
            | Self::PublishBranch { .. }
            | Self::Pull { .. }
            | Self::Push { .. }
            | Self::ForcePush { .. } => None,
        }
    }

    pub const fn is_force_push(&self) -> bool {
        matches!(self, Self::ForcePush { .. })
    }
}

pub fn last_fetched_text(relative: Option<&str>) -> String {
    relative.map_or_else(
        || "Never fetched".to_owned(),
        |relative| format!("Last fetched {relative}"),
    )
}

#[cfg(test)]
mod tests;
