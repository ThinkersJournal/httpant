// SPDX-License-Identifier: MIT OR Apache-2.0
//! Case 26: a handler that panics (ROADMAP row 27). The client gets `500` with no body, on every adapter, and the server goes on serving.
//! A response body that panics, or reports an error, part way through is cut off, never ended as if it were complete.

use std::time::Duration;

use httpant_core::BoxFuture;
use httpant_server::Limits;

use crate::app::app;
use crate::raw::{RawRequest, send};
use crate::subject::{Setup, Subject};

type Outcome = Result<(), String>;

pub fn handler_panics(s: &dyn Subject) -> BoxFuture<'_, Outcome> {
    Box::pin(async move {
        let server = s
            .start_with(
                app(),
                Setup {
                    // Far fewer slots than panics: a connection a panic leaked would show as a later request not served.
                    limits: Limits::default().max_connections(4),
                    ..Setup::default()
                },
            )
            .await
            .map_err(|e| format!("could not start: {e}"))?;
        let addr = server.addr();
        let ask = |path: &'static str| async move {
            tokio::time::timeout(
                Duration::from_secs(5),
                send(
                    addr,
                    &RawRequest::new("GET", path).header("Connection", "close"),
                ),
            )
            .await
            .map_err(|_| format!("{path}: no answer within 5 s"))?
            .map_err(|e| format!("{path}: request failed: {e}"))
        };
        let mut bad = Vec::new();
        // Many times over: a worker that a panic took down, or a slot it kept, would show in the later ones.
        for n in 1..=40 {
            match ask("/panic").await {
                Ok(res) if res.status == 500 && res.body.is_empty() => {}
                Ok(res) => bad.push(format!(
                    "panic {n} was answered {} with {} body bytes (it must be 500, empty)",
                    res.status,
                    res.body.len()
                )),
                Err(e) => bad.push(format!("panic {n}: {e}")),
            }
        }
        // Every panic fails alike on a broken adapter: the first says it, the count says how many.
        if bad.len() > 1 {
            bad = vec![format!("{} (and {} more)", bad[0], bad.len() - 1)];
        }
        // A body that panics part way: the head has gone, so the one thing left to get right is that the cut body never looks whole.
        if let Ok(res) = ask("/stream-panic").await {
            bad.push(format!(
                "a body that panicked part way arrived as a complete {} response of {} bytes",
                res.status,
                res.body.len()
            ));
        }
        // The same for a body whose source reports an error.
        if let Ok(res) = ask("/stream-error").await {
            bad.push(format!(
                "a body that failed part way arrived as a complete {} response of {} bytes",
                res.status,
                res.body.len()
            ));
        }
        match ask("/status/204").await {
            Ok(res) if res.status == 204 => {}
            Ok(res) => bad.push(format!("after the panics: 204 arrived as {}", res.status)),
            Err(e) => bad.push(format!("after the panics: {e}")),
        }
        // A request or task left behind would hold shutdown for its whole grace period.
        if tokio::time::timeout(Duration::from_secs(5), server.shutdown())
            .await
            .is_err()
        {
            bad.push("after the panics: shutdown did not finish within 5 s".to_owned());
        }
        if bad.is_empty() {
            Ok(())
        } else {
            Err(bad.join("; "))
        }
    })
}
