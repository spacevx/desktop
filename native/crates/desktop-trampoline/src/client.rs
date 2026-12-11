use std::{
    io::{self, Read, Write},
    net::{Ipv4Addr, TcpStream},
};

use anyhow::{Context, Result, anyhow, bail};

use crate::request::{Invocation, Mode, TOKEN_VARIABLE, until_separator};

const PORT_VARIABLE: &str = "DESKTOP_PORT";
const BUFFER_LENGTH: u64 = 4096;
const UNKNOWN_ERROR_CODE: i32 = 0;

fn socket_error(context: &str, error: &io::Error) -> anyhow::Error {
    let code = error.raw_os_error().unwrap_or(UNKNOWN_ERROR_CODE);
    anyhow!("{context} ({code}): {error}")
}

fn port() -> Result<u16> {
    let Some(port) = std::env::var_os(PORT_VARIABLE) else {
        bail!("Missing {PORT_VARIABLE} environment variable");
    };
    port.to_string_lossy()
        .trim()
        .parse()
        .ok()
        .with_context(|| format!("Invalid {PORT_VARIABLE} environment variable"))
}

fn connect(port: u16) -> Result<TcpStream> {
    TcpStream::connect((Ipv4Addr::LOCALHOST, port)).map_err(|error| {
        let context = format!(
            "Couldn't connect to 127.0.0.1:{port} - Please make sure you don't have an antivirus or firewall blocking this connection."
        );
        socket_error(&context, &error)
    })
}

fn read_stdin(mode: Mode) -> Vec<u8> {
    let mut input = Vec::new();
    match mode {
        Mode::Askpass => {}
        Mode::CredentialHelper => {
            let _partial = io::stdin()
                .lock()
                .take(BUFFER_LENGTH)
                .read_to_end(&mut input);
        }
    }
    input
}

fn read_response(stream: &TcpStream) -> Result<Vec<u8>> {
    let mut response = Vec::new();
    stream
        .take(BUFFER_LENGTH)
        .read_to_end(&mut response)
        .map_err(|error| socket_error("Error reading from socket", &error))?;
    Ok(response)
}

pub(crate) fn run() -> Result<()> {
    let port = port()?;
    let invocation = Invocation::from_arguments(std::env::args_os().skip(1));
    let token = std::env::var_os(TOKEN_VARIABLE).map(|token| token.to_string_lossy().into_owned());
    let mut stream = connect(port)?;
    let stdin = read_stdin(invocation.mode);
    let request = invocation.encode(token.as_deref(), &stdin);
    stream
        .write_all(&request)
        .map_err(|error| socket_error("Couldn't send the request", &error))?;
    let response = read_response(&stream)?;
    let mut stdout = io::stdout().lock();
    stdout
        .write_all(until_separator(&response))
        .and_then(|()| stdout.flush())
        .context("Couldn't write the response")
}
