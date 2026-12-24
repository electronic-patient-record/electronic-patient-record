//! Every screen sends an `Idempotency-Key` with a write that is stored again when it is sent twice (OF-1, H-043).
//! `sent_twice.rs` proves which those are; this reads the UI's source for one sent without a key.

use crate::sent_twice::REPEATS;

/// A `POST` that a screen makes: its path with every `${…}` as `{}`, and whether it sends an `Idempotency-Key`.
#[derive(Debug, PartialEq, Eq)]
struct Post {
    path: Option<String>,
    keyed: bool,
}

/// The text up to the bracket that closes one already open.
fn to_closing(text: &str) -> &str {
    let mut open = 1_u32;
    for (at, c) in text.char_indices() {
        match c {
            '(' | '[' | '{' => open = open.saturating_add(1),
            ')' | ']' | '}' => open = open.saturating_sub(1),
            _ => {}
        }
        if open == 0 {
            return text.get(..at).unwrap_or(text);
        }
    }
    text
}

/// The first API path in `text`.
fn api_path(text: &str) -> Option<String> {
    let (_, rest) = text.split_once("/api/")?;
    Some(format!("/api/{}", filled(rest)?))
}

/// The text up to the quote that ends it, each `${…}` as `{}`.
fn filled(text: &str) -> Option<String> {
    let (mut path, mut rest) = (String::new(), text);
    loop {
        let end = rest.find(['`', '"', '\'', '$'])?;
        path.push_str(rest.get(..end)?);
        let Some(inside) = rest.get(end..)?.strip_prefix("${") else {
            return Some(path);
        };
        path.push_str("{}");
        rest = inside.get(to_closing(inside).len().checked_add(1)?..)?;
    }
}

/// Every `call("POST", …)` in a source file. A path kept in `base` is looked up in the same file.
fn posts(source: &str) -> Vec<Post> {
    source
        .split("call(")
        .skip(1)
        .map(to_closing)
        .filter(|arguments| arguments.trim_start().starts_with("\"POST\""))
        .map(|arguments| {
            let base = || {
                let root = api_path(source.split_once("const base = ")?.1)?;
                let after = arguments
                    .split_once("${base}")
                    .map_or(Some(String::new()), |(_, rest)| filled(rest))?;
                arguments.contains("base").then(|| format!("{root}{after}"))
            };
            Post {
                path: api_path(arguments).or_else(base),
                keyed: arguments.contains("idempotencyKey"),
            }
        })
        .collect()
}

/// Whether a path a screen sends can be one of `route`: a `{}` on either side stands for any one part.
fn may_be(path: &str, route: &str) -> bool {
    let (path, route): (Vec<&str>, Vec<&str>) =
        (path.split('/').collect(), route.split('/').collect());
    path.len() == route.len()
        && path
            .iter()
            .zip(&route)
            .all(|(a, b)| a == b || *a == "{}" || b.starts_with('{'))
}

/// A path the reader cannot tell from one that repeats, with what it is.
const KNOWN: &[(&str, &str)] = &[(
    "MergeSection.svelte",
    "its last part is `merge` or `unmerge`, by its type",
)];

#[test]
fn every_screen_sends_a_key_with_what_is_stored_again() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../electronic-patient-record-ui-with-svelte/src");
    let (mut open, mut keyed, mut without, mut wrong) = (vec![root], 0, 0, Vec::new());
    while let Some(folder) = open.pop() {
        for entry in std::fs::read_dir(&folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                open.push(path);
                continue;
            }
            let file = path.file_name().unwrap().to_string_lossy().into_owned();
            if !["ts", "svelte"]
                .iter()
                .any(|e| path.extension().is_some_and(|x| x == *e))
            {
                continue;
            }
            for post in posts(&std::fs::read_to_string(&path).unwrap()) {
                if post.keyed {
                    keyed += 1;
                    continue;
                }
                without += 1;
                let Some(sent) = &post.path else {
                    wrong.push(format!("{file}: a POST whose path cannot be read"));
                    continue;
                };
                let again = REPEATS
                    .iter()
                    .filter_map(|r| r.strip_prefix("POST "))
                    .find(|r| may_be(sent, r));
                if let Some(route) = again
                    && !KNOWN.iter().any(|(known, _)| *known == file)
                {
                    wrong.push(format!(
                        "{file} sends POST {sent} with no key, and {route} is stored again when it is sent twice"
                    ));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!(
        keyed >= 15 && without >= 15,
        "the screens' writes are no longer found: {keyed} with a key, {without} without"
    );
}

#[test]
fn the_reader_finds_a_planted_write_with_no_key() {
    let post = |path: &str, keyed| Post {
        path: Some(path.to_string()),
        keyed,
    };
    let source = r#"
        const base = `/api/patients/${encodeURIComponent(id)}/problems`;
        await call("GET", `/api/patients/${id}/allergies`);
        await call("POST", `/api/patients/${id}/allergies`, { allergy: built(x) });
        await call(
          "POST",
          `/api/patients/${id}/allergies`, body, undefined, { idempotencyKey: key });
        await call("POST", base, { record });
        await call("POST", `${base}/${p.id}/labels`, { act });
        await call("POST", somewhere, {});"#;
    assert_eq!(
        posts(source),
        [
            post("/api/patients/{}/allergies", false),
            post("/api/patients/{}/allergies", true),
            post("/api/patients/{}/problems", false),
            post("/api/patients/{}/problems/{}/labels", false),
            Post {
                path: None,
                keyed: false
            },
        ]
    );
    assert!(may_be(
        "/api/patients/{}/allergies",
        "/api/patients/{id}/allergies"
    ));
    assert!(may_be(
        "/api/patients/{}/{}",
        "/api/patients/{id}/allergies"
    ));
    assert!(!may_be(
        "/api/patients/{}/watch-list",
        "/api/patients/{id}/allergies"
    ));
    assert!(!may_be(
        "/api/patients/{}/allergies/{}",
        "/api/patients/{id}/allergies"
    ));
}
