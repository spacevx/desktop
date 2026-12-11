use desktop_kit::{Checkbox, RadioButton, RadioGroup, RadioSelection, Theme};
use desktop_state::{Confirmation, FilteredCommitConfirmation, UncommittedChangesStrategy};
use gpui_kit::{Context, Div, ParentElement, Styled};

use super::{
    dialog::PreferencesDialog,
    layout::{checkbox_value, heading, section, tab_content},
};

const CONFIRMATIONS: [(Confirmation, &str); 6] = [
    (Confirmation::DiscardChanges, "Discarding changes"),
    (
        Confirmation::DiscardChangesPermanently,
        "Discarding changes permanently",
    ),
    (Confirmation::DiscardStash, "Discarding stash"),
    (Confirmation::CheckoutCommit, "Checking out a commit"),
    (Confirmation::ForcePush, "Force pushing"),
    (Confirmation::UndoCommit, "Undo commit"),
];

impl PreferencesDialog {
    fn confirmation(
        &self,
        index: usize,
        confirmation: Confirmation,
        label: &'static str,
        cx: &Context<'_, Self>,
    ) -> Checkbox {
        Checkbox::new(("confirmation", index), label)
            .value(checkbox_value(
                self.prompts.confirmations.is_asking(confirmation),
            ))
            .on_change(Self::toggle(cx, move |this, is_on| {
                this.prompts.confirmations.set(confirmation, is_on);
            }))
    }

    fn confirmations(&self, cx: &Context<'_, Self>) -> Div {
        let tokens = Theme::tokens(cx);
        let repository = Checkbox::new("confirm-repository-removal", "Removing repositories")
            .value(checkbox_value(
                self.draft.prompts.is_confirming_repository_removal,
            ))
            .on_change(Self::toggle(cx, |this, is_on| {
                this.draft.prompts.is_confirming_repository_removal = is_on;
            }));
        let worktrees = Checkbox::new("confirm-worktree-removal", "Removing worktrees")
            .value(checkbox_value(self.prompts.is_confirming_worktree_removal))
            .on_change(Self::toggle(cx, |this, is_on| {
                this.prompts.is_confirming_worktree_removal = is_on;
            }));
        let is_asking_filtered = self.prompts.filtered_commit == FilteredCommitConfirmation::Ask;
        let filtered = Checkbox::new(
            "confirm-filtered-commit",
            "Committing changes hidden by filter",
        )
        .value(checkbox_value(is_asking_filtered))
        .on_change(Self::toggle(cx, |this, is_on| {
            this.prompts.filtered_commit = if is_on {
                FilteredCommitConfirmation::Ask
            } else {
                FilteredCommitConfirmation::Skip
            };
        }));
        let confirmations =
            CONFIRMATIONS
                .iter()
                .enumerate()
                .map(|(index, (confirmation, label))| {
                    self.confirmation(index, *confirmation, label, cx)
                });
        section(tokens)
            .child(heading("Show a confirmation dialog before...", tokens).mb_0())
            .child(repository)
            .children(confirmations)
            .child(worktrees)
            .child(filtered)
    }

    fn switch_branch(&self, cx: &Context<'_, Self>) -> Div {
        let tokens = Theme::tokens(cx);
        let selected = self.draft.prompts.uncommitted_changes;
        let group = UncommittedChangesStrategy::ALL
            .iter()
            .copied()
            .enumerate()
            .fold(
                RadioGroup::new("uncommitted-changes-strategy"),
                |group, (index, strategy)| {
                    let selection = if strategy == selected {
                        RadioSelection::Selected
                    } else {
                        RadioSelection::Unselected
                    };
                    group.button(
                        RadioButton::new(("uncommitted-changes", index), strategy.label())
                            .selection(selection)
                            .on_select(Self::callback(cx, move |this, cx| {
                                this.draft.prompts.uncommitted_changes = strategy;
                                cx.notify();
                            })),
                    )
                },
            );
        section(tokens)
            .child(heading("If I have changes and I switch branches...", tokens).mb_0())
            .child(group)
    }

    fn commit_length(&self, cx: &Context<'_, Self>) -> Div {
        let tokens = Theme::tokens(cx);
        let warning = Checkbox::new("show-commit-length-warning", "Show commit length warning")
            .value(checkbox_value(
                self.draft.prompts.shows_commit_length_warning,
            ))
            .on_change(Self::toggle(cx, |this, is_on| {
                this.draft.prompts.shows_commit_length_warning = is_on;
            }));
        section(tokens)
            .child(heading("Commit Length", tokens).mb_0())
            .child(warning)
    }

    pub(super) fn render_prompts(&self, cx: &Context<'_, Self>) -> Div {
        let tokens = Theme::tokens(cx);
        tab_content(tokens)
            .child(self.confirmations(cx))
            .child(self.switch_branch(cx))
            .child(self.commit_length(cx))
    }
}
