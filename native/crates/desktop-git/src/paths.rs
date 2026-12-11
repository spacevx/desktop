use std::{
    io,
    path::{Component, Path, PathBuf},
};

pub(crate) fn resolve(base: &Path, relative: impl AsRef<Path>) -> PathBuf {
    let mut resolved = PathBuf::new();
    for component in base.join(relative).components() {
        match component {
            Component::ParentDir => {
                resolved.pop();
            }
            Component::CurDir => {}
            Component::Prefix(_) | Component::RootDir | Component::Normal(_) => {
                resolved.push(component);
            }
        }
    }
    resolved
}

pub(crate) async fn real_path(path: &Path) -> io::Result<PathBuf> {
    let canonical = async_fs::canonicalize(path).await?;
    Ok(dunce::simplified(&canonical).to_path_buf())
}

pub(crate) async fn is_directory(path: &Path) -> bool {
    async_fs::metadata(path)
        .await
        .is_ok_and(|metadata| metadata.is_dir())
}

pub(crate) fn with_forward_slashes(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::resolve;

    #[test]
    fn resolves_relative_and_absolute_paths() {
        let base = Path::new(r"C:\work\repository\nested\deeper");
        assert_eq!(
            resolve(base, "../../"),
            PathBuf::from(r"C:\work\repository")
        );
        assert_eq!(resolve(base, ""), PathBuf::from(base));
        assert_eq!(resolve(base, ".git"), base.join(".git"));
        assert_eq!(
            resolve(base, "C:/other/.git"),
            PathBuf::from(r"C:\other\.git")
        );
    }
}
