use desktop_state::ChangesFilterVisibility;

use super::{
    BranchPlacement, MenuContext, RepositoryStatus, Rule, Selection, StashStatus, TipKind,
};
use crate::actions::Command;

const COMMAND: Command = Command::Quit;

fn status(tip: TipKind) -> RepositoryStatus {
    RepositoryStatus {
        tip,
        has_remote: true,
        is_network_action_in_progress: false,
        stash: StashStatus::default(),
        branch: BranchPlacement::default(),
    }
}

fn with_repository(status: RepositoryStatus) -> MenuContext {
    MenuContext {
        has_popup: false,
        has_repositories: true,
        selection: Selection::Repository(status),
        text_commands: Vec::new(),
        changes_filter: ChangesFilterVisibility::Shown,
        ..MenuContext::default()
    }
}

fn with_popup(context: MenuContext) -> MenuContext {
    MenuContext {
        has_popup: true,
        ..context
    }
}

fn allowed(context: &MenuContext, rules: &[Rule]) -> Vec<bool> {
    rules
        .iter()
        .map(|rule| context.allows(*rule, COMMAND))
        .collect()
}

#[test]
fn unported_items_are_never_enabled_and_plain_ones_always_are() {
    let contexts = [
        MenuContext::default(),
        with_repository(status(TipKind::Published)),
        with_popup(with_repository(status(TipKind::Published))),
    ];
    for context in contexts {
        assert!(!context.allows(Rule::Unported, COMMAND));
        assert!(context.allows(Rule::Always, COMMAND));
    }
}

#[test]
fn without_a_repository_only_application_items_are_enabled() {
    let context = MenuContext::default();
    assert!(context.allows(Rule::WithoutPopup, COMMAND));
    let repository_rules = [
        Rule::RepositoryList,
        Rule::Repository,
        Rule::RemoveRepository,
        Rule::Push,
        Rule::Pull,
        Rule::Fetch,
    ];
    assert_eq!(allowed(&context, &repository_rules), [false; 6]);
    assert!(!context.has_active_repository());
}

#[test]
fn the_repository_list_needs_at_least_one_repository() {
    let context = MenuContext {
        has_repositories: true,
        ..MenuContext::default()
    };
    assert!(context.allows(Rule::RepositoryList, COMMAND));
    assert!(!context.allows(Rule::Repository, COMMAND));
    assert!(!with_popup(context).allows(Rule::RepositoryList, COMMAND));
}

#[test]
fn a_published_branch_enables_every_repository_item() {
    let context = with_repository(status(TipKind::Published));
    let rules = [
        Rule::WithoutPopup,
        Rule::RepositoryList,
        Rule::Repository,
        Rule::RemoveRepository,
        Rule::Push,
        Rule::Pull,
        Rule::Fetch,
    ];
    assert_eq!(allowed(&context, &rules), [true; 7]);
    assert!(context.has_active_repository());
}

#[test]
fn a_popup_disables_everything_it_covers() {
    let context = with_popup(with_repository(status(TipKind::Published)));
    let rules = [
        Rule::WithoutPopup,
        Rule::RepositoryList,
        Rule::Repository,
        Rule::RemoveRepository,
        Rule::Push,
        Rule::Pull,
        Rule::Fetch,
    ];
    assert_eq!(allowed(&context, &rules), [false; 7]);
    assert!(!context.has_active_repository());
}

#[test]
fn push_needs_a_branch_and_pull_needs_an_upstream() {
    let rules = [Rule::Push, Rule::Pull];
    let expectations = [
        (TipKind::Unknown, [true, false]),
        (TipKind::Unborn, [false, false]),
        (TipKind::Detached, [false, false]),
        (TipKind::Unpublished, [true, false]),
        (TipKind::Published, [true, true]),
    ];
    for (tip, expected) in expectations {
        let context = with_repository(status(tip));
        assert_eq!(allowed(&context, &rules), expected, "{tip:?}");
    }
}

#[test]
fn fetch_needs_a_remote() {
    let without_remote = with_repository(RepositoryStatus {
        has_remote: false,
        ..status(TipKind::Unpublished)
    });
    assert!(!without_remote.allows(Rule::Fetch, COMMAND));
    assert!(without_remote.allows(Rule::Push, COMMAND));
    assert!(with_repository(status(TipKind::Detached)).allows(Rule::Fetch, COMMAND));
}

#[test]
fn a_running_network_action_disables_push_pull_and_fetch() {
    let context = with_repository(RepositoryStatus {
        is_network_action_in_progress: true,
        ..status(TipKind::Published)
    });
    let rules = [Rule::Push, Rule::Pull, Rule::Fetch];
    assert_eq!(allowed(&context, &rules), [false; 3]);
    assert!(context.allows(Rule::Repository, COMMAND));
    assert!(context.allows(Rule::RemoveRepository, COMMAND));
}

#[test]
fn a_missing_repository_can_only_be_removed() {
    let context = MenuContext {
        has_repositories: true,
        selection: Selection::MissingRepository,
        ..MenuContext::default()
    };
    assert!(context.allows(Rule::RemoveRepository, COMMAND));
    assert!(context.allows(Rule::RepositoryList, COMMAND));
    let rules = [Rule::Repository, Rule::Push, Rule::Pull, Rule::Fetch];
    assert_eq!(allowed(&context, &rules), [false; 4]);
    assert!(!context.has_active_repository());
    assert!(!with_popup(context).allows(Rule::RemoveRepository, COMMAND));
}

#[test]
fn text_commands_follow_the_focused_input() {
    let context = MenuContext {
        text_commands: vec![Command::Copy, Command::SelectAll],
        ..MenuContext::default()
    };
    assert!(context.allows(Rule::TextInput, Command::Copy));
    assert!(context.allows(Rule::TextInput, Command::SelectAll));
    assert!(!context.allows(Rule::TextInput, Command::Paste));
    assert!(!MenuContext::default().allows(Rule::TextInput, Command::Copy));
    assert!(with_popup(context).allows(Rule::TextInput, Command::Copy));
}
