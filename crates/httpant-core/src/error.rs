// SPDX-License-Identifier: MIT OR Apache-2.0
use http::StatusCode;

use crate::BoxError;

/// `Result` with HTTPAnt's [`Error`].
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// HTTPAnt's error. Every message ends with what to do next.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// A body was larger than the limit it was read with.
    #[error("body is larger than the limit of {limit} bytes: raise the limit or stream the body")]
    BodyTooLarge {
        /// The limit that was exceeded, in bytes.
        limit: usize,
    },
    /// The client stopped sending the request body: no data for the server's body read timeout.
    #[error(
        "the request body stopped arriving for {idle:?}: send the body without long pauses, or ask the operator to raise the body read timeout"
    )]
    BodyTimeout {
        /// How long the body was waited for.
        idle: std::time::Duration,
    },
    /// The server was asked to hold more connections than the process may have open: refused at start, not found out under load.
    #[error(
        "the connection limit of {wanted} needs about {needed} open files but this process may have {available}: raise the limit (`ulimit -n`), or lower `Limits::max_connections`"
    )]
    ConnectionLimitTooHigh {
        /// The configured limit.
        wanted: usize,
        /// What the limit needs: connections plus a reserve for the listener, files and the rest.
        needed: usize,
        /// The process's soft limit on open files.
        available: usize,
    },
    /// Reading a body failed part-way.
    #[error("body could not be read: {0}; treat the request as failed")]
    Body(BoxError),
    /// A body was read as text but is not UTF-8.
    #[error("body is not valid UTF-8: read it as bytes instead")]
    NotUtf8,
    /// A value given to a client request's `.json(..)` could not be written as JSON (a map with keys that are not strings, a `Serialize` that failed).
    #[error(
        "the request body could not be written as JSON: {0}; send a type that serializes to JSON, or build the body yourself"
    )]
    JsonEncode(String),
    /// A response was read as JSON but its `Content-Type` is not a JSON type.
    #[error(
        "the response is not JSON (its content type is {content_type}): read it as text or bytes instead"
    )]
    NotJson {
        /// The media type the response declared, without parameters, or `none` when it declared no content type.
        content_type: String,
    },
    /// A response was read as JSON but its body is not JSON of the type asked for. The reason names the kind of failure and where, never the
    /// body's own text (which can hold secrets).
    #[error(
        "the response body is not the JSON asked for ({reason}): read it as text to see what the peer sent"
    )]
    InvalidJson {
        /// The kind of failure and its line and column.
        reason: String,
    },
    /// Binding or serving failed at the operating-system level.
    #[error("i/o error: {0}; check that the address is free and permitted")]
    Io(#[from] std::io::Error),
    /// An adapter id that no adapter has.
    #[error("unknown adapter `{id}`: use one of {available:?}")]
    UnknownAdapter {
        /// The id that was requested.
        id: String,
        /// The ids that exist in this build.
        available: Vec<&'static str>,
    },
    /// An adapter was asked for by id but is not compiled in.
    #[error("adapter `{id}` is not compiled in: enable the `{id}` feature")]
    AdapterNotCompiledIn {
        /// The adapter id that was requested.
        id: String,
    },
    /// A client request URL that is not usable.
    #[error("invalid URL `{url}`: {reason}; use an absolute http:// or https:// URL")]
    InvalidUrl {
        /// The URL as given, without any user name, password, query or fragment (those can carry secrets and never appear in an error).
        url: String,
        /// What is wrong with it.
        reason: &'static str,
    },
    /// A header name or value a client request cannot carry.
    #[error(
        "invalid header `{name}`: names are HTTP tokens and values may not contain CR, LF or NUL; remove or encode the offending characters"
    )]
    InvalidHeader {
        /// The header name as given (lossy for non-UTF8 bytes).
        name: String,
    },
    /// A client request for a scheme the chosen client adapter does not do.
    #[error(
        "scheme `{scheme}` is not supported by the `{adapter}` client adapter: use http:// or https://"
    )]
    UnsupportedScheme {
        /// The scheme asked for.
        scheme: String,
        /// The client adapter id.
        adapter: &'static str,
    },
    /// TLS was asked for on an adapter that does not terminate it; the server does not start, it never serves in clear instead.
    #[error(
        "the `{adapter}` adapter cannot terminate TLS: use the hyper or axum adapter, or terminate TLS at an edge and trust its proxy"
    )]
    TlsNotSupported {
        /// The adapter id.
        adapter: &'static str,
    },
    /// Cleartext HTTP/2 was asked for on an adapter that cannot serve it; the server does not start, it never serves HTTP/1.1 instead.
    #[error(
        "the `{adapter}` adapter cannot serve cleartext HTTP/2 (h2c): leave h2c off, or use the hyper, axum, poem, salvo or warp adapter with the `http2` feature"
    )]
    H2cNotSupported {
        /// The adapter id.
        adapter: &'static str,
    },
    /// A handler that is not `Send` was registered (`Server::local_route`) on an adapter that cannot run one; the server does not start.
    #[error(
        "the `{adapter}` adapter cannot run handlers that are not `Send`: use the actix-web adapter, or write the handler to be `Send` (an `Arc` where it holds an `Rc`)"
    )]
    LocalHandlersNotSupported {
        /// The adapter id.
        adapter: &'static str,
    },
    /// A client request for a scheme that exists but whose cargo feature is off.
    #[error("scheme `{scheme}` is not compiled in: enable the `{feature}` feature")]
    SchemeNotCompiledIn {
        /// The scheme asked for.
        scheme: String,
        /// The cargo feature that provides it.
        feature: &'static str,
    },
    /// A client told to refuse private addresses was about to connect to one (loopback, a private network, link-local such as a cloud metadata
    /// address, and the like), whether the URL named it, a name resolved to it, or a connection reached it.
    #[error(
        "refused to connect to the private address {address}: this client was built to refuse loopback, private, link-local and other non-public addresses; use a public address, or build the client without refuse_private_addresses"
    )]
    PrivateAddress {
        /// The address that was refused.
        address: std::net::IpAddr,
    },
    /// A client's TLS handshake failed (an untrusted or expired certificate, a name that does not match, a peer that does not speak TLS).
    #[error(
        "TLS handshake failed: {0}; check the host name and that its certificate is trusted and not expired (add_root_pem trusts a private CA)"
    )]
    TlsHandshake(String),
    /// TLS is configured wrongly (bad certificate or key, or the `tls` feature is off).
    #[error(
        "TLS configuration: {0}; check the root certificates given to the client (add_root_pem, root_store) and that the system certificate store is readable"
    )]
    Tls(String),
    /// A client could not use its proxy (a refused or failed CONNECT, wrong credentials, or a proxy setting that cannot be honoured).
    #[error(
        "proxy: {0}; check the proxy address and its credentials, and that it allows CONNECT to this host and port"
    )]
    Proxy(String),
    /// A client was told to follow redirects and one could not be followed (too many, a downgrade from https to http, an unusable `Location`).
    #[error("redirect: {0}; fetch the new address yourself, or adjust follow_redirects")]
    Redirect(String),
    /// A client request did not get a response head before its timeout.
    #[error("request timed out after {0:?}: raise the timeout or check the peer")]
    Timeout(std::time::Duration),
    /// A client could not connect before the connect timeout.
    #[error(
        "connecting timed out after {0:?}: raise the connect timeout or check the address and the network"
    )]
    ConnectTimeout(std::time::Duration),
    /// A response body went quiet for longer than the read timeout.
    #[error("the response went quiet for {0:?}: raise the read timeout or check the peer")]
    ReadTimeout(std::time::Duration),
    /// A client request failed in the transport (connect, send, receive).
    #[error("request failed: {0}; check the address and that the peer is up")]
    Request(BoxError),
}

impl Error {
    /// The status the default mapper answers with.
    pub fn status(&self) -> StatusCode {
        match self {
            Error::BodyTooLarge { .. } => StatusCode::PAYLOAD_TOO_LARGE,
            Error::BodyTimeout { .. } => StatusCode::REQUEST_TIMEOUT,
            Error::Body(_) | Error::NotUtf8 => StatusCode::BAD_REQUEST,
            Error::NotJson { .. } | Error::InvalidJson { .. } => StatusCode::BAD_GATEWAY,
            Error::JsonEncode(_)
            | Error::AdapterNotCompiledIn { .. }
            | Error::Io(_)
            | Error::UnknownAdapter { .. }
            | Error::InvalidUrl { .. }
            | Error::InvalidHeader { .. }
            | Error::UnsupportedScheme { .. }
            | Error::SchemeNotCompiledIn { .. }
            | Error::TlsNotSupported { .. }
            | Error::H2cNotSupported { .. }
            | Error::LocalHandlersNotSupported { .. }
            | Error::ConnectionLimitTooHigh { .. }
            | Error::Tls(_) => StatusCode::INTERNAL_SERVER_ERROR,
            Error::Timeout(_) | Error::ConnectTimeout(_) | Error::ReadTimeout(_) => {
                StatusCode::GATEWAY_TIMEOUT
            }
            Error::Request(_)
            | Error::TlsHandshake(_)
            | Error::PrivateAddress { .. }
            | Error::Proxy(_)
            | Error::Redirect(_) => StatusCode::BAD_GATEWAY,
        }
    }
}
