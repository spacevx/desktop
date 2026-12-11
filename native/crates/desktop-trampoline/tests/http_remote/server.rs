use std::{
    io::{BufRead, BufReader, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

pub(crate) const MAIN_SHA: &str = "0123456789abcdef0123456789abcdef01234567";
const AUTHORIZATION: &str = "authorization: basic bw9uytpodw50zxiy";
const INFO_REFS: &str = "/repo.git/info/refs";
const HEAD: &str = "/repo.git/HEAD";

pub(crate) struct DumbHttpRemote {
    port: u16,
    should_stop: Arc<AtomicBool>,
    pub(crate) rejected: Arc<AtomicUsize>,
    thread: Option<JoinHandle<()>>,
}

struct Request {
    path: String,
    is_authorized: bool,
}

fn read_request(stream: &TcpStream) -> Option<Request> {
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    let path = line.split_whitespace().nth(1)?.to_owned();
    let mut is_authorized = false;
    loop {
        let mut header = String::new();
        reader.read_line(&mut header).ok()?;
        let header = header.trim_end();
        if header.is_empty() {
            break;
        }
        is_authorized |= header.to_lowercase() == AUTHORIZATION;
    }
    Some(Request {
        path,
        is_authorized,
    })
}

fn respond(mut stream: &TcpStream, status: &str, extra_headers: &str, body: &str) {
    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n{extra_headers}\r\n{body}",
        body.len()
    );
    let _closed = stream.write_all(response.as_bytes());
}

fn serve(stream: &TcpStream, rejected: &AtomicUsize) {
    let Some(request) = read_request(stream) else {
        return;
    };
    if !request.is_authorized {
        rejected.fetch_add(1, Ordering::SeqCst);
        let challenge = "WWW-Authenticate: Basic realm=\"Example\"\r\n";
        respond(stream, "401 Unauthorized", challenge, "");
        return;
    }
    let path = request.path.split('?').next().unwrap_or_default();
    if path == INFO_REFS {
        respond(
            stream,
            "200 OK",
            "",
            &format!("{MAIN_SHA}\trefs/heads/main\n"),
        );
    } else if path == HEAD {
        respond(stream, "200 OK", "", "ref: refs/heads/main\n");
    } else {
        respond(stream, "404 Not Found", "", "");
    }
}

impl DumbHttpRemote {
    pub(crate) fn start() -> Self {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let should_stop = Arc::new(AtomicBool::new(false));
        let rejected = Arc::new(AtomicUsize::new(0));
        let stop = Arc::clone(&should_stop);
        let counter = Arc::clone(&rejected);
        let thread = thread::spawn(move || {
            while !stop.load(Ordering::SeqCst) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        stream.set_nonblocking(false).unwrap();
                        serve(&stream, &counter);
                    }
                    Err(_) => thread::sleep(Duration::from_millis(5)),
                }
            }
        });
        Self {
            port,
            should_stop,
            rejected,
            thread: Some(thread),
        }
    }

    pub(crate) fn url(&self) -> String {
        format!("http://127.0.0.1:{}/repo.git", self.port)
    }

    pub(crate) fn endpoint(&self) -> String {
        format!("http://127.0.0.1:{}/", self.port)
    }
}

impl Drop for DumbHttpRemote {
    fn drop(&mut self) {
        self.should_stop.store(true, Ordering::SeqCst);
        if let Some(thread) = self.thread.take() {
            let _stopped = thread.join();
        }
    }
}
