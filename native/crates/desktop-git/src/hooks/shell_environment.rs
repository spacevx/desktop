use std::{
    ffi::OsString,
    io,
    path::{Path, PathBuf},
    process::Stdio,
    sync::{Mutex, PoisonError},
};

use async_process::{Command, windows::CommandExt};

use super::shell::{
    DEFAULT_PATH_EXTENSIONS, LOGIN_SHELL_ARGUMENTS, find_git_bash, find_on_path,
    quote_bash_command, quote_msys2_argument,
};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const BEGIN_MARKER: &str = "--printenvz--begin";
const END_MARKER: &str = "--printenvz--end";
const PATH_EXTENSIONS_VARIABLE: &str = "PATHEXT";
const SEARCH_PATH_VARIABLE: &str = "PATH";
pub(crate) const EXEC_PATH_VARIABLE: &str = "GIT_EXEC_PATH";

pub(crate) type Variables = Vec<(String, String)>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ShellEnvironment {
    Loaded(Variables),
    GitBashNotFound,
}

fn after_begin_marker(output: &str) -> Option<&str> {
    let start = output.find(BEGIN_MARKER)?;
    let rest = output.get(start + BEGIN_MARKER.len()..)?;
    rest.strip_prefix("\r\n")
        .or_else(|| rest.strip_prefix('\n'))
}

fn before_end_marker(body: &str) -> Option<&str> {
    let end = body.rfind(&format!("\n{END_MARKER}"))?;
    let body = body.get(..end)?;
    Some(body.strip_suffix('\r').unwrap_or(body))
}

pub(crate) fn parse_printenvz(output: &str) -> Option<Variables> {
    let body = before_end_marker(after_begin_marker(output)?)?;
    let mut variables = Vec::new();
    let mut entries: Vec<&str> = body.split('\0').collect();
    entries.pop();
    for entry in entries {
        let entry = entry.trim_start_matches('=');
        if let Some((key, value)) = entry.split_once('=') {
            variables.push((key.to_owned(), value.to_owned()));
        }
    }
    Some(variables)
}

fn path_extensions() -> OsString {
    std::env::vars_os()
        .find(|(key, _)| {
            key.to_string_lossy()
                .eq_ignore_ascii_case(PATH_EXTENSIONS_VARIABLE)
        })
        .map(|(_, value)| value)
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| DEFAULT_PATH_EXTENSIONS.into())
}

async fn run_printenvz(bash: &Path, directory: &Path, printenvz: &Path) -> io::Result<String> {
    let command_line = quote_bash_command(&[&printenvz.to_string_lossy()]);
    let output = Command::new(bash)
        .raw_arg(LOGIN_SHELL_ARGUMENTS)
        .raw_arg(quote_msys2_argument(&command_line))
        .env_clear()
        .env(PATH_EXTENSIONS_VARIABLE, path_extensions())
        .current_dir(directory)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .kill_on_drop(true)
        .output()
        .await?;
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

pub(crate) async fn load_shell_environment(
    directory: &Path,
    printenvz: &Path,
) -> io::Result<ShellEnvironment> {
    let Some(bash) = find_git_bash() else {
        return Ok(ShellEnvironment::GitBashNotFound);
    };
    let output = run_printenvz(&bash, directory, printenvz).await?;
    parse_printenvz(&output)
        .map(ShellEnvironment::Loaded)
        .ok_or_else(|| io::Error::other("could not find the printenvz markers in the shell output"))
}

pub(crate) fn variable<'a>(variables: &'a Variables, name: &str) -> Option<&'a str> {
    variables
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.as_str())
}

async fn exec_path_of(git: &Path, variables: &Variables) -> Option<String> {
    let output = Command::new(git)
        .arg("--exec-path")
        .env_clear()
        .envs(variables.iter().map(|(key, value)| (key, value)))
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .kill_on_drop(true)
        .output()
        .await
        .ok()?;
    let text = String::from_utf8_lossy(&output.stdout);
    let path = text.trim_end_matches(['\r', '\n']);
    (output.status.success() && !path.is_empty()).then(|| path.to_owned())
}

#[derive(Default)]
pub(crate) struct ShellEnvironmentCache {
    last: Mutex<Option<(PathBuf, ShellEnvironment)>>,
    exec_paths: Mutex<Vec<(PathBuf, Option<String>)>>,
}

impl ShellEnvironmentCache {
    pub(crate) async fn load(
        &self,
        directory: &Path,
        printenvz: &Path,
    ) -> io::Result<ShellEnvironment> {
        if let Some((cached_directory, environment)) = self.cached()
            && cached_directory == directory
        {
            return Ok(environment);
        }
        let environment = load_shell_environment(directory, printenvz).await?;
        *self.last.lock().unwrap_or_else(PoisonError::into_inner) =
            Some((directory.to_path_buf(), environment.clone()));
        Ok(environment)
    }

    pub(crate) fn forget(&self) {
        *self.last.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }

    fn cached(&self) -> Option<(PathBuf, ShellEnvironment)> {
        self.last
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub(crate) async fn with_exec_path(&self, mut variables: Variables) -> Variables {
        if variable(&variables, EXEC_PATH_VARIABLE).is_some() {
            return variables;
        }
        let Some(search_path) = variable(&variables, SEARCH_PATH_VARIABLE) else {
            return variables;
        };
        let extensions = path_extensions().to_string_lossy().into_owned();
        let Some(git) = find_on_path("git", search_path.as_ref(), &extensions) else {
            log::debug!("hooks: Failed to find system git in PATH");
            return variables;
        };
        let cached = self
            .exec_paths
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .find(|(path, _)| *path == git)
            .map(|(_, exec_path)| exec_path.clone());
        let exec_path = if let Some(exec_path) = cached {
            exec_path
        } else {
            let exec_path = exec_path_of(&git, &variables).await;
            self.exec_paths
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push((git, exec_path.clone()));
            exec_path
        };
        if let Some(exec_path) = exec_path {
            log::debug!("hooks: Setting GIT_EXEC_PATH from system git ({exec_path})");
            variables.push((EXEC_PATH_VARIABLE.to_owned(), exec_path));
        }
        variables
    }
}

#[cfg(test)]
mod tests {
    use super::{parse_printenvz, variable};

    fn pair(key: &str, value: &str) -> (String, String) {
        (key.to_owned(), value.to_owned())
    }

    #[test]
    fn reads_variables_between_the_markers() {
        let output = "Welcome to the login shell\n--printenvz--begin\r\nPath=C:\\Windows\0=C:=C:\\work\0MULTI=one\ntwo\0\r\n--printenvz--end\r\n";
        let variables = parse_printenvz(output).unwrap();
        assert_eq!(
            variables,
            [
                pair("Path", "C:\\Windows"),
                pair("C:", "C:\\work"),
                pair("MULTI", "one\ntwo")
            ]
        );
        assert_eq!(variable(&variables, "PATH"), Some("C:\\Windows"));
    }

    #[test]
    fn uses_the_last_end_marker_and_rejects_missing_markers() {
        let output = "--printenvz--begin\nA=1\0\n--printenvz--end\nB=2\0\n--printenvz--end\n";
        assert_eq!(
            parse_printenvz(output).unwrap(),
            [pair("A", "1"), pair("\n--printenvz--end\nB", "2")]
        );
        assert_eq!(parse_printenvz("A=1\0"), None);
        assert_eq!(parse_printenvz("--printenvz--begin\nA=1\0"), None);
    }
}
