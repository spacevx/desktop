use desktop_models::{
    AppFileStatus, AppFileStatusDetail, CommittedFileChange, Repository, SubmoduleStatus,
};

use crate::{Git, GitCommand, GitError};

const PARSER_NAME: &str = "parseRawLogWithNumstat";
const SUBMODULE_FILE_MODE: &str = "160000";
const RAW_ENTRY_PREFIX: char = ':';
const BINARY_LINE_COUNT: &str = "-";
const EXACT_RENAME: &str = "R100";
const RENAME_CODE: char = 'R';
const COPY_CODE: char = 'C';
const RENAME_NUMSTAT_PATH_FIELDS: usize = 2;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChangesetData {
    pub files: Vec<CommittedFileChange>,
    pub lines_added: usize,
    pub lines_deleted: usize,
}

#[derive(Clone, Copy)]
struct FileModes<'a> {
    source: &'a str,
    destination: &'a str,
}

fn malformed(detail: &str) -> GitError {
    GitError::unexpected(PARSER_NAME, detail)
}

fn map_submodule_status_file_modes(status: &str, modes: FileModes<'_>) -> Option<SubmoduleStatus> {
    let is_source_submodule = modes.source == SUBMODULE_FILE_MODE;
    let is_destination_submodule = modes.destination == SUBMODULE_FILE_MODE;
    if is_source_submodule && is_destination_submodule && status == "M" {
        Some(SubmoduleStatus {
            has_commit_changed: true,
            ..SubmoduleStatus::default()
        })
    } else if (is_source_submodule && status == "D") || (is_destination_submodule && status == "A")
    {
        Some(SubmoduleStatus::default())
    } else {
        None
    }
}

fn has_similarity_score(status: &str, code: char) -> bool {
    status
        .chars()
        .zip(status.chars().skip(1))
        .any(|(current, next)| current == code && next.is_ascii_digit())
}

fn map_status_detail(status: &str, old_path: Option<&str>) -> AppFileStatusDetail {
    let renamed = |includes_modifications| {
        old_path.map(|old_path| AppFileStatusDetail::Renamed {
            old_path: old_path.to_owned(),
            includes_modifications,
        })
    };
    let copied = || {
        old_path.map(|old_path| AppFileStatusDetail::Copied {
            old_path: old_path.to_owned(),
            includes_modifications: false,
        })
    };
    let detail = match status {
        "M" => Some(AppFileStatusDetail::Modified),
        "A" => Some(AppFileStatusDetail::New),
        "?" => Some(AppFileStatusDetail::Untracked),
        "D" => Some(AppFileStatusDetail::Deleted),
        "R" => renamed(false),
        "C" => copied(),
        _ => None,
    };
    detail
        .or_else(|| {
            has_similarity_score(status, RENAME_CODE)
                .then(|| renamed(status != EXACT_RENAME))
                .flatten()
        })
        .or_else(|| {
            has_similarity_score(status, COPY_CODE)
                .then(copied)
                .flatten()
        })
        .unwrap_or(AppFileStatusDetail::Modified)
}

fn map_status(raw_status: &str, old_path: Option<&str>, modes: FileModes<'_>) -> AppFileStatus {
    let status = raw_status.trim();
    AppFileStatus::new(map_status_detail(status, old_path))
        .with_submodule_status(map_submodule_status_file_modes(status, modes))
}

fn has_old_path(status: &str) -> bool {
    status.starts_with(RENAME_CODE) || status.contains(COPY_CODE)
}

fn is_copy_or_rename(status: &AppFileStatus) -> bool {
    match status.detail {
        AppFileStatusDetail::Copied { .. } | AppFileStatusDetail::Renamed { .. } => true,
        AppFileStatusDetail::New
        | AppFileStatusDetail::Modified
        | AppFileStatusDetail::Deleted
        | AppFileStatusDetail::Conflicted(_)
        | AppFileStatusDetail::Untracked => false,
    }
}

fn parse_line_count(text: &str) -> Option<usize> {
    if text == BINARY_LINE_COUNT {
        return Some(0);
    }
    let is_number = !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    is_number.then(|| text.parse().ok()).flatten()
}

fn parse_numstat_line(line: &str) -> Option<(usize, usize)> {
    let mut fields = line.splitn(3, '\t');
    let added = parse_line_count(fields.next()?)?;
    let deleted = parse_line_count(fields.next()?)?;
    fields.next()?;
    Some((added, deleted))
}

struct RawEntry<'a> {
    status: &'a str,
    modes: FileModes<'a>,
}

fn parse_raw_entry(line: &str) -> Result<RawEntry<'_>, GitError> {
    let mut components = line.split(' ');
    let source = components.next().unwrap_or_default();
    let source = source.strip_prefix(RAW_ENTRY_PREFIX).unwrap_or(source);
    let destination = components
        .next()
        .ok_or_else(|| malformed("Invalid log output (dstMode)"))?;
    let status = components.next_back().unwrap_or(destination);
    Ok(RawEntry {
        status,
        modes: FileModes {
            source,
            destination,
        },
    })
}

#[derive(Clone, Copy)]
struct Commitishes<'a> {
    sha: &'a str,
    parent: &'a str,
}

fn parse_file_entry(
    lines: &[&str],
    index: &mut usize,
    commitishes: Commitishes<'_>,
) -> Result<CommittedFileChange, GitError> {
    let line = lines.get(*index).copied().unwrap_or_default();
    let entry = parse_raw_entry(line)?;
    let old_path = if has_old_path(entry.status) {
        *index += 1;
        let old_path = lines.get(*index).copied();
        Some(old_path.ok_or_else(|| malformed("Missing old path"))?)
    } else {
        None
    };
    *index += 1;
    let path = lines.get(*index).copied();
    let path = path.ok_or_else(|| malformed("Missing path"))?;
    Ok(CommittedFileChange {
        path: path.to_owned(),
        status: map_status(entry.status, old_path, entry.modes),
        commitish: commitishes.sha.to_owned(),
        parent_commitish: commitishes.parent.to_owned(),
    })
}

pub fn parse_raw_log_with_numstat(
    stdout: &str,
    sha: &str,
    parent_commitish: &str,
) -> Result<ChangesetData, GitError> {
    let commitishes = Commitishes {
        sha,
        parent: parent_commitish,
    };
    let lines: Vec<&str> = stdout.split('\0').collect();
    let mut changeset = ChangesetData::default();
    let mut numstat_count = 0;
    let mut index = 0;
    while index + 1 < lines.len() {
        let line = lines.get(index).copied().unwrap_or_default();
        if line.starts_with(RAW_ENTRY_PREFIX) {
            let file = parse_file_entry(&lines, &mut index, commitishes)?;
            changeset.files.push(file);
        } else {
            let (added, deleted) =
                parse_numstat_line(line).ok_or_else(|| malformed("Invalid numstat line"))?;
            changeset.lines_added += added;
            changeset.lines_deleted += deleted;
            let file = changeset.files.get(numstat_count);
            let file = file.ok_or_else(|| malformed("Numstat line without a matching file"))?;
            if is_copy_or_rename(&file.status) {
                index += RENAME_NUMSTAT_PATH_FIELDS;
            }
            numstat_count += 1;
        }
        index += 1;
    }
    Ok(changeset)
}

pub async fn get_changed_files(
    git: &Git,
    repository: &Repository,
    sha: &str,
) -> Result<ChangesetData, GitError> {
    let command = GitCommand::new("getChangesFiles", &repository.path).args([
        "log",
        sha,
        "-C",
        "-M",
        "-m",
        "-1",
        "--no-show-signature",
        "--first-parent",
        "--raw",
        "--format=format:",
        "--numstat",
        "-z",
        "--",
    ]);
    let output = git.run(command).await?;
    parse_raw_log_with_numstat(&output.stdout_text(), sha, &format!("{sha}^"))
}

#[cfg(test)]
mod tests;
