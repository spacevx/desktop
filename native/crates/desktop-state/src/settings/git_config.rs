use std::path::{Path, PathBuf};

use desktop_git::{
    ConfigScope, Git, GitError, GitErrorKind, get_config_value, get_default_branch,
    set_config_value, set_default_branch,
};
use desktop_models::BranchName;

pub const INVALID_GIT_AUTHOR_NAME_MESSAGE: &str =
    "Name is invalid, it consists only of disallowed characters.";

const NAME_KEY: &str = "user.name";
const EMAIL_KEY: &str = "user.email";
const LOCK_PREFIX: &str = "error: could not lock config file ";
const LOCK_SUFFIX: &str = ": File exists";
const LOCK_EXTENSION: &str = ".lock";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GitPreferences {
    pub name: String,
    pub email: String,
    pub default_branch: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GitPreferencesError {
    LockFileExists(PathBuf),
    Failed(String),
}

const fn is_crud(character: char) -> bool {
    matches!(
        character,
        '\u{0}'..='\u{20}' | '.' | ',' | ':' | ';' | '<' | '>' | '"' | '\\' | '\''
    )
}

pub fn is_valid_git_author_name(name: &str) -> bool {
    name.is_empty() || !name.chars().all(is_crud)
}

pub fn author_name_problem(name: &str) -> Option<&'static str> {
    (!is_valid_git_author_name(name)).then_some(INVALID_GIT_AUTHOR_NAME_MESSAGE)
}

pub fn config_lock_file_path(stderr: &str, directory: &Path) -> Option<PathBuf> {
    let locked = stderr.lines().find_map(|line| {
        line.trim_end_matches('\r')
            .strip_prefix(LOCK_PREFIX)?
            .strip_suffix(LOCK_SUFFIX)
    })?;
    let normalized = locked.replace('/', "\\");
    Some(directory.join(format!("{normalized}{LOCK_EXTENSION}")))
}

fn describe(error: &GitError, git: &Git) -> GitPreferencesError {
    let lock_file = error
        .failure()
        .filter(|_| error.is_kind(GitErrorKind::ConfigLockFileAlreadyExists))
        .and_then(|failure| {
            config_lock_file_path(&failure.output.stderr_text(), git.installation().root())
        });
    lock_file.map_or_else(
        || GitPreferencesError::Failed(error.to_string()),
        GitPreferencesError::LockFileExists,
    )
}

pub async fn load_git_preferences(git: &Git) -> GitPreferences {
    let read = |name| get_config_value(git, ConfigScope::Global, name);
    let name = read(NAME_KEY).await.ok().flatten().unwrap_or_default();
    let email = read(EMAIL_KEY).await.ok().flatten().unwrap_or_default();
    let default_branch = get_default_branch(git)
        .await
        .map_or_else(|_| String::new(), |branch| branch.as_str().to_owned());
    GitPreferences {
        name,
        email,
        default_branch,
    }
}

async fn write(git: &Git, initial: &GitPreferences, next: &GitPreferences) -> Result<(), GitError> {
    if next.name != initial.name {
        set_config_value(git, ConfigScope::Global, NAME_KEY, &next.name).await?;
    }
    if next.email != initial.email {
        set_config_value(git, ConfigScope::Global, EMAIL_KEY, &next.email).await?;
    }
    if !next.default_branch.is_empty() && next.default_branch != initial.default_branch {
        let branch = BranchName::new(&next.default_branch)?;
        set_default_branch(git, &branch).await?;
    }
    Ok(())
}

pub async fn save_git_preferences(
    git: &Git,
    initial: &GitPreferences,
    next: &GitPreferences,
) -> Result<(), GitPreferencesError> {
    write(git, initial, next)
        .await
        .map_err(|error| describe(&error, git))
}
