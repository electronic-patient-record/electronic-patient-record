//! PQ-1: the pure matcher locks no cryptographic crate. This reads only the matcher's own `Cargo.lock` so CI keeps
//! matcher-only runs separate from the service (LC-22).

use std::collections::BTreeSet;
use std::path::Path;

/// Whether a crate's name says it does cryptography or chooses what does. Kept in step with the service's
/// `tests/crypto_inventory.rs`.
fn looks_cryptographic(name: &str) -> bool {
    const EXACT: [&str; 18] = [
        "ring",
        "hmac",
        "hkdf",
        "md-5",
        "md5",
        "rsa",
        "ecdsa",
        "p256",
        "p384",
        "p521",
        "signature",
        "jsonwebtoken",
        "integrity-mac",
        "argon2",
        "bcrypt",
        "scrypt",
        "pbkdf2",
        "native-tls",
    ];
    const PART: [&str; 14] = [
        "rustls", "aws-lc", "openssl", "25519", "ed25519", "chacha", "poly1305", "paseto",
        "webpki", "ml-kem", "ml-dsa", "libcrux", "pqc", "blake",
    ];
    EXACT.contains(&name)
        || PART.iter().any(|p| name.contains(p))
        || name.starts_with("aes")
        || name
            .strip_prefix("sha")
            .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit()))
}

fn locked(lock: &str) -> BTreeSet<&str> {
    lock.lines()
        .filter_map(|l| l.strip_prefix("name = \"")?.strip_suffix('"'))
        .collect()
}

fn cryptographic<'a>(lock: &'a str) -> Vec<&'a str> {
    locked(lock)
        .into_iter()
        .filter(|name| looks_cryptographic(name))
        .collect()
}

#[test]
fn matcher_locks_no_cryptographic_crate() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.lock");
    let lock = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    assert_eq!(cryptographic(&lock), Vec::<&str>::new());
}

#[test]
fn planted_cryptographic_crates_are_caught() {
    let lock = "[[package]]\nname = \"ring\"\n\n[[package]]\nname = \"aws-lc-rs\"\n\n[[package]]\nname = \"serde\"\n";
    assert_eq!(cryptographic(lock), vec!["aws-lc-rs", "ring"]);
}
