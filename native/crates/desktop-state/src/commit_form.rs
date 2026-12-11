use desktop_models::{AppFileStatusKind, CommitContext, WorkingDirectoryFileChange};

use crate::{CommitMessage, RepositoryState, Tip};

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
        }
    }

    pub fn of(repository: &RepositoryState) -> Self {
        Self::new(
            repository.commit_message(),
            repository.changes().working_directory().files(),
            commit_branch_name(repository.tip()),
            repository.is_committing(),
        )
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

    pub fn can_commit(&self) -> bool {
        let has_content = (self.files_to_commit > 0 && !self.summary.is_empty())
            || self.is_summary_prepopulated();
        has_content && !self.is_summary_blank() && !self.is_committing
    }

    pub fn is_summary_too_long(&self) -> bool {
        self.summary.chars().count() > IDEAL_SUMMARY_LENGTH
    }

    pub fn button_label(&self) -> CommitButtonLabel {
        let verb = if self.is_committing {
            "Committing"
        } else {
            "Commit"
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
        } else if self.files_to_commit == 0 && self.has_changed_files {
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
            is_amend: false,
            trailers: Vec::new(),
        })
    }
}

#[cfg(test)]
mod tests {
    use desktop_models::{
        AppFileStatus, AppFileStatusDetail, CommitSha, DiffSelection, InitialSelection,
        WorkingDirectoryFileChange,
    };

    use super::{CommitBlocker, CommitForm, commit_branch_name};
    use crate::{CommitMessage, Tip};

    fn change(path: &str, detail: AppFileStatusDetail) -> WorkingDirectoryFileChange {
        WorkingDirectoryFileChange::new(
            path.to_owned(),
            AppFileStatus::new(detail),
            DiffSelection::from_initial_selection(InitialSelection::All),
        )
    }

    fn message(summary: &str, description: &str) -> CommitMessage {
        CommitMessage {
            summary: summary.to_owned(),
            description: description.to_owned(),
        }
    }

    fn two_files() -> Vec<WorkingDirectoryFileChange> {
        vec![
            change("README.md", AppFileStatusDetail::Modified),
            change("src/main.rs", AppFileStatusDetail::Modified),
        ]
    }

    #[test]
    fn requires_a_summary_for_several_files() {
        let form = CommitForm::new(&message("", ""), &two_files(), Some("main"), false);
        assert_eq!(form.placeholder(), "Summary (required)");
        assert!(!form.can_commit());
        assert_eq!(form.context(), None);
        assert_eq!(form.blocker(), Some(CommitBlocker::MissingSummary));
        assert_eq!(
            CommitBlocker::MissingSummary.message(),
            "A commit summary is required to commit"
        );
    }

    #[test]
    fn suggests_a_summary_for_a_single_file() {
        let placeholder = |path: &str, detail| {
            let files = [change(path, detail)];
            CommitForm::new(&message("", ""), &files, None, false)
                .placeholder()
                .to_owned()
        };
        assert_eq!(
            placeholder("docs/guide.md", AppFileStatusDetail::Deleted),
            "Delete guide.md"
        );
        assert_eq!(
            placeholder("notes/todo.txt", AppFileStatusDetail::Untracked),
            "Create todo.txt"
        );
        assert_eq!(placeholder("a.rs", AppFileStatusDetail::New), "Create a.rs");
        assert_eq!(
            placeholder("src/main.rs", AppFileStatusDetail::Modified),
            "Update main.rs"
        );
        let renamed = AppFileStatusDetail::Renamed {
            old_path: "old.txt".to_owned(),
            includes_modifications: false,
        };
        assert_eq!(placeholder("new.txt", renamed), "Update new.txt");
    }

    #[test]
    fn commits_a_single_file_with_the_suggested_summary() {
        let files = [
            change("README.md", AppFileStatusDetail::Modified),
            change("src/main.rs", AppFileStatusDetail::Modified).with_include_all(false),
        ];
        let form = CommitForm::new(&message("", "Details"), &files, Some("main"), false);
        assert!(form.can_commit());
        let context = form.context().unwrap();
        assert_eq!(context.summary, "Update README.md");
        assert_eq!(context.description.as_deref(), Some("Details"));
        assert!(!context.is_amend);
        assert_eq!(context.trailers, []);
        assert_eq!(form.blocker(), None);
    }

    #[test]
    fn commits_the_typed_summary() {
        let form = CommitForm::new(&message("Fix it", ""), &two_files(), Some("main"), false);
        let context = form.context().unwrap();
        assert_eq!(context.summary, "Fix it");
        assert_eq!(context.description, None);
    }

    #[test]
    fn rejects_a_blank_summary() {
        let form = CommitForm::new(&message("   ", ""), &two_files(), Some("main"), false);
        assert!(!form.can_commit());
        let single = [change("README.md", AppFileStatusDetail::Modified)];
        let form = CommitForm::new(&message("   ", ""), &single, Some("main"), false);
        assert!(!form.can_commit());
    }

    #[test]
    fn requires_an_included_file() {
        let files: Vec<_> = two_files()
            .iter()
            .map(|file| file.with_include_all(false))
            .collect();
        let form = CommitForm::new(&message("Fix it", ""), &files, Some("main"), false);
        assert!(!form.can_commit());
        assert_eq!(form.blocker(), Some(CommitBlocker::NoIncludedFile));
        assert_eq!(
            CommitBlocker::NoIncludedFile.message(),
            "Select one or more files to commit"
        );
        let empty = CommitForm::new(&message("Fix it", ""), &[], Some("main"), false);
        assert!(!empty.can_commit());
        assert_eq!(empty.blocker(), None);
    }

    #[test]
    fn stays_disabled_while_committing() {
        let form = CommitForm::new(&message("Fix it", ""), &two_files(), Some("main"), true);
        assert!(form.is_committing());
        assert!(!form.can_commit());
        assert_eq!(form.blocker(), Some(CommitBlocker::Committing));
        assert_eq!(CommitBlocker::Committing.message(), "Committing changes…");
        assert_eq!(form.button_label().text(), "Committing 2 files to main");
    }

    #[test]
    fn labels_the_button_with_the_file_count_and_branch() {
        let label = |files: &[WorkingDirectoryFileChange], branch| {
            CommitForm::new(&message("", ""), files, branch, false).button_label()
        };
        let several = label(&two_files(), Some("main"));
        assert_eq!(several.action, "Commit 2 files to ");
        assert_eq!(several.branch.as_deref(), Some("main"));
        let single = [change("README.md", AppFileStatusDetail::Modified)];
        assert_eq!(label(&single, Some("main")).text(), "Commit 1 file to main");
        assert_eq!(label(&[], Some("main")).text(), "Commit to main");
        assert_eq!(label(&two_files(), None).text(), "Commit");
    }

    #[test]
    fn hints_at_long_summaries() {
        let long = "x".repeat(51);
        let form = CommitForm::new(&message(&long, ""), &two_files(), None, false);
        assert!(form.is_summary_too_long());
        let ideal = "x".repeat(50);
        let form = CommitForm::new(&message(&ideal, ""), &two_files(), None, false);
        assert!(!form.is_summary_too_long());
    }

    #[test]
    fn names_the_branch_that_receives_the_commit() {
        let unborn = Tip::Unborn {
            reference: "main".to_owned(),
        };
        assert_eq!(commit_branch_name(&unborn), Some("main"));
        let sha = CommitSha::new("0123456789abcdef0123456789abcdef01234567").unwrap();
        assert_eq!(commit_branch_name(&Tip::Detached { sha }), None);
        assert_eq!(commit_branch_name(&Tip::Unknown), None);
    }
}
