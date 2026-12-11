#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ManualConflictResolution {
    Theirs,
    Ours,
}

impl ManualConflictResolution {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Theirs => "theirs",
            Self::Ours => "ours",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ManualConflictResolution;

    #[test]
    fn names_the_side_git_checks_out() {
        assert_eq!(ManualConflictResolution::Theirs.as_str(), "theirs");
        assert_eq!(ManualConflictResolution::Ours.as_str(), "ours");
    }
}
