use desktop_git::{CommitFlag, HookVerification};
use desktop_models::CommitContext;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct CommitOptions {
    pub hooks: HookVerification,
}

impl CommitOptions {
    pub const fn is_skipping_hooks(self) -> bool {
        matches!(self.hooks, HookVerification::Skip)
    }

    #[must_use]
    pub const fn with_hooks_toggled(self) -> Self {
        let hooks = match self.hooks {
            HookVerification::Run => HookVerification::Skip,
            HookVerification::Skip => HookVerification::Run,
        };
        Self { hooks }
    }

    pub const fn is_default(self) -> bool {
        !self.is_skipping_hooks()
    }
}

pub fn commit_flags(context: &CommitContext, hooks: HookVerification) -> Vec<CommitFlag> {
    let amend = context.is_amend.then_some(CommitFlag::Amend);
    let no_verify = match hooks {
        HookVerification::Run => None,
        HookVerification::Skip => Some(CommitFlag::NoVerify),
    };
    amend.into_iter().chain(no_verify).collect()
}

#[cfg(test)]
mod tests {
    use desktop_git::{CommitFlag, HookVerification};
    use desktop_models::CommitContext;

    use super::{CommitOptions, commit_flags};

    #[test]
    fn toggles_the_hook_verification() {
        let options = CommitOptions::default();
        assert!(!options.is_skipping_hooks());
        assert!(options.is_default());
        let toggled = options.with_hooks_toggled();
        assert!(toggled.is_skipping_hooks());
        assert!(!toggled.is_default());
        assert_eq!(toggled.with_hooks_toggled(), options);
    }

    #[test]
    fn passes_no_verify_when_bypassing_hooks() {
        let amend = CommitContext {
            is_amend: true,
            ..CommitContext::default()
        };
        assert_eq!(
            commit_flags(&CommitContext::default(), HookVerification::Run),
            Vec::<CommitFlag>::new()
        );
        assert_eq!(
            commit_flags(&CommitContext::default(), HookVerification::Skip),
            [CommitFlag::NoVerify]
        );
        assert_eq!(
            commit_flags(&amend, HookVerification::Skip),
            [CommitFlag::Amend, CommitFlag::NoVerify]
        );
    }
}
