use std::{
    fmt,
    path::{Path, PathBuf},
    str::FromStr,
    sync::Arc,
};

use crate::ModelError;

const MINIMUM_SHA_LENGTH: usize = 4;
const MAXIMUM_SHA_LENGTH: usize = 64;
const SHORT_SHA_LENGTH: usize = 7;

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CommitSha(Arc<str>);

impl CommitSha {
    pub fn new(sha: &str) -> Result<Self, ModelError> {
        let has_valid_length = (MINIMUM_SHA_LENGTH..=MAXIMUM_SHA_LENGTH).contains(&sha.len());
        if has_valid_length && sha.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            Ok(Self(Arc::from(sha)))
        } else {
            Err(ModelError::InvalidCommitSha(sha.to_owned()))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn short(&self) -> &str {
        self.0.get(..SHORT_SHA_LENGTH).unwrap_or(&self.0)
    }
}

fn is_valid_ref_component(name: &str) -> bool {
    !name.is_empty() && !name.chars().any(char::is_control)
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BranchName(Arc<str>);

impl BranchName {
    pub fn new(name: &str) -> Result<Self, ModelError> {
        if is_valid_ref_component(name) {
            Ok(Self(Arc::from(name)))
        } else {
            Err(ModelError::InvalidBranchName(name.to_owned()))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RemoteName(Arc<str>);

impl RemoteName {
    pub fn new(name: &str) -> Result<Self, ModelError> {
        if is_valid_ref_component(name) {
            Ok(Self(Arc::from(name)))
        } else {
            Err(ModelError::InvalidRemoteName(name.to_owned()))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RepositoryPath(Arc<Path>);

impl RepositoryPath {
    pub fn new(path: impl Into<PathBuf>) -> Result<Self, ModelError> {
        let path = path.into();
        if path.is_absolute() {
            Ok(Self(Arc::from(path)))
        } else {
            Err(ModelError::RelativeRepositoryPath(
                path.display().to_string(),
            ))
        }
    }

    pub fn as_path(&self) -> &Path {
        &self.0
    }

    pub fn join(&self, relative: impl AsRef<Path>) -> PathBuf {
        self.0.join(relative)
    }
}

impl AsRef<Path> for RepositoryPath {
    fn as_ref(&self) -> &Path {
        &self.0
    }
}

impl fmt::Display for RepositoryPath {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.display().fmt(formatter)
    }
}

macro_rules! text_identifier {
    ($name:ident) => {
        impl fmt::Display for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str(&self.0)
            }
        }

        impl AsRef<str> for $name {
            fn as_ref(&self) -> &str {
                &self.0
            }
        }

        impl AsRef<std::ffi::OsStr> for $name {
            fn as_ref(&self) -> &std::ffi::OsStr {
                std::ffi::OsStr::new(&*self.0)
            }
        }

        impl FromStr for $name {
            type Err = ModelError;

            fn from_str(text: &str) -> Result<Self, Self::Err> {
                Self::new(text)
            }
        }
    };
}

text_identifier!(CommitSha);
text_identifier!(BranchName);
text_identifier!(RemoteName);

#[cfg(test)]
mod tests {
    use super::{BranchName, CommitSha, RemoteName, RepositoryPath};

    #[test]
    fn accepts_full_and_abbreviated_shas() {
        let sha = CommitSha::new("7cd6640e5b6ca8dbfd0b33d0281ebe702127079c").unwrap();
        assert_eq!(sha.short(), "7cd6640");
        assert_eq!(CommitSha::new("7cd6").unwrap().short(), "7cd6");
    }

    #[test]
    fn rejects_text_that_is_not_hexadecimal() {
        assert!(CommitSha::new("HEAD").is_err());
        assert!(CommitSha::new("7cd").is_err());
        assert!(CommitSha::new("").is_err());
    }

    #[test]
    fn rejects_names_git_cannot_use() {
        assert_eq!(BranchName::new("--force").unwrap().as_str(), "--force");
        assert_eq!(RemoteName::new("--remote").unwrap().as_str(), "--remote");
        assert_eq!(RemoteName::new("-remote").unwrap().as_str(), "-remote");
        assert!(RemoteName::new("").is_err());
        assert!(RemoteName::new("with\ttab").is_err());
        assert!(BranchName::new("").is_err());
        assert!(BranchName::new("line\nbreak").is_err());
        assert_eq!(BranchName::new("feature/a").unwrap().as_str(), "feature/a");
    }

    #[test]
    fn requires_an_absolute_repository_path() {
        assert!(RepositoryPath::new("relative/path").is_err());
        assert!(RepositoryPath::new(std::env::temp_dir()).is_ok());
    }
}
