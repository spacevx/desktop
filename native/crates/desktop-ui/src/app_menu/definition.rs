use super::{accelerator::Accelerator, availability::Rule};
use crate::actions::Command;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ItemDefinition {
    pub(crate) label: &'static str,
    pub(crate) command: Command,
    pub(crate) accelerator: Option<Accelerator>,
    pub(crate) rule: Rule,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EntryDefinition {
    Item(ItemDefinition),
    Separator,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MenuScope {
    Application,
    Repository,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct MenuDefinition {
    pub(crate) label: &'static str,
    pub(crate) scope: MenuScope,
    pub(crate) entries: &'static [EntryDefinition],
}

const SEPARATOR: EntryDefinition = EntryDefinition::Separator;

const fn item(
    label: &'static str,
    command: Command,
    accelerator: &'static str,
    rule: Rule,
) -> EntryDefinition {
    EntryDefinition::Item(ItemDefinition {
        label,
        command,
        accelerator: Some(Accelerator::new(accelerator)),
        rule,
    })
}

const fn plain(label: &'static str, command: Command, rule: Rule) -> EntryDefinition {
    EntryDefinition::Item(ItemDefinition {
        label,
        command,
        accelerator: None,
        rule,
    })
}

const fn unported(
    label: &'static str,
    command: Command,
    accelerator: &'static str,
) -> EntryDefinition {
    item(label, command, accelerator, Rule::Unported)
}

const fn text(label: &'static str, command: Command, accelerator: &'static str) -> EntryDefinition {
    item(label, command, accelerator, Rule::TextInput)
}

const FILE: &[EntryDefinition] = &[
    item(
        "New &repository…",
        Command::NewRepository,
        "CmdOrCtrl+N",
        Rule::WithoutPopup,
    ),
    SEPARATOR,
    item(
        "Add &local repository…",
        Command::AddLocalRepository,
        "CmdOrCtrl+O",
        Rule::WithoutPopup,
    ),
    item(
        "Clo&ne repository…",
        Command::CloneRepository,
        "CmdOrCtrl+Shift+O",
        Rule::WithoutPopup,
    ),
    SEPARATOR,
    item(
        "&Options…",
        Command::ShowPreferences,
        "CmdOrCtrl+,",
        Rule::WithoutPopup,
    ),
    SEPARATOR,
    item("E&xit", Command::Quit, "Alt+F4", Rule::Always),
];

const EDIT: &[EntryDefinition] = &[
    text("&Undo", Command::Undo, "CommandOrControl+Z"),
    text("&Redo", Command::Redo, "Control+Y"),
    SEPARATOR,
    text("Cu&t", Command::Cut, "CommandOrControl+X"),
    text("&Copy", Command::Copy, "CommandOrControl+C"),
    text("&Paste", Command::Paste, "CommandOrControl+V"),
    text("Select &all", Command::SelectAll, "CmdOrCtrl+A"),
    SEPARATOR,
    unported("&Find", Command::Find, "CmdOrCtrl+F"),
];

const VIEW: &[EntryDefinition] = &[
    item(
        "&Changes",
        Command::ShowChanges,
        "CmdOrCtrl+1",
        Rule::Repository,
    ),
    item(
        "&History",
        Command::ShowHistory,
        "CmdOrCtrl+2",
        Rule::Repository,
    ),
    item(
        "Repository &list",
        Command::ShowRepositoryList,
        "CmdOrCtrl+T",
        Rule::RepositoryList,
    ),
    item(
        "&Branches list",
        Command::ShowBranchesList,
        "CmdOrCtrl+B",
        Rule::Repository,
    ),
    item(
        "Wor&ktrees list",
        Command::ShowWorktreesList,
        "CmdOrCtrl+Alt+W",
        Rule::Repository,
    ),
    SEPARATOR,
    item(
        "Go to &Summary",
        Command::GoToCommitMessage,
        "CmdOrCtrl+G",
        Rule::Repository,
    ),
    item(
        "Sho&w stashed changes",
        Command::ToggleStashedChanges,
        "Ctrl+H",
        Rule::ToggleStashedChanges,
    ),
    item(
        "Hide Toggle Chan&ges Filter",
        Command::ToggleChangesFilter,
        "CmdOrCtrl+L",
        Rule::Repository,
    ),
    item(
        "Toggle &full screen",
        Command::ToggleFullScreen,
        "F11",
        Rule::Always,
    ),
    SEPARATOR,
    unported("Reset zoom", Command::ResetZoom, "CmdOrCtrl+0"),
    unported("Zoom in", Command::ZoomIn, "CmdOrCtrl+="),
    unported("Zoom out", Command::ZoomOut, "CmdOrCtrl+-"),
    unported(
        "Expand active resizable",
        Command::ExpandActiveResizable,
        "CmdOrCtrl+9",
    ),
    unported(
        "Contract active resizable",
        Command::ContractActiveResizable,
        "CmdOrCtrl+8",
    ),
];

const REPOSITORY: &[EntryDefinition] = &[
    item("P&ush", Command::Push, "CmdOrCtrl+P", Rule::Push),
    item("Pu&ll", Command::Pull, "CmdOrCtrl+Shift+P", Rule::Pull),
    item("&Fetch", Command::Fetch, "CmdOrCtrl+Shift+T", Rule::Fetch),
    item(
        "&Remove…",
        Command::RemoveRepository,
        "CmdOrCtrl+Backspace",
        Rule::RemoveRepository,
    ),
    SEPARATOR,
    unported(
        "&View on GitHub",
        Command::ViewRepositoryOnGitHub,
        "CmdOrCtrl+Shift+G",
    ),
    item(
        "O&pen in shell",
        Command::OpenInShell,
        "Ctrl+`",
        Rule::Repository,
    ),
    item(
        "Show in E&xplorer",
        Command::ShowInExplorer,
        "CmdOrCtrl+Shift+F",
        Rule::Repository,
    ),
    item(
        "&Open in external editor",
        Command::OpenInExternalEditor,
        "CmdOrCtrl+Shift+A",
        Rule::Repository,
    ),
    item(
        "Open &with…",
        Command::OpenWithExternalEditor,
        "CmdOrCtrl+Shift+Alt+A",
        Rule::Repository,
    ),
    SEPARATOR,
    unported(
        "Create &issue on GitHub",
        Command::CreateIssueOnGitHub,
        "CmdOrCtrl+I",
    ),
    SEPARATOR,
    item(
        "New work&tree…",
        Command::NewWorktree,
        "CmdOrCtrl+Shift+W",
        Rule::Repository,
    ),
    SEPARATOR,
    plain(
        "Repository &settings…",
        Command::ShowRepositorySettings,
        Rule::Unported,
    ),
];

const BRANCH: &[EntryDefinition] = &[
    item(
        "New &branch…",
        Command::NewBranch,
        "CmdOrCtrl+Shift+N",
        Rule::CreateBranch,
    ),
    item(
        "&Rename…",
        Command::RenameBranch,
        "CmdOrCtrl+Shift+R",
        Rule::RenameBranch,
    ),
    item(
        "&Delete…",
        Command::DeleteBranch,
        "CmdOrCtrl+Shift+D",
        Rule::DeleteBranch,
    ),
    SEPARATOR,
    item(
        "Discard all changes…",
        Command::DiscardAllChanges,
        "CmdOrCtrl+Shift+Backspace",
        Rule::DiscardAllChanges,
    ),
    item(
        "&Stash all changes…",
        Command::StashAllChanges,
        "CmdOrCtrl+Shift+S",
        Rule::StashAllChanges,
    ),
    SEPARATOR,
    item(
        "&Update from default branch",
        Command::UpdateFromDefaultBranch,
        "CmdOrCtrl+Shift+U",
        Rule::UpdateFromDefaultBranch,
    ),
    item(
        "&Compare to branch",
        Command::CompareToBranch,
        "CmdOrCtrl+Shift+B",
        Rule::CompareToBranch,
    ),
    item(
        "&Merge into current branch…",
        Command::MergeBranch,
        "CmdOrCtrl+Shift+M",
        Rule::MergeIntoBranch,
    ),
    item(
        "Squas&h and merge into current branch…",
        Command::SquashAndMergeBranch,
        "CmdOrCtrl+Shift+H",
        Rule::MergeIntoBranch,
    ),
    item(
        "R&ebase current branch…",
        Command::RebaseBranch,
        "CmdOrCtrl+Shift+E",
        Rule::MergeIntoBranch,
    ),
    SEPARATOR,
    unported(
        "Compare on &GitHub",
        Command::CompareOnGitHub,
        "CmdOrCtrl+Shift+C",
    ),
    unported(
        "View branch on GitHub",
        Command::ViewBranchOnGitHub,
        "CmdOrCtrl+Alt+B",
    ),
    unported(
        "Preview pull request",
        Command::PreviewPullRequest,
        "CmdOrCtrl+Alt+P",
    ),
    unported(
        "Create &pull request",
        Command::CreatePullRequest,
        "CmdOrCtrl+R",
    ),
];

const HELP: &[EntryDefinition] = &[
    plain("Report issue…", Command::ReportIssue, Rule::Always),
    plain(
        "&Contact GitHub support…",
        Command::ContactSupport,
        Rule::Always,
    ),
    plain("Show User Guides", Command::ShowUserGuides, Rule::Always),
    plain(
        "Show keyboard shortcuts",
        Command::ShowKeyboardShortcuts,
        Rule::Always,
    ),
    plain("S&how logs in Explorer", Command::ShowLogs, Rule::Unported),
    SEPARATOR,
    plain("&About GitHub Desktop", Command::ShowAbout, Rule::Unported),
];

const fn menu(
    label: &'static str,
    scope: MenuScope,
    entries: &'static [EntryDefinition],
) -> MenuDefinition {
    MenuDefinition {
        label,
        scope,
        entries,
    }
}

pub(crate) const MENUS: [MenuDefinition; 6] = [
    menu("&File", MenuScope::Application, FILE),
    menu("&Edit", MenuScope::Application, EDIT),
    menu("&View", MenuScope::Application, VIEW),
    menu("&Repository", MenuScope::Repository, REPOSITORY),
    menu("&Branch", MenuScope::Repository, BRANCH),
    menu("&Help", MenuScope::Application, HELP),
];

pub(crate) fn items() -> impl Iterator<Item = &'static ItemDefinition> {
    MENUS
        .iter()
        .flat_map(|menu| menu.entries)
        .filter_map(|entry| match entry {
            EntryDefinition::Item(item) => Some(item),
            EntryDefinition::Separator => None,
        })
}

pub(crate) fn item_for(command: Command) -> Option<&'static ItemDefinition> {
    items().find(|item| item.command == command)
}

#[cfg(test)]
mod tests;
