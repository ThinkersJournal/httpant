// SPDX-License-Identifier: MIT OR Apache-2.0
//! `Limits::write_idle_timeout` (ROADMAP row 42) on every adapter. A client asks for an endless streamed body and does not read. With the
//! knob set, an adapter that declares it drops the body; with the knob off (the control, same wait) it still holds it. An adapter that
//! declares `No` holds it either way, so the declaration cannot go stale. A client that does read is not cut.
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use http_body::Frame;
use httpant_core::{Body, Bytes, Request, Response, Support};
use httpant_server::{
    CertSource, CertSourceError, Limits, RunningServer, Server, ServerCert, TlsAcceptor,
};
use rustls::pki_types::{CertificateDer, ServerName};

const IDS: [&str; 6] = ["hyper", "axum", "actix-web", "poem", "salvo", "warp"];
const IDLE: Duration = Duration::from_secs(2);
const WAIT: Duration = Duration::from_secs(8);

/// Endless 64 KiB chunks; says when it is dropped.
struct Endless {
    chunk: Bytes,
    dropped: Arc<AtomicBool>,
}

impl Drop for Endless {
    fn drop(&mut self) {
        self.dropped.store(true, Ordering::SeqCst);
    }
}

impl http_body::Body for Endless {
    type Data = Bytes;
    type Error = std::convert::Infallible;

    fn poll_frame(
        self: Pin<&mut Self>,
        _cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, Self::Error>>> {
        Poll::Ready(Some(Ok(Frame::data(self.chunk.clone()))))
    }
}

struct Source(Arc<ServerCert>);

impl CertSource for Source {
    fn cert_for<'a>(
        &'a self,
        _name: Option<&'a str>,
    ) -> httpant_core::BoxFuture<'a, Result<Option<Arc<ServerCert>>, CertSourceError>> {
        Box::pin(async move { Ok(Some(Arc::clone(&self.0))) })
    }
}

#[allow(deprecated)] // rustls deprecates `ring` (no post-quantum); switching providers is ROADMAP row 43
fn tls_pair() -> (TlsAcceptor, Arc<rustls::ClientConfig>) {
    let made = rcgen::generate_simple_self_signed(vec!["localhost".into()]).unwrap();
    let cert = ServerCert::from_pem(
        made.cert.pem().as_bytes(),
        made.signing_key.serialize_pem().as_bytes(),
    )
    .unwrap();
    let mut roots = rustls::RootCertStore::empty();
    roots
        .add(CertificateDer::from(made.cert.der().to_vec()))
        .unwrap();
    let client = rustls::ClientConfig::builder_with_provider(Arc::new(
        rustls::crypto::ring::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .unwrap()
    .with_root_certificates(roots)
    .with_no_client_auth();
    (TlsAcceptor::new(Source(Arc::new(cert))), Arc::new(client))
}

async fn start(
    id: &str,
    idle: Duration,
    tls: Option<TlsAcceptor>,
) -> (RunningServer, Arc<AtomicBool>) {
    let dropped = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&dropped);
    let mut server = Server::with_adapter(id)
        .unwrap()
        .limits(Limits::default().write_idle_timeout(idle))
        .shutdown_grace(Duration::from_secs(1))
        .get("/stream", move |_req: Request| {
            let dropped = Arc::clone(&flag);
            async move {
                Response::new(Body::new(Endless {
                    chunk: Bytes::from(vec![b'x'; 64 * 1024]),
                    dropped,
                }))
            }
        });
    if let Some(tls) = tls {
        server = server.tls(tls);
    }
    (server.bind("127.0.0.1:0").await.unwrap(), dropped)
}

const REQUEST: &[u8] = b"GET /stream HTTP/1.1\r\nHost: localhost\r\n\r\n";

/// Ask for the stream, never read, and say whether the server dropped the body within `WAIT`. The socket stays open throughout.
fn dropped_while_unread(
    addr: SocketAddr,
    tls: Option<Arc<rustls::ClientConfig>>,
    dropped: &AtomicBool,
) -> bool {
    let mut tcp = TcpStream::connect(addr).unwrap();
    let mut session = tls.map(|c| {
        rustls::ClientConnection::new(c, ServerName::try_from("localhost").unwrap()).unwrap()
    });
    match &mut session {
        Some(s) => {
            let mut stream = rustls::Stream::new(s, &mut tcp);
            stream.write_all(REQUEST).unwrap();
            stream.flush().unwrap();
        }
        None => tcp.write_all(REQUEST).unwrap(),
    }
    let started = Instant::now();
    while started.elapsed() < WAIT && !dropped.load(Ordering::SeqCst) {
        std::thread::sleep(Duration::from_millis(100));
    }
    dropped.load(Ordering::SeqCst)
}

async fn check(id: &'static str, over_tls: bool, idle: Duration, expect_drop: bool) {
    let (acceptor, client) = if over_tls {
        let (a, c) = tls_pair();
        (Some(a), Some(c))
    } else {
        (None, None)
    };
    let (server, dropped) = start(id, idle, acceptor).await;
    let addr = server.addr();
    let flag = Arc::clone(&dropped);
    let got = tokio::task::spawn_blocking(move || dropped_while_unread(addr, client, &flag))
        .await
        .unwrap();
    assert_eq!(
        got, expect_drop,
        "{id} (tls: {over_tls}, knob: {idle:?}): body dropped = {got}"
    );
    let _ = server.shutdown().await;
}

fn declares(id: &str) -> bool {
    let capability = match id {
        "hyper" | "axum" | "poem" | "salvo" => Support::Yes,
        _ => Support::No,
    };
    capability == Support::Yes
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn cleartext_with_the_knob_on_and_off() {
    let mut all = tokio::task::JoinSet::new();
    for id in IDS {
        all.spawn(check(id, false, IDLE, declares(id)));
        all.spawn(check(id, false, Duration::ZERO, false));
    }
    while let Some(done) = all.join_next().await {
        done.unwrap();
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn tls_with_the_knob_on_and_off() {
    let mut all = tokio::task::JoinSet::new();
    // warp does not terminate TLS here.
    for id in ["hyper", "axum", "actix-web", "poem", "salvo"] {
        all.spawn(check(id, true, IDLE, true));
        all.spawn(check(id, true, Duration::ZERO, false));
    }
    while let Some(done) = all.join_next().await {
        done.unwrap();
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_client_that_reads_is_not_cut() {
    for id in IDS {
        let (server, dropped) = start(id, IDLE, None).await;
        let addr = server.addr();
        let flag = Arc::clone(&dropped);
        let read = tokio::task::spawn_blocking(move || {
            let mut tcp = TcpStream::connect(addr).unwrap();
            tcp.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            tcp.write_all(REQUEST).unwrap();
            let mut buf = vec![0u8; 64 * 1024];
            let started = Instant::now();
            while started.elapsed() < IDLE * 3 {
                match tcp.read(&mut buf) {
                    Ok(0) => return Err("closed".to_owned()),
                    Ok(_) => {}
                    Err(e) => return Err(e.to_string()),
                }
            }
            // Looked at while the socket is still open: closing it drops the body too.
            if flag.load(Ordering::SeqCst) {
                return Err("body dropped".to_owned());
            }
            Ok(())
        })
        .await
        .unwrap();
        assert_eq!(read, Ok(()), "{id}");
        let _ = server.shutdown().await;
    }
}

#[test]
fn the_declarations_are_the_ones_this_file_tests() {
    use httpant_server::{
        ActixAdapter, AxumAdapter, HyperAdapter, PoemAdapter, SalvoAdapter, ServerAdapter,
        WarpAdapter,
    };
    let adapters: [&dyn ServerAdapter; 6] = [
        &HyperAdapter,
        &AxumAdapter,
        &ActixAdapter,
        &PoemAdapter,
        &SalvoAdapter,
        &WarpAdapter,
    ];
    for a in adapters {
        let want = if declares(a.id()) {
            Support::Yes
        } else {
            Support::No
        };
        assert_eq!(a.capabilities().write_idle_timeout, want, "{}", a.id());
    }
}
