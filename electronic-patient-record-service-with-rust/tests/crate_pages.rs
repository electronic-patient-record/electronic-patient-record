//! Crate pages (HO-8): each published crate's manifest names its repository, home page and documentation, and its
//! README links only to full URLs, since crates.io shows the README away from the repository and a relative link
//! there leads nowhere. It reads the manifests and READMEs as text; it does not fetch the pages.

use std::{fs, path::Path};

const ROOT: &str = env!("CARGO_MANIFEST_DIR");
const REPOSITORY: &str = "https://github.com/electronic-patient-record/electronic-patient-record";

/// (crate name, its directory relative to the service crate).
const CRATES: [(&str, &str); 3] = [
    ("electronic-patient-record", "."),
    (
        "electronic-patient-record-domain",
        "electronic-patient-record-domain",
    ),
    (
        "electronic-patient-record-matcher",
        "../electronic-patient-record-matcher-with-rust",
    ),
];

/// The value of `key = "…"` in a manifest's text, or `None`.
fn value<'a>(manifest: &'a str, key: &str) -> Option<&'a str> {
    manifest.lines().find_map(|line| {
        let rest = line
            .strip_prefix(key)?
            .trim_start()
            .strip_prefix('=')?
            .trim();
        rest.strip_prefix('"')?.strip_suffix('"')
    })
}

/// Markdown link targets in `text` that are not full URLs, a fragment or an email address.
fn relative_links(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    for part in text.split("](").skip(1) {
        let target = part.split(')').next().unwrap_or("");
        let full = ["https://", "http://", "#", "mailto:"]
            .iter()
            .any(|p| target.starts_with(p));
        if !full {
            found.push(target.to_string());
        }
    }
    found
}

#[test]
fn each_published_crate_names_its_repository_home_page_and_documentation() {
    for (name, dir) in CRATES {
        let manifest = fs::read_to_string(Path::new(ROOT).join(dir).join("Cargo.toml"))
            .expect("manifest readable");
        assert_eq!(
            value(&manifest, "name"),
            Some(name),
            "{dir}: the crate's name"
        );
        assert_eq!(
            value(&manifest, "repository"),
            Some(REPOSITORY),
            "{name}: repository"
        );
        let homepage = value(&manifest, "homepage").unwrap_or("");
        assert!(
            homepage.starts_with("https://"),
            "{name}: homepage is a full URL, got {homepage:?}"
        );
        let documentation = format!("https://docs.rs/{name}");
        assert_eq!(
            value(&manifest, "documentation"),
            Some(documentation.as_str()),
            "{name}: documentation"
        );
    }
}

#[test]
fn each_published_readme_links_only_to_full_urls() {
    for (name, dir) in CRATES {
        let readme = fs::read_to_string(Path::new(ROOT).join(dir).join("README.md"))
            .expect("README readable");
        assert_eq!(
            relative_links(&readme),
            Vec::<String>::new(),
            "{name}: README links that crates.io cannot follow"
        );
    }
}

#[test]
fn the_census_sees_a_planted_relative_link() {
    let text = "See [the spec](spec/index.md), [the site](https://example.org) and [above](#top).";
    assert_eq!(relative_links(text), vec!["spec/index.md".to_string()]);
    assert_eq!(
        value("name = \"x\"\nrepository = \"y\"", "repository"),
        Some("y")
    );
    assert_eq!(value("repository-x = \"y\"", "repository"), None);
}
