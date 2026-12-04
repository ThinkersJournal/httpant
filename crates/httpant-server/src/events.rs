// SPDX-License-Identifier: MIT OR Apache-2.0
//! Failures the operator would not otherwise see (ROADMAP row 28): one hook, [`ServerEvents`], and the backoff every accept loop of
//! HTTPAnt's own shares.
//!
//! What is reported depends on who owns the accept loop. hyper, axum, poem, salvo and actix-web with TLS accept through HTTPAnt's code, so a
//! failed accept is reported there. actix-web without TLS and warp accept inside their library, which says nothing to HTTPAnt: no
//! [`ServerEvent::AcceptFailed`] comes from them. A handler panic is reported on every adapter. Errors on a connection that is already open
//! (a reset, a malformed request, a refused write) are not reported.

use std::fmt;
use std::io;
use std::sync::Arc;
use std::time::Duration;

/// Something that went wrong in a running server.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ServerEvent {
    /// The listening socket failed to accept a connection (for example, the process is out of file descriptors). The server waits and
    /// tries again. A client that gives up before it is accepted is not reported.
    AcceptFailed {
        /// The kind of the error.
        kind: io::ErrorKind,
        /// The operating system's message.
        error: String,
    },
    /// A handler, or a layer around the routes, panicked; the client got `500`. The panic's message is not repeated here (the panic hook
    /// has it). `path` is client-supplied: it is cut to 256 bytes and anything that is not printable ASCII is replaced by `?`.
    HandlerPanicked {
        /// The request's method.
        method: String,
        /// The request's path, without the query.
        path: String,
    },
}

/// Receives [`ServerEvent`]s, see [`Server::on_event`](crate::Server::on_event). Called on the server's own tasks, so it must not block:
/// queue the event and return. Any `Fn(&ServerEvent)` closure is one.
pub trait ServerEvents: Send + Sync + 'static {
    /// Something happened.
    fn event(&self, event: &ServerEvent);
}

impl<F: Fn(&ServerEvent) + Send + Sync + 'static> ServerEvents for F {
    fn event(&self, event: &ServerEvent) {
        self(event);
    }
}

/// The sink, if there is one.
#[derive(Clone, Default)]
pub(crate) struct Events(Option<Arc<dyn ServerEvents>>);

impl fmt::Debug for Events {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(if self.0.is_some() {
            "Events(set)"
        } else {
            "Events(none)"
        })
    }
}

impl Events {
    pub(crate) fn new(sink: impl ServerEvents) -> Self {
        Self(Some(Arc::new(sink)))
    }

    pub(crate) fn emit(&self, event: &ServerEvent) {
        if let Some(sink) = &self.0 {
            sink.event(event);
        }
    }
}

const FIRST_WAIT: Duration = Duration::from_millis(5);
const LONGEST_WAIT: Duration = Duration::from_secs(1);

/// The waits between failed accepts: 5 ms, doubling to 1 s. Make a new one after a successful accept.
pub(crate) struct AcceptBackoff(Duration);

impl AcceptBackoff {
    pub(crate) fn new() -> Self {
        Self(FIRST_WAIT)
    }

    /// Report a failed accept and wait. An error that belongs to the one connection that was being accepted is neither reported nor
    /// waited for: the next accept can succeed at once.
    pub(crate) async fn failed(&mut self, events: &Events, error: &io::Error) {
        use io::ErrorKind::{ConnectionAborted, ConnectionRefused, ConnectionReset};
        if matches!(
            error.kind(),
            ConnectionAborted | ConnectionRefused | ConnectionReset
        ) {
            return;
        }
        events.emit(&ServerEvent::AcceptFailed {
            kind: error.kind(),
            error: error.to_string(),
        });
        tokio::time::sleep(self.0).await;
        self.0 = (self.0 * 2).min(LONGEST_WAIT);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    fn recorder() -> (Events, Arc<Mutex<Vec<ServerEvent>>>) {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&seen);
        let events = Events::new(move |e: &ServerEvent| sink.lock().unwrap().push(e.clone()));
        (events, seen)
    }

    #[tokio::test(start_paused = true)]
    async fn a_failure_is_reported_and_the_wait_doubles_to_one_second() {
        let (events, seen) = recorder();
        let mut backoff = AcceptBackoff::new();
        let mut waits = Vec::new();
        for _ in 0..10 {
            let before = tokio::time::Instant::now();
            backoff
                .failed(&events, &io::Error::other("too many open files"))
                .await;
            waits.push(before.elapsed().as_millis());
        }
        assert_eq!(waits, [5, 10, 20, 40, 80, 160, 320, 640, 1000, 1000]);
        assert_eq!(seen.lock().unwrap().len(), 10);
    }

    #[tokio::test(start_paused = true)]
    async fn a_connection_that_gave_up_is_neither_reported_nor_waited_for() {
        let (events, seen) = recorder();
        let before = tokio::time::Instant::now();
        AcceptBackoff::new()
            .failed(&events, &io::ErrorKind::ConnectionAborted.into())
            .await;
        assert_eq!(before.elapsed(), Duration::ZERO);
        assert!(seen.lock().unwrap().is_empty());
    }
}
