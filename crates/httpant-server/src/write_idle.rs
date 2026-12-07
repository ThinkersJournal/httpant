// SPDX-License-Identifier: MIT OR Apache-2.0
//! The opt-in write-idle timeout: [`Limits::write_idle_timeout`](crate::Limits::write_idle_timeout).
//!
//! A body wrapper cannot do this: a writer blocked on a full socket does not poll the body. So the stream is wrapped: when a write, flush
//! or shutdown cannot make progress, a timer starts; any progress clears it; if it runs out the stream fails, for good, and the web library
//! drops the connection. Time with nothing to write is not counted, so a response that is merely quiet is never cut.
use std::future::Future;
use std::io;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Duration;

use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::time::{Sleep, sleep};

pub(crate) struct WriteIdle<S> {
    inner: S,
    /// Zero: off.
    timeout: Duration,
    stalled: Option<Pin<Box<Sleep>>>,
    expired: bool,
}

impl<S> WriteIdle<S> {
    pub(crate) fn new(inner: S, timeout: Duration) -> Self {
        Self {
            inner,
            timeout,
            stalled: None,
            expired: false,
        }
    }
}

fn expired() -> io::Error {
    io::Error::new(io::ErrorKind::TimedOut, "write idle timeout")
}

impl<S: Unpin> WriteIdle<S> {
    fn watch<T>(
        &mut self,
        cx: &mut Context<'_>,
        op: impl FnOnce(Pin<&mut S>, &mut Context<'_>) -> Poll<io::Result<T>>,
    ) -> Poll<io::Result<T>> {
        if self.expired {
            return Poll::Ready(Err(expired()));
        }
        match op(Pin::new(&mut self.inner), cx) {
            Poll::Ready(done) => {
                self.stalled = None;
                Poll::Ready(done)
            }
            Poll::Pending if self.timeout.is_zero() => Poll::Pending,
            Poll::Pending => {
                let timeout = self.timeout;
                let timer = self.stalled.get_or_insert_with(|| Box::pin(sleep(timeout)));
                std::task::ready!(timer.as_mut().poll(cx));
                self.expired = true;
                Poll::Ready(Err(expired()))
            }
        }
    }
}

impl<S: AsyncRead + Unpin> AsyncRead for WriteIdle<S> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_read(cx, buf)
    }
}

impl<S: AsyncWrite + Unpin> AsyncWrite for WriteIdle<S> {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        self.watch(cx, |s, cx| s.poll_write(cx, buf))
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        self.watch(cx, |s, cx| s.poll_flush(cx))
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        self.watch(cx, |s, cx| s.poll_shutdown(cx))
    }

    fn poll_write_vectored(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        bufs: &[io::IoSlice<'_>],
    ) -> Poll<io::Result<usize>> {
        self.watch(cx, |s, cx| s.poll_write_vectored(cx, bufs))
    }

    fn is_write_vectored(&self) -> bool {
        self.inner.is_write_vectored()
    }
}

#[cfg(test)]
mod tests {
    use tokio::io::{AsyncReadExt, AsyncWriteExt, duplex};

    use super::*;

    #[tokio::test(start_paused = true)]
    async fn a_write_that_makes_no_progress_fails_and_stays_failed() {
        let (_client, server) = duplex(4);
        let mut w = WriteIdle::new(server, Duration::from_secs(10));
        let err = w.write_all(&[0; 8]).await.unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::TimedOut);
        assert_eq!(
            w.write(&[0]).await.unwrap_err().kind(),
            io::ErrorKind::TimedOut
        );
    }

    #[tokio::test(start_paused = true)]
    async fn progress_and_quiet_time_are_not_counted() {
        let (mut client, server) = duplex(4);
        let mut w = WriteIdle::new(server, Duration::from_secs(10));
        // Far longer than the timeout in total, never longer than it without progress, with a quiet hour in between.
        let reader = tokio::spawn(async move {
            let mut got = [0u8; 4];
            for _ in 0..10 {
                sleep(Duration::from_secs(8)).await;
                client.read_exact(&mut got).await.unwrap();
            }
            client
        });
        w.write_all(&[0; 20]).await.unwrap();
        sleep(Duration::from_secs(3600)).await;
        w.write_all(&[0; 20]).await.unwrap();
        reader.await.unwrap();
    }

    #[tokio::test(start_paused = true)]
    async fn zero_is_off() {
        let (_client, server) = duplex(4);
        let mut w = WriteIdle::new(server, Duration::ZERO);
        let stuck = tokio::time::timeout(Duration::from_secs(3600), w.write_all(&[0; 8])).await;
        assert!(stuck.is_err(), "the write ended: {stuck:?}");
    }
}
