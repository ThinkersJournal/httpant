// SPDX-License-Identifier: MIT OR Apache-2.0
//! Adapter parity over HTTP/2 on TLS (ROADMAP row 35, the part the h2c pass left): a request body cut short, a response body that fails
//! part way, a handler that panics, a body over the limit, a body that stalls, and a connection that never sends a request. The client is
//! hyper's HTTP/2 client over tokio-rustls, not HTTPAnt. Each probe's answer is printed per adapter (`--nocapture`); an adapter that
//! negotiates h2 must give the same answer as every other, and the control (an ordinary request) must work first, so a silent probe is not
//! read as a defended one.
use std::collections::BTreeMap;
use std::io;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures_util::{StreamExt, stream};
use http_body::Frame;
use http_body_util::{BodyExt, Empty, Full, StreamBody};
use httpant_core::{Body, Bytes, IntoResponse, Request, Response};
use httpant_server::{FixedCert, Limits, Server, ServerCert, TlsAcceptor};
use hyper::client::conn::http2;
use hyper_util::rt::{TokioExecutor, TokioIo};
use rustls::RootCertStore;
use rustls::pki_types::{CertificateDer, ServerName};
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;

// warp terminates no TLS (`TlsNotSupported`), so it has no h2 over TLS to probe.
const IDS: &[&str] = &["hyper", "axum", "actix-web", "poem", "salvo"];
const WAIT: Duration = Duration::from_secs(6);

/// The adapters whose library gives HTTPAnt no head timer to set.
const HEADER_TIMEOUT_NOT_SET: &[&str] = &["axum", "poem"];

static HANDLER_SAW: Mutex<Option<String>> = Mutex::new(None);

/// What the handler saw of its request body, waiting up to 5 s for it (a loaded runner can answer the client first).
async fn handler_saw() -> String {
    for _ in 0..100 {
        if let Some(seen) = HANDLER_SAW.lock().unwrap().clone() {
            return seen;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    "never finished".to_owned()
}

async fn ok(_req: Request) -> Response {
    "ok".into_response()
}

/// Records that the handler future was dropped before it finished: an adapter may cancel a handler when the client resets the stream, and
/// that is a different answer from a handler that hangs.
struct DropNote(bool);

impl Drop for DropNote {
    fn drop(&mut self) {
        if !self.0 {
            let mut seen = HANDLER_SAW.lock().unwrap();
            seen.get_or_insert_with(|| "dropped".to_owned());
        }
    }
}

/// What the handler saw, as the parity matrix compares it: an adapter that hands the handler the body error and one that cancels the
/// handler both leave it without a complete body, so the two are one answer. Only a handler that neither ends nor is dropped is "never finished".
fn handler_outcome(seen: String) -> String {
    if seen == "dropped" {
        "error body could not be read".to_owned()
    } else {
        seen
    }
}

async fn echo(req: Request) -> Response {
    let mut note = DropNote(false);
    let seen = match req.into_body().bytes(1 << 20).await {
        Ok(b) => format!("complete {} bytes", b.len()),
        Err(e) => format!("error {}", e.to_string().split(':').next().unwrap_or("")),
    };
    *HANDLER_SAW.lock().unwrap() = Some(seen.clone());
    note.0 = true;
    seen.into_response()
}

async fn fail(_req: Request) -> Response {
    let frames: Vec<Result<Frame<Bytes>, io::Error>> = vec![
        Ok(Frame::data(Bytes::from_static(b"first part"))),
        Err(io::Error::other("source failed")),
    ];
    Response::new(Body::new(StreamBody::new(stream::iter(frames))))
}

async fn boom(_req: Request) -> Response {
    panic!("probe panic");
}

fn pair() -> (TlsAcceptor, TlsConnector) {
    let made = rcgen::generate_simple_self_signed(vec!["localhost".to_owned()]).unwrap();
    let cert = ServerCert::from_pem(
        made.cert.pem().as_bytes(),
        made.signing_key.serialize_pem().as_bytes(),
    )
    .unwrap();
    let mut roots = RootCertStore::empty();
    roots
        .add(CertificateDer::from(made.cert.der().to_vec()))
        .unwrap();
    let mut config = rustls::ClientConfig::builder_with_provider(Arc::new(
        rustls::crypto::aws_lc_rs::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .unwrap()
    .with_root_certificates(roots)
    .with_no_client_auth();
    config.alpn_protocols = vec![b"h2".to_vec(), b"http/1.1".to_vec()];
    (
        TlsAcceptor::new(FixedCert::new(cert)),
        TlsConnector::from(Arc::new(config)),
    )
}

type Sender<B> = http2::SendRequest<B>;

/// A further connection to a server that already negotiated h2 once: a loaded runner can fail one connect or handshake, so it is tried a few
/// times before the probe is called failed.
async fn reconnect<B>(addr: std::net::SocketAddr, c: &TlsConnector) -> Sender<B>
where
    B: http_body::Body<Data = Bytes> + Send + Unpin + 'static,
    B::Error: Into<Box<dyn std::error::Error + Send + Sync>>,
{
    for attempt in 1..=5 {
        if let Some(s) = connect::<B>(addr, c).await {
            return s;
        }
        eprintln!("reconnect to {addr}: try {attempt} of 5 got no h2 connection");
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    panic!("no h2 connection after 5 tries to a server that negotiated h2 before");
}

/// A TLS connection; `None` when the adapter did not negotiate h2.
async fn connect<B>(addr: std::net::SocketAddr, c: &TlsConnector) -> Option<Sender<B>>
where
    B: http_body::Body<Data = Bytes> + Send + Unpin + 'static,
    B::Error: Into<Box<dyn std::error::Error + Send + Sync>>,
{
    let tcp = TcpStream::connect(addr).await.ok()?;
    let tls = c
        .connect(ServerName::try_from("localhost").unwrap(), tcp)
        .await
        .ok()?;
    if tls.get_ref().1.alpn_protocol() != Some(&b"h2"[..]) {
        return None;
    }
    let (sender, conn) = http2::handshake(TokioExecutor::new(), TokioIo::new(tls))
        .await
        .ok()?;
    tokio::spawn(conn);
    Some(sender)
}

type Chunks = stream::Iter<std::vec::IntoIter<Result<Frame<Bytes>, io::Error>>>;
type Cut = StreamBody<Chunks>;

async fn status_and_body<B>(sender: &mut Sender<B>, req: hyper::Request<B>) -> String
where
    B: http_body::Body<Data = Bytes> + Send + Unpin + 'static,
    B::Error: Into<Box<dyn std::error::Error + Send + Sync>>,
{
    match tokio::time::timeout(WAIT, sender.send_request(req)).await {
        Err(_) => "no answer".to_owned(),
        Ok(Err(_)) => "stream reset or connection closed".to_owned(),
        Ok(Ok(res)) => {
            let status = res.status().as_u16();
            match tokio::time::timeout(WAIT, res.into_body().collect()).await {
                Err(_) => format!("{status}, body never ended"),
                Ok(Err(_)) => format!("{status}, body cut"),
                Ok(Ok(_)) => format!("{status}, body complete"),
            }
        }
    }
}

fn cut_body(parts: usize) -> Cut {
    let mut frames: Vec<Result<Frame<Bytes>, io::Error>> = (0..parts)
        .map(|_| Ok(Frame::data(Bytes::from(vec![b'x'; 100]))))
        .collect();
    frames.push(Err(io::Error::other("client gave up")));
    StreamBody::new(stream::iter(frames))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn h2_over_tls_agrees_on_every_adapter() {
    let mut matrix: BTreeMap<&str, BTreeMap<String, String>> = BTreeMap::new();
    for id in IDS {
        let (acceptor, client) = pair();
        let server = Server::with_adapter(id)
            .unwrap()
            .limits(
                Limits::default()
                    .max_body_bytes(1024)
                    .body_read_timeout(Duration::from_secs(1))
                    .header_read_timeout(Duration::from_secs(1)),
            )
            .shutdown_grace(Duration::from_secs(1))
            .tls(acceptor)
            .get("/ok", ok)
            .post("/echo", echo)
            .get("/fail", fail)
            .get("/boom", boom)
            .bind("127.0.0.1:0")
            .await
            .unwrap();
        let addr = server.addr();
        let mut row: BTreeMap<String, String> = BTreeMap::new();
        let uri = |p: &str| format!("https://localhost{p}");

        // Control: an ordinary request on a fresh h2 connection.
        let Some(mut s) = connect::<Empty<Bytes>>(addr, &client).await else {
            println!("{id}: does not negotiate h2");
            let _ = server.shutdown().await;
            continue;
        };
        let req = hyper::Request::get(uri("/ok")).body(Empty::new()).unwrap();
        row.insert("control".into(), status_and_body(&mut s, req).await);

        // A request body cut short: the client resets the stream after 100 bytes.
        *HANDLER_SAW.lock().unwrap() = None;
        let mut s = reconnect::<Cut>(addr, &client).await;
        let req = hyper::Request::post(uri("/echo"))
            .body(cut_body(1))
            .unwrap();
        let answer = status_and_body(&mut s, req).await;
        let saw = handler_saw().await;
        println!("{id}: cut request body, handler ended as `{saw}`");
        row.insert(
            "cut request body".into(),
            format!("client: {answer}; handler: {}", handler_outcome(saw)),
        );

        // A response body whose source fails part way.
        let mut s = reconnect::<Empty<Bytes>>(addr, &client).await;
        let req = hyper::Request::get(uri("/fail"))
            .body(Empty::new())
            .unwrap();
        // The error either resets the stream before the head is read or cuts the body after a 200 head: both are a body that was not
        // ended as complete, and which one the client sees depends on timing. Only a complete answer is a divergence.
        let answer = status_and_body(&mut s, req).await;
        let answer = if answer.ends_with("body complete") {
            answer
        } else if answer == "stream reset or connection closed" || answer.ends_with("body cut") {
            "cut, not complete".to_owned()
        } else {
            answer
        };
        row.insert("failing response body".into(), answer);

        // A panic, then an ordinary request on the same connection.
        let mut s = reconnect::<Empty<Bytes>>(addr, &client).await;
        let req = hyper::Request::get(uri("/boom"))
            .body(Empty::new())
            .unwrap();
        let first = status_and_body(&mut s, req).await;
        let req = hyper::Request::get(uri("/ok")).body(Empty::new()).unwrap();
        let after = status_and_body(&mut s, req).await;
        row.insert(
            "panic, then same connection".into(),
            format!("{first}; then {after}"),
        );

        // A body over the limit, announced by Content-Length.
        let mut s = reconnect::<Full<Bytes>>(addr, &client).await;
        let req = hyper::Request::post(uri("/echo"))
            .body(Full::new(Bytes::from(vec![b'x'; 4096])))
            .unwrap();
        row.insert(
            "over limit, length known".into(),
            status_and_body(&mut s, req).await,
        );

        // A body over the limit with no length: 8 chunks of 512 bytes.
        *HANDLER_SAW.lock().unwrap() = None;
        let mut s = reconnect::<StreamBody<Chunks>>(addr, &client).await;
        let frames: Vec<Result<Frame<Bytes>, io::Error>> = (0..8)
            .map(|_| Ok(Frame::data(Bytes::from(vec![b'x'; 512]))))
            .collect();
        let req = hyper::Request::post(uri("/echo"))
            .body(StreamBody::new(stream::iter(frames)))
            .unwrap();
        let answer = status_and_body(&mut s, req).await;
        row.insert(
            "over limit, no length".into(),
            format!("client: {answer}; handler: {}", handler_saw().await),
        );

        // A body that stalls after 100 bytes (the limit is a 1 s idle wait).
        *HANDLER_SAW.lock().unwrap() = None;
        let mut s = reconnect::<
            StreamBody<stream::Chain<Chunks, stream::Pending<Result<Frame<Bytes>, io::Error>>>>,
        >(addr, &client)
        .await;
        let first: Vec<Result<Frame<Bytes>, io::Error>> =
            vec![Ok(Frame::data(Bytes::from(vec![b'x'; 100])))];
        let req = hyper::Request::post(uri("/echo"))
            .body(StreamBody::new(
                stream::iter(first).chain(stream::pending()),
            ))
            .unwrap();
        let answer = status_and_body(&mut s, req).await;
        row.insert(
            "stalled request body".into(),
            format!("client: {answer}; handler: {}", handler_saw().await),
        );

        // Connected and negotiated, then silent: does the server let go?
        let tcp = TcpStream::connect(addr).await.unwrap();
        let tls = client
            .connect(ServerName::try_from("localhost").unwrap(), tcp)
            .await
            .unwrap();
        let mut tls = tls;
        let mut b = [0u8; 64];
        let held = match tokio::time::timeout(
            Duration::from_secs(4),
            tokio::io::AsyncReadExt::read(&mut tls, &mut b),
        )
        .await
        {
            Err(_) => "held open 4 s".to_owned(),
            Ok(Ok(0)) | Ok(Err(_)) => "closed".to_owned(),
            Ok(Ok(_)) => "sent bytes (settings) and kept it".to_owned(),
        };
        row.insert("silent after TLS".into(), held);
        let _ = server.shutdown().await;
        matrix.insert(id, row);
    }

    // A connection that negotiated h2 and then says nothing is let go by the adapters that declare `header_read_timeout: Yes`
    // (docs/LIMITS-BY-ADAPTER.md); the others hold it, and say so. Held to the declaration rather than to each other.
    for (id, row) in &mut matrix {
        let answer = row.remove("silent after TLS").unwrap();
        let declared = !HEADER_TIMEOUT_NOT_SET.contains(id);
        assert_eq!(
            answer == "closed",
            declared,
            "{id}: a silent h2 connection was `{answer}` but the adapter declares header_read_timeout {declared}"
        );
    }
    let probes: Vec<String> = matrix
        .values()
        .next()
        .map(|r| r.keys().cloned().collect())
        .unwrap_or_default();
    let mut disagreements = Vec::new();
    for probe in &probes {
        println!("-- {probe}");
        let mut answers: BTreeMap<&String, Vec<&str>> = BTreeMap::new();
        for (id, row) in &matrix {
            let a = &row[probe];
            println!("   {id:10} {a}");
            answers.entry(a).or_default().push(id);
        }
        if answers.len() > 1 {
            disagreements.push(format!("{probe}: {answers:?}"));
        }
    }
    for (id, row) in &matrix {
        assert!(
            row["control"].starts_with("200, body complete"),
            "{id}: the control failed: {}",
            row["control"]
        );
    }
    assert!(
        matrix.len() >= 4,
        "only {} adapters negotiated h2",
        matrix.len()
    );
    assert!(
        disagreements.is_empty(),
        "adapters disagree over h2 on TLS:\n{}",
        disagreements.join("\n")
    );
}

#[test]
fn the_declarations_are_the_ones_this_file_tests() {
    use httpant_core::Support;
    use httpant_server::{AxumAdapter, HyperAdapter, PoemAdapter, SalvoAdapter, ServerAdapter};
    let adapters: [&dyn ServerAdapter; 4] =
        [&HyperAdapter, &AxumAdapter, &PoemAdapter, &SalvoAdapter];
    for a in adapters {
        let want = if HEADER_TIMEOUT_NOT_SET.contains(&a.id()) {
            Support::No
        } else {
            Support::Yes
        };
        assert_eq!(a.capabilities().header_read_timeout, want, "{}", a.id());
    }
}

/// The retry in `reconnect` must not turn a server that is not there into a pass: with nothing listening, all five tries fail and the probe panics.
#[tokio::test]
#[should_panic(expected = "no h2 connection after 5 tries")]
async fn reconnect_still_fails_when_nothing_is_listening() {
    let (_acceptor, client) = pair();
    let addr = {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.local_addr().unwrap()
    };
    let _ = reconnect::<Empty<Bytes>>(addr, &client).await;
}
