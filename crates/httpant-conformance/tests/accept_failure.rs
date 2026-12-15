// SPDX-License-Identifier: MIT OR Apache-2.0
//! ROADMAP row 28, the part the unit tests could not reach: a real `accept()` that fails. The process runs out of file descriptors with
//! exactly one connection waiting, so the operating system answers `EMFILE`. Each adapter whose accept loop HTTPAnt owns must report
//! [`ServerEvent::AcceptFailed`], keep running, and serve the waiting connection once descriptors are free again. Linux only (the limit is
//! per process, so this file holds one test and nothing else runs beside it).
#![cfg(target_os = "linux")]

use std::fs::File;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use httpant_server::{Server, ServerEvent};

/// The adapters that accept through HTTPAnt's own loop on a cleartext listener.
const OWNED: [&str; 4] = ["hyper", "axum", "poem", "salvo"];

/// Descriptor numbers in use, not counting the one `read_dir` holds while it lists them.
fn open_fds() -> Vec<u64> {
    let mut fds: Vec<u64> = std::fs::read_dir("/proc/self/fd")
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().parse().unwrap())
        .collect();
    fds.sort_unstable();
    // The listing's own descriptor is the highest one, opened last.
    fds.pop();
    fds
}

/// Lower the soft limit so that exactly one descriptor is free; the returned files hold the rest.
fn leave_one_free(hard: u64) -> Vec<File> {
    let used = open_fds();
    let limit = used.last().unwrap() + 2;
    rlimit::Resource::NOFILE.set(limit, hard).unwrap();
    let mut held = Vec::new();
    while (open_fds().len() as u64) < limit - 1 {
        held.push(File::open("/dev/null").unwrap());
    }
    held
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_real_failing_accept_is_reported_and_the_server_recovers() {
    let (soft, hard) = rlimit::Resource::NOFILE.get().unwrap();
    for id in OWNED {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&seen);
        let server = Server::with_adapter(id)
            .unwrap()
            .on_event(move |e: &ServerEvent| sink.lock().unwrap().push(e.clone()))
            .get("/", || async { "ok" })
            .bind("127.0.0.1:0")
            .await
            .unwrap();
        let addr = server.addr();
        tokio::time::sleep(Duration::from_millis(300)).await;

        let held = leave_one_free(hard);
        // The client takes the last descriptor; the server's accept has none left for the connection it finds waiting.
        let mut waiting = TcpStream::connect(addr).unwrap();
        let started = Instant::now();
        while seen.lock().unwrap().is_empty() && started.elapsed() < Duration::from_secs(10) {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        drop(held);
        rlimit::Resource::NOFILE.set(soft, hard).unwrap();

        let events = seen.lock().unwrap().clone();
        assert!(
            matches!(events.first(), Some(ServerEvent::AcceptFailed { error, .. }) if error.contains("os error 24")),
            "{id}: no AcceptFailed for a real EMFILE, saw {events:?}"
        );

        // Descriptors are back: the connection that was waiting is served, so the loop survived the failures.
        waiting
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        waiting
            .write_all(b"GET / HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n")
            .unwrap();
        let mut answer = String::new();
        waiting.read_to_string(&mut answer).unwrap();
        // The message names only the adapter and the length: nothing read from the socket is printed.
        assert!(
            answer.starts_with("HTTP/1.1 200"),
            "{id}: the connection that was waiting was not answered 200 ({} bytes came back)",
            answer.len()
        );
        let _ = server.shutdown().await;
    }
}
