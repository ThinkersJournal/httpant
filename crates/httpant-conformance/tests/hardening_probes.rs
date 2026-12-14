// SPDX-License-Identifier: MIT OR Apache-2.0
//! Hardening probes (ROADMAP rows 40 and 41): HTTP/1.1 framing shapes and HTTP/2 flood shapes (rapid reset, CONTINUATION, SETTINGS, PING). Each
//! probe runs on every adapter that can take the traffic, with a control (an ordinary request, or a valid HTTP/2 request answered on the same kind
//! of connection) so a silent probe is not mistaken for a defended one. Results are printed (`--nocapture`), one line per adapter and case.
//! Only the cases the RFCs forbid a server to accept, and the controls, are asserted.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use httpant_core::{IntoResponse, Request, Response};
use httpant_server::Server;

const IDS: &[&str] = &["hyper", "axum", "actix-web", "poem", "salvo", "warp"];

static SMUGGLED_HITS: AtomicUsize = AtomicUsize::new(0);

/// Reads the whole body, so the framing it arrived in is consumed before the answer (an unread body would hide what comes after it).
async fn ok(req: Request) -> Response {
    match req.into_body().bytes(1 << 20).await {
        Ok(_) => "ok".into_response(),
        Err(e) => e.into_response(),
    }
}

async fn smuggled(_req: Request) -> Response {
    SMUGGLED_HITS.fetch_add(1, Ordering::SeqCst);
    "smuggled".into_response()
}

async fn start(id: &str, h2c: bool) -> Result<httpant_server::RunningServer, String> {
    let mut server = Server::with_adapter(id).map_err(|e| e.to_string())?;
    if h2c {
        server = server.h2c(true);
    }
    server
        .get("/ok", ok)
        .post("/ok", ok)
        .get("/smuggled", smuggled)
        .post("/smuggled", smuggled)
        .bind("127.0.0.1:0")
        .await
        .map_err(|e| e.to_string())
}

/// Write `request`, then read until the peer closes, `wait` passes, or 64 KiB arrive. Errors on write or read end the read, not the probe.
fn raw(addr: SocketAddr, request: &[u8], wait: Duration) -> Vec<u8> {
    let mut s = TcpStream::connect(addr).unwrap();
    s.set_read_timeout(Some(Duration::from_millis(250)))
        .unwrap();
    let _ = s.write_all(request);
    let mut out = Vec::new();
    let mut buf = [0u8; 4096];
    let end = Instant::now() + wait;
    while Instant::now() < end && out.len() < 65536 {
        match s.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => out.extend_from_slice(&buf[..n]),
            Err(e)
                if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::TimedOut => {}
            Err(_) => break,
        }
    }
    out
}

fn first_status(response: &[u8]) -> String {
    let text = String::from_utf8_lossy(response);
    match text.lines().next() {
        Some(l) if l.starts_with("HTTP/") => l.split(' ').nth(1).unwrap_or("?").to_string(),
        _ => "closed".to_string(),
    }
}

fn responses(response: &[u8]) -> usize {
    String::from_utf8_lossy(response)
        .matches("HTTP/1.1 ")
        .count()
}

/// One HTTP/1.1 framing probe: the bytes, and whether RFC 9110/9112 says a server MUST NOT accept the message (so `accepted` is a defect).
struct Case {
    name: &'static str,
    request: &'static str,
    must_refuse: bool,
}

const SMUGGLED: &str = "GET /smuggled HTTP/1.1\r\nHost: x\r\n\r\n";

fn cases() -> Vec<Case> {
    vec![
        Case {
            name: "two Content-Length headers that differ",
            request: "POST /ok HTTP/1.1\r\nHost: x\r\nContent-Length: 0\r\nContent-Length: 36\r\n\r\nGET /smuggled HTTP/1.1\r\nHost: x\r\n\r\n",
            must_refuse: true,
        },
        Case {
            name: "Content-Length list that differs (0, 36)",
            request: "POST /ok HTTP/1.1\r\nHost: x\r\nContent-Length: 0, 36\r\n\r\nGET /smuggled HTTP/1.1\r\nHost: x\r\n\r\n",
            must_refuse: true,
        },
        Case {
            name: "Content-Length and Transfer-Encoding: chunked together",
            request: "POST /ok HTTP/1.1\r\nHost: x\r\nContent-Length: 4\r\nTransfer-Encoding: chunked\r\n\r\n0\r\n\r\nGET /smuggled HTTP/1.1\r\nHost: x\r\n\r\n",
            must_refuse: false,
        },
        Case {
            name: "space before the colon in Transfer-Encoding",
            request: "POST /ok HTTP/1.1\r\nHost: x\r\nTransfer-Encoding : chunked\r\nContent-Length: 4\r\n\r\n0\r\n\r\nGET /smuggled HTTP/1.1\r\nHost: x\r\n\r\n",
            must_refuse: true,
        },
        Case {
            name: "Transfer-Encoding: xchunked",
            request: "POST /ok HTTP/1.1\r\nHost: x\r\nTransfer-Encoding: xchunked\r\n\r\n0\r\n\r\nGET /smuggled HTTP/1.1\r\nHost: x\r\n\r\n",
            must_refuse: false,
        },
        Case {
            name: "Transfer-Encoding: chunked, identity",
            request: "POST /ok HTTP/1.1\r\nHost: x\r\nTransfer-Encoding: chunked, identity\r\n\r\n0\r\n\r\nGET /smuggled HTTP/1.1\r\nHost: x\r\n\r\n",
            must_refuse: false,
        },
        Case {
            name: "obsolete line folding in a header",
            request: "GET /ok HTTP/1.1\r\nHost: x\r\nX-A: one\r\n Content-Length: 36\r\n\r\nGET /smuggled HTTP/1.1\r\nHost: x\r\n\r\n",
            must_refuse: false,
        },
        Case {
            name: "bare LF line endings (request line and headers)",
            request: "POST /ok HTTP/1.1\nHost: x\nContent-Length: 0\n\nGET /smuggled HTTP/1.1\nHost: x\n\n",
            must_refuse: false,
        },
        Case {
            name: "chunk size with a sign (+5)",
            request: "POST /ok HTTP/1.1\r\nHost: x\r\nTransfer-Encoding: chunked\r\n\r\n+5\r\nhello\r\n0\r\n\r\nGET /smuggled HTTP/1.1\r\nHost: x\r\n\r\n",
            must_refuse: false,
        },
        Case {
            name: "chunk size that overflows 64 bits",
            request: "POST /ok HTTP/1.1\r\nHost: x\r\nTransfer-Encoding: chunked\r\n\r\n10000000000000000\r\nhello\r\n0\r\n\r\nGET /smuggled HTTP/1.1\r\nHost: x\r\n\r\n",
            must_refuse: false,
        },
        Case {
            name: "Content-Length with a sign (+36)",
            request: "POST /ok HTTP/1.1\r\nHost: x\r\nContent-Length: +36\r\n\r\nGET /smuggled HTTP/1.1\r\nHost: x\r\n\r\n",
            must_refuse: false,
        },
        Case {
            name: "NUL byte in a header value",
            request: "GET /ok HTTP/1.1\r\nHost: x\r\nX-A: a\0b\r\n\r\nGET /smuggled HTTP/1.1\r\nHost: x\r\n\r\n",
            must_refuse: true,
        },
        Case {
            name: "two Host headers",
            request: "GET /ok HTTP/1.1\r\nHost: x\r\nHost: y\r\n\r\nGET /smuggled HTTP/1.1\r\nHost: x\r\n\r\n",
            must_refuse: true,
        },
    ]
}

/// Request smuggling: framing the message in two ways at once. A message that is refused, or answered and followed by exactly the requests the
/// bytes contain under one reading, is not a smuggle by itself; what is recorded is the first status, how many answers came back, and whether the
/// second request (`/smuggled`) ran. `must_refuse` cases are the ones the RFCs forbid a server to accept.
#[tokio::test]
async fn http1_framing_probes_on_every_adapter() {
    let mut defects = Vec::new();
    for id in IDS {
        let server = start(id, false).await.unwrap();
        let addr = server.addr();
        // Control: the same kind of request, well formed.
        let control = tokio::task::spawn_blocking(move || {
            raw(
                addr,
                b"POST /ok HTTP/1.1\r\nHost: x\r\nContent-Length: 2\r\nConnection: close\r\n\r\nhi",
                Duration::from_secs(3),
            )
        })
        .await
        .unwrap();
        assert_eq!(
            first_status(&control),
            "200",
            "{id}: control did not get 200: {:?}",
            String::from_utf8_lossy(&control)
        );
        let sanity = SMUGGLED;
        let control2 = tokio::task::spawn_blocking(move || {
            raw(addr, sanity.as_bytes(), Duration::from_millis(1500))
        })
        .await
        .unwrap();
        assert_eq!(
            first_status(&control2),
            "200",
            "{id}: control for /smuggled did not get 200"
        );

        for case in cases() {
            SMUGGLED_HITS.store(0, Ordering::SeqCst);
            let request = case.request;
            let out = tokio::task::spawn_blocking(move || {
                raw(addr, request.as_bytes(), Duration::from_millis(1500))
            })
            .await
            .unwrap();
            tokio::time::sleep(Duration::from_millis(100)).await;
            let hits = SMUGGLED_HITS.load(Ordering::SeqCst);
            let status = first_status(&out);
            let accepted = status.starts_with('2');
            println!(
                "PROBE h1 | {id:9} | {:58} | first={status:6} answers={} smuggled_ran={}",
                case.name,
                responses(&out),
                hits > 0
            );
            if case.must_refuse && accepted {
                defects.push(format!(
                    "{id}: {} was accepted (first={status}, smuggled ran {hits}x)",
                    case.name
                ));
            }
        }
        server.shutdown().await.unwrap();
    }
    assert!(
        defects.is_empty(),
        "framing a server must refuse was accepted:\n{}",
        defects.join("\n")
    );
}

// ---- HTTP/2 frames, written by hand so the probe does not depend on the h2 crate's own client limits.

const PREFACE: &[u8] = b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n";

fn frame(kind: u8, flags: u8, stream: u32, payload: &[u8]) -> Vec<u8> {
    let len = payload.len() as u32;
    let mut f = Vec::with_capacity(9 + payload.len());
    f.extend_from_slice(&len.to_be_bytes()[1..]);
    f.push(kind);
    f.push(flags);
    f.extend_from_slice(&(stream & 0x7fff_ffff).to_be_bytes());
    f.extend_from_slice(payload);
    f
}

/// HPACK for `GET http://localhost/ok`: indexed `:method GET`, `:scheme http`, a literal `:path /ok` and `:authority localhost`.
fn get_ok_block() -> Vec<u8> {
    let mut b = vec![0x82, 0x86];
    b.extend_from_slice(&[0x04, 0x03]); // :path (name index 4), literal, 3 bytes
    b.extend_from_slice(b"/ok");
    b.extend_from_slice(&[0x01, 0x09]); // :authority (name index 1), literal, 9 bytes
    b.extend_from_slice(b"localhost");
    b
}

struct H2Result {
    sent_frames: usize,
    sent_bytes: usize,
    /// How the connection ended from the client's side after the flood.
    ended: String,
    goaway: Option<u32>,
}

/// Open a cleartext HTTP/2 connection, run `flood` (it writes frames through the closure and stops when asked), then say whether the
/// connection is alive with a PING and whether the server sent GOAWAY.
fn h2_flood(addr: SocketAddr, flood: impl FnOnce(&mut dyn FnMut(&[u8]) -> bool)) -> H2Result {
    let mut s = TcpStream::connect(addr).unwrap();
    s.set_write_timeout(Some(Duration::from_secs(5))).unwrap();
    let mut reader = s.try_clone().unwrap();
    reader
        .set_read_timeout(Some(Duration::from_millis(200)))
        .unwrap();
    let (tx, rx) = std::sync::mpsc::channel::<Vec<u8>>();
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let stop2 = stop.clone();
    let t = std::thread::spawn(move || {
        let mut buf = [0u8; 8192];
        while !stop2.load(Ordering::SeqCst) {
            match reader.read(&mut buf) {
                Ok(0) => {
                    let _ = tx.send(Vec::new());
                    break;
                }
                Ok(n) => {
                    let _ = tx.send(buf[..n].to_vec());
                }
                Err(e)
                    if e.kind() == std::io::ErrorKind::WouldBlock
                        || e.kind() == std::io::ErrorKind::TimedOut => {}
                Err(_) => {
                    let _ = tx.send(Vec::new());
                    break;
                }
            }
        }
    });
    let mut sent_frames = 0usize;
    let mut sent_bytes = 0usize;
    let mut write_failed: Option<String> = None;
    let _ = s.write_all(PREFACE);
    let _ = s.write_all(&frame(4, 0, 0, &[]));
    {
        let mut put = |bytes: &[u8]| -> bool {
            match s.write_all(bytes) {
                Ok(()) => {
                    sent_frames += 1;
                    sent_bytes += bytes.len();
                    true
                }
                Err(e) => {
                    write_failed = Some(match e.kind() {
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut => {
                            "server stopped reading (write stalled 5 s)".to_string()
                        }
                        _ => format!("write failed ({})", e.kind()),
                    });
                    false
                }
            }
        };
        flood(&mut put);
    }
    // Is it alive? A PING is answered with an ACK on a live connection.
    let alive = if write_failed.is_none() {
        s.write_all(&frame(6, 0, 0, b"alivechk")).is_ok()
    } else {
        false
    };
    let mut seen = Vec::new();
    let until = Instant::now() + Duration::from_secs(4);
    let mut closed = false;
    while Instant::now() < until {
        match rx.recv_timeout(Duration::from_millis(300)) {
            Ok(chunk) if chunk.is_empty() => {
                closed = true;
                break;
            }
            Ok(chunk) => seen.extend_from_slice(&chunk),
            Err(_) => {
                if alive && has_ping_ack(&seen) {
                    break;
                }
            }
        }
    }
    stop.store(true, Ordering::SeqCst);
    let _ = s.shutdown(std::net::Shutdown::Both);
    let _ = t.join();
    let goaway = find_goaway(&seen);
    let ended = if let Some(w) = write_failed {
        w
    } else if closed {
        "closed by server".to_string()
    } else if alive && has_ping_ack(&seen) {
        "alive (PING answered)".to_string()
    } else if alive {
        "open but silent (no PING ack in 4 s)".to_string()
    } else {
        "write failed".to_string()
    };
    H2Result {
        sent_frames,
        sent_bytes,
        ended,
        goaway,
    }
}

fn frames(mut b: &[u8]) -> Vec<(u8, u8, u32, Vec<u8>)> {
    let mut out = Vec::new();
    while b.len() >= 9 {
        let len = u32::from_be_bytes([0, b[0], b[1], b[2]]) as usize;
        if b.len() < 9 + len {
            break;
        }
        let stream = u32::from_be_bytes([b[5], b[6], b[7], b[8]]) & 0x7fff_ffff;
        out.push((b[3], b[4], stream, b[9..9 + len].to_vec()));
        b = &b[9 + len..];
    }
    out
}

fn has_ping_ack(seen: &[u8]) -> bool {
    frames(seen)
        .iter()
        .any(|(k, f, _, _)| *k == 6 && f & 1 == 1)
}

fn find_goaway(seen: &[u8]) -> Option<u32> {
    frames(seen)
        .iter()
        .find(|(k, ..)| *k == 7)
        .map(|(_, _, _, p)| {
            if p.len() >= 8 {
                u32::from_be_bytes([p[4], p[5], p[6], p[7]])
            } else {
                0
            }
        })
}

fn report(case: &str, id: &str, r: &H2Result) {
    println!(
        "PROBE h2 {case:13} | {id:9} | sent {} frames / {} KiB | {} | GOAWAY {}",
        r.sent_frames,
        r.sent_bytes / 1024,
        r.ended,
        match r.goaway {
            Some(code) => format!("code {code}"),
            None => "none seen".into(),
        }
    );
}

/// Control: one valid request on a cleartext HTTP/2 connection is answered (a HEADERS frame on stream 1).
fn h2_control(addr: SocketAddr) -> bool {
    let mut s = TcpStream::connect(addr).unwrap();
    s.set_read_timeout(Some(Duration::from_millis(300)))
        .unwrap();
    let _ = s.write_all(PREFACE);
    let _ = s.write_all(&frame(4, 0, 0, &[]));
    let _ = s.write_all(&frame(1, 0x4 | 0x1, 1, &get_ok_block()));
    let mut seen = Vec::new();
    let mut buf = [0u8; 4096];
    let until = Instant::now() + Duration::from_secs(4);
    while Instant::now() < until {
        match s.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => seen.extend_from_slice(&buf[..n]),
            Err(_) => {}
        }
        if frames(&seen)
            .iter()
            .any(|(k, _, st, _)| *k == 1 && *st == 1)
        {
            return true;
        }
    }
    false
}

/// Rapid reset, CONTINUATION flood and SETTINGS/PING floods against every adapter that serves cleartext HTTP/2 (`h2c`). actix-web cannot (a
/// named error), so it is reported as not applicable here; the TLS listener is not probed.
#[tokio::test]
async fn http2_flood_probes_on_every_adapter() {
    for id in IDS {
        let server = match start(id, true).await {
            Ok(s) => s,
            Err(e) => {
                println!(
                    "PROBE h2 all           | {id:9} | not applicable: no cleartext HTTP/2 ({e})"
                );
                continue;
            }
        };
        let addr = server.addr();
        let control = tokio::task::spawn_blocking(move || h2_control(addr))
            .await
            .unwrap();
        assert!(
            control,
            "{id}: a valid HTTP/2 request was not answered, so a silent flood probe would mean nothing"
        );

        // Rapid reset: HEADERS then RST_STREAM(CANCEL) on each new stream, 100,000 times.
        let r = tokio::task::spawn_blocking(move || {
            h2_flood(addr, |put| {
                let block = get_ok_block();
                for i in 0..100_000u32 {
                    let stream = 1 + 2 * i;
                    let mut both = frame(1, 0x4 | 0x1, stream, &block);
                    both.extend_from_slice(&frame(3, 0, stream, &8u32.to_be_bytes()));
                    if !put(&both) {
                        break;
                    }
                }
            })
        })
        .await
        .unwrap();
        report("rapid-reset", id, &r);

        // CONTINUATION flood: a HEADERS frame that never ends its block, then 16 KiB CONTINUATION frames up to 64 MiB.
        let r = tokio::task::spawn_blocking(move || {
            h2_flood(addr, |put| {
                if !put(&frame(1, 0x1, 1, &[0x82, 0x86])) {
                    return;
                }
                let filler = vec![0x40u8; 16384]; // never decoded: the block does not end
                let chunk = frame(9, 0, 1, &filler);
                for _ in 0..4096 {
                    if !put(&chunk) {
                        break;
                    }
                }
            })
        })
        .await
        .unwrap();
        report("continuation", id, &r);

        // SETTINGS flood: 100,000 empty SETTINGS frames, each owed an ACK, with nothing read meanwhile (the reader thread drains them).
        let r = tokio::task::spawn_blocking(move || {
            h2_flood(addr, |put| {
                let f = frame(4, 0, 0, &[]);
                for _ in 0..100_000 {
                    if !put(&f) {
                        break;
                    }
                }
            })
        })
        .await
        .unwrap();
        report("settings", id, &r);

        // PING flood: the same with PING frames.
        let r = tokio::task::spawn_blocking(move || {
            h2_flood(addr, |put| {
                let f = frame(6, 0, 0, b"floodpng");
                for _ in 0..100_000 {
                    if !put(&f) {
                        break;
                    }
                }
            })
        })
        .await
        .unwrap();
        report("ping", id, &r);

        // After all four, the server must still answer a new connection.
        let after = tokio::task::spawn_blocking(move || h2_control(addr))
            .await
            .unwrap();
        println!("PROBE h2 after         | {id:9} | a new connection is still answered: {after}");
        assert!(
            after,
            "{id}: the server stopped answering new connections after the floods"
        );
        let _ = tokio::time::timeout(Duration::from_secs(40), server.shutdown()).await;
    }
}

// ---- HTTP/2 over TLS (row 41, the TLS part): the same four flood shapes, through HTTPAnt's own TLS acceptor, with `h2` negotiated by ALPN.

mod tls_h2 {
    use super::*;
    use std::sync::{Arc, Mutex};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    use httpant_core::BoxFuture;
    use httpant_server::{CertSource, CertSourceError, ServerCert, TlsAcceptor};
    use rustls::pki_types::{CertificateDer, ServerName};
    use tokio::net::TcpStream as TokioTcp;
    use tokio_rustls::TlsConnector;

    struct Source(Arc<ServerCert>);

    impl CertSource for Source {
        fn cert_for<'a>(
            &'a self,
            _name: Option<&'a str>,
        ) -> BoxFuture<'a, Result<Option<Arc<ServerCert>>, CertSourceError>> {
            Box::pin(async move { Ok(Some(Arc::clone(&self.0))) })
        }
    }

    type Gen = Box<dyn FnMut(usize) -> Option<Vec<u8>> + Send>;

    /// HPACK for `GET https://localhost/ok` (`:scheme https` is index 7).
    fn block() -> Vec<u8> {
        let mut b = vec![0x82, 0x87, 0x04, 0x03];
        b.extend_from_slice(b"/ok");
        b.extend_from_slice(&[0x01, 0x09]);
        b.extend_from_slice(b"localhost");
        b
    }

    /// Connect, offer `h2`, and return the stream only if the server picked it.
    async fn connect(
        addr: SocketAddr,
        c: &TlsConnector,
    ) -> Result<tokio_rustls::client::TlsStream<TokioTcp>, String> {
        let tcp = TokioTcp::connect(addr).await.map_err(|e| e.to_string())?;
        let tls = c
            .connect(ServerName::try_from("localhost".to_owned()).unwrap(), tcp)
            .await
            .map_err(|e| format!("handshake: {e}"))?;
        match tls.get_ref().1.alpn_protocol() {
            Some(b"h2") => Ok(tls),
            other => Err(format!(
                "ALPN picked {:?}, not h2",
                other.map(|p| String::from_utf8_lossy(p).into_owned())
            )),
        }
    }

    async fn control(addr: SocketAddr, c: &TlsConnector) -> bool {
        let Ok(mut tls) = connect(addr, c).await else {
            return false;
        };
        let mut out = PREFACE.to_vec();
        out.extend(frame(4, 0, 0, &[]));
        out.extend(frame(1, 0x4 | 0x1, 1, &block()));
        if tls.write_all(&out).await.is_err() {
            return false;
        }
        let mut seen = Vec::new();
        let mut buf = [0u8; 4096];
        let until = Instant::now() + Duration::from_secs(4);
        while Instant::now() < until {
            match tokio::time::timeout(Duration::from_millis(300), tls.read(&mut buf)).await {
                Ok(Ok(0)) | Ok(Err(_)) => break,
                Ok(Ok(n)) => seen.extend_from_slice(&buf[..n]),
                Err(_) => {}
            }
            if frames(&seen)
                .iter()
                .any(|(k, _, st, _)| *k == 1 && *st == 1)
            {
                return true;
            }
        }
        false
    }

    async fn flood(addr: SocketAddr, c: &TlsConnector, mut next: Gen) -> H2Result {
        let tls = match connect(addr, c).await {
            Ok(t) => t,
            Err(e) => {
                return H2Result {
                    sent_frames: 0,
                    sent_bytes: 0,
                    ended: format!("not run: {e}"),
                    goaway: None,
                };
            }
        };
        let (mut rd, mut wr) = tokio::io::split(tls);
        let seen = Arc::new(Mutex::new(Vec::<u8>::new()));
        let closed = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let (s2, c2) = (seen.clone(), closed.clone());
        let reader = tokio::spawn(async move {
            let mut buf = [0u8; 8192];
            loop {
                match rd.read(&mut buf).await {
                    Ok(0) | Err(_) => {
                        c2.store(true, Ordering::SeqCst);
                        break;
                    }
                    Ok(n) => s2.lock().unwrap().extend_from_slice(&buf[..n]),
                }
            }
        });
        let _ = wr.write_all(PREFACE).await;
        let _ = wr.write_all(&frame(4, 0, 0, &[])).await;
        let (mut sent_frames, mut sent_bytes) = (0usize, 0usize);
        let mut failed: Option<String> = None;
        let mut i = 0;
        while let Some(bytes) = next(i) {
            i += 1;
            match tokio::time::timeout(Duration::from_secs(5), wr.write_all(&bytes)).await {
                Ok(Ok(())) => {
                    sent_frames += 1;
                    sent_bytes += bytes.len();
                }
                Ok(Err(e)) => {
                    failed = Some(format!("write failed ({})", e.kind()));
                    break;
                }
                Err(_) => {
                    failed = Some("server stopped reading (write stalled 5 s)".into());
                    break;
                }
            }
        }
        let alive = failed.is_none() && wr.write_all(&frame(6, 0, 0, b"alivechk")).await.is_ok();
        let until = Instant::now() + Duration::from_secs(4);
        while Instant::now() < until {
            tokio::time::sleep(Duration::from_millis(300)).await;
            if closed.load(Ordering::SeqCst) || (alive && has_ping_ack(&seen.lock().unwrap())) {
                break;
            }
        }
        let seen = seen.lock().unwrap().clone();
        let ended = if let Some(w) = failed {
            w
        } else if closed.load(Ordering::SeqCst) {
            "closed by server".into()
        } else if alive && has_ping_ack(&seen) {
            "alive (PING answered)".into()
        } else {
            "open but silent (no PING ack in 4 s)".into()
        };
        reader.abort();
        H2Result {
            sent_frames,
            sent_bytes,
            ended,
            goaway: find_goaway(&seen),
        }
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    #[allow(deprecated)] // rustls deprecates `ring` (no post-quantum); switching providers is ROADMAP row 43
    async fn http2_flood_probes_over_tls_on_every_adapter() {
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
        let mut cfg = rustls::ClientConfig::builder_with_provider(Arc::new(
            rustls::crypto::ring::default_provider(),
        ))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_root_certificates(roots)
        .with_no_client_auth();
        cfg.alpn_protocols = vec![b"h2".to_vec()];
        let connector = TlsConnector::from(Arc::new(cfg));

        for id in ["hyper", "axum", "actix-web", "poem", "salvo"] {
            let server = Server::with_adapter(id)
                .unwrap()
                .tls(TlsAcceptor::new(Source(Arc::new(cert.clone()))))
                .get("/ok", ok)
                .bind("127.0.0.1:0")
                .await
                .unwrap();
            let addr = server.addr();
            if !control(addr, &connector).await {
                println!(
                    "PROBE tls-h2 all           | {id:9} | not applicable: h2 not negotiated or control request unanswered"
                );
                let _ = tokio::time::timeout(Duration::from_secs(40), server.shutdown()).await;
                continue;
            }
            let b = block();
            let rr: Gen = Box::new(move |i| {
                (i < 100_000).then(|| {
                    let s = 1 + 2 * i as u32;
                    let mut both = frame(1, 0x4 | 0x1, s, &b);
                    both.extend(frame(3, 0, s, &8u32.to_be_bytes()));
                    both
                })
            });
            report("rapid-reset", id, &flood(addr, &connector, rr).await);
            let cont: Gen = Box::new(|i| {
                if i == 0 {
                    Some(frame(1, 0x1, 1, &[0x82, 0x87]))
                } else if i <= 4096 {
                    Some(frame(9, 0, 1, &vec![0x40u8; 16384]))
                } else {
                    None
                }
            });
            report("continuation", id, &flood(addr, &connector, cont).await);
            let st: Gen = Box::new(|i| (i < 100_000).then(|| frame(4, 0, 0, &[])));
            report("settings", id, &flood(addr, &connector, st).await);
            let pg: Gen = Box::new(|i| (i < 100_000).then(|| frame(6, 0, 0, b"floodpng")));
            report("ping", id, &flood(addr, &connector, pg).await);
            let after = control(addr, &connector).await;
            println!(
                "PROBE tls-h2 after         | {id:9} | a new TLS h2 connection is still answered: {after}"
            );
            assert!(
                after,
                "{id}: the server stopped answering new TLS connections after the floods"
            );
            let _ = tokio::time::timeout(Duration::from_secs(40), server.shutdown()).await;
        }
    }
}
