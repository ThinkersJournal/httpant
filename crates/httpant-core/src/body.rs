// SPDX-License-Identifier: MIT OR Apache-2.0
use std::pin::Pin;
use std::task::{Context, Poll};

use bytes::{Buf, Bytes, BytesMut};
use http_body::{Body as _, Frame, SizeHint};
use http_body_util::BodyExt;
use http_body_util::combinators::UnsyncBoxBody;

use crate::{Error, Result};

/// The error type a boxed body reports.
pub type BoxError = Box<dyn std::error::Error + Send + Sync>;

/// The error a body reports when it was read past a limit someone set on it (the server's request-body limit, for one). [`Body::bytes`] turns it
/// into [`Error::BodyTooLarge`], which answers `413`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BodyLimitExceeded {
    limit: u64,
}

impl BodyLimitExceeded {
    /// A body that went past `limit` bytes.
    pub fn new(limit: u64) -> Self {
        Self { limit }
    }

    /// The limit that was exceeded, in bytes.
    pub fn limit(&self) -> u64 {
        self.limit
    }
}

impl std::fmt::Display for BodyLimitExceeded {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "body is larger than the limit of {} bytes", self.limit)
    }
}

impl std::error::Error for BodyLimitExceeded {}

/// The error a body reports when no data came for longer than the idle time someone set on it (the server's body read timeout, for one).
/// [`Body::bytes`] turns it into [`Error::BodyTimeout`], which answers `408`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BodyReadTimeout {
    idle: std::time::Duration,
}

impl BodyReadTimeout {
    /// A body that went `idle` without data.
    pub fn new(idle: std::time::Duration) -> Self {
        Self { idle }
    }

    /// How long the body was waited for.
    pub fn idle(&self) -> std::time::Duration {
        self.idle
    }
}

impl std::fmt::Display for BodyReadTimeout {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "no part of the body arrived within {:?}", self.idle)
    }
}

impl std::error::Error for BodyReadTimeout {}

/// A streaming HTTP body. Streaming is the representation; buffering is a convenience that always takes an explicit limit.
///
/// There is deliberately no method that reads without a limit (the old axum adapter read with `usize::MAX`).
pub struct Body(UnsyncBoxBody<Bytes, BoxError>);

impl Body {
    /// A body with no bytes.
    pub fn empty() -> Self {
        Self::new(http_body_util::Empty::<Bytes>::new())
    }

    /// A body holding exactly these bytes.
    pub fn from_bytes(bytes: impl Into<Bytes>) -> Self {
        Self::new(http_body_util::Full::new(bytes.into()))
    }

    /// Wrap any `http_body::Body` over `Bytes`.
    pub fn new<B>(body: B) -> Self
    where
        B: http_body::Body<Data = Bytes> + Send + 'static,
        B::Error: Into<BoxError>,
    {
        // A `Body` given back (every `Response` that goes through `IntoResponse`) is kept, not boxed a second time.
        let mut slot = Some(body);
        if let Some(same) = (&mut slot as &mut dyn std::any::Any).downcast_mut::<Option<Body>>()
            && let Some(body) = same.take()
        {
            return body;
        }
        match slot {
            Some(body) => Self(body.map_err(Into::into).boxed_unsync()),
            None => unreachable!("the slot is only emptied on the path that returns"),
        }
    }

    /// Read the whole body, failing with [`Error::BodyTooLarge`] as soon as more than `limit` bytes are seen or announced.
    pub async fn bytes(mut self, limit: usize) -> Result<Bytes> {
        if self.size_hint().lower() > limit as u64 {
            return Err(Error::BodyTooLarge { limit });
        }
        let mut out = BytesMut::new();
        while let Some(frame) = self.frame().await {
            let frame = frame.map_err(|e| {
                if let Some(over) = e.downcast_ref::<BodyLimitExceeded>() {
                    Error::BodyTooLarge {
                        limit: usize::try_from(over.limit()).unwrap_or(usize::MAX),
                    }
                } else if let Some(stalled) = e.downcast_ref::<BodyReadTimeout>() {
                    Error::BodyTimeout {
                        idle: stalled.idle(),
                    }
                } else {
                    Error::Body(e)
                }
            })?;
            if let Ok(mut data) = frame.into_data() {
                if data.remaining() > limit - out.len() {
                    return Err(Error::BodyTooLarge { limit });
                }
                out.extend_from_slice(&data.copy_to_bytes(data.remaining()));
            }
        }
        Ok(out.freeze())
    }

    /// Like [`Body::bytes`], then require valid UTF-8.
    pub async fn text(self, limit: usize) -> Result<String> {
        String::from_utf8(self.bytes(limit).await?.to_vec()).map_err(|_| Error::NotUtf8)
    }
}

impl From<String> for Body {
    fn from(text: String) -> Self {
        Self::from_bytes(text)
    }
}

impl From<&'static str> for Body {
    fn from(text: &'static str) -> Self {
        Self::from_bytes(text)
    }
}

impl From<Vec<u8>> for Body {
    fn from(bytes: Vec<u8>) -> Self {
        Self::from_bytes(bytes)
    }
}

impl From<Bytes> for Body {
    fn from(bytes: Bytes) -> Self {
        Self::from_bytes(bytes)
    }
}

impl Default for Body {
    fn default() -> Self {
        Self::empty()
    }
}

impl std::fmt::Debug for Body {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Body")
            .field("size_hint", &self.size_hint())
            .finish()
    }
}

impl http_body::Body for Body {
    type Data = Bytes;
    type Error = BoxError;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<std::result::Result<Frame<Bytes>, BoxError>>> {
        Pin::new(&mut self.0).poll_frame(cx)
    }

    fn is_end_stream(&self) -> bool {
        self.0.is_end_stream()
    }

    fn size_hint(&self) -> SizeHint {
        self.0.size_hint()
    }
}

#[cfg(test)]
mod tests {
    use std::convert::Infallible;

    use http_body_util::StreamBody;

    use super::*;

    fn chunked(parts: &[&'static str]) -> Body {
        let frames: Vec<std::result::Result<Frame<Bytes>, Infallible>> = parts
            .iter()
            .map(|p| Ok(Frame::data(Bytes::from(*p))))
            .collect();
        Body::new(StreamBody::new(futures_util::stream::iter(frames)))
    }

    #[tokio::test]
    async fn reads_a_body_under_the_limit() {
        assert_eq!(Body::from_bytes("hello").bytes(5).await.unwrap(), "hello");
    }

    #[tokio::test]
    async fn a_body_limit_error_from_below_is_body_too_large() {
        struct Over;
        impl http_body::Body for Over {
            type Data = Bytes;
            type Error = BoxError;
            fn poll_frame(
                self: Pin<&mut Self>,
                _: &mut Context<'_>,
            ) -> Poll<Option<std::result::Result<Frame<Bytes>, BoxError>>> {
                Poll::Ready(Some(Err(Box::new(BodyLimitExceeded::new(7)))))
            }
        }
        let err = Body::new(Over).bytes(1 << 20).await.unwrap_err();
        assert!(matches!(err, Error::BodyTooLarge { limit: 7 }), "{err:?}");
    }

    #[tokio::test]
    async fn owned_and_static_values_convert_into_a_body() {
        for body in [
            Body::from(String::from("ab")),
            Body::from("ab"),
            Body::from(vec![b'a', b'b']),
            Body::from(Bytes::from_static(b"ab")),
        ] {
            assert_eq!(body.bytes(2).await.unwrap(), "ab");
        }
    }

    #[tokio::test]
    async fn empty_body_is_empty() {
        assert!(Body::empty().bytes(0).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn announced_size_over_the_limit_is_refused_before_reading() {
        let err = Body::from_bytes("hello").bytes(4).await.unwrap_err();
        assert!(matches!(err, Error::BodyTooLarge { limit: 4 }), "{err:?}");
    }

    #[tokio::test]
    async fn unannounced_size_over_the_limit_is_refused_while_streaming() {
        // A stream has no lower size hint, so only the running count can catch this.
        assert_eq!(chunked(&["abc", "de"]).size_hint().lower(), 0);
        let err = chunked(&["abc", "de"]).bytes(4).await.unwrap_err();
        assert!(matches!(err, Error::BodyTooLarge { limit: 4 }), "{err:?}");
    }

    #[tokio::test]
    async fn chunks_are_joined_in_order_and_exact_limit_is_allowed() {
        assert_eq!(chunked(&["abc", "de"]).bytes(5).await.unwrap(), "abcde");
    }

    #[tokio::test]
    async fn invalid_utf8_is_an_error_not_a_lossy_string() {
        let err = Body::from_bytes(vec![0xff, 0xfe])
            .text(8)
            .await
            .unwrap_err();
        assert!(matches!(err, Error::NotUtf8), "{err:?}");
    }

    #[tokio::test]
    async fn a_failing_stream_surfaces_as_a_body_error() {
        let frames: Vec<std::result::Result<Frame<Bytes>, std::io::Error>> = vec![
            Ok(Frame::data(Bytes::from("a"))),
            Err(std::io::Error::other("reset")),
        ];
        let body = Body::new(StreamBody::new(futures_util::stream::iter(frames)));
        let err = body.bytes(10).await.unwrap_err();
        assert!(matches!(err, Error::Body(_)), "{err:?}");
    }
}
