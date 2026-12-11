use std::{io, path::Path};

use desktop_git::{Git, get_partial_blob_contents};
use desktop_models::{AppFileStatusKind, Repository, WorkingDirectoryFileChange};
use futures_lite::{AsyncReadExt, future::zip};

pub(crate) const MAXIMUM_HIGHLIGHT_CONTENT_LENGTH: usize = 1024 * 1024;
const HEAD: &str = "HEAD";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct HighlightContents {
    pub(crate) old: Option<String>,
    pub(crate) new: Option<String>,
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

async fn old_contents(
    git: &Git,
    repository: &Repository,
    file: &WorkingDirectoryFileChange,
) -> Option<String> {
    match file.kind() {
        AppFileStatusKind::New | AppFileStatusKind::Untracked => return None,
        AppFileStatusKind::Modified
        | AppFileStatusKind::Deleted
        | AppFileStatusKind::Copied
        | AppFileStatusKind::Renamed
        | AppFileStatusKind::Conflicted => {}
    }
    let path = file.status.old_path().unwrap_or(&file.path);
    let length = MAXIMUM_HIGHLIGHT_CONTENT_LENGTH;
    match get_partial_blob_contents(git, repository, HEAD, path, length).await {
        Ok(contents) => contents.as_deref().map(text),
        Err(error) => {
            log::error!("cannot load the old contents of {path} for highlighting: {error}");
            None
        }
    }
}

async fn read_partial(path: &Path, length: usize) -> io::Result<Vec<u8>> {
    let file = async_fs::File::open(path).await?;
    let mut bytes = Vec::new();
    file.take(u64::try_from(length).unwrap_or(u64::MAX))
        .read_to_end(&mut bytes)
        .await?;
    Ok(bytes)
}

async fn new_contents(
    repository: &Repository,
    file: &WorkingDirectoryFileChange,
) -> Option<String> {
    match file.kind() {
        AppFileStatusKind::Deleted => return None,
        AppFileStatusKind::New
        | AppFileStatusKind::Untracked
        | AppFileStatusKind::Modified
        | AppFileStatusKind::Copied
        | AppFileStatusKind::Renamed
        | AppFileStatusKind::Conflicted => {}
    }
    let path = repository.path.as_path().join(&file.path);
    match read_partial(&path, MAXIMUM_HIGHLIGHT_CONTENT_LENGTH).await {
        Ok(bytes) => Some(text(&bytes)),
        Err(error) => {
            log::error!(
                "cannot load the new contents of {} for highlighting: {error}",
                file.path
            );
            None
        }
    }
}

pub(crate) async fn load_highlight_contents(
    git: &Git,
    repository: &Repository,
    file: &WorkingDirectoryFileChange,
) -> HighlightContents {
    let (old, new) = zip(
        old_contents(git, repository, file),
        new_contents(repository, file),
    )
    .await;
    HighlightContents { old, new }
}
