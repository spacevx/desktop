use std::{
    fs::File,
    io::{self, Read},
    path::Path,
};

use desktop_git::{Git, get_partial_blob_contents};
use desktop_models::{AppFileStatusKind, Repository, WorkingDirectoryFileChange};

const MAXIMUM_CONTENT_LENGTH: usize = 1024 * 1024;
const MAXIMUM_EXPANDABLE_LENGTH: usize = MAXIMUM_CONTENT_LENGTH - 1;
const HEAD: &str = "HEAD";
const GIT_SEPARATOR: char = '/';

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DiffFileContents {
    pub old_lines: Vec<String>,
    pub new_lines: Vec<String>,
    pub can_be_expanded: bool,
}

fn lines(contents: Option<&[u8]>) -> Vec<String> {
    contents.map_or_else(Vec::new, |bytes| {
        String::from_utf8_lossy(bytes)
            .split('\n')
            .map(|line| line.strip_suffix('\r').unwrap_or(line).to_owned())
            .collect()
    })
}

async fn old_contents(
    git: &Git,
    repository: &Repository,
    file: &WorkingDirectoryFileChange,
) -> Option<Vec<u8>> {
    if matches!(
        file.status.kind(),
        AppFileStatusKind::New | AppFileStatusKind::Untracked
    ) {
        return None;
    }
    let path = file.status.old_path().unwrap_or(&file.path);
    get_partial_blob_contents(git, repository, HEAD, path, MAXIMUM_CONTENT_LENGTH)
        .await
        .unwrap_or_else(|error| {
            log::error!("Could not load the old contents of {path}: {error}");
            None
        })
}

fn read_partial(path: &Path) -> io::Result<Vec<u8>> {
    let mut contents = Vec::new();
    let limit = u64::try_from(MAXIMUM_CONTENT_LENGTH).unwrap_or(u64::MAX);
    File::open(path)?.take(limit).read_to_end(&mut contents)?;
    Ok(contents)
}

fn new_contents(repository: &Repository, file: &WorkingDirectoryFileChange) -> Option<Vec<u8>> {
    if file.status.kind() == AppFileStatusKind::Deleted {
        return None;
    }
    let path = file
        .path
        .split(GIT_SEPARATOR)
        .fold(repository.path.as_path().to_path_buf(), |path, part| {
            path.join(part)
        });
    read_partial(&path)
        .inspect_err(|error| {
            log::error!("Could not load the new contents of {}: {error}", file.path);
        })
        .ok()
}

pub async fn load_diff_file_contents(
    git: &Git,
    repository: &Repository,
    file: &WorkingDirectoryFileChange,
) -> DiffFileContents {
    let old = old_contents(git, repository, file).await;
    let new = new_contents(repository, file);
    DiffFileContents {
        can_be_expanded: new
            .as_ref()
            .is_some_and(|contents| contents.len() <= MAXIMUM_EXPANDABLE_LENGTH),
        old_lines: lines(old.as_deref()),
        new_lines: lines(new.as_deref()),
    }
}
