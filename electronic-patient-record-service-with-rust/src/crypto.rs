//! The TLS provider (PQ-3, `spec/post-quantum-cryptography/project.md`): aws-lc-rs, which prefers the hybrid
//! post-quantum key exchange `X25519MLKEM768` and still offers the classical groups, so no peer is refused for
//! being older. The groups are the library's default and are not listed here.
//!
//! It covers the MLLP listener and the connections that take the process's default provider (the sign-in key
//! fetches). The database connection is `sqlx`'s own: it takes aws-lc-rs because no crate turns on a ring TLS feature
//! of `sqlx`, which `deny.toml` refuses (PQ-11).
//!
//! **Counted (PQ-5).** The HTTP client does not say which group a connection got, so the installed provider's groups
//! count each key exchange they complete as a client. The database connection is not counted: `sqlx` builds its own
//! provider whatever is installed, and neither it nor PostgreSQL reports the group.

use std::sync::{Arc, OnceLock};

use rustls::crypto::{
    ActiveKeyExchange, CompletedKeyExchange, CryptoProvider, SharedSecret, SupportedKxGroup,
};
use rustls::ffdhe_groups::FfdheGroup;
use rustls::{Error, NamedGroup, ProtocolVersion, SupportedProtocolVersion};

/// The provider for a TLS configuration built here.
#[must_use]
pub fn provider() -> Arc<CryptoProvider> {
    Arc::new(rustls::crypto::aws_lc_rs::default_provider())
}

/// [`provider`], with each key exchange it completes for an outbound connection counted. The groups, their order and
/// everything else are the same.
#[must_use]
pub fn outbound_provider() -> CryptoProvider {
    static COUNTING: OnceLock<CryptoProvider> = OnceLock::new();
    COUNTING
        .get_or_init(|| {
            let mut counting = rustls::crypto::aws_lc_rs::default_provider();
            for group in &mut counting.kx_groups {
                // A provider holds its groups for the life of the process. This runs once.
                *group = Box::leak(Box::new(Counted(*group)));
            }
            counting
        })
        .clone()
}

/// A group that counts the key exchanges it completes as a client.
#[derive(Debug)]
struct Counted(&'static dyn SupportedKxGroup);

impl SupportedKxGroup for Counted {
    fn start(&self) -> Result<Box<dyn ActiveKeyExchange>, Error> {
        Ok(Box::new(CountedExchange(self.0.start()?)))
    }

    /// Only a server calls this, and no server here takes the installed provider: not counted.
    fn start_and_complete(&self, peer_pub_key: &[u8]) -> Result<CompletedKeyExchange, Error> {
        self.0.start_and_complete(peer_pub_key)
    }

    fn ffdhe_group(&self) -> Option<FfdheGroup<'static>> {
        self.0.ffdhe_group()
    }

    fn name(&self) -> NamedGroup {
        self.0.name()
    }

    fn fips(&self) -> bool {
        self.0.fips()
    }

    fn usable_for_version(&self, version: ProtocolVersion) -> bool {
        self.0.usable_for_version(version)
    }
}

/// A key exchange under way. A client may start one and drop it when the server picks another group, so only a
/// completed one is counted.
struct CountedExchange(Box<dyn ActiveKeyExchange>);

impl ActiveKeyExchange for CountedExchange {
    fn complete(self: Box<Self>, peer_pub_key: &[u8]) -> Result<SharedSecret, Error> {
        let group = self.0.group();
        let secret = self.0.complete(peer_pub_key)?;
        count_outbound(group);
        Ok(secret)
    }

    fn complete_for_tls_version(
        self: Box<Self>,
        peer_pub_key: &[u8],
        tls_version: &SupportedProtocolVersion,
    ) -> Result<SharedSecret, Error> {
        let group = self.0.group();
        let secret = self.0.complete_for_tls_version(peer_pub_key, tls_version)?;
        count_outbound(group);
        Ok(secret)
    }

    fn hybrid_component(&self) -> Option<(NamedGroup, &[u8])> {
        self.0.hybrid_component()
    }

    /// The server took the classical half of the hybrid offered to it, so the connection is a classical one.
    fn complete_hybrid_component(
        self: Box<Self>,
        peer_pub_key: &[u8],
    ) -> Result<SharedSecret, Error> {
        let secret = self.0.complete_hybrid_component(peer_pub_key)?;
        crate::metrics::OUTBOUND_TLS_CLASSICAL.inc();
        Ok(secret)
    }

    fn pub_key(&self) -> &[u8] {
        self.0.pub_key()
    }

    fn ffdhe_group(&self) -> Option<FfdheGroup<'static>> {
        self.0.ffdhe_group()
    }

    fn group(&self) -> NamedGroup {
        self.0.group()
    }
}

/// One more outbound key exchange, by whether it was the hybrid.
fn count_outbound(group: NamedGroup) {
    if is_hybrid(group) {
        crate::metrics::OUTBOUND_TLS_HYBRID.inc();
    } else {
        tracing::debug!(?group, "outbound TLS without a post-quantum key exchange");
        crate::metrics::OUTBOUND_TLS_CLASSICAL.inc();
    }
}

/// Make [`outbound_provider`] the process's default. It must run before `axa` or a key fetch, which install ring when
/// nothing is installed. Safe to call more than once; the first provider installed stays.
pub fn install_provider() {
    // An error says that one is installed already. `installed_is_hybrid` is what a caller asks afterwards.
    let _ = outbound_provider().install_default();
}

/// Whether the process's default provider offers a hybrid post-quantum key exchange.
#[must_use]
pub fn installed_is_hybrid() -> bool {
    CryptoProvider::get_default().is_some_and(|p| p.kx_groups.iter().any(|g| is_hybrid(g.name())))
}

/// Whether `group` is the hybrid post-quantum key exchange this service offers.
#[must_use]
pub fn is_hybrid(group: NamedGroup) -> bool {
    group == NamedGroup::X25519MLKEM768
}

#[cfg(test)]
mod tests {
    use super::{is_hybrid, outbound_provider, provider};
    use rustls::NamedGroup;

    #[test]
    fn the_hybrid_is_offered_first_and_a_classical_group_is_still_offered() {
        let groups: Vec<NamedGroup> = provider().kx_groups.iter().map(|g| g.name()).collect();
        assert_eq!(
            groups.first(),
            Some(&NamedGroup::X25519MLKEM768),
            "{groups:?}"
        );
        assert!(groups.contains(&NamedGroup::X25519), "{groups:?}");
        assert!(groups.contains(&NamedGroup::secp256r1), "{groups:?}");
        assert!(is_hybrid(NamedGroup::X25519MLKEM768));
        assert!(!is_hybrid(NamedGroup::X25519));
    }

    #[test]
    fn counting_changes_no_group_and_no_order() {
        let names = |p: &rustls::crypto::CryptoProvider| -> Vec<NamedGroup> {
            p.kx_groups.iter().map(|g| g.name()).collect()
        };
        assert_eq!(names(&outbound_provider()), names(&provider()));
        for (ours, theirs) in outbound_provider()
            .kx_groups
            .iter()
            .zip(&provider().kx_groups)
        {
            for version in [
                rustls::ProtocolVersion::TLSv1_2,
                rustls::ProtocolVersion::TLSv1_3,
            ] {
                assert_eq!(
                    ours.usable_for_version(version),
                    theirs.usable_for_version(version)
                );
            }
            assert_eq!(ours.fips(), theirs.fips());
        }
    }
}
