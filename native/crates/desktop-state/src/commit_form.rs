use desktop_models::{AppFileStatusKind, CommitContext, WorkingDirectoryFileChange};

use crate::{CommitMessage, EmptyCommit, RepositoryState, Tip};

const REQUIRED_SUMMARY_PLACEHOLDER: &str = "Summary (required)";
const IDEAL_SUMMARY_LENGTH: usize = 50;
const SUMMARY_REQUIRED_TOOLTIP: &str = "A commit summary is required to commit";
const FILES_REQUIRED_TOOLTIP: &str = "Select one or more files to commit";
const COMMITTING_TOOLTIP: &str = "Committing changes…";
const GIT_SEPARATOR: char = '/';

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommitBlocker {
    MissingSummary,
    NoIncludedFile,
    Committing,
}

impl CommitBlocker {
    pub const fn message(self) -> &'static str {
        match self {
            Self::MissingSummary => SUMMARY_REQUIRED_TOOLTIP,
            Self::NoIncludedFile => FILES_REQUIRED_TOOLTIP,
            Self::Committing => COMMITTING_TOOLTIP,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CommitMode {
    #[default]
    NewCommit,
    Amend,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommitButtonLabel {
    pub action: String,
    pub branch: Option<String>,
}

impl CommitButtonLabel {
    pub fn text(&self) -> String {
        match &self.branch {
            Some(branch) => format!("{}{branch}", self.action),
            None => self.action.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommitForm {
    summary: String,
    description: String,
    placeholder: String,
    files_to_commit: usize,
    has_changed_files: bool,
    branch: Option<String>,
    is_committing: bool,
    mode: CommitMode,
    empty_commit: EmptyCommit,
}

fn file_name(path: &str) -> &str {
    let trimmed = path.trim_end_matches(GIT_SEPARATOR);
    trimmed.rsplit(GIT_SEPARATOR).next().unwrap_or(trimmed)
}

fn summary_placeholder(files_to_commit: &[&WorkingDirectoryFileChange]) -> String {
    let [file] = files_to_commit else {
        return REQUIRED_SUMMARY_PLACEHOLDER.to_owned();
    };
    let verb = match file.kind() {
        AppFileStatusKind::New | AppFileStatusKind::Untracked => "Create",
        AppFileStatusKind::Deleted => "Delete",
        AppFileStatusKind::Modified
        | AppFileStatusKind::Copied
        | AppFileStatusKind::Renamed
        | AppFileStatusKind::Conflicted => "Update",
    };
    format!("{verb} {}", file_name(&file.path))
}

fn amend_label(verb: &str) -> CommitButtonLabel {
    CommitButtonLabel {
        action: format!("{verb} last commit"),
        branch: None,
    }
}

pub fn commit_branch_name(tip: &Tip) -> Option<&str> {
    match tip {
        Tip::Valid(branch) => Some(branch.name.as_str()),
        Tip::Unborn { reference } => Some(reference),
        Tip::Detached { .. } | Tip::Unknown => None,
    }
}

impl CommitForm {
    pub fn new(
        message: &CommitMessage,
        files: &[WorkingDirectoryFileChange],
        branch: Option<&str>,
        is_committing: bool,
    ) -> Self {
        let files_to_commit: Vec<&WorkingDirectoryFileChange> = files
            .iter()
            .filter(|file| !file.is_excluded_from_commit())
            .collect();
        Self {
            summary: message.summary.clone(),
            description: message.description.clone(),
            placeholder: summary_placeholder(&files_to_commit),
            files_to_commit: files_to_commit.len(),
            has_changed_files: !files.is_empty(),
            branch: branch.map(str::to_owned),
            is_committing,
            mode: CommitMode::NewCommit,
            empty_commit: EmptyCommit::Refused,
        }
    }

    #[must_use]
    pub const fn with_empty_commit(mut self, empty_commit: EmptyCommit) -> Self {
        self.empty_commit = empty_commit;
        self
    }

    #[must_use]
    pub const fn with_mode(mut self, mode: CommitMode) -> Self {
        self.mode = mode;
        self
    }

    pub fn of(repository: &RepositoryState) -> Self {
        Self::new(
            repository.commit_message(),
            repository.changes().working_directory().files(),
            commit_branch_name(repository.tip()),
            repository.is_committing(),
        )
        .with_mode(repository.commit_mode())
        .with_empty_commit(repository.commit_options().empty_commit)
    }

    pub fn placeholder(&self) -> &str {
        &self.placeholder
    }

    pub const fn is_committing(&self) -> bool {
        self.is_committing
    }

    const fn is_summary_prepopulated(&self) -> bool {
        self.files_to_commit == 1
    }

    fn summary_or_placeholder(&self) -> &str {
        if self.is_summary_prepopulated() && self.summary.is_empty() {
            &self.placeholder
        } else {
            &self.summary
        }
    }

    fn is_summary_blank(&self) -> bool {
        self.summary_or_placeholder().trim().is_empty()
    }

    const fn is_allowing_empty(&self) -> bool {
        matches!(self.empty_commit, EmptyCommit::Allowed)
    }

    pub const fn mode(&self) -> CommitMode {
        self.mode
    }

    pub fn can_commit(&self) -> bool {
        let is_amending = self.mode == CommitMode::Amend;
        let has_files = self.files_to_commit > 0 || self.is_allowing_empty();
        let has_content = ((has_files || is_amending) && !self.summary.is_empty())
            || self.is_summary_prepopulated();
        has_content && !self.is_summary_blank() && !self.is_committing
    }

    pub fn is_summary_too_long(&self) -> bool {
        self.summary.chars().count() > IDEAL_SUMMARY_LENGTH
    }

    pub fn button_label(&self) -> CommitButtonLabel {
        let verb = match (self.mode, self.is_committing) {
            (CommitMode::NewCommit, true) => "Committing",
            (CommitMode::NewCommit, false) => "Commit",
            (CommitMode::Amend, true) => return amend_label("Amending"),
            (CommitMode::Amend, false) => return amend_label("Amend"),
        };
        let Some(branch) = &self.branch else {
            return CommitButtonLabel {
                action: verb.to_owned(),
                branch: None,
            };
        };
        let files = match self.files_to_commit {
            0 => String::new(),
            1 => "1 file ".to_owned(),
            count => format!("{count} files "),
        };
        CommitButtonLabel {
            action: format!("{verb} {files}to "),
            branch: Some(branch.clone()),
        }
    }

    pub fn blocker(&self) -> Option<CommitBlocker> {
        if self.can_commit() {
            None
        } else if self.is_summary_blank() {
            Some(CommitBlocker::MissingSummary)
        } else if self.files_to_commit == 0 && self.has_changed_files && !self.is_allowing_empty() {
            Some(CommitBlocker::NoIncludedFile)
        } else if self.is_committing {
            Some(CommitBlocker::Committing)
        } else {
            None
        }
    }

    pub fn context(&self) -> Option<CommitContext> {
        self.can_commit().then(|| CommitContext {
            summary: self.summary_or_placeholder().to_owned(),
            description: (!self.description.is_empty()).then(|| self.description.clone()),
            is_amend: self.mode == CommitMode::Amend,
            trailers: Vec::new(),
        })
    }
}

#[cfg(test)]
mod tests;
