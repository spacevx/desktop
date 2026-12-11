use std::path::PathBuf;

const LOCAL_BRANCH_PREFIX: &str = "refs/heads/";
const SHORT_SHA_LENGTH: usize = 7;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WorktreeKind {
    Main,
    Linked,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct WorktreeEntry {
    pub path: PathBuf,
    pub head: String,
    pub branch: Option<String>,
    pub is_detached: bool,
    pub kind: WorktreeKind,
    pub is_locked: bool,
    pub is_prunable: bool,
}

impl WorktreeEntry {
    pub fn display_name(&self) -> String {
        self.path.file_name().map_or_else(
            || self.path.display().to_string(),
            |name| name.to_string_lossy().into_owned(),
        )
    }

    pub fn branch_name(&self) -> Option<&str> {
        let branch = self.branch.as_deref()?;
        Some(branch.strip_prefix(LOCAL_BRANCH_PREFIX).unwrap_or(branch))
    }

    pub fn description(&self) -> String {
        self.branch_name().map_or_else(
            || self.head.chars().take(SHORT_SHA_LENGTH).collect(),
            str::to_owned,
        )
    }

    pub fn accessibility_label(&self) -> String {
        let missing = if self.is_prunable { ", missing" } else { "" };
        format!("{}{missing}, {}", self.display_name(), self.description())
    }

    pub const fn is_main(&self) -> bool {
        matches!(self.kind, WorktreeKind::Main)
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{WorktreeEntry, WorktreeKind};

    fn entry(path: &str, branch: Option<&str>) -> WorktreeEntry {
        WorktreeEntry {
            path: PathBuf::from(path),
            head: "0123456789abcdef0123456789abcdef01234567".to_owned(),
            branch: branch.map(str::to_owned),
            is_detached: branch.is_none(),
            kind: WorktreeKind::Linked,
            is_locked: false,
            is_prunable: false,
        }
    }

    #[test]
    fn names_a_worktree_after_its_folder() {
        let worktree = entry(r"C:\work\feature-x", Some("refs/heads/feature/x"));
        assert_eq!(worktree.display_name(), "feature-x");
        assert_eq!(worktree.description(), "feature/x");
        assert_eq!(worktree.accessibility_label(), "feature-x, feature/x");
    }

    #[test]
    fn describes_a_detached_worktree_by_its_short_sha() {
        let mut worktree = entry(r"C:\work\detached", None);
        worktree.is_prunable = true;
        assert_eq!(worktree.description(), "0123456");
        assert_eq!(worktree.accessibility_label(), "detached, missing, 0123456");
    }
}
