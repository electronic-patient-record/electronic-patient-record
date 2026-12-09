//! The service's public base URL (`EPR_PUBLIC_BASE_URL`), for the absolute `fullUrl` FHIR requires on each entry of a
//! search set (base FHIR: "fullUrl SHALL be an absolute URL"). The service cannot know the address its clients reach it
//! at (a proxy sits in front), so the operator says it, and it is checked at start: an absolute `http` or `https` URL
//! with a host, no user, query or fragment; a trailing `/` is dropped. Unset, a `fullUrl` stays relative to the server
//! (`/fhir/R4/Patient/…`), which base FHIR refuses, and start-up logs a warning that says so.

use crate::runtime::Runtime;

/// The base from a setting: `Ok(None)` when unset or blank.
///
/// # Errors
///
/// When the setting is not an absolute `http` or `https` URL with a host, or carries a user, a query or a fragment.
pub fn base_from(setting: Option<&str>) -> Result<Option<String>, String> {
    let Some(raw) = setting.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    let parsed = url::Url::parse(raw)
        .map_err(|e| format!("EPR_PUBLIC_BASE_URL is not an absolute URL: {e}"))?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err("EPR_PUBLIC_BASE_URL must be an http or https URL".into());
    }
    if parsed.host_str().is_none_or(str::is_empty) {
        return Err("EPR_PUBLIC_BASE_URL has no host".into());
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err("EPR_PUBLIC_BASE_URL must not carry a user or password".into());
    }
    if parsed.query().is_some() || parsed.fragment().is_some() {
        return Err("EPR_PUBLIC_BASE_URL must not carry a query or a fragment".into());
    }
    Ok(Some(raw.trim_end_matches('/').to_string()))
}

/// Read and check `EPR_PUBLIC_BASE_URL` once, at start.
///
/// # Errors
///
/// As [`base_from`].
pub fn init() -> Result<(), String> {
    let base = base_from(crate::runtime::setting("EPR_PUBLIC_BASE_URL").as_deref())?;
    if base.is_none() {
        tracing::warn!(
            "EPR_PUBLIC_BASE_URL is not set: FHIR search sets carry a relative fullUrl, which base FHIR refuses"
        );
    }
    let _ = Runtime::current().public_base.set(base);
    Ok(())
}

/// The base [`init`] checked, or `None` when it is unset or has not run (a test).
#[must_use]
pub fn base() -> Option<String> {
    Runtime::current().public_base.get().cloned().flatten()
}

/// `path` (`/fhir/R4/Patient/…`) as a `fullUrl`: on the public base when one is set, else as it is.
#[must_use]
pub fn full_url(path: &str) -> String {
    match base() {
        Some(b) => format!("{b}{path}"),
        None => path.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_base_is_an_absolute_http_url_and_loses_its_trailing_slash() {
        assert_eq!(base_from(None), Ok(None));
        assert_eq!(base_from(Some("  ")), Ok(None));
        assert_eq!(
            base_from(Some("https://epr.example.org/")),
            Ok(Some("https://epr.example.org".into()))
        );
        assert_eq!(
            base_from(Some("http://10.0.0.1:8080/records")),
            Ok(Some("http://10.0.0.1:8080/records".into()))
        );
        for bad in [
            "/fhir",
            "epr.example.org",
            "ftp://epr.example.org",
            "https://user:pw@epr.example.org",
            "https://epr.example.org/?a=1",
            "https://epr.example.org/#x",
        ] {
            assert!(base_from(Some(bad)).is_err(), "{bad}");
        }
    }

    #[tokio::test]
    async fn a_full_url_is_on_the_base_when_one_is_set_and_relative_otherwise() {
        use crate::runtime::Settings;
        use std::sync::Arc;
        let set = Arc::new(Runtime::with_settings(Settings::from_pairs(&[(
            "EPR_PUBLIC_BASE_URL",
            "https://epr.example.org/",
        )])));
        let got = Runtime::scope(set, async {
            init().unwrap();
            full_url("/fhir/R4/Patient/p1")
        })
        .await;
        assert_eq!(got, "https://epr.example.org/fhir/R4/Patient/p1");
        let unset = Arc::new(Runtime::with_settings(Settings::from_pairs(&[])));
        let got = Runtime::scope(unset, async {
            init().unwrap();
            full_url("/fhir/R4/Patient/p1")
        })
        .await;
        assert_eq!(got, "/fhir/R4/Patient/p1");
    }
}
