// SPDX-License-Identifier: MIT OR Apache-2.0
//! The server's TLS provider: aws-lc-rs, which negotiates a post-quantum key exchange, unless the application installed its own rustls
//! provider. Installing is process-wide, so this is one test in its own binary: first without, then with.
#![cfg(feature = "tls")]

use std::sync::Arc;

use httpant_server::{FixedCert, RunningServer, Server, ServerCert, TlsAcceptor};
use rustls::pki_types::{CertificateDer, ServerName};
use rustls::{NamedGroup, RootCertStore};
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;

async fn serve() -> (RunningServer, Vec<u8>) {
    let ck = rcgen::generate_simple_self_signed(vec!["localhost".to_owned()]).unwrap();
    let cert = ServerCert::from_pem(
        ck.cert.pem().as_bytes(),
        ck.signing_key.serialize_pem().as_bytes(),
    )
    .unwrap();
    let server = Server::new()
        .tls(TlsAcceptor::new(FixedCert::new(cert)))
        .get("/", || async { "ok" })
        .bind("127.0.0.1:0")
        .await
        .unwrap();
    (server, ck.cert.der().to_vec())
}

/// The key exchange a client with every aws-lc-rs group, whatever is installed, ends up with.
async fn negotiated() -> NamedGroup {
    let (server, der) = serve().await;
    let mut roots = RootCertStore::empty();
    roots.add(CertificateDer::from(der)).unwrap();
    let config = rustls::ClientConfig::builder_with_provider(Arc::new(
        rustls::crypto::aws_lc_rs::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .unwrap()
    .with_root_certificates(roots)
    .with_no_client_auth();
    let tcp = TcpStream::connect(server.addr()).await.unwrap();
    let tls = TlsConnector::from(Arc::new(config))
        .connect(ServerName::try_from("localhost").unwrap(), tcp)
        .await
        .unwrap();
    let group = tls
        .get_ref()
        .1
        .negotiated_key_exchange_group()
        .unwrap()
        .name();
    drop(tls);
    server.shutdown().await.unwrap();
    group
}

#[tokio::test]
async fn post_quantum_by_default_and_the_applications_provider_when_it_installs_one() {
    assert_eq!(negotiated().await, NamedGroup::X25519MLKEM768);
    let mut own = rustls::crypto::aws_lc_rs::default_provider();
    own.kx_groups = vec![rustls::crypto::aws_lc_rs::kx_group::SECP384R1];
    own.install_default().expect("nothing was installed before");
    assert_eq!(negotiated().await, NamedGroup::secp384r1);
}
