//! PQ-1: the cryptography inventory (`governance/crypto-inventory.csv`) cannot go stale unnoticed. A locked crate that
//! looks cryptographic and that no row names fails here. The patterns go by name, so a crate with an unrelated name
//! can still slip past: they are a net, not a proof.

use std::collections::BTreeSet;
use std::path::Path;

/// Whether a crate's name says it does cryptography or chooses what does.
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

/// The package names in a `Cargo.lock`.
fn locked(lock: &str) -> BTreeSet<&str> {
    lock.lines()
        .filter_map(|l| l.strip_prefix("name = \"")?.strip_suffix('"'))
        .collect()
}

/// The libraries the inventory names: its fourth column, split at `;`. No field before it holds a comma.
fn named(inventory: &str) -> BTreeSet<&str> {
    inventory
        .lines()
        .skip(1)
        .filter_map(|l| l.split(',').nth(3))
        .flat_map(|field| field.split(';'))
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect()
}

fn unnamed<'a>(lock: &'a str, inventory: &str) -> Vec<&'a str> {
    let named = named(inventory);
    locked(lock)
        .into_iter()
        .filter(|c| looks_cryptographic(c) && !named.contains(c))
        .collect()
}

fn read(relative: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(relative);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

#[test]
fn every_cryptographic_crate_that_is_locked_is_in_the_inventory() {
    let inventory = read("../governance/crypto-inventory.csv");
    let lock = read("Cargo.lock");
    assert_eq!(unnamed(&lock, &inventory), Vec::<&str>::new());
    // And no row names a crate that has gone. `node:` names are the UI's.
    let locked = locked(&lock);
    let gone: Vec<&str> = named(&inventory)
        .into_iter()
        .filter(|n| !n.starts_with("node:") && !locked.contains(n))
        .collect();
    assert_eq!(gone, Vec::<&str>::new());
}

#[test]
fn a_planted_dependency_is_noticed() {
    let inventory = read("../governance/crypto-inventory.csv");
    let lock = format!(
        "{}\n[[package]]\nname = \"openssl\"\n\n[[package]]\nname = \"sha3\"\n\n[[package]]\nname = \"sharded-slab\"\n",
        read("Cargo.lock")
    );
    assert_eq!(unnamed(&lock, &inventory), ["openssl", "sha3"]);
}
