use std::{
    ffi::OsString,
    fmt,
    net::Ipv4Addr,
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
};

use async_net::TcpListener;
use futures_lite::future::{or, pending};
use uuid::Uuid;

use crate::{Git, GitCommand, GitError, GitOutput};

use super::{
    callbacks::HookCallbacks,
    proxy::{ProxyContext, handle_connection},
    repository_hooks::get_repository_hooks,
    shell_environment::ShellEnvironmentCache,
};

const PROXY_EXECUTABLE: &str = "desktop-process-proxy.exe";
const PRINTENVZ_EXECUTABLE: &str = "printenvz.exe";
const CONFIG_PARAMETERS_VARIABLE: &str = "GIT_CONFIG_PARAMETERS";
const PORT_VARIABLE: &str = "PROCESS_PROXY_PORT";
const TOKEN_VARIABLE: &str = "PROCESS_PROXY_TOKEN";
const DIRECTORY_PREFIX: &str = "desktop-git-hooks-";
const MAXIMUM_ACCEPT_FAILURES: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HookEnvironmentOptions {
    pub is_enabled: bool,
    pub is_cached: bool,
}

impl Default for HookEnvironmentOptions {
    fn default() -> Self {
        Self {
            is_enabled: true,
            is_cached: true,
        }
    }
}

pub struct HookInterception {
    proxy_executable: PathBuf,
    printenvz_executable: PathBuf,
    shell_environment: ShellEnvironmentCache,
    options: Mutex<HookEnvironmentOptions>,
}

impl fmt::Debug for HookInterception {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("HookInterception")
            .field("proxy_executable", &self.proxy_executable)
            .field("printenvz_executable", &self.printenvz_executable)
            .finish_non_exhaustive()
    }
}

impl HookInterception {
    pub fn new(proxy_executable: PathBuf, printenvz_executable: PathBuf) -> Self {
        Self {
            proxy_executable,
            printenvz_executable,
            shell_environment: ShellEnvironmentCache::default(),
            options: Mutex::new(HookEnvironmentOptions::default()),
        }
    }

    pub fn options(&self) -> HookEnvironmentOptions {
        *self.options.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn set_options(&self, options: HookEnvironmentOptions) {
        *self.options.lock().unwrap_or_else(PoisonError::into_inner) = options;
        if !options.is_cached {
            self.shell_environment.forget();
        }
    }

    pub fn in_directory(directory: &Path) -> Option<Self> {
        let proxy = directory.join(PROXY_EXECUTABLE);
        let printenvz = directory.join(PRINTENVZ_EXECUTABLE);
        (proxy.is_file() && printenvz.is_file()).then(|| Self::new(proxy, printenvz))
    }

    pub fn locate() -> Option<Self> {
        let executable = std::env::current_exe().ok()?;
        executable
            .ancestors()
            .skip(1)
            .take(2)
            .find_map(Self::in_directory)
    }
}

fn single_quoted(value: &str) -> String {
    format!("'{}'", value.replace('\'', r"'\''"))
}

fn hooks_path_parameters(existing: Option<&str>, directory: &Path) -> String {
    let parameter = single_quoted(&format!("core.hooksPath={}", directory.display()));
    match existing.filter(|existing| !existing.is_empty()) {
        Some(existing) => format!("{existing} {parameter}"),
        None => parameter,
    }
}

fn explicit_variable(command: &GitCommand, name: &str) -> Option<String> {
    command
        .variables
        .iter()
        .rev()
        .find(|(key, _)| key.to_string_lossy().eq_ignore_ascii_case(name))
        .and_then(|(_, value)| value.as_ref())
        .map(|value| value.to_string_lossy().into_owned())
}

struct HooksDirectory(PathBuf);

impl HooksDirectory {
    async fn create(proxy: &Path, hooks: &[String]) -> Result<Self, GitError> {
        let simple = Uuid::new_v4().simple().to_string();
        let path = std::env::temp_dir().join(format!("{DIRECTORY_PREFIX}{simple}"));
        let directory = Self(path);
        async_fs::create_dir(&directory.0).await.map_err(io_error)?;
        for hook in hooks {
            async_fs::copy(proxy, directory.0.join(format!("{hook}.exe")))
                .await
                .map_err(io_error)?;
        }
        Ok(directory)
    }
}

impl Drop for HooksDirectory {
    fn drop(&mut self) {
        let _ignored = std::fs::remove_dir_all(&self.0);
    }
}

fn io_error(source: std::io::Error) -> GitError {
    GitError::Io {
        context: "preparing the Git hooks",
        source,
    }
}

async fn serve(listener: TcpListener, context: ProxyContext<'_>) -> Result<GitOutput, GitError> {
    let mut failures = 0;
    while failures < MAXIMUM_ACCEPT_FAILURES {
        match listener.accept().await {
            Ok((stream, _)) => {
                failures = 0;
                handle_connection(stream, &context).await;
            }
            Err(error) => {
                failures += 1;
                log::error!("hooks: cannot accept a proxy connection: {error}");
            }
        }
    }
    pending().await
}

pub async fn run_with_hooks(
    git: &Git,
    command: GitCommand,
    intercepted: &[&str],
    callbacks: &HookCallbacks,
) -> Result<GitOutput, GitError> {
    let Some(interception) = git
        .hook_interception()
        .filter(|interception| interception.options().is_enabled)
    else {
        return git.run(command).await;
    };
    let hooks = get_repository_hooks(git, &command.path, intercepted).await;
    if hooks.is_empty() {
        return git.run(command).await;
    }
    if !interception.options().is_cached {
        interception.shell_environment.forget();
    }
    let directory = HooksDirectory::create(&interception.proxy_executable, &hooks).await?;
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
        .await
        .map_err(io_error)?;
    let port = listener.local_addr().map_err(io_error)?.port();
    let token = Uuid::new_v4().to_string();
    let existing = git
        .command_environment(&command)
        .get(CONFIG_PARAMETERS_VARIABLE)
        .map(|value| value.to_string_lossy().into_owned());
    let context = ProxyContext {
        token: &token,
        hooks_directory: &directory.0,
        git_binary: git.installation().binary(),
        printenvz: &interception.printenvz_executable,
        shell_environment: &interception.shell_environment,
        callbacks,
        captured_config_parameters: explicit_variable(&command, CONFIG_PARAMETERS_VARIABLE),
    };
    let command = command
        .env(
            CONFIG_PARAMETERS_VARIABLE,
            hooks_path_parameters(existing.as_deref(), &directory.0),
        )
        .env(PORT_VARIABLE, OsString::from(port.to_string()))
        .env(TOKEN_VARIABLE, token.as_str());
    let result = or(git.run(command), serve(listener, context)).await;
    drop(directory);
    result
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::hooks_path_parameters;

    #[test]
    fn appends_the_hooks_path_to_existing_parameters() {
        let directory = Path::new(r"C:\Temp\desktop-git-hooks-1");
        assert_eq!(
            hooks_path_parameters(None, directory),
            r"'core.hooksPath=C:\Temp\desktop-git-hooks-1'"
        );
        assert_eq!(
            hooks_path_parameters(Some("'user.name=Mona'"), directory),
            r"'user.name=Mona' 'core.hooksPath=C:\Temp\desktop-git-hooks-1'"
        );
        assert_eq!(
            hooks_path_parameters(Some(""), Path::new(r"C:\O'Neil")),
            r"'core.hooksPath=C:\O'\''Neil'"
        );
    }
}
