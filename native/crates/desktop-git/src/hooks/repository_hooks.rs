use std::path::{Path, PathBuf};

use futures_lite::StreamExt;

use crate::{Git, GitCommand};

use super::known::is_known_hook;

const EXECUTABLE_EXTENSION: &str = ".exe";
const NOT_FOUND_EXIT_CODE: i32 = 1;

async fn configured_hooks_path(git: &Git, path: &Path) -> Option<String> {
    let command = GitCommand::new("getRepoHooks", path)
        .args(["config", "-z", "--get", "core.hooksPath"])
        .success_exit_codes(&[0, NOT_FOUND_EXIT_CODE]);
    let output = git.run(command).await.ok()?;
    if output.exit_code != 0 {
        return None;
    }
    output.stdout_text().split('\0').next().map(str::to_owned)
}

async fn default_hooks_path(git: &Git, path: &Path) -> Option<String> {
    let command = GitCommand::new("getRepoHooks", path).args(["rev-parse", "--git-path", "hooks"]);
    let output = git.run(command).await.ok()?;
    let text = output.stdout_text();
    Some(
        text.strip_suffix('\n')
            .map_or(text.as_ref(), |line| {
                line.strip_suffix('\r').unwrap_or(line)
            })
            .to_owned(),
    )
}

pub(crate) async fn hooks_directory(git: &Git, path: &Path) -> Option<PathBuf> {
    let hooks_path = match configured_hooks_path(git, path).await {
        Some(configured) => configured,
        None => default_hooks_path(git, path).await?,
    };
    Some(path.join(hooks_path))
}

pub(crate) fn hook_name(file_name: &str) -> &str {
    file_name
        .strip_suffix(EXECUTABLE_EXTENSION)
        .unwrap_or(file_name)
}

async fn hook_file_names(directory: &Path) -> Vec<String> {
    let Ok(mut entries) = async_fs::read_dir(directory).await else {
        return Vec::new();
    };
    let mut names = Vec::new();
    while let Some(Ok(entry)) = entries.next().await {
        let is_file = entry
            .file_type()
            .await
            .is_ok_and(|file_type| file_type.is_file());
        if is_file {
            names.push(entry.file_name().to_string_lossy().into_owned());
        }
    }
    names
}

pub(crate) fn select_hooks(file_names: &[String], filter: &[&str]) -> Vec<String> {
    let mut hooks: Vec<String> = file_names
        .iter()
        .map(|file_name| hook_name(file_name))
        .filter(|name| filter.contains(name) && is_known_hook(name))
        .map(str::to_owned)
        .collect();
    hooks.sort();
    hooks.dedup();
    hooks
}

pub async fn get_repository_hooks(git: &Git, path: &Path, filter: &[&str]) -> Vec<String> {
    let Some(directory) = hooks_directory(git, path).await else {
        return Vec::new();
    };
    select_hooks(&hook_file_names(&directory).await, filter)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::{get_repository_hooks, select_hooks};
    use crate::test_support::{block_on, empty_repository, git};

    const COMMIT_HOOKS: [&str; 3] = ["pre-commit", "commit-msg", "post-commit"];

    #[test]
    fn selects_known_hooks_named_in_the_filter() {
        let names = [
            "pre-commit".to_owned(),
            "commit-msg.exe".to_owned(),
            "commit-msg".to_owned(),
            "pre-push".to_owned(),
            "pre-commit.sample".to_owned(),
            "post-commit.exe".to_owned(),
        ];
        assert_eq!(
            select_hooks(&names, &COMMIT_HOOKS),
            ["commit-msg", "post-commit", "pre-commit"]
        );
    }

    #[test]
    fn finds_hooks_in_the_git_directory() {
        let repository = empty_repository();
        let hooks = repository.path().join(".git").join("hooks");
        fs::create_dir_all(&hooks).unwrap();
        fs::write(hooks.join("pre-commit"), "#!/bin/sh\n").unwrap();
        fs::write(hooks.join("pre-push"), "#!/bin/sh\n").unwrap();
        let found = block_on(get_repository_hooks(
            &git(),
            repository.path(),
            &COMMIT_HOOKS,
        ));
        assert_eq!(found, ["pre-commit"]);
    }

    #[test]
    fn follows_the_configured_hooks_path() {
        let repository = empty_repository();
        let custom = repository.path().join("custom-hooks");
        fs::create_dir_all(&custom).unwrap();
        fs::write(custom.join("commit-msg"), "#!/bin/sh\n").unwrap();
        repository.git(&["config", "core.hooksPath", "custom-hooks"]);
        let found = block_on(get_repository_hooks(
            &git(),
            repository.path(),
            &COMMIT_HOOKS,
        ));
        assert_eq!(found, ["commit-msg"]);
    }
}
