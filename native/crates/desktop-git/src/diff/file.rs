use desktop_models::{AppFileStatus, CommittedFileChange, WorkingDirectoryFileChange};

const HIDE_WHITESPACE_FLAG: &str = "-w";
const LITERAL_PATHSPEC: &str = ":(literal)";
const TOP_LITERAL_PATHSPEC: &str = ":(top,literal)";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum WhitespaceChanges {
    #[default]
    Shown,
    Hidden,
}

impl WhitespaceChanges {
    pub(super) const fn flag(self) -> Option<&'static str> {
        match self {
            Self::Shown => None,
            Self::Hidden => Some(HIDE_WHITESPACE_FLAG),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum ChangedFile<'a> {
    Plain {
        path: &'a str,
        status: &'a AppFileStatus,
    },
    WorkingDirectory(&'a WorkingDirectoryFileChange),
    Committed(&'a CommittedFileChange),
}

impl<'a> ChangedFile<'a> {
    pub const fn new(path: &'a str, status: &'a AppFileStatus) -> Self {
        Self::Plain { path, status }
    }

    pub fn path(&self) -> &'a str {
        match self {
            Self::Plain { path, .. } => path,
            Self::WorkingDirectory(file) => &file.path,
            Self::Committed(file) => &file.path,
        }
    }

    pub const fn status(&self) -> &'a AppFileStatus {
        match self {
            Self::Plain { status, .. } => status,
            Self::WorkingDirectory(file) => &file.status,
            Self::Committed(file) => &file.status,
        }
    }

    pub fn old_path_or_default(&self) -> &'a str {
        self.status().old_path().unwrap_or_else(|| self.path())
    }

    pub(super) fn pathspecs(&self) -> Vec<String> {
        std::iter::once(self.path())
            .chain(self.status().old_path())
            .map(ensure_relative_path)
            .collect()
    }
}

impl<'a> From<&'a WorkingDirectoryFileChange> for ChangedFile<'a> {
    fn from(file: &'a WorkingDirectoryFileChange) -> Self {
        Self::WorkingDirectory(file)
    }
}

impl<'a> From<&'a CommittedFileChange> for ChangedFile<'a> {
    fn from(file: &'a CommittedFileChange) -> Self {
        Self::Committed(file)
    }
}

fn is_absolute(path: &str) -> bool {
    match path.as_bytes() {
        [b'/' | b'\\', ..] => true,
        [drive, b':', b'/' | b'\\', ..] => drive.is_ascii_alphabetic(),
        _ => false,
    }
}

pub(super) fn ensure_relative_path(path: &str) -> String {
    let magic = if is_absolute(path) {
        TOP_LITERAL_PATHSPEC
    } else {
        LITERAL_PATHSPEC
    };
    format!("{magic}{path}")
}
