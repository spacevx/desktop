use std::path::PathBuf;

use crate::{AheadBehind, GitHubRepository, RepositoryPath};

const GIT_DIRECTORY: &str = ".git";
const UNSAVED_REPOSITORY_ID: i64 = -1;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ForkContributionTarget {
    #[default]
    Parent,
    Own,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct WorkflowPreferences {
    pub fork_contribution_target: Option<ForkContributionTarget>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct AccountIdentity {
    pub endpoint: String,
    pub login: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LocalRepositoryState {
    pub ahead_behind: Option<AheadBehind>,
    pub changed_files_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Repository {
    pub path: RepositoryPath,
    pub id: i64,
    pub github_repository: Option<GitHubRepository>,
    pub is_missing: bool,
    pub alias: Option<String>,
    pub workflow_preferences: WorkflowPreferences,
    pub is_tutorial_repository: bool,
    pub git_dir: Option<PathBuf>,
    pub main_worktree_path: Option<PathBuf>,
    pub login: Option<String>,
    pub account_endpoint: Option<String>,
}

impl Repository {
    pub const fn new(path: RepositoryPath, id: i64) -> Self {
        Self {
            path,
            id,
            github_repository: None,
            is_missing: false,
            alias: None,
            workflow_preferences: WorkflowPreferences {
                fork_contribution_target: None,
            },
            is_tutorial_repository: false,
            git_dir: None,
            main_worktree_path: None,
            login: None,
            account_endpoint: None,
        }
    }

    pub const fn unsaved(path: RepositoryPath) -> Self {
        Self::new(path, UNSAVED_REPOSITORY_ID)
    }

    pub fn name(&self) -> String {
        if let Some(github_repository) = &self.github_repository {
            return github_repository.name.clone();
        }
        let path = self.path.as_path();
        path.file_name().map_or_else(
            || path.display().to_string(),
            |name| name.to_string_lossy().into_owned(),
        )
    }

    pub fn display_name(&self) -> String {
        self.github_repository
            .as_ref()
            .map_or_else(|| self.name(), GitHubRepository::full_name)
    }

    pub fn resolved_git_dir(&self) -> PathBuf {
        self.git_dir
            .clone()
            .unwrap_or_else(|| self.path.join(GIT_DIRECTORY))
    }

    pub fn account_identity(&self) -> Option<AccountIdentity> {
        let endpoint = self
            .github_repository
            .as_ref()
            .map(|repository| repository.endpoint().to_owned())
            .or_else(|| self.account_endpoint.clone())?;
        Some(AccountIdentity {
            endpoint,
            login: self.login.clone()?,
        })
    }

    pub fn fork_contribution_target(&self) -> ForkContributionTarget {
        self.workflow_preferences
            .fork_contribution_target
            .unwrap_or_default()
    }

    pub fn non_fork_github_repository(&self) -> Option<&GitHubRepository> {
        let repository = self.github_repository.as_ref()?;
        match (
            repository.parent.as_deref(),
            self.fork_contribution_target(),
        ) {
            (Some(parent), ForkContributionTarget::Parent) => Some(parent),
            (Some(_), ForkContributionTarget::Own) | (None, _) => Some(repository),
        }
    }

    pub fn is_fork_contributing_to_parent(&self) -> bool {
        self.github_repository
            .as_ref()
            .is_some_and(GitHubRepository::is_fork)
            && self.fork_contribution_target() == ForkContributionTarget::Parent
    }
}
