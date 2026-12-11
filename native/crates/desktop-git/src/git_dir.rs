use std::{io, path::Path};

use desktop_models::Repository;

pub(crate) async fn contains(repository: &Repository, relative: impl AsRef<Path>) -> bool {
    async_fs::metadata(repository.resolved_git_dir().join(relative))
        .await
        .is_ok()
}

pub(crate) async fn read_text(
    repository: &Repository,
    relative: impl AsRef<Path>,
) -> io::Result<String> {
    let contents = async_fs::read(repository.resolved_git_dir().join(relative)).await?;
    Ok(String::from_utf8_lossy(&contents).into_owned())
}
