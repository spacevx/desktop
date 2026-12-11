use std::{
    io,
    net::Ipv4Addr,
    pin::Pin,
    sync::Arc,
    task::{Context, Poll},
    time::Duration,
};

use async_io::Timer;
use async_net::{Incoming, TcpListener, TcpStream};
use futures_lite::{
    AsyncReadExt, AsyncWriteExt, Stream,
    future::{or, poll_fn},
};

use crate::BoxFuture;

use super::{
    command::{TrampolineCommand, TrampolineCommandHandler, TrampolineCommandIdentifier},
    error::{TrampolineError, TrampolineRequestError},
    parser::{TrampolineCommandParser, TrampolineLimits},
    tokens::TrampolineTokens,
};

const ANY_PORT: u16 = 0;
const READ_BUFFER_SIZE: usize = 4096;
const DEFAULT_REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_CONNECTIONS: usize = 64;
const MAX_CONSECUTIVE_ACCEPT_FAILURES: usize = 16;

struct Handlers {
    tokens: TrampolineTokens,
    askpass: Option<Arc<dyn TrampolineCommandHandler>>,
    credential_helper: Option<Arc<dyn TrampolineCommandHandler>>,
    limits: TrampolineLimits,
    request_timeout: Duration,
}

impl Handlers {
    fn handler(
        &self,
        identifier: TrampolineCommandIdentifier,
    ) -> Option<&dyn TrampolineCommandHandler> {
        match identifier {
            TrampolineCommandIdentifier::Askpass => self.askpass.as_deref(),
            TrampolineCommandIdentifier::CredentialHelper => self.credential_helper.as_deref(),
        }
    }
}

pub struct TrampolineServer {
    listener: TcpListener,
    port: u16,
    handlers: Handlers,
}

impl TrampolineServer {
    pub async fn bind(tokens: TrampolineTokens) -> Result<Self, TrampolineError> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, ANY_PORT))
            .await
            .map_err(|source| TrampolineError::Io {
                context: "starting the trampoline server",
                source,
            })?;
        let address = listener
            .local_addr()
            .map_err(|source| TrampolineError::Io {
                context: "reading the trampoline server port",
                source,
            })?;
        Ok(Self {
            listener,
            port: address.port(),
            handlers: Handlers {
                tokens,
                askpass: None,
                credential_helper: None,
                limits: TrampolineLimits::default(),
                request_timeout: DEFAULT_REQUEST_TIMEOUT,
            },
        })
    }

    pub const fn port(&self) -> u16 {
        self.port
    }

    #[must_use]
    pub fn with_handler(
        mut self,
        identifier: TrampolineCommandIdentifier,
        handler: Arc<dyn TrampolineCommandHandler>,
    ) -> Self {
        match identifier {
            TrampolineCommandIdentifier::Askpass => self.handlers.askpass = Some(handler),
            TrampolineCommandIdentifier::CredentialHelper => {
                self.handlers.credential_helper = Some(handler);
            }
        }
        self
    }

    #[must_use]
    pub const fn with_limits(mut self, limits: TrampolineLimits) -> Self {
        self.handlers.limits = limits;
        self
    }

    #[must_use]
    pub const fn with_request_timeout(mut self, timeout: Duration) -> Self {
        self.handlers.request_timeout = timeout;
        self
    }

    pub async fn serve(self) -> Result<(), TrampolineError> {
        let Self {
            listener, handlers, ..
        } = self;
        let mut accept_loop = AcceptLoop {
            incoming: listener.incoming(),
            handlers: Arc::new(handlers),
            connections: Vec::new(),
            consecutive_failures: 0,
        };
        poll_fn(|context| accept_loop.poll(context))
            .await
            .map_err(|source| TrampolineError::Io {
                context: "accepting a trampoline connection",
                source,
            })
    }
}

struct AcceptLoop<'a> {
    incoming: Incoming<'a>,
    handlers: Arc<Handlers>,
    connections: Vec<BoxFuture<'static, ()>>,
    consecutive_failures: usize,
}

impl AcceptLoop<'_> {
    fn poll(&mut self, context: &mut Context<'_>) -> Poll<io::Result<()>> {
        loop {
            match Pin::new(&mut self.incoming).poll_next(context) {
                Poll::Ready(Some(Ok(stream))) => {
                    self.consecutive_failures = 0;
                    self.accept(stream);
                }
                Poll::Ready(Some(Err(error))) => {
                    self.consecutive_failures += 1;
                    if self.consecutive_failures > MAX_CONSECUTIVE_ACCEPT_FAILURES {
                        return Poll::Ready(Err(error));
                    }
                    log::error!("Trampoline client error: {error}");
                }
                Poll::Ready(None) => return Poll::Ready(Ok(())),
                Poll::Pending => break,
            }
        }
        self.connections
            .retain_mut(|connection| connection.as_mut().poll(context).is_pending());
        Poll::Pending
    }

    fn accept(&mut self, stream: TcpStream) {
        if self.connections.len() >= MAX_CONNECTIONS {
            log::error!("Too many trampoline connections, refusing a new one");
            return;
        }
        let handlers = Arc::clone(&self.handlers);
        self.connections
            .push(Box::pin(serve_connection(stream, handlers)));
    }
}

async fn read_command(
    stream: &mut TcpStream,
    limits: TrampolineLimits,
) -> Result<TrampolineCommand, TrampolineError> {
    let mut parser = TrampolineCommandParser::new(limits);
    let mut buffer = vec![0; READ_BUFFER_SIZE];
    while !parser.has_finished() {
        let count = stream
            .read(&mut buffer)
            .await
            .map_err(|source| TrampolineError::Io {
                context: "reading a trampoline request",
                source,
            })?;
        let chunk = buffer
            .get(..count)
            .filter(|chunk| !chunk.is_empty())
            .ok_or(TrampolineRequestError::Disconnected)?;
        parser.push_bytes(chunk)?;
    }
    Ok(parser.into_command()?)
}

async fn read_command_in_time(
    stream: &mut TcpStream,
    handlers: &Handlers,
) -> Result<TrampolineCommand, TrampolineError> {
    let timeout = async {
        Timer::after(handlers.request_timeout).await;
        Err(TrampolineRequestError::TimedOut.into())
    };
    or(read_command(stream, handlers.limits), timeout).await
}

async fn serve_connection(mut stream: TcpStream, handlers: Arc<Handlers>) {
    let command = match read_command_in_time(&mut stream, &handlers).await {
        Ok(command) => command,
        Err(error) => {
            log::error!("Error processing trampoline data: {error}");
            return;
        }
    };
    if !handlers.tokens.is_valid(&command.token) {
        log::error!("Tried to use invalid trampoline token");
        return;
    }
    let Some(handler) = handlers.handler(command.identifier) else {
        return;
    };
    let output = handler.handle(&command).await;
    if let Some(output) = output
        && let Err(error) = stream.write_all(output.as_bytes()).await
    {
        log::error!("Trampoline client error: {error}");
    }
    if let Err(error) = stream.close().await {
        log::debug!("Trampoline client error: {error}");
    }
}

#[cfg(test)]
mod tests;
