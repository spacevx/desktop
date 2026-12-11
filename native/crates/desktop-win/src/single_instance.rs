use std::{
    fs::{File, OpenOptions},
    io::{self, Read, Write},
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    thread,
    time::Duration,
};

use thiserror::Error;
use windows::{
    Win32::{
        Foundation::{
            ERROR_ACCESS_DENIED, ERROR_NO_DATA, ERROR_PIPE_BUSY, ERROR_PIPE_CONNECTED, HANDLE,
        },
        Storage::FileSystem::{
            FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAGS_AND_ATTRIBUTES, PIPE_ACCESS_INBOUND,
        },
        System::Pipes::{
            ConnectNamedPipe, CreateNamedPipeW, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS,
            PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
        },
    },
    core::HSTRING,
};

const PIPE_PREFIX: &str = r"\\.\pipe\";
const BUFFER_SIZE: u32 = 4096;
const MAXIMUM_MESSAGE_SIZE: u64 = 64 * 1024;
const CONNECTION_ATTEMPTS: u32 = 20;
const RETRY_DELAY: Duration = Duration::from_millis(50);

#[derive(Debug, Error)]
pub enum SingleInstanceError {
    #[error("cannot create the instance pipe: {0}")]
    Pipe(#[from] windows::core::Error),
    #[error("cannot exchange the message with the running instance: {0}")]
    Io(#[from] io::Error),
    #[error("the running instance does not accept connections")]
    Busy,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstancePipe {
    path: String,
}

impl InstancePipe {
    pub fn new(name: &str) -> Self {
        let safe: String = name
            .chars()
            .map(|character| {
                if character.is_ascii_alphanumeric() || character == '-' {
                    character
                } else {
                    '_'
                }
            })
            .collect();
        Self {
            path: format!("{PIPE_PREFIX}{safe}"),
        }
    }

    pub fn path(&self) -> &str {
        &self.path
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PipeInstance {
    First,
    Additional,
}

pub enum InstanceRole {
    Primary(InstanceListener),
    Secondary,
}

pub struct InstanceListener {
    name: HSTRING,
    pending: OwnedHandle,
}

#[expect(
    unsafe_code,
    reason = "the name is a valid null-terminated wide string and no security attributes are passed"
)]
fn create_pipe(name: &HSTRING, open_mode: FILE_FLAGS_AND_ATTRIBUTES) -> HANDLE {
    let pipe_mode = PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS;
    unsafe {
        CreateNamedPipeW(
            name,
            open_mode,
            pipe_mode,
            PIPE_UNLIMITED_INSTANCES,
            BUFFER_SIZE,
            BUFFER_SIZE,
            0,
            None,
        )
    }
}

#[expect(
    unsafe_code,
    reason = "CreateNamedPipeW returned a valid handle that nothing else owns"
)]
fn owned(handle: HANDLE) -> OwnedHandle {
    unsafe { OwnedHandle::from_raw_handle(handle.0) }
}

#[expect(
    unsafe_code,
    reason = "the handle is a live pipe instance owned by the caller and the call is synchronous"
)]
fn connect_client(pipe: &OwnedHandle) -> windows::core::Result<()> {
    unsafe { ConnectNamedPipe(HANDLE(pipe.as_raw_handle()), None) }
}

fn create_instance(name: &HSTRING, instance: PipeInstance) -> windows::core::Result<OwnedHandle> {
    let open_mode = match instance {
        PipeInstance::First => PIPE_ACCESS_INBOUND | FILE_FLAG_FIRST_PIPE_INSTANCE,
        PipeInstance::Additional => PIPE_ACCESS_INBOUND,
    };
    let handle = create_pipe(name, open_mode);
    if handle.is_invalid() {
        return Err(windows::core::Error::from_thread());
    }
    Ok(owned(handle))
}

pub fn claim(pipe: &InstancePipe) -> Result<InstanceRole, SingleInstanceError> {
    let name = HSTRING::from(pipe.path());
    match create_instance(&name, PipeInstance::First) {
        Ok(pending) => Ok(InstanceRole::Primary(InstanceListener { name, pending })),
        Err(error) if error.code() == ERROR_ACCESS_DENIED.to_hresult() => {
            Ok(InstanceRole::Secondary)
        }
        Err(error) => Err(error.into()),
    }
}

impl InstanceListener {
    pub fn accept(&mut self) -> Result<Vec<u8>, SingleInstanceError> {
        if let Err(error) = connect_client(&self.pending)
            && !is_already_connected(&error)
        {
            return Err(error.into());
        }
        let next = create_instance(&self.name, PipeInstance::Additional)?;
        let connected = std::mem::replace(&mut self.pending, next);
        let mut message = Vec::new();
        File::from(connected)
            .take(MAXIMUM_MESSAGE_SIZE)
            .read_to_end(&mut message)?;
        Ok(message)
    }
}

fn is_already_connected(error: &windows::core::Error) -> bool {
    error.code() == ERROR_PIPE_CONNECTED.to_hresult() || error.code() == ERROR_NO_DATA.to_hresult()
}

fn is_busy(error: &io::Error) -> bool {
    error
        .raw_os_error()
        .and_then(|code| u32::try_from(code).ok())
        .is_some_and(|code| code == ERROR_PIPE_BUSY.0)
}

pub fn send_to_primary(pipe: &InstancePipe, message: &[u8]) -> Result<(), SingleInstanceError> {
    for _ in 0..CONNECTION_ATTEMPTS {
        match OpenOptions::new().write(true).open(pipe.path()) {
            Ok(mut file) => {
                file.write_all(message)?;
                return Ok(());
            }
            Err(error) if is_busy(&error) => thread::sleep(RETRY_DELAY),
            Err(error) => return Err(error.into()),
        }
    }
    Err(SingleInstanceError::Busy)
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::*;

    fn unique_pipe() -> InstancePipe {
        InstancePipe::new(&format!("desktop-win-test-{}", std::process::id()))
    }

    #[test]
    fn sanitizes_the_pipe_name() {
        assert_eq!(
            InstancePipe::new("app dev/user").path(),
            r"\\.\pipe\app_dev_user"
        );
    }

    #[test]
    fn forwards_messages_from_secondary_instances_to_the_primary() {
        let pipe = unique_pipe();
        let InstanceRole::Primary(mut listener) = claim(&pipe).unwrap() else {
            panic!("the first claim must be the primary");
        };
        assert!(matches!(claim(&pipe).unwrap(), InstanceRole::Secondary));
        let (sender, receiver) = mpsc::channel();
        let server = thread::spawn(move || {
            for _ in 0..2 {
                sender.send(listener.accept().unwrap()).unwrap();
            }
        });
        send_to_primary(&pipe, b"first").unwrap();
        send_to_primary(&pipe, b"second").unwrap();
        server.join().unwrap();
        let messages: Vec<Vec<u8>> = receiver.iter().collect();
        assert_eq!(messages, [b"first".to_vec(), b"second".to_vec()]);
    }
}
