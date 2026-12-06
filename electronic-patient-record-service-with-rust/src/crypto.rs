//! The TLS provider (PQ-3, `spec/post-quantum-cryptography/project.md`): aws-lc-rs, which prefers the hybrid
//! post-quantum key exchange `X25519MLKEM768` and still offers the classical groups, so no peer is refused for
//! being older. The groups are the library's default and are not listed here.
//!
//! It covers the MLLP listener and the connections that take the process's default provider (the sign-in key
//! fetches). The database connection is `sqlx`'s own: it takes aws-lc-rs because no crate turns on a ring TLS feature
//! of `sqlx`, which `deny.toml` refuses (PQ-11).

use std::sync::Arc;

use rustls::crypto::CryptoProvider;

/// The provider for a TLS configuration built here.
#[must_use]
pub fn provider() -> Arc<CryptoProvider> {
    Arc::new(rustls::crypto::aws_lc_rs::default_provider())
}

/// Make [`provider`] the process's default. It must run before `axa` or a key fetch, which install ring when
/// nothing is installed. Safe to call more than once; the first provider installed stays.
pub fn install_provider() {
    // An error says that one is installed already. `installed_is_hybrid` is what a caller asks afterwards.
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
}

/// Whether the process's default provider offers a hybrid post-quantum key exchange.
#[must_use]
pub fn installed_is_hybrid() -> bool {
    CryptoProvider::get_default().is_some_and(|p| p.kx_groups.iter().any(|g| is_hybrid(g.name())))
}

/// Whether `group` is the hybrid post-quantum key exchange this service offers.
#[must_use]
pub fn is_hybrid(group: rustls::NamedGroup) -> bool {
    group == rustls::NamedGroup::X25519MLKEM768
}

#[cfg(test)]
mod tests {
    use super::{is_hybrid, provider};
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
}
