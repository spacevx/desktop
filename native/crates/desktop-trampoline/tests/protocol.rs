#![expect(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "an integration test fails by panicking"
)]

use std::{
    io::{ErrorKind, Read, Write},
    net::{TcpListener, TcpStream},
    process::{Command, Output, Stdio},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use desktop_git::TrampolineCommandParser;

const TRAMPOLINE: &str = env!("CARGO_BIN_EXE_desktop-trampoline");
const TIMEOUT: Duration = Duration::from_secs(20);
const INHERITED_VARIABLES: [&str; 3] = [
    "DESKTOP_PORT",
    "DESKTOP_TRAMPOLINE_TOKEN",
    "DESKTOP_TRAMPOLINE_IDENTIFIER",
];

struct CaptureServer {
    port: u16,
    thread: JoinHandle<Vec<String>>,
}

impl CaptureServer {
    fn start(response: &'static [u8]) -> Self {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let thread = thread::spawn(move || {
            let mut stream = accept(&listener);
            let values = read_request(&mut stream);
            stream.write_all(response).unwrap();
            values
        });
        Self { port, thread }
    }

    fn port(&self) -> String {
        self.port.to_string()
    }

    fn values(self) -> Vec<String> {
        self.thread.join().unwrap()
    }
}

fn accept(listener: &TcpListener) -> TcpStream {
    listener.set_nonblocking(true).unwrap();
    let deadline = Instant::now() + TIMEOUT;
    loop {
        match listener.accept() {
            Ok((stream, _)) => {
                stream.set_nonblocking(false).unwrap();
                stream.set_read_timeout(Some(TIMEOUT)).unwrap();
                return stream;
            }
            Err(error) if error.kind() == ErrorKind::WouldBlock => {
                assert!(Instant::now() < deadline, "the trampoline never connected");
                thread::sleep(Duration::from_millis(5));
            }
            Err(error) => panic!("could not accept the trampoline: {error}"),
        }
    }
}

fn read_request(stream: &mut TcpStream) -> Vec<String> {
    let mut parser = TrampolineCommandParser::default();
    let mut received = Vec::new();
    let mut buffer = [0; 1024];
    while !parser.has_finished() {
        let count = stream.read(&mut buffer).unwrap();
        assert_ne!(count, 0, "the trampoline closed the connection early");
        parser.push_bytes(&buffer[..count]).unwrap();
        received.extend_from_slice(&buffer[..count]);
    }
    assert_eq!(received.pop(), Some(0));
    received
        .split(|byte| *byte == 0)
        .map(|value| String::from_utf8(value.to_vec()).unwrap())
        .collect()
}

fn run(arguments: &[&str], variables: &[(&str, &str)], stdin: &[u8]) -> Output {
    let mut command = Command::new(TRAMPOLINE);
    command
        .args(arguments)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for variable in INHERITED_VARIABLES {
        command.env_remove(variable);
    }
    command.envs(variables.iter().copied());
    let mut child = command.spawn().unwrap();
    let mut input = child.stdin.take().unwrap();
    let _closed_early = input.write_all(stdin);
    drop(input);
    child.wait_with_output().unwrap()
}

fn unused_port() -> u16 {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    listener.local_addr().unwrap().port()
}

#[test]
fn fails_when_the_required_environment_variables_are_missing() {
    let output = run(&["Username"], &[], b"");
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(output.stdout, b"");
    assert_eq!(
        String::from_utf8_lossy(&output.stderr).trim_end(),
        "ERROR: Missing DESKTOP_PORT environment variable"
    );
}

#[test]
fn fails_when_the_port_is_not_a_number() {
    let output = run(&["Username"], &[("DESKTOP_PORT", "desktop")], b"");
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("Invalid DESKTOP_PORT"));
}

#[test]
fn fails_when_the_server_is_unreachable() {
    let port = unused_port().to_string();
    let output = run(&["Username"], &[("DESKTOP_PORT", &port)], b"");
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(output.stdout, b"");
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(error.starts_with(&format!("ERROR: Couldn't connect to 127.0.0.1:{port} - ")));
}

#[test]
fn forwards_arguments_and_valid_environment_variables() {
    let server = CaptureServer::start(b"the answer");
    let output = run(
        &["baz"],
        &[
            ("DESKTOP_TRAMPOLINE_TOKEN", "123456"),
            ("DESKTOP_PORT", &server.port()),
            ("INVALID_VARIABLE", "foo bar"),
        ],
        b"",
    );
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(output.stdout, b"the answer");
    assert_eq!(output.stderr, b"");
    assert_eq!(
        server.values(),
        [
            "1",
            "baz",
            "2",
            "DESKTOP_TRAMPOLINE_IDENTIFIER=ASKPASS",
            "DESKTOP_TRAMPOLINE_TOKEN=123456",
            ""
        ]
    );
}

#[test]
fn forwards_every_argument_untouched() {
    let server = CaptureServer::start(b"");
    let prompt = "Enter passphrase for key '/c/Users/mona lisa/.ssh/id_ed25519': ";
    let output = run(
        &[prompt, "", "caf\u{e9} \u{1f600}"],
        &[("DESKTOP_PORT", &server.port())],
        b"",
    );
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(output.stdout, b"");
    assert_eq!(
        server.values(),
        [
            "3",
            prompt,
            "",
            "caf\u{e9} \u{1f600}",
            "1",
            "DESKTOP_TRAMPOLINE_IDENTIFIER=ASKPASS",
            ""
        ]
    );
}

#[test]
fn forwards_stdin_when_running_in_credential_helper_mode() {
    let server = CaptureServer::start(b"username=mona\npassword=hunter2\n");
    let output = run(
        &["--credential-helper", "get"],
        &[("DESKTOP_PORT", &server.port())],
        b"oh hai\n",
    );
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(output.stdout, b"username=mona\npassword=hunter2\n");
    assert_eq!(
        server.values(),
        [
            "1",
            "get",
            "1",
            "DESKTOP_TRAMPOLINE_IDENTIFIER=CREDENTIALHELPER",
            "oh hai\n"
        ]
    );
}

#[test]
fn does_not_forward_stdin_when_running_in_askpass_mode() {
    let server = CaptureServer::start(b"");
    let output = run(&["get"], &[("DESKTOP_PORT", &server.port())], b"oh hai\n");
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(server.values().last().unwrap(), "");
}

#[test]
fn ignores_the_identifier_found_in_the_environment() {
    for (arguments, identifier) in [
        (["get"].as_slice(), "ASKPASS"),
        (
            ["--credential-helper", "get"].as_slice(),
            "CREDENTIALHELPER",
        ),
    ] {
        let server = CaptureServer::start(b"");
        let output = run(
            arguments,
            &[
                ("DESKTOP_PORT", &server.port()),
                ("DESKTOP_TRAMPOLINE_IDENTIFIER", "foo"),
            ],
            b"oh hai\n",
        );
        assert_eq!(output.status.code(), Some(0));
        let values = server.values();
        assert_eq!(values[2], "1");
        assert_eq!(
            values[3],
            format!("DESKTOP_TRAMPOLINE_IDENTIFIER={identifier}")
        );
    }
}

#[test]
fn sends_at_most_one_buffer_of_stdin_and_prints_at_most_one_buffer() {
    static LONG_RESPONSE: [u8; 6000] = [b'r'; 6000];
    let server = CaptureServer::start(&LONG_RESPONSE);
    let output = run(
        &["--credential-helper", "store"],
        &[("DESKTOP_PORT", &server.port())],
        &[b'i'; 6000],
    );
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(output.stdout, [b'r'; 4096]);
    assert_eq!(server.values().last().unwrap().len(), 4096);
}

#[test]
fn stops_printing_at_the_first_nul_byte() {
    let server = CaptureServer::start(b"visible\0hidden");
    let output = run(&["prompt"], &[("DESKTOP_PORT", &server.port())], b"");
    assert_eq!(output.stdout, b"visible");
}
