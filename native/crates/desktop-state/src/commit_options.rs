mod automatic_push;
mod push_preference;

use desktop_git::{CommitFlag, HookVerification};
use desktop_models::CommitContext;

pub use self::automatic_push::{
    AutomaticPushContext, branch_to_push_after_commit, verify_branch_to_push,
};
pub(crate) use self::push_preference::store_push_after_commit;
pub use self::push_preference::{load_push_after_commit, push_after_commit_key};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SignOff {
    #[default]
    Omitted,
    Added,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum EmptyCommit {
    #[default]
    Refused,
    Allowed,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PushAfterCommit {
    #[default]
    Disabled,
    Enabled,
}

impl PushAfterCommit {
    pub const fn from_enabled(is_enabled: bool) -> Self {
        if is_enabled {
            Self::Enabled
        } else {
            Self::Disabled
        }
    }

    pub const fn is_enabled(self) -> bool {
        matches!(self, Self::Enabled)
    }

    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            Self::Enabled => Self::Disabled,
            Self::Disabled => Self::Enabled,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct CommitOptions {
    pub hooks: HookVerification,
    pub sign_off: SignOff,
    pub empty_commit: EmptyCommit,
    pub push_after_commit: PushAfterCommit,
}

impl CommitOptions {
    pub const fn is_skipping_hooks(self) -> bool {
        matches!(self.hooks, HookVerification::Skip)
    }

    pub const fn is_signing_off(self) -> bool {
        matches!(self.sign_off, SignOff::Added)
    }

    pub const fn is_allowing_empty(self) -> bool {
        matches!(self.empty_commit, EmptyCommit::Allowed)
    }

    pub const fn is_pushing_after_commit(self) -> bool {
        self.push_after_commit.is_enabled()
    }

    #[must_use]
    pub const fn with_hooks_toggled(mut self) -> Self {
        self.hooks = match self.hooks {
            HookVerification::Run => HookVerification::Skip,
            HookVerification::Skip => HookVerification::Run,
        };
        self
    }

    #[must_use]
    pub const fn with_sign_off_toggled(mut self) -> Self {
        self.sign_off = match self.sign_off {
            SignOff::Omitted => SignOff::Added,
            SignOff::Added => SignOff::Omitted,
        };
        self
    }

    #[must_use]
    pub const fn with_empty_commit_toggled(mut self) -> Self {
        self.empty_commit = match self.empty_commit {
            EmptyCommit::Refused => EmptyCommit::Allowed,
            EmptyCommit::Allowed => EmptyCommit::Refused,
        };
        self
    }

    #[must_use]
    pub const fn with_push_after_commit(mut self, push: PushAfterCommit) -> Self {
        self.push_after_commit = push;
        self
    }

    #[must_use]
    pub const fn after_commit(mut self) -> Self {
        self.empty_commit = EmptyCommit::Refused;
        self
    }

    pub const fn is_default(self) -> bool {
        !self.is_skipping_hooks()
            && !self.is_signing_off()
            && !self.is_allowing_empty()
            && !self.is_pushing_after_commit()
    }
}

pub fn commit_flags(context: &CommitContext, options: CommitOptions) -> Vec<CommitFlag> {
    let amend = context.is_amend.then_some(CommitFlag::Amend);
    let no_verify = options.is_skipping_hooks().then_some(CommitFlag::NoVerify);
    let sign_off = options.is_signing_off().then_some(CommitFlag::SignOff);
    let allow_empty = options
        .is_allowing_empty()
        .then_some(CommitFlag::AllowEmpty);
    [amend, no_verify, sign_off, allow_empty]
        .into_iter()
        .flatten()
        .collect()
}

#[cfg(test)]
mod tests;
