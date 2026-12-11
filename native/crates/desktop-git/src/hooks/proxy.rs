use std::{
    io,
    path::{Path, PathBuf},
    process::Stdio,
    time::{Duration, Instant},
};

use async_io::Timer;
use async_net::TcpStream;
use async_process::{Command, windows::CommandExt};
use futures_lite::{AsyncReadExt, AsyncWriteExt, future::or};

use super::{
    callbacks::{HookCallbacks, HookFailure, HookFailureResolution, HookStatus},
    known::{AUTO_GC_HOOK, is_failure_ignored, safe_variables},
    protocol::{
        HookRequest, MAXIMUM_REQUEST_BYTES, ParseOutcome, exit_frame, parse_request, stderr_frame,
    },
    repository_hooks::hook_name,
    shell_environment::{ShellEnvironment, ShellEnvironmentCache, Variables},
};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const READ_BUFFER_SIZE: usize = 16 * 1024;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
const FAILURE_EXIT_CODE: i32 = 1;
const STDIN_SUFFIX_LENGTH: usize = 8;
const CONFIG_PARAMETERS_VARIABLE: &str = "GIT_CONFIG_PARAMETERS";
const DESKTOP_VARIABLE: &str = "GITHUB_DESKTOP";
const SHELL_NOT_FOUND: &str = "Failed to load shell environment for hook {hook}.\nGit Bash not found. Please ensure Git for Windows is installed and added to your PATH.\n\nConfigure the shell to use in Preferences > Git > Hooks.";

pub(crate) struct ProxyContext<'a> {
    pub(crate) token: &'a str,
    pub(crate) hooks_directory: &'a Path,
    pub(crate) git_binary: PathBuf,
    pub(crate) printenvz: &'a Path,
    pub(crate) shell_environment: &'a ShellEnvironmentCache,
    pub(crate) callbacks: &'a HookCallbacks,
    pub(crate) captured_config_parameters: Option<String>,
}

async fn read_request(stream: &mut TcpStream) -> Option<HookRequest> {
    let mut buffer = Vec::new();
    let mut chunk = vec![0; READ_BUFFER_SIZE];
    loop {
        let count = stream.read(&mut chunk).await.ok()?;
        let received = chunk.get(..count).filter(|received| !received.is_empty())?;
        buffer.extend_from_slice(received);
        if buffer.len() > MAXIMUM_REQUEST_BYTES {
            return None;
        }
        match parse_request(&buffer) {
            Ok(request) => return Some(request),
            Err(ParseOutcome::Incomplete) => {}
            Err(ParseOutcome::Invalid) => return None,
        }
    }
}

async fn write_line(stream: &mut TcpStream, line: &str) -> io::Result<()> {
    let text = format!("{line}\n");
    match stderr_frame(text.as_bytes()) {
        Some(frame) => stream.write_all(&frame).await,
        None => Ok(()),
    }
}

async fn exit_with(stream: &mut TcpStream, code: i32) {
    if let Err(error) = stream.write_all(&exit_frame(code)).await {
        log::debug!("hooks: failed to exit proxy: {error}");
    }
    let _closed = stream.close().await;
}

fn hook_arguments(name: &str, stdin_path: Option<&Path>, request: &HookRequest) -> Vec<String> {
    let mut arguments = vec!["hook".to_owned(), "run".to_owned(), name.to_owned()];
    if name == AUTO_GC_HOOK {
        arguments.push("--ignore-missing".to_owned());
    }
    if let Some(path) = stdin_path {
        arguments.push(format!("--to-stdin={}", path.display()));
    }
    arguments.push("--".to_owned());
    arguments.extend(request.arguments.iter().skip(1).cloned());
    arguments
}

fn hook_environment(
    shell: Variables,
    request: &HookRequest,
    context: &ProxyContext<'_>,
) -> Variables {
    let mut environment = shell;
    environment.extend(safe_variables(&request.variables));
    environment.push((DESKTOP_VARIABLE.to_owned(), "1".to_owned()));
    if let Some(parameters) = &context.captured_config_parameters {
        environment.push((CONFIG_PARAMETERS_VARIABLE.to_owned(), parameters.clone()));
    }
    environment
}

async fn buffer_stdin(
    context: &ProxyContext<'_>,
    name: &str,
    stdin: &[u8],
) -> io::Result<Option<PathBuf>> {
    if stdin.is_empty() {
        return Ok(None);
    }
    let suffix: String = uuid::Uuid::new_v4()
        .simple()
        .to_string()
        .chars()
        .take(STDIN_SUFFIX_LENGTH)
        .collect();
    let path = context
        .hooks_directory
        .join(format!("{name}-{suffix}.stdin"));
    async_fs::write(&path, stdin).await?;
    Ok(Some(path))
}

async fn run_hook(
    stream: &mut TcpStream,
    context: &ProxyContext<'_>,
    request: &HookRequest,
    arguments: &[String],
    environment: Variables,
) -> io::Result<(i32, Vec<u8>)> {
    let mut child = Command::new(&context.git_binary)
        .args(arguments)
        .current_dir(&request.directory)
        .env_clear()
        .envs(environment)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW)
        .kill_on_drop(true)
        .spawn()?;
    let mut output = Vec::new();
    if let Some(mut stderr) = child.stderr.take() {
        let mut chunk = vec![0; READ_BUFFER_SIZE];
        loop {
            let count = stderr.read(&mut chunk).await?;
            let Some(received) = chunk.get(..count).filter(|received| !received.is_empty()) else {
                break;
            };
            output.extend_from_slice(received);
            if let Some(frame) = stderr_frame(received) {
                stream.write_all(&frame).await?;
            }
        }
    }
    let status = child.status().await?;
    Ok((status.code().unwrap_or(FAILURE_EXIT_CODE), output))
}

fn termination_message(name: &str, code: i32, started: Instant) -> String {
    let seconds = started.elapsed().as_secs_f64();
    let outcome = if code == 0 {
        "done".to_owned()
    } else {
        format!("failed with code {code}")
    };
    format!("{name} hook {outcome} after {seconds:.2}s")
}

async fn resolve_failure(
    context: &ProxyContext<'_>,
    name: &str,
    code: i32,
    output: Vec<u8>,
    message: &str,
) -> HookFailureResolution {
    let Some(handler) = context.callbacks.on_failure.as_ref() else {
        return HookFailureResolution::Abort;
    };
    if code == 0 || is_failure_ignored(name) {
        return HookFailureResolution::Abort;
    }
    let mut terminal_output = String::from_utf8_lossy(&output).into_owned();
    terminal_output.push_str(message);
    terminal_output.push('\n');
    handler(HookFailure {
        hook_name: name.to_owned(),
        terminal_output,
    })
    .await
}

async fn shell_variables(
    stream: &mut TcpStream,
    context: &ProxyContext<'_>,
    name: &str,
    directory: &Path,
) -> Option<Variables> {
    match context
        .shell_environment
        .load(directory, context.printenvz)
        .await
    {
        Ok(ShellEnvironment::Loaded(variables)) => {
            Some(context.shell_environment.with_exec_path(variables).await)
        }
        Ok(ShellEnvironment::GitBashNotFound) => {
            log::debug!("hooks: Failed to load shell environment for hook {name}.");
            let _closed = write_line(stream, &SHELL_NOT_FOUND.replace("{hook}", name)).await;
            None
        }
        Err(error) => {
            log::error!("hooks proxy failed: {error}");
            None
        }
    }
}

async fn proxy_hook(
    stream: &mut TcpStream,
    context: &ProxyContext<'_>,
    request: HookRequest,
) -> io::Result<()> {
    let started = Instant::now();
    let name = request
        .arguments
        .first()
        .and_then(|path| Path::new(path).file_name())
        .map_or_else(String::new, |file_name| {
            hook_name(&file_name.to_string_lossy()).to_owned()
        });
    write_line(stream, &format!("Running {name} hook...")).await?;
    context.callbacks.progress(&name, HookStatus::Started);
    let Some(shell) = shell_variables(stream, context, &name, &request.directory).await else {
        exit_with(stream, FAILURE_EXIT_CODE).await;
        return Ok(());
    };
    let stdin_path = match buffer_stdin(context, &name, &request.stdin).await {
        Ok(path) => path,
        Err(error) => {
            write_line(
                stream,
                &format!("Failed to buffer stdin for {name} hook: {error}"),
            )
            .await?;
            exit_with(stream, FAILURE_EXIT_CODE).await;
            context.callbacks.progress(&name, HookStatus::Failed);
            return Ok(());
        }
    };
    let arguments = hook_arguments(&name, stdin_path.as_deref(), &request);
    let environment = hook_environment(shell, &request, context);
    let (code, output) = run_hook(stream, context, &request, &arguments, environment).await?;
    let message = termination_message(&name, code, started);
    log::debug!("hooks: {message}");
    let resolution = resolve_failure(context, &name, code, output, &message).await;
    write_line(stream, &message).await?;
    let is_ignored = code != 0 && resolution == HookFailureResolution::Ignore;
    if is_ignored {
        log::debug!("hooks: ignoring error from hook {name} as per onHookFailure result");
        write_line(stream, &format!("{name} hook failure ignored by user")).await?;
    }
    let exit_code = if is_ignored { 0 } else { code };
    exit_with(stream, exit_code).await;
    let status = if exit_code == 0 {
        HookStatus::Finished
    } else {
        HookStatus::Failed
    };
    context.callbacks.progress(&name, status);
    Ok(())
}

pub(crate) async fn handle_connection(mut stream: TcpStream, context: &ProxyContext<'_>) {
    let timeout = async {
        Timer::after(REQUEST_TIMEOUT).await;
        None
    };
    let Some(request) = or(read_request(&mut stream), timeout).await else {
        return;
    };
    if request.token != context.token {
        log::warn!("hooks: rejected a proxy connection with an unknown token");
        return;
    }
    if let Err(error) = proxy_hook(&mut stream, context, request).await {
        log::error!("hooks proxy failed: {error}");
        exit_with(&mut stream, FAILURE_EXIT_CODE).await;
    }
}
