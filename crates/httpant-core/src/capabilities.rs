// SPDX-License-Identifier: MIT OR Apache-2.0
/// Default limit applied when buffering a body, in bytes (2 MiB). Visible in [`Capabilities`] so it is never a hidden number.
pub const DEFAULT_BODY_LIMIT: usize = 2 * 1024 * 1024;

/// Whether an adapter does a thing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Support {
    /// Passes the conformance case for it.
    Yes,
    /// Cannot do it; using it must return a named error, never partly work.
    No,
    /// Not yet established by a conformance run. The starting value for every adapter.
    Unknown,
}

/// What an adapter can and cannot do (design section 8). Filled by the conformance run, not by assertion.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Capabilities {
    /// Request bodies reach the handler incrementally.
    pub streaming_request_bodies: Support,
    /// Response bodies are sent as produced.
    pub streaming_response_bodies: Support,
    /// An in-flight request completes after shutdown is requested.
    pub graceful_shutdown: Support,
    /// Accepts handlers that are not `Send` (actix-web).
    pub local_handlers: Support,
    /// Terminates TLS on the listener using a certificate source (feature `tls`). An adapter that says `No` is refused a TLS request at start-up, never served in clear.
    pub tls: Support,
    /// Serves HTTP/2 on TLS listeners, negotiated by ALPN `h2` (feature `http2` of `httpant-server`). An adapter that says `No` never offers `h2`, so
    /// a client always gets HTTP/1.1 from it.
    pub http2: Support,
    /// Serves cleartext HTTP/2 by prior knowledge (h2c) when asked to (`h2c(true)`; feature `http2`). An adapter that says `No` makes a request for
    /// h2c fail at start-up with a named error, never serving HTTP/1.1 instead.
    pub h2c: Support,
    /// Refuses cleartext HTTP/2 unless asked for it, which is the default everywhere it can be done. `No` means the adapter's web library accepts the
    /// h2c preface on a cleartext listener and HTTPAnt cannot stop it (warp, `docs/H2C-POLICY.md`): said in the capability matrix, not hidden.
    pub h2c_refusable: Support,
    /// Enforces `Limits::max_connections` itself (accepting pauses at the limit and resumes as connections close). `No` means HTTPAnt cannot
    /// reach the library's accept loop (warp) and the number of connections is whatever the operating system and the library allow:
    /// said in the capability documents, not hidden.
    pub connection_limit: Support,
    /// Enforces `Limits::header_read_timeout` (a client that does not finish its request head in time is cut off). `No` means the library gives
    /// HTTPAnt no way to set one (axum, poem, warp) and what it does by default is what a client gets: said in the capability documents.
    pub header_read_timeout: Support,
    /// Enforces `Limits::write_idle_timeout` (off unless set) on cleartext and TLS listeners alike. `No` means HTTPAnt does not hold the stream
    /// on at least the cleartext listener: warp, and actix-web (which does enforce it over TLS).
    pub write_idle_timeout: Support,
    /// The body limit the adapter applies unless told otherwise, in bytes.
    pub default_body_limit: usize,
}

impl Default for Capabilities {
    fn default() -> Self {
        Self {
            streaming_request_bodies: Support::Unknown,
            streaming_response_bodies: Support::Unknown,
            graceful_shutdown: Support::Unknown,
            local_handlers: Support::Unknown,
            tls: Support::Unknown,
            http2: Support::Unknown,
            h2c: Support::Unknown,
            h2c_refusable: Support::Unknown,
            connection_limit: Support::Unknown,
            header_read_timeout: Support::Unknown,
            write_idle_timeout: Support::Unknown,
            default_body_limit: DEFAULT_BODY_LIMIT,
        }
    }
}

/// What a client adapter can and cannot do (design section 5). Filled by the client conformance run, not by assertion.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ClientCapabilities {
    /// A request body is sent as it is produced.
    pub streaming_request_bodies: Support,
    /// A response body reaches the caller as it arrives.
    pub streaming_response_bodies: Support,
    /// Idle connections are reused for later requests to the same host.
    pub connection_reuse: Support,
    /// `3xx` responses are followed. A client that does not follow returns the `3xx` as it is, never half-follows.
    pub follows_redirects: Support,
    /// `https://` is supported.
    pub tls: Support,
    /// The limit `ClientResponse::bytes`/`text` apply unless told otherwise, in bytes.
    pub default_body_limit: usize,
}

impl Default for ClientCapabilities {
    fn default() -> Self {
        Self {
            streaming_request_bodies: Support::Unknown,
            streaming_response_bodies: Support::Unknown,
            connection_reuse: Support::Unknown,
            follows_redirects: Support::Unknown,
            tls: Support::Unknown,
            default_body_limit: DEFAULT_BODY_LIMIT,
        }
    }
}
