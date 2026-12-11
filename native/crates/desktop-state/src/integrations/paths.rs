use std::path::{Component, Path, PathBuf};

pub(crate) fn join_normalized(base: &str, parts: &[&str]) -> PathBuf {
    let mut joined = PathBuf::new();
    for component in Path::new(base).join(parts.join(r"\")).components() {
        match component {
            Component::ParentDir => {
                if !joined.pop() {
                    joined.push(component);
                }
            }
            Component::CurDir => {}
            Component::Prefix(_) | Component::RootDir | Component::Normal(_) => {
                joined.push(component);
            }
        }
    }
    joined
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::join_normalized;

    #[test]
    fn joins_like_path_join() {
        assert_eq!(
            join_normalized(
                r"C:\Android Studio\uninstall.exe",
                &["..", "bin", "studio64.exe"]
            ),
            PathBuf::from(r"C:\Android Studio\bin\studio64.exe")
        );
        assert_eq!(
            join_normalized(r"C:\Code\", &["code.exe"]),
            PathBuf::from(r"C:\Code\code.exe")
        );
        assert_eq!(
            join_normalized(r"C:\cygwin64", &[r"bin\mintty.exe"]),
            PathBuf::from(r"C:\cygwin64\bin\mintty.exe")
        );
    }
}
