use std::{
    ffi::OsString,
    io::{self, Read, Write},
    net::{Ipv4Addr, TcpStream},
};

use anyhow::{Context, Result, bail};

const PORT_VARIABLE: &str = "PROCESS_PROXY_PORT";
const TOKEN_VARIABLE: &str = "PROCESS_PROXY_TOKEN";
const STDERR_FRAME: u8 = b'e';
const EXIT_FRAME: u8 = b'x';
const FAILURE_CODE: u8 = 1;

fn variable(name: &str) -> Result<String> {
    std::env::var_os(name)
        .map(|value| value.to_string_lossy().into_owned())
        .with_context(|| format!("Missing {name} environment variable"))
}

fn push_field(request: &mut Vec<u8>, field: &str) {
    request.extend_from_slice(field.as_bytes());
    request.push(0);
}

fn lossy(value: &OsString) -> String {
    value.to_string_lossy().into_owned()
}

fn encode_request(token: &str, stdin: &[u8]) -> Result<Vec<u8>> {
    let mut request = Vec::new();
    push_field(&mut request, token);
    let arguments: Vec<OsString> = std::env::args_os().collect();
    push_field(&mut request, &arguments.len().to_string());
    for argument in &arguments {
        push_field(&mut request, &lossy(argument));
    }
    let variables: Vec<(OsString, OsString)> = std::env::vars_os().collect();
    push_field(&mut request, &variables.len().to_string());
    for (key, value) in &variables {
        push_field(&mut request, &format!("{}={}", lossy(key), lossy(value)));
    }
    let directory = std::env::current_dir().context("Cannot read the working directory")?;
    push_field(&mut request, &directory.to_string_lossy());
    push_field(&mut request, &stdin.len().to_string());
    request.extend_from_slice(stdin);
    Ok(request)
}

fn read_array<const N: usize>(stream: &mut TcpStream) -> Result<[u8; N]> {
    let mut bytes = [0; N];
    stream
        .read_exact(&mut bytes)
        .context("The connection to GitHub Desktop closed unexpectedly")?;
    Ok(bytes)
}

fn exit_code(code: i32) -> u8 {
    match u8::try_from(code) {
        Ok(code) => code,
        Err(_) => FAILURE_CODE,
    }
}

fn relay_frames(stream: &mut TcpStream) -> Result<u8> {
    let mut stderr = io::stderr().lock();
    loop {
        let [tag] = read_array::<1>(stream)?;
        match tag {
            STDERR_FRAME => {
                let length = u32::from_le_bytes(read_array::<4>(stream)?);
                let mut chunk = Vec::new();
                Read::by_ref(stream)
                    .take(u64::from(length))
                    .read_to_end(&mut chunk)
                    .context("The connection to GitHub Desktop closed unexpectedly")?;
                stderr.write_all(&chunk)?;
                stderr.flush()?;
            }
            EXIT_FRAME => {
                let code = i32::from_le_bytes(read_array::<4>(stream)?);
                return Ok(exit_code(code));
            }
            _ => bail!("Unexpected message from GitHub Desktop"),
        }
    }
}

pub(crate) fn run() -> Result<u8> {
    let port: u16 = variable(PORT_VARIABLE)?
        .trim()
        .parse()
        .with_context(|| format!("Invalid {PORT_VARIABLE} environment variable"))?;
    let token = variable(TOKEN_VARIABLE)?;
    let mut stdin = Vec::new();
    io::stdin()
        .lock()
        .read_to_end(&mut stdin)
        .context("Cannot read the standard input")?;
    let request = encode_request(&token, &stdin)?;
    let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).with_context(|| {
        format!(
            "Couldn't connect to 127.0.0.1:{port} - Please make sure you don't have an antivirus or firewall blocking this connection."
        )
    })?;
    stream
        .write_all(&request)
        .context("Cannot send the hook to GitHub Desktop")?;
    relay_frames(&mut stream)
}
