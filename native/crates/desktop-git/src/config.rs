use std::path::{Path, PathBuf};

use desktop_models::Repository;

use crate::{
    Git, GitCommand, GitError,
    paths::{real_path, with_forward_slashes},
};

const MISSING_VALUE_EXIT_CODE: i32 = 1;
const SAFE_DIRECTORY_KEY: &str = "safe.directory";

#[derive(Clone, Copy, Debug)]
pub enum ConfigScope<'a> {
    Repository(&'a Repository),
    RepositoryLocal(&'a Repository),
    Global,
}

impl ConfigScope<'_> {
    fn directory<'a>(&'a self, git: &'a Git) -> &'a Path {
        match self {
            Self::Repository(repository) | Self::RepositoryLocal(repository) => {
                repository.path.as_path()
            }
            Self::Global => git.installation().root(),
        }
    }

    const fn read_flag(&self) -> Option<&'static str> {
        match self {
            Self::Repository(_) => None,
            Self::RepositoryLocal(_) => Some("--local"),
            Self::Global => Some("--global"),
        }
    }

    const fn write_flag(&self) -> Option<&'static str> {
        match self {
            Self::Repository(_) | Self::RepositoryLocal(_) => None,
            Self::Global => Some("--global"),
        }
    }
}

async fn read_value(
    git: &Git,
    scope: ConfigScope<'_>,
    name: &str,
    value_type: Option<&str>,
) -> Result<Option<String>, GitError> {
    let mut command = GitCommand::new("getConfigValueInPath", scope.directory(git))
        .args(["config", "-z"])
        .args(scope.read_flag())
        .success_exit_codes(&[0, MISSING_VALUE_EXIT_CODE]);
    if let Some(value_type) = value_type {
        command = command.args(["--type", value_type]);
    }
    let output = git.run(command.arg(name)).await?;
    if output.exit_code == MISSING_VALUE_EXIT_CODE {
        return Ok(None);
    }
    let text = output.stdout_text();
    Ok(text.split('\0').next().map(str::to_owned))
}

pub async fn get_config_value(
    git: &Git,
    scope: ConfigScope<'_>,
    name: &str,
) -> Result<Option<String>, GitError> {
    read_value(git, scope, name, None).await
}

pub async fn get_boolean_config_value(
    git: &Git,
    scope: ConfigScope<'_>,
    name: &str,
) -> Result<Option<bool>, GitError> {
    let value = read_value(git, scope, name, Some("bool")).await?;
    Ok(value.map(|value| value != "false"))
}

pub async fn set_config_value(
    git: &Git,
    scope: ConfigScope<'_>,
    name: &str,
    value: &str,
) -> Result<(), GitError> {
    let command = GitCommand::new("setConfigValueInPath", scope.directory(git))
        .arg("config")
        .args(scope.write_flag())
        .args(["--replace-all", name, value]);
    git.run(command).await.map(drop)
}

pub async fn remove_config_value(
    git: &Git,
    scope: ConfigScope<'_>,
    name: &str,
) -> Result<(), GitError> {
    let command = GitCommand::new("removeConfigValueInPath", scope.directory(git))
        .arg("config")
        .args(scope.write_flag())
        .args(["--unset-all", name]);
    git.run(command).await.map(drop)
}

pub async fn add_global_config_value(git: &Git, name: &str, value: &str) -> Result<(), GitError> {
    let command = GitCommand::new("addGlobalConfigValue", git.installation().root())
        .args(["config", "--global", "--add", name, value]);
    git.run(command).await.map(drop)
}

pub async fn add_global_config_value_if_missing(
    git: &Git,
    name: &str,
    value: &str,
) -> Result<(), GitError> {
    let command = GitCommand::new("addGlobalConfigValue", git.installation().root())
        .args([
            "config",
            "--global",
            "-z",
            "--fixed-value",
            "--get-all",
            name,
            value,
        ])
        .success_exit_codes(&[0, MISSING_VALUE_EXIT_CODE]);
    let output = git.run(command).await?;
    let is_present = output.exit_code == 0
        && output
            .stdout_text()
            .split('\0')
            .any(|existing| existing == value);
    if is_present {
        Ok(())
    } else {
        add_global_config_value(git, name, value).await
    }
}

pub async fn get_global_config_path(git: &Git) -> Result<PathBuf, GitError> {
    let command = GitCommand::new("getGlobalConfigPath", git.installation().root())
        .args(["config", "--edit", "--global"])
        .env("GIT_EDITOR", "printf %s");
    let output = git.run(command).await?;
    Ok(Path::new(output.stdout_text().as_ref())
        .components()
        .collect())
}

pub async fn add_safe_directory(git: &Git, path: &Path) -> Result<(), GitError> {
    if !path.is_absolute() {
        return Err(GitError::Environment(
            "A directory exception requires an absolute path.".to_owned(),
        ));
    }
    let canonical = real_path(path).await.map_err(|source| GitError::Io {
        context: "resolving the directory to trust",
        source,
    })?;
    let mut directory = with_forward_slashes(&canonical);
    if directory.ends_with("/*") {
        return Err(GitError::Environment(
            "A directory exception must refer to a single directory.".to_owned(),
        ));
    }
    if directory.starts_with('/') {
        directory = format!("%(prefix)/{directory}");
    }
    add_global_config_value_if_missing(git, SAFE_DIRECTORY_KEY, &directory).await
}

#[cfg(test)]
mod tests;
