// SPDX-License-Identifier: MIT OR Apache-2.0
//! A name lookup of your own, for tests and for custom DNS ([`Resolve`], set with `ClientBuilder::resolver`).
//!
//! The private-address guard still wraps whatever lookup is used: `GuardResolver` filters what a [`Resolve`] returns exactly as it filters the
//! system's answer, and `GuardConnector` still looks at the address a connection really reached. A resolver cannot be used to get around
//! `refuse_private_addresses`; that is the point of putting the hook under the guard and not beside it.

use std::future::Future;
use std::net::{IpAddr, SocketAddr};
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};

use httpant_core::{BoxError, BoxFuture};
use hyper_util::client::legacy::connect::dns::{GaiResolver, Name};
use tower::Service;

/// Looks a host name up. Set with [`ClientBuilder::resolver`](crate::ClientBuilder::resolver); for tests (a name that answers `10.0.0.5`, or
/// `::ffff:127.0.0.1`, or a public address and a private one) and for custom DNS.
///
/// It is asked for host **names** only: an IP address written in the URL is never looked up, so it never reaches a resolver (and the guard
/// judges it before connecting). The addresses it returns are tried in order; the port is the URL's, so return the address alone.
/// With `refuse_private_addresses(true)` the guard drops the private addresses from the answer, and an answer that is only private addresses is
/// the `PrivateAddress` error, whoever gave it.
pub trait Resolve: Send + Sync + 'static {
    /// The addresses of `host` (a name such as `example.com`, as written in the URL).
    fn resolve(&self, host: &str) -> BoxFuture<'static, Result<Vec<IpAddr>, BoxError>>;
}

/// What the connector asks: the system's lookup, or the caller's.
#[derive(Clone)]
pub(crate) enum AnyResolver {
    System(GaiResolver),
    Custom(Arc<dyn Resolve>),
}

impl AnyResolver {
    pub(crate) fn new(custom: Option<&Arc<dyn Resolve>>) -> Self {
        match custom {
            Some(r) => Self::Custom(Arc::clone(r)),
            None => Self::System(GaiResolver::new()),
        }
    }
}

impl Service<Name> for AnyResolver {
    type Response = std::vec::IntoIter<SocketAddr>;
    type Error = BoxError;
    type Future = Pin<Box<dyn Future<Output = Result<Self::Response, BoxError>> + Send>>;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), BoxError>> {
        match self {
            Self::System(g) => g.poll_ready(cx).map_err(Into::into),
            Self::Custom(_) => Poll::Ready(Ok(())),
        }
    }

    fn call(&mut self, name: Name) -> Self::Future {
        match self {
            Self::System(g) => {
                let lookup = g.call(name);
                Box::pin(async move { Ok(lookup.await?.collect::<Vec<_>>().into_iter()) })
            }
            Self::Custom(r) => {
                let lookup = r.resolve(name.as_str());
                Box::pin(async move {
                    let found = lookup.await?;
                    Ok(found
                        .into_iter()
                        .map(|ip| SocketAddr::new(ip, 0))
                        .collect::<Vec<_>>()
                        .into_iter())
                })
            }
        }
    }
}

/// `Debug` for the builder's settings: the resolver itself is not printed.
#[derive(Clone)]
pub(crate) struct ResolverHandle(pub(crate) Arc<dyn Resolve>);

impl std::fmt::Debug for ResolverHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Resolver(..)")
    }
}

#[cfg(test)]
mod tests {
    use std::str::FromStr;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    use httpant_core::Error;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    use super::*;
    use crate::Client;
    use crate::guard::GuardResolver;

    /// Answers every name with the same addresses and counts how often it was asked.
    #[derive(Clone)]
    struct Fixed {
        answer: Vec<IpAddr>,
        asked: Arc<AtomicUsize>,
    }

    impl Fixed {
        fn new(answer: &[&str]) -> Self {
            Self {
                answer: answer
                    .iter()
                    .map(|a| IpAddr::from_str(a).unwrap())
                    .collect(),
                asked: Arc::new(AtomicUsize::new(0)),
            }
        }
    }

    impl Resolve for Fixed {
        fn resolve(&self, _host: &str) -> BoxFuture<'static, Result<Vec<IpAddr>, BoxError>> {
            self.asked.fetch_add(1, Ordering::SeqCst);
            let answer = self.answer.clone();
            Box::pin(async move { Ok(answer) })
        }
    }

    fn name(s: &str) -> Name {
        Name::from_str(s).unwrap()
    }

    async fn answer_of(resolver: Fixed, refuse: bool) -> Result<Vec<SocketAddr>, BoxError> {
        let mut guarded = GuardResolver::new(AnyResolver::Custom(Arc::new(resolver)), refuse);
        guarded
            .call(name("allowed.test"))
            .await
            .map(Iterator::collect)
    }

    #[tokio::test]
    async fn a_custom_answer_is_returned_as_given_with_the_guard_off() {
        let got = answer_of(Fixed::new(&["10.0.0.5", "8.8.8.8"]), false)
            .await
            .unwrap();
        assert_eq!(
            got,
            [
                "10.0.0.5:0".parse::<SocketAddr>().unwrap(),
                "8.8.8.8:0".parse().unwrap()
            ]
        );
    }

    #[tokio::test]
    async fn with_the_guard_on_only_the_public_addresses_of_a_mixed_answer_are_kept() {
        let got = answer_of(
            Fixed::new(&["10.0.0.5", "8.8.8.8", "::ffff:127.0.0.1"]),
            true,
        )
        .await
        .unwrap();
        assert_eq!(got, ["8.8.8.8:0".parse::<SocketAddr>().unwrap()]);
    }

    #[tokio::test]
    async fn with_the_guard_on_an_answer_of_only_private_addresses_is_refused_by_name() {
        for private in [
            &["10.0.0.5"][..],
            &["::ffff:127.0.0.1"][..],
            &["10.0.0.5", "192.168.1.1"][..],
        ] {
            let err = answer_of(Fixed::new(private), true).await.unwrap_err();
            assert!(
                err.downcast_ref::<crate::guard::PrivateAddress>().is_some(),
                "{private:?}: {err}"
            );
        }
    }

    #[tokio::test]
    async fn a_client_built_to_refuse_private_addresses_refuses_a_custom_answer_that_is_private() {
        for private in ["10.0.0.5", "::ffff:127.0.0.1"] {
            let client = Client::builder()
                .refuse_private_addresses(true)
                .resolver(Fixed::new(&[private]))
                .connect_timeout(Duration::from_secs(2))
                .build()
                .unwrap();
            let err = client
                .get("http://allowed.test:8080/")
                .send()
                .await
                .unwrap_err();
            assert!(
                matches!(err, Error::PrivateAddress { .. }),
                "{private}: {err}"
            );
        }
    }

    #[tokio::test]
    async fn the_hook_is_used_and_the_url_port_is_kept() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (mut conn, _) = listener.accept().await.unwrap();
            let mut buf = [0u8; 1024];
            let _ = conn.read(&mut buf).await;
            let _ = conn
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nhi")
                .await;
        });
        let resolver = Fixed::new(&["127.0.0.1"]);
        let asked = Arc::clone(&resolver.asked);
        let client = Client::builder().resolver(resolver).build().unwrap();
        let res = client
            .get(format!("http://allowed.test:{port}/"))
            .send()
            .await
            .unwrap();
        assert_eq!(res.text().await.unwrap(), "hi");
        assert_eq!(asked.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn an_ip_address_in_the_url_is_never_looked_up() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let (mut conn, _) = listener.accept().await.unwrap();
            let mut buf = [0u8; 1024];
            let _ = conn.read(&mut buf).await;
            let _ = conn
                .write_all(b"HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n")
                .await;
        });
        let resolver = Fixed::new(&["8.8.8.8"]);
        let asked = Arc::clone(&resolver.asked);
        let client = Client::builder().resolver(resolver).build().unwrap();
        let res = client.get(format!("http://{addr}/")).send().await.unwrap();
        assert_eq!(res.status().as_u16(), 204);
        assert_eq!(asked.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn the_addresses_of_an_answer_are_tried_in_order_and_the_next_is_used_when_one_is_refused()
     {
        // Nothing listens on 127.0.0.2:port, so a connection there is refused; the server is on 127.0.0.1:port.
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let accepted = Arc::new(AtomicUsize::new(0));
        let seen = Arc::clone(&accepted);
        tokio::spawn(async move {
            loop {
                let (mut conn, _) = listener.accept().await.unwrap();
                seen.fetch_add(1, Ordering::SeqCst);
                let mut buf = [0u8; 1024];
                let _ = conn.read(&mut buf).await;
                let _ = conn
                    .write_all(
                        b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nhi",
                    )
                    .await;
            }
        });
        // The first address is refused, so the second must be used.
        let client = Client::builder()
            .resolver(Fixed::new(&["127.0.0.2", "127.0.0.1"]))
            .build()
            .unwrap();
        let res = client
            .get(format!("http://allowed.test:{port}/"))
            .send()
            .await
            .unwrap();
        assert_eq!(res.text().await.unwrap(), "hi");
        assert_eq!(accepted.load(Ordering::SeqCst), 1);
        // The reachable address first: it is used, and the refused one is never needed.
        let client = Client::builder()
            .resolver(Fixed::new(&["127.0.0.1", "127.0.0.2"]))
            .build()
            .unwrap();
        let res = client
            .get(format!("http://allowed.test:{port}/"))
            .send()
            .await
            .unwrap();
        assert_eq!(res.text().await.unwrap(), "hi");
        assert_eq!(accepted.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn the_builder_settings_print_a_placeholder_and_not_the_resolver() {
        let handle = ResolverHandle(Arc::new(Fixed::new(&["10.0.0.5"])));
        assert_eq!(format!("{handle:?}"), "Resolver(..)");
    }

    #[tokio::test]
    async fn a_resolver_that_fails_is_a_request_error_not_a_hang() {
        struct Fails;
        impl Resolve for Fails {
            fn resolve(&self, _host: &str) -> BoxFuture<'static, Result<Vec<IpAddr>, BoxError>> {
                Box::pin(async { Err("no such name".into()) })
            }
        }
        let client = Client::builder().resolver(Fails).build().unwrap();
        let err = client
            .get("http://allowed.test:8080/")
            .send()
            .await
            .unwrap_err();
        assert!(!matches!(err, Error::PrivateAddress { .. }), "{err}");
        assert!(err.to_string().contains("no such name"), "{err}");
    }
}
