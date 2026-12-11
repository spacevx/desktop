use std::{io, path::Path, process::Stdio, sync::Mutex};

use async_process::{Command, windows::CommandExt};
use futures_lite::{AsyncRead, AsyncReadExt, AsyncWriteExt, future::zip};

use super::{
    command::{LineListener, OutputListener},
    environment::EnvironmentMap,
};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const READ_BUFFER_SIZE: usize = 16 * 1024;
const TERMINAL_CAPACITY: usize = 256 * 1024;
const UNKNOWN_EXIT_CODE: i32 = -1;

pub(crate) struct ProcessRequest<'a> {
    pub(crate) binary: &'a Path,
    pub(crate) directory: &'a Path,
    pub(crate) arguments: &'a [std::ffi::OsString],
    pub(crate) environment: &'a EnvironmentMap,
    pub(crate) stdin: Option<&'a [u8]>,
    pub(crate) on_stderr_line: Option<LineListener>,
    pub(crate) on_output: Option<OutputListener>,
}

pub(crate) struct ProcessOutput {
    pub(crate) stdout: Vec<u8>,
    pub(crate) stderr: Vec<u8>,
    pub(crate) exit_code: i32,
    pub(crate) terminal_output: String,
}

#[derive(Default)]
pub(crate) struct TerminalTail {
    bytes: Vec<u8>,
}

impl TerminalTail {
    pub(crate) fn push(&mut self, chunk: &[u8]) {
        self.bytes.extend_from_slice(chunk);
        if self.bytes.len() > TERMINAL_CAPACITY * 2 {
            self.trim();
        }
    }

    fn trim(&mut self) {
        let overrun = self.bytes.len().saturating_sub(TERMINAL_CAPACITY);
        self.bytes.drain(..overrun);
    }

    pub(crate) fn into_text(mut self) -> String {
        self.trim();
        String::from_utf8_lossy(&self.bytes).into_owned()
    }
}

#[derive(Default)]
pub(crate) struct LineSplitter {
    pending: Vec<u8>,
}

impl LineSplitter {
    pub(crate) fn push(&mut self, chunk: &[u8], listener: &mut dyn FnMut(&str)) {
        for byte in chunk {
            if matches!(byte, b'\n' | b'\r') {
                self.flush(listener);
            } else {
                self.pending.push(*byte);
            }
        }
    }

    pub(crate) fn flush(&mut self, listener: &mut dyn FnMut(&str)) {
        if !self.pending.is_empty() {
            listener(&String::from_utf8_lossy(&self.pending));
            self.pending.clear();
        }
    }
}

async fn read_stream(
    stream: Option<impl AsyncRead + Unpin>,
    terminal: &Mutex<TerminalTail>,
    output_listener: Option<&Mutex<OutputListener>>,
    mut listener: Option<LineListener>,
) -> io::Result<Vec<u8>> {
    let mut output = Vec::new();
    let Some(mut stream) = stream else {
        return Ok(output);
    };
    let mut splitter = LineSplitter::default();
    let mut buffer = vec![0; READ_BUFFER_SIZE];
    loop {
        let count = stream.read(&mut buffer).await?;
        let Some(chunk) = buffer.get(..count).filter(|chunk| !chunk.is_empty()) else {
            break;
        };
        output.extend_from_slice(chunk);
        if let Ok(mut terminal) = terminal.lock() {
            terminal.push(chunk);
        }
        if let Some(Ok(mut output_listener)) = output_listener.map(Mutex::lock) {
            output_listener(chunk);
        }
        if let Some(listener) = listener.as_mut() {
            splitter.push(chunk, listener);
        }
    }
    if let Some(listener) = listener.as_mut() {
        splitter.flush(listener);
    }
    Ok(output)
}

async fn write_stdin(pipe: Option<async_process::ChildStdin>, input: Option<&[u8]>) {
    let Some(mut pipe) = pipe else {
        return;
    };
    if let Some(input) = input {
        let _closed_early = pipe.write_all(input).await;
    }
    let _closed_early = pipe.close().await;
}

pub(crate) async fn run(request: ProcessRequest<'_>) -> io::Result<ProcessOutput> {
    let mut command = Command::new(request.binary);
    command
        .args(request.arguments)
        .current_dir(request.directory)
        .env_clear()
        .envs(request.environment.iter())
        .stdin(if request.stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .creation_flags(CREATE_NO_WINDOW);
    let mut child = command.spawn()?;

    let terminal = Mutex::new(TerminalTail::default());
    let output_listener = request.on_output.map(Mutex::new);
    let stdin = write_stdin(child.stdin.take(), request.stdin);
    let stdout = read_stream(
        child.stdout.take(),
        &terminal,
        output_listener.as_ref(),
        None,
    );
    let stderr = read_stream(
        child.stderr.take(),
        &terminal,
        output_listener.as_ref(),
        request.on_stderr_line,
    );
    let (((), stdout), stderr) = zip(zip(stdin, stdout), stderr).await;
    let status = child.status().await?;

    Ok(ProcessOutput {
        stdout: stdout?,
        stderr: stderr?,
        exit_code: status.code().unwrap_or(UNKNOWN_EXIT_CODE),
        terminal_output: terminal
            .into_inner()
            .map_or_default(TerminalTail::into_text),
    })
}

#[cfg(test)]
mod tests {
    use super::{LineSplitter, TERMINAL_CAPACITY, TerminalTail};

    #[test]
    fn splits_progress_lines_on_carriage_returns_and_line_feeds() {
        let mut lines = Vec::new();
        let mut splitter = LineSplitter::default();
        let mut listener = |line: &str| lines.push(line.to_owned());
        splitter.push(b"Receiving objects:  10%\rReceiving ob", &mut listener);
        splitter.push(b"jects:  20%\r\ndone", &mut listener);
        splitter.flush(&mut listener);
        assert_eq!(
            lines,
            ["Receiving objects:  10%", "Receiving objects:  20%", "done"]
        );
    }

    #[test]
    fn keeps_only_the_end_of_long_terminal_output() {
        let mut tail = TerminalTail::default();
        tail.push(&vec![b'a'; TERMINAL_CAPACITY]);
        tail.push(&vec![b'b'; TERMINAL_CAPACITY]);
        tail.push(b"end");
        let text = tail.into_text();
        assert_eq!(text.len(), TERMINAL_CAPACITY);
        assert!(text.ends_with("bend"));
        assert!(!text.contains('a'));
    }
}
