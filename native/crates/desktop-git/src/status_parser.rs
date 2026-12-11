use std::sync::LazyLock;

use desktop_models::{
    FileEntry, GitStatusEntry, IndexState, OrdinaryChange, SubmoduleStatus, UnmergedEntry,
    UnmergedEntrySummary,
};
use regex::{Captures, Regex};

use crate::GitError;

const PARSER_NAME: &str = "parsePorcelainStatus";
const FIELD_SEPARATOR: u8 = 0;
const HEADER_PREFIX: &str = "# ";
const CHANGED_ENTRY_TYPE: char = '1';
const RENAMED_OR_COPIED_ENTRY_TYPE: char = '2';
const UNMERGED_ENTRY_TYPE: char = 'u';
const UNTRACKED_ENTRY_TYPE: char = '?';
const UNTRACKED_STATUS_CODE: &str = "??";
const UNTRACKED_SUBMODULE_STATUS_CODE: &str = "????";
const SUBMODULE_MARKER: char = 'S';

const CHANGED_ENTRY: &str = r"(?s)^1 ([MADRCUTX?!.]{2}) (N\.\.\.|S[C.][M.][U.]) ([0-9]+) ([0-9]+) ([0-9]+) ([a-f0-9]+) ([a-f0-9]+) (.*)$";
const RENAMED_OR_COPIED_ENTRY: &str = r"(?s)^2 ([MADRCUTX?!.]{2}) (N\.\.\.|S[C.][M.][U.]) ([0-9]+) ([0-9]+) ([0-9]+) ([a-f0-9]+) ([a-f0-9]+) ([RC][0-9]+) (.*)$";
const UNMERGED_ENTRY: &str = r"(?s)^u ([DAU]{2}) (N\.\.\.|S[C.][M.][U.]) ([0-9]+) ([0-9]+) ([0-9]+) ([0-9]+) ([a-f0-9]+) ([a-f0-9]+) ([a-f0-9]+) (.*)$";

static CHANGED_ENTRY_MATCHER: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(CHANGED_ENTRY).ok());
static RENAMED_OR_COPIED_ENTRY_MATCHER: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(RENAMED_OR_COPIED_ENTRY).ok());
static UNMERGED_ENTRY_MATCHER: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(UNMERGED_ENTRY).ok());

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct StatusHeader {
    pub value: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct StatusEntry {
    pub path: String,
    pub status_code: String,
    pub submodule_status_code: String,
    pub old_path: Option<String>,
    pub rename_or_copy_score: Option<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum StatusItem {
    Header(StatusHeader),
    Entry(StatusEntry),
}

impl StatusItem {
    pub const fn header(&self) -> Option<&StatusHeader> {
        match self {
            Self::Header(header) => Some(header),
            Self::Entry(_) => None,
        }
    }

    pub const fn entry(&self) -> Option<&StatusEntry> {
        match self {
            Self::Entry(entry) => Some(entry),
            Self::Header(_) => None,
        }
    }
}

pub fn parse_porcelain_status(output: &[u8]) -> Result<Vec<StatusItem>, GitError> {
    let mut items = Vec::new();
    let mut tokens = output.split(|byte| *byte == FIELD_SEPARATOR);
    while let Some(token) = tokens.next() {
        let field = String::from_utf8_lossy(token);
        if let Some(value) = field.strip_prefix(HEADER_PREFIX)
            && !value.is_empty()
        {
            items.push(StatusItem::Header(StatusHeader {
                value: value.to_owned(),
            }));
            continue;
        }
        let entry = match field.chars().next() {
            Some(CHANGED_ENTRY_TYPE) => Some(parse_changed_entry(&field)?),
            Some(RENAMED_OR_COPIED_ENTRY_TYPE) => {
                let old_path = tokens.next().map(String::from_utf8_lossy);
                Some(parse_renamed_or_copied_entry(&field, old_path.as_deref())?)
            }
            Some(UNMERGED_ENTRY_TYPE) => Some(parse_unmerged_entry(&field)?),
            Some(UNTRACKED_ENTRY_TYPE) => Some(parse_untracked_entry(&field)),
            Some(_) | None => None,
        };
        items.extend(entry.map(StatusItem::Entry));
    }
    Ok(items)
}

fn match_entry<'a>(
    matcher: &LazyLock<Option<Regex>>,
    field: &'a str,
    description: &str,
) -> Result<Captures<'a>, GitError> {
    matcher
        .as_ref()
        .and_then(|matcher| matcher.captures(field))
        .ok_or_else(|| {
            log::debug!("{description} parse error: {field}");
            GitError::unexpected(
                PARSER_NAME,
                format!("Failed to parse status line for {description}"),
            )
        })
}

fn group(captures: &Captures<'_>, index: usize) -> String {
    captures
        .get(index)
        .map_or_else(String::new, |group| group.as_str().to_owned())
}

fn parse_changed_entry(field: &str) -> Result<StatusEntry, GitError> {
    let captures = match_entry(&CHANGED_ENTRY_MATCHER, field, "changed entry")?;
    Ok(StatusEntry {
        status_code: group(&captures, 1),
        submodule_status_code: group(&captures, 2),
        path: group(&captures, 8),
        old_path: None,
        rename_or_copy_score: None,
    })
}

fn parse_renamed_or_copied_entry(
    field: &str,
    old_path: Option<&str>,
) -> Result<StatusEntry, GitError> {
    let captures = match_entry(
        &RENAMED_OR_COPIED_ENTRY_MATCHER,
        field,
        "renamed or copied entry",
    )?;
    let old_path = old_path.filter(|path| !path.is_empty()).ok_or_else(|| {
        GitError::unexpected(
            PARSER_NAME,
            "Failed to parse renamed or copied entry, could not parse old path",
        )
    })?;
    let score = group(&captures, 8);
    Ok(StatusEntry {
        status_code: group(&captures, 1),
        submodule_status_code: group(&captures, 2),
        old_path: Some(old_path.to_owned()),
        rename_or_copy_score: score.chars().skip(1).collect::<String>().parse().ok(),
        path: group(&captures, 9),
    })
}

fn parse_unmerged_entry(field: &str) -> Result<StatusEntry, GitError> {
    let captures = match_entry(&UNMERGED_ENTRY_MATCHER, field, "unmerged entry")?;
    Ok(StatusEntry {
        status_code: group(&captures, 1),
        submodule_status_code: group(&captures, 2),
        path: group(&captures, 10),
        old_path: None,
        rename_or_copy_score: None,
    })
}

fn parse_untracked_entry(field: &str) -> StatusEntry {
    StatusEntry {
        status_code: UNTRACKED_STATUS_CODE.to_owned(),
        submodule_status_code: UNTRACKED_SUBMODULE_STATUS_CODE.to_owned(),
        path: field.chars().skip(2).collect(),
        old_path: None,
        rename_or_copy_score: None,
    }
}

fn map_submodule_status(submodule_status_code: &str) -> Option<SubmoduleStatus> {
    let mut flags = submodule_status_code
        .strip_prefix(SUBMODULE_MARKER)?
        .chars();
    Some(SubmoduleStatus {
        has_commit_changed: flags.next() == Some('C'),
        has_modified_changes: flags.next() == Some('M'),
        has_untracked_changes: flags.next() == Some('U'),
    })
}

fn ordinary_change(status_code: &str) -> Option<(OrdinaryChange, GitStatusEntry, GitStatusEntry)> {
    use GitStatusEntry::{Added, Deleted, Modified, Unchanged};
    match status_code {
        ".M" => Some((OrdinaryChange::Modified, Unchanged, Modified)),
        "M." => Some((OrdinaryChange::Modified, Modified, Unchanged)),
        ".A" => Some((OrdinaryChange::Added, Unchanged, Added)),
        "A." => Some((OrdinaryChange::Added, Added, Unchanged)),
        ".D" => Some((OrdinaryChange::Deleted, Unchanged, Deleted)),
        "D." => Some((OrdinaryChange::Deleted, Deleted, Unchanged)),
        "AD" => Some((OrdinaryChange::Added, Added, Deleted)),
        "AM" => Some((OrdinaryChange::Added, Added, Modified)),
        _ => None,
    }
}

fn renamed_state(status_code: &str) -> Option<(GitStatusEntry, GitStatusEntry)> {
    use GitStatusEntry::{Deleted, Modified, Renamed, Unchanged};
    match status_code {
        "R." => Some((Renamed, Unchanged)),
        ".R" => Some((Unchanged, Renamed)),
        "RM" => Some((Renamed, Modified)),
        "RD" => Some((Renamed, Deleted)),
        _ => None,
    }
}

fn copied_state(status_code: &str) -> Option<(GitStatusEntry, GitStatusEntry)> {
    use GitStatusEntry::{Copied, Unchanged};
    match status_code {
        "C." => Some((Copied, Unchanged)),
        ".C" => Some((Unchanged, Copied)),
        _ => None,
    }
}

fn unmerged_summary(status_code: &str) -> Option<UnmergedEntrySummary> {
    match status_code {
        "DD" => Some(UnmergedEntrySummary::BothDeleted),
        "AU" => Some(UnmergedEntrySummary::AddedByUs),
        "UD" => Some(UnmergedEntrySummary::DeletedByThem),
        "UA" => Some(UnmergedEntrySummary::AddedByThem),
        "DU" => Some(UnmergedEntrySummary::DeletedByUs),
        "AA" => Some(UnmergedEntrySummary::BothAdded),
        "UU" => Some(UnmergedEntrySummary::BothModified),
        _ => None,
    }
}

pub(crate) fn is_conflict_status_code(status_code: &str) -> bool {
    unmerged_summary(status_code).is_some()
}

pub fn map_status(
    status_code: &str,
    submodule_status_code: &str,
    rename_or_copy_score: Option<u8>,
) -> FileEntry {
    let submodule_status = map_submodule_status(submodule_status_code);
    let state = |(index, working_tree): (GitStatusEntry, GitStatusEntry)| IndexState {
        index: Some(index),
        working_tree: Some(working_tree),
        submodule_status,
    };
    if status_code == UNTRACKED_STATUS_CODE {
        return FileEntry::Untracked { submodule_status };
    }
    if let Some((change, index, working_tree)) = ordinary_change(status_code) {
        return FileEntry::Ordinary {
            change,
            state: state((index, working_tree)),
        };
    }
    if let Some(renamed) = renamed_state(status_code) {
        return FileEntry::Renamed {
            state: state(renamed),
            score: rename_or_copy_score,
        };
    }
    if let Some(copied) = copied_state(status_code) {
        return FileEntry::Copied {
            state: state(copied),
            score: None,
        };
    }
    if let Some(action) = unmerged_summary(status_code) {
        return FileEntry::Conflicted(UnmergedEntry::new(action, submodule_status));
    }
    FileEntry::Ordinary {
        change: OrdinaryChange::Modified,
        state: IndexState {
            index: None,
            working_tree: None,
            submodule_status,
        },
    }
}

#[cfg(test)]
mod tests;
