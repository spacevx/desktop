use std::{
    io::{Read, Write},
    net::{Shutdown, TcpStream},
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

use async_io::Timer;
use futures_lite::future::or;

use super::TrampolineServer;
use crate::{
    BoxFuture,
    test_support::block_on,
    trampoline::{
        command::{TrampolineCommand, TrampolineCommandHandler, TrampolineCommandIdentifier},
        parser::TrampolineLimits,
        tokens::{TokenContext, TrampolineToken, TrampolineTokens},
    },
};

const CLIENT_TIMEOUT: Duration = Duration::from_secs(10);
const POLL_INTERVAL: Duration = Duration::from_millis(5);
const SLOW_PROMPT: &str = "slow";

#[derive(Default)]
struct RecordingHandler {
    commands: Mutex<Vec<TrampolineCommand>>,
}

impl TrampolineCommandHandler for RecordingHandler {
    fn handle<'a>(&'a self, command: &'a TrampolineCommand) -> BoxFuture<'a, Option<String>> {
        Box::pin(async move {
            self.commands.lock().unwrap().push(command.clone());
            let parameter = command.parameters.first()?;
            if parameter == SLOW_PROMPT {
                Timer::after(Duration::from_millis(300)).await;
            }
            (parameter != "silent").then(|| format!("answer to {parameter}"))
        })
    }
}

struct RunningServer {
    port: u16,
    tokens: TrampolineTokens,
    handler: Arc<RecordingHandler>,
    should_stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl RunningServer {
    fn start(configure: impl FnOnce(TrampolineServer) -> TrampolineServer) -> Self {
        let tokens = TrampolineTokens::new();
        let handler = Arc::new(RecordingHandler::default());
        let server = block_on(TrampolineServer::bind(tokens.clone()))
            .unwrap()
            .with_handler(
                TrampolineCommandIdentifier::Askpass,
                Arc::<RecordingHandler>::clone(&handler),
            );
        let server = configure(server);
        let port = server.port();
        let should_stop = Arc::new(AtomicBool::new(false));
        let stop = Arc::clone(&should_stop);
        let thread = thread::spawn(move || {
            let stopped = async {
                while !stop.load(Ordering::SeqCst) {
                    Timer::after(POLL_INTERVAL).await;
                }
                Ok(())
            };
            block_on(or(server.serve(), stopped)).unwrap();
        });
        Self {
            port,
            tokens,
            handler,
            should_stop,
            thread: Some(thread),
        }
    }

    fn token(&self) -> TrampolineToken {
        self.tokens.request(TokenContext {
            path: PathBuf::from("C:/repo"),
            is_background_task: false,
            fallback_account: None,
        })
    }

    fn connect(&self) -> TcpStream {
        let stream = TcpStream::connect(("127.0.0.1", self.port)).unwrap();
        stream.set_read_timeout(Some(CLIENT_TIMEOUT)).unwrap();
        stream
    }

    fn exchange(&self, request: &[u8]) -> String {
        let mut stream = self.connect();
        stream.write_all(request).unwrap();
        read_response(&mut stream)
    }

    fn handled(&self) -> usize {
        self.handler.commands.lock().unwrap().len()
    }
}

impl Drop for RunningServer {
    fn drop(&mut self) {
        self.should_stop.store(true, Ordering::SeqCst);
        if let Some(thread) = self.thread.take() {
            let _stopped = thread.join();
        }
    }
}

fn read_response(stream: &mut TcpStream) -> String {
    let mut response = String::new();
    let _closed_abruptly = stream.read_to_string(&mut response);
    response
}

fn request(identifier: &str, token: &str, parameter: &str) -> Vec<u8> {
    format!(
        "1\0{parameter}\x002\0DESKTOP_TRAMPOLINE_IDENTIFIER={identifier}\0DESKTOP_TRAMPOLINE_TOKEN={token}\0\0"
    )
    .into_bytes()
}

#[test]
fn listens_on_the_loopback_interface_only() {
    let server = block_on(TrampolineServer::bind(TrampolineTokens::new())).unwrap();
    let address = server.listener.local_addr().unwrap();
    assert!(address.ip().is_loopback());
    assert_eq!(address.port(), server.port());
    assert_ne!(server.port(), 0);
}

#[test]
fn answers_a_command_with_the_output_of_its_handler() {
    let server = RunningServer::start(|server| server);
    let token = server.token();
    let response = server.exchange(&request("ASKPASS", token.as_str(), "prompt"));
    assert_eq!(response, "answer to prompt");
    let commands = server.handler.commands.lock().unwrap();
    assert_eq!(commands.len(), 1);
    assert_eq!(commands[0].parameters, ["prompt"]);
    assert_eq!(commands[0].token, token.as_str());
}

#[test]
fn accepts_a_request_sent_in_small_pieces() {
    let server = RunningServer::start(|server| server);
    let token = server.token();
    let mut stream = server.connect();
    for chunk in request("ASKPASS", token.as_str(), "prompt").chunks(7) {
        stream.write_all(chunk).unwrap();
        stream.flush().unwrap();
        thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(read_response(&mut stream), "answer to prompt");
}

#[test]
fn closes_the_connection_without_output_when_the_handler_has_none() {
    let server = RunningServer::start(|server| server);
    let token = server.token();
    let response = server.exchange(&request("ASKPASS", token.as_str(), "silent"));
    assert_eq!(response, "");
    assert_eq!(server.handled(), 1);
}

#[test]
fn rejects_unknown_and_revoked_tokens() {
    let server = RunningServer::start(|server| server);
    let token = server.token();
    assert_eq!(server.exchange(&request("ASKPASS", "forged", "prompt")), "");
    assert_eq!(server.exchange(&request("ASKPASS", "", "prompt")), "");
    server.tokens.revoke(&token);
    assert_eq!(
        server.exchange(&request("ASKPASS", token.as_str(), "prompt")),
        ""
    );
    assert_eq!(server.handled(), 0);
}

#[test]
fn rejects_requests_without_a_token_or_a_known_identifier() {
    let server = RunningServer::start(|server| server);
    let token = server.token();
    assert_eq!(
        server.exchange(b"1\0prompt\x001\0DESKTOP_TRAMPOLINE_IDENTIFIER=ASKPASS\0\0"),
        ""
    );
    assert_eq!(
        server.exchange(&request("OTHER", token.as_str(), "prompt")),
        ""
    );
    assert_eq!(server.exchange(b"not a count\0"), "");
    assert_eq!(server.handled(), 0);
}

#[test]
fn ignores_commands_without_a_registered_handler() {
    let server = RunningServer::start(|server| server);
    let token = server.token();
    assert_eq!(
        server.exchange(&request("CREDENTIALHELPER", token.as_str(), "get")),
        ""
    );
    assert_eq!(server.handled(), 0);
}

#[test]
fn refuses_requests_larger_than_the_limit() {
    let limits = TrampolineLimits {
        max_request_bytes: 128,
        ..TrampolineLimits::default()
    };
    let server = RunningServer::start(|server| server.with_limits(limits));
    let token = server.token();
    let oversized = "a".repeat(4096);
    let mut stream = server.connect();
    let _refused = stream.write_all(&request("ASKPASS", token.as_str(), &oversized));
    assert_eq!(read_response(&mut stream), "");
    assert_eq!(server.handled(), 0);
    assert_eq!(
        server.exchange(&request("ASKPASS", token.as_str(), "prompt")),
        "answer to prompt"
    );
}

#[test]
fn drops_clients_that_do_not_send_a_request_in_time() {
    let server =
        RunningServer::start(|server| server.with_request_timeout(Duration::from_millis(100)));
    let mut idle = server.connect();
    idle.write_all(b"1\0").unwrap();
    assert_eq!(read_response(&mut idle), "");
    let mut closed_early = server.connect();
    closed_early.write_all(b"1\0prompt").unwrap();
    closed_early.shutdown(Shutdown::Write).unwrap();
    assert_eq!(read_response(&mut closed_early), "");
    assert_eq!(server.handled(), 0);
}

#[test]
fn serves_other_clients_while_a_handler_is_waiting() {
    let server = RunningServer::start(|server| server);
    let token = server.token();
    let mut slow = server.connect();
    slow.write_all(&request("ASKPASS", token.as_str(), SLOW_PROMPT))
        .unwrap();
    while server.handled() == 0 {
        thread::sleep(POLL_INTERVAL);
    }
    let fast = server.exchange(&request("ASKPASS", token.as_str(), "fast"));
    assert_eq!(fast, "answer to fast");
    assert_eq!(server.handled(), 2);
    assert_eq!(read_response(&mut slow), "answer to slow");
}
