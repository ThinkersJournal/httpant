// SPDX-License-Identifier: MIT OR Apache-2.0
//! README: the https client uses "TLS 1.2 and 1.3". A server that speaks only TLS 1.2 and one that speaks only TLS 1.3 each answer the
//! HTTPAnt client. The control: a raw rustls client pinned to the other version is refused by each server, so the servers really are pinned.

use std::sync::Arc;

use httpant_client::Client;
use rcgen::{CertificateParams, KeyPair};
use rustls::pki_types::{PrivateKeyDer, ServerName};
use rustls::{RootCertStore, SupportedProtocolVersion};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio_rustls::{TlsAcceptor, TlsConnector};

fn provider() -> Arc<rustls::crypto::CryptoProvider> {
    Arc::new(rustls::crypto::aws_lc_rs::default_provider())
}

/// A server for 127.0.0.1 that speaks only `version`; the PEM of its self-signed certificate and its address.
async fn only(
    version: &'static SupportedProtocolVersion,
) -> (String, Vec<u8>, std::net::SocketAddr) {
    let key = KeyPair::generate().unwrap();
    let cert = CertificateParams::new(vec!["127.0.0.1".to_owned()])
        .unwrap()
        .self_signed(&key)
        .unwrap();
    let config = rustls::ServerConfig::builder_with_provider(provider())
        .with_protocol_versions(&[version])
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(
            vec![cert.der().clone()],
            PrivateKeyDer::try_from(key.serialize_der()).unwrap(),
        )
        .unwrap();
    let acceptor = TlsAcceptor::from(Arc::new(config));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        while let Ok((tcp, _)) = listener.accept().await {
            let acceptor = acceptor.clone();
            tokio::spawn(async move {
                let Ok(mut tls) = acceptor.accept(tcp).await else {
                    return;
                };
                let mut buf = Vec::new();
                let mut chunk = [0u8; 4096];
                while !buf.windows(4).any(|w| w == b"\r\n\r\n") {
                    match tls.read(&mut chunk).await {
                        Ok(0) | Err(_) => return,
                        Ok(n) => buf.extend_from_slice(&chunk[..n]),
                    }
                }
                let _ = tls
                    .write_all(
                        b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok",
                    )
                    .await;
                let _ = tls.shutdown().await;
            });
        }
    });
    (cert.pem(), cert.der().to_vec(), addr)
}

/// Whether a raw rustls client allowed only `version` completes a handshake with the server.
async fn handshake(
    version: &'static SupportedProtocolVersion,
    der: &[u8],
    addr: std::net::SocketAddr,
) -> bool {
    let mut roots = RootCertStore::empty();
    roots.add(der.to_vec().into()).unwrap();
    let config = rustls::ClientConfig::builder_with_provider(provider())
        .with_protocol_versions(&[version])
        .unwrap()
        .with_root_certificates(roots)
        .with_no_client_auth();
    let tcp = TcpStream::connect(addr).await.unwrap();
    TlsConnector::from(Arc::new(config))
        .connect(ServerName::try_from("127.0.0.1").unwrap(), tcp)
        .await
        .is_ok()
}

#[tokio::test]
async fn the_client_reaches_a_tls_1_2_only_server_and_a_tls_1_3_only_server() {
    let (tls12, tls13) = (&rustls::version::TLS12, &rustls::version::TLS13);
    for (name, version, other) in [("TLS 1.2", tls12, tls13), ("TLS 1.3", tls13, tls12)] {
        let (pem, der, addr) = only(version).await;
        // Control: the server is pinned (the other version is refused) and speaks its own.
        assert!(
            handshake(version, &der, addr).await,
            "{name}: the pinned server should accept its own version"
        );
        assert!(
            !handshake(other, &der, addr).await,
            "{name}: the control server also accepted the other version"
        );
        let client = Client::builder()
            .add_root_pem(pem.as_bytes())
            .build()
            .unwrap();
        let text = client
            .get(format!("https://{addr}/"))
            .send()
            .await
            .unwrap_or_else(|e| panic!("{name}: the client could not connect: {e}"))
            .text()
            .await
            .unwrap();
        assert_eq!(text, "ok", "{name}");
    }
}
