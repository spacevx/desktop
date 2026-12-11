use gpui_kit::{Action, base::input};

pub(crate) trait MenuAction: Action {
    const COMMAND: Command;
}

macro_rules! menu_commands {
    (
        own: [$($own:ident),* $(,)?],
        forwarded: [$($forwarded:ident),* $(,)?] $(,)?
    ) => {
        gpui_kit::actions!(app_menu, [$($own),*]);

        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub(crate) enum Command {
            $($own,)*
            $($forwarded,)*
        }

        impl Command {
            pub(crate) const FORWARDED: &'static [Self] = &[$(Self::$forwarded),*];

            pub(crate) fn action(self) -> Box<dyn Action> {
                match self {
                    $(Self::$own => Box::new($own),)*
                    $(Self::$forwarded => Box::new(input::$forwarded),)*
                }
            }
        }

        $(
            impl MenuAction for $own {
                const COMMAND: Command = Command::$own;
            }
        )*
    };
}

menu_commands! {
    own: [
        NewRepository,
        AddLocalRepository,
        CloneRepository,
        ShowPreferences,
        Quit,
        Find,
        ShowChanges,
        ShowHistory,
        ShowRepositoryList,
        ShowBranchesList,
        ShowWorktreesList,
        GoToCommitMessage,
        ToggleStashedChanges,
        ToggleChangesFilter,
        ToggleFullScreen,
        ResetZoom,
        ZoomIn,
        ZoomOut,
        ExpandActiveResizable,
        ContractActiveResizable,
        Push,
        Pull,
        Fetch,
        RemoveRepository,
        ViewRepositoryOnGitHub,
        OpenInShell,
        ShowInExplorer,
        OpenInExternalEditor,
        OpenWithExternalEditor,
        CreateIssueOnGitHub,
        NewWorktree,
        ShowRepositorySettings,
        NewBranch,
        RenameBranch,
        DeleteBranch,
        DiscardAllChanges,
        StashAllChanges,
        UpdateFromDefaultBranch,
        CompareToBranch,
        MergeBranch,
        SquashAndMergeBranch,
        RebaseBranch,
        CompareOnGitHub,
        ViewBranchOnGitHub,
        PreviewPullRequest,
        CreatePullRequest,
        ReportIssue,
        ContactSupport,
        ShowUserGuides,
        ShowKeyboardShortcuts,
        ShowLogs,
        ShowAbout,
    ],
    forwarded: [Undo, Redo, Cut, Copy, Paste, SelectAll],
}

impl Command {
    pub(crate) fn is_forwarded(self) -> bool {
        Self::FORWARDED.contains(&self)
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::base::input;

    use super::{Command, MenuAction, NewRepository, Push};

    #[test]
    fn own_commands_dispatch_their_own_action() {
        assert!(Command::Push.action().partial_eq(&Push));
        assert_eq!(
            <NewRepository as MenuAction>::COMMAND,
            Command::NewRepository
        );
        assert!(!Command::Push.is_forwarded());
    }

    #[test]
    fn text_commands_are_forwarded_to_the_input_actions() {
        assert!(Command::Undo.action().partial_eq(&input::Undo));
        assert!(Command::SelectAll.action().partial_eq(&input::SelectAll));
        assert_eq!(Command::FORWARDED.len(), 6);
        assert!(Command::Copy.is_forwarded());
    }
}
