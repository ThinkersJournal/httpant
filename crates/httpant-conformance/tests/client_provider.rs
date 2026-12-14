// SPDX-License-Identifier: MIT OR Apache-2.0
//! The client's TLS provider: aws-lc-rs, which offers a post-quantum key exchange first, unless the application installed its own rustls
//! provider. Installing is process-wide, so this is one test in its own binary: first without, then with.

use std::sync::Arc;

use httpant_client::Client;
use rustls::NamedGroup;
use rustls::pki_types::PrivateKeyDer;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio_rustls::TlsAcceptor;

/// The key exchange a new HTTPAnt client ends up with against a server that has every aws-lc-rs group, whatever is installed.
async fn negotiated() -> NamedGroup {
    let ck = rcgen::generate_simple_self_signed(vec!["127.0.0.1".to_owned()]).unwrap();
    let key = PrivateKeyDer::try_from(ck.signing_key.serialize_der()).unwrap();
    let config = rustls::ServerConfig::builder_with_provider(Arc::new(
        rustls::crypto::aws_lc_rs::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .unwrap()
    .with_no_client_auth()
    .with_single_cert(vec![ck.cert.der().clone()], key)
    .unwrap();
    let acceptor = TlsAcceptor::from(Arc::new(config));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("https://{}/", listener.local_addr().unwrap());
    let server = tokio::spawn(async move {
        let (tcp, _) = listener.accept().await.unwrap();
        let mut tls = acceptor.accept(tcp).await.unwrap();
        let group = tls
            .get_ref()
            .1
            .negotiated_key_exchange_group()
            .unwrap()
            .name();
        let mut request = [0u8; 1024];
        let _ = tls.read(&mut request).await.unwrap();
        tls.write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 2\r\nconnection: close\r\n\r\nok")
            .await
            .unwrap();
        tls.shutdown().await.unwrap();
        group
    });
    let client = Client::builder()
        .add_root_pem(ck.cert.pem())
        .build()
        .unwrap();
    assert_eq!(
        client.get(url).send().await.unwrap().text().await.unwrap(),
        "ok"
    );
    server.await.unwrap()
}

#[tokio::test]
async fn post_quantum_by_default_and_the_applications_provider_when_it_installs_one() {
    assert_eq!(negotiated().await, NamedGroup::X25519MLKEM768);
    let mut own = rustls::crypto::aws_lc_rs::default_provider();
    own.kx_groups = vec![rustls::crypto::aws_lc_rs::kx_group::SECP384R1];
    own.install_default().expect("nothing was installed before");
    assert_eq!(negotiated().await, NamedGroup::secp384r1);
}
