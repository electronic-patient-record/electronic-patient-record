//! PQ-5: an outbound TLS connection is counted by whether its key exchange was the hybrid post-quantum one. The provider
//! that counts is the one the binary installs; `start_binary` shows the binary's own key fetch in the same counts.

use electronic_patient_record::crypto::outbound_provider;
use electronic_patient_record::metrics::{OUTBOUND_TLS_CLASSICAL, OUTBOUND_TLS_HYBRID};
use rustls::crypto::SupportedKxGroup;
use rustls::crypto::aws_lc_rs::kx_group::{SECP256R1, X25519, X25519MLKEM768};
use rustls::{ClientConnection, NamedGroup, RootCertStore, ServerConnection};
use rustls_pki_types::pem::PemObject;
use rustls_pki_types::{CertificateDer, ServerName};
use std::sync::Arc;

use crate::mllp_feed::{Certs, tls_server_taking};

/// Pass what each side has to say to the other, in memory, until both have finished or one refuses.
fn handshake(client: &mut ClientConnection, server: &mut ServerConnection) -> Result<(), String> {
    for _ in 0..10 {
        let mut sent = Vec::new();
        while client.wants_write() {
            client.write_tls(&mut sent).map_err(|e| e.to_string())?;
        }
        let mut unread = sent.as_slice();
        while !unread.is_empty() {
            server.read_tls(&mut unread).map_err(|e| e.to_string())?;
            server.process_new_packets().map_err(|e| e.to_string())?;
        }
        let mut answered = Vec::new();
        while server.wants_write() {
            server.write_tls(&mut answered).map_err(|e| e.to_string())?;
        }
        let mut unread = answered.as_slice();
        while !unread.is_empty() {
            client.read_tls(&mut unread).map_err(|e| e.to_string())?;
            client.process_new_packets().map_err(|e| e.to_string())?;
        }
        if !client.is_handshaking() && !server.is_handshaking() {
            return Ok(());
        }
    }
    Err("the handshake did not finish".to_string())
}

/// One test, because the counts are the process's and each case says by exactly how much they moved.
#[test]
fn an_outbound_key_exchange_is_counted_once_as_hybrid_or_classical() {
    let certs = Certs::make();
    let tls13: &[_] = &[&rustls::version::TLS13];
    let tls12: &[_] = &[&rustls::version::TLS12];
    let only = |g: &'static dyn SupportedKxGroup| vec![g];
    for (why, groups, versions, trusted, expected) in [
        (
            "a server with the hybrid",
            vec![X25519MLKEM768, X25519],
            tls13,
            true,
            NamedGroup::X25519MLKEM768,
        ),
        // The client sent the hybrid's classical half as a share of its own, and the server took that one.
        (
            "a server with X25519 only",
            only(X25519),
            tls13,
            true,
            NamedGroup::X25519,
        ),
        // The client has to start again with another group: the first exchange was never completed.
        (
            "a server with P-256 only",
            only(SECP256R1),
            tls13,
            true,
            NamedGroup::secp256r1,
        ),
        (
            "a TLS 1.2 server",
            only(X25519),
            tls12,
            true,
            NamedGroup::X25519,
        ),
        // The key exchange comes before the certificate, so this one is counted and then refused.
        (
            "a server whose certificate is not trusted",
            only(X25519),
            tls13,
            false,
            NamedGroup::X25519,
        ),
    ] {
        let mut roots = RootCertStore::empty();
        if trusted {
            for ca in CertificateDer::pem_file_iter(certs.path("ca.pem")).unwrap() {
                roots.add(ca.unwrap()).unwrap();
            }
        }
        let config = rustls::ClientConfig::builder_with_provider(Arc::new(outbound_provider()))
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_root_certificates(roots)
            .with_no_client_auth();
        let name = ServerName::try_from("127.0.0.1").unwrap();
        let mut client = ClientConnection::new(Arc::new(config), name).unwrap();
        let mut server =
            ServerConnection::new(tls_server_taking(&certs, groups, versions)).unwrap();
        let before = (OUTBOUND_TLS_HYBRID.get(), OUTBOUND_TLS_CLASSICAL.get());
        let outcome = handshake(&mut client, &mut server);
        assert_eq!(outcome.is_ok(), trusted, "{why}: {outcome:?}");
        assert_eq!(
            client.negotiated_key_exchange_group().map(|g| g.name()),
            Some(expected),
            "{why}"
        );
        let hybrid = u64::from(expected == NamedGroup::X25519MLKEM768);
        assert_eq!(
            (OUTBOUND_TLS_HYBRID.get(), OUTBOUND_TLS_CLASSICAL.get()),
            (before.0 + hybrid, before.1 + (1 - hybrid)),
            "{why}"
        );
    }
}
