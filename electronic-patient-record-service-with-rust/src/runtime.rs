//! The settings one running service reads, and the way code finds them (QA-16).
//!
//! A service used to read `std::env::var` wherever it needed a setting, so a test that wanted a different
//! setting had to change the process environment, which every thread shares. Now a [`Runtime`] holds one
//! service's settings, and [`Runtime::current`] gives the one the running request belongs to:
//!
//! - inside a request, the runtime the app was booted with, put there by [`scope_mw`];
//! - anywhere else (a job, the command line, a unit test that calls a function directly), the process
//!   default, which reads the process environment each time it is asked, exactly as the service did before.
//!
//! A service booted from the process environment ([`Runtime::process`]) therefore behaves as it always did, and
//! one booted with [`TestApp::boot_test_with`](axa::boot::TestApp::boot_test_with) reads the settings its
//! test named, with no process environment involved, so tests in one program can differ.
//!
//! A task spawned from a request does not inherit the runtime (a tokio task-local belongs to its task); code
//! that spawns must pass `Runtime::current()` in and call [`Runtime::scope`] on the new task.

use std::future::Future;
use std::sync::{Arc, LazyLock, OnceLock};

use axum::{extract::Request, middleware::Next, response::Response};

/// Where a setting's value comes from: a lookup that gives the value of a name, or `None` when unset.
#[derive(Clone)]
pub struct Settings(axa::boot::Lookup);

impl Settings {
    /// The process environment, read at each call, so a change made later is seen.
    #[must_use]
    pub fn process() -> Self {
        Self(Arc::new(|name| std::env::var(name).ok()))
    }

    /// Settings given as pairs, and nothing else: no process environment.
    #[must_use]
    pub fn from_pairs(pairs: &[(&str, &str)]) -> Self {
        let map: std::collections::BTreeMap<String, String> = pairs
            .iter()
            .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
            .collect();
        Self(Arc::new(move |name| map.get(name).cloned()))
    }

    /// Settings read through the lookup `axa` gives `boot_test_with`.
    #[must_use]
    pub fn from_lookup(lookup: axa::boot::Lookup) -> Self {
        Self(lookup)
    }

    /// The value of `name`, or `None` when unset. A blank value is returned as it is; callers that treat
    /// blank as unset say so.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<String> {
        (self.0)(name)
    }

    /// The lookup, for the constructors that take one (`from_lookup`).
    pub fn lookup(&self) -> impl Fn(&str) -> Option<String> + '_ {
        move |name| self.get(name)
    }
}

impl std::fmt::Debug for Settings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Never print values: settings hold keys.
        f.write_str("Settings(..)")
    }
}

/// One running service's settings, and the state built from them the first time it is needed.
pub struct Runtime {
    settings: Settings,
    /// The audit chain, keyed from the settings (`audit::chain`).
    pub(crate) chain: OnceLock<Arc<crate::audit::Chain>>,
    /// `EPR_AUDIT_SERVER_ADDRESS`, checked at start (`audit::init_server`).
    pub(crate) audit_server: OnceLock<Option<String>>,
    /// `EPR_REFERRAL_TIMEOUTS`, checked at start (`referral_timeouts::init`).
    pub(crate) referral_timeouts: OnceLock<crate::referral_timeouts::Timeouts>,
    /// The site's task rules file, read at start (`tasks_store::init_rules`); unset, the built-in catalogue runs.
    pub(crate) site_rules: OnceLock<Arc<Vec<electronic_patient_record_domain::task_rules::Rule>>>,
    /// The deployment's reasons for a missed appointment, read at start (`missed_reasons::init`); unset, the built-in list.
    pub(crate) missed_reasons: OnceLock<Arc<Vec<electronic_patient_record_domain::missed::Reason>>>,
    /// The feed the listener serves and its thresholds, set when the health loop starts (`feed_health::run_loop`).
    pub(crate) feed_health: OnceLock<(String, crate::feed_health::Thresholds)>,
    /// The identity of the feed the listener serves, set when the listener starts (`adt_feed::set_configured`).
    pub(crate) feed_identity: OnceLock<crate::adt_feed::FeedIdentity>,
    /// The PASETO verifier, built at start (`auth::init`) and replaced when its key set is fetched again.
    pub(crate) auth_verifier: OnceLock<Arc<authentication_verifier::ReloadableVerifier>>,
    /// The Keycloak verifier, when `EPR_KEYCLOAK_URL` is set (`auth::init`).
    pub(crate) auth_keycloak: OnceLock<authentication_verifier::keycloak::KeycloakVerifier>,
    /// Whether login is required, decided at start (`auth::init`).
    pub(crate) auth_require: OnceLock<bool>,
    /// The database integration tokens sign in against (`auth::init_tokens`).
    pub(crate) auth_token_db: OnceLock<sqlx::PgPool>,
    /// Whether a permission basis is required for a clinical read (`permission::init`).
    pub(crate) permission_required: OnceLock<bool>,
    /// The site's time zone, checked at start (`site::init`).
    pub(crate) site_zone: OnceLock<String>,
    /// Whether the zone was set by the operator, or is the default (CQ-48).
    pub(crate) site_zone_set: OnceLock<bool>,
    /// The site's holidays, checked at start (`site::init`).
    pub(crate) site_holidays: OnceLock<Arc<std::collections::BTreeSet<jiff::civil::Date>>>,
    /// The service's public base URL, checked at start (`public_base::init`); `None` when unset.
    pub(crate) public_base: OnceLock<Option<String>>,
}

impl std::fmt::Debug for Runtime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Never print what was built from keys.
        f.write_str("Runtime(..)")
    }
}

/// The runtime used outside a request when none was given: it reads the process environment, and there is one.
static PROCESS: LazyLock<Arc<Runtime>> = LazyLock::new(|| Arc::new(Runtime::process()));

tokio::task_local! {
    static CURRENT: Arc<Runtime>;
}

impl Runtime {
    /// A runtime that reads the process environment: what a service booted the usual way has.
    #[must_use]
    pub fn process() -> Self {
        Self::with_settings(Settings::process())
    }

    /// A runtime that reads `settings` and nothing else.
    #[must_use]
    pub fn with_settings(settings: Settings) -> Self {
        Self {
            settings,
            chain: OnceLock::new(),
            audit_server: OnceLock::new(),
            referral_timeouts: OnceLock::new(),
            site_rules: OnceLock::new(),
            missed_reasons: OnceLock::new(),
            feed_health: OnceLock::new(),
            feed_identity: OnceLock::new(),
            auth_verifier: OnceLock::new(),
            auth_keycloak: OnceLock::new(),
            auth_require: OnceLock::new(),
            auth_token_db: OnceLock::new(),
            permission_required: OnceLock::new(),
            site_zone: OnceLock::new(),
            site_zone_set: OnceLock::new(),
            site_holidays: OnceLock::new(),
            public_base: OnceLock::new(),
        }
    }

    /// The runtime of the running request, or the process default outside one.
    #[must_use]
    pub fn current() -> Arc<Runtime> {
        CURRENT
            .try_with(Arc::clone)
            .unwrap_or_else(|_| Arc::clone(&PROCESS))
    }

    /// This runtime's settings.
    #[must_use]
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Run `future` with `runtime` as [`Runtime::current`].
    pub async fn scope<F: Future>(runtime: Arc<Runtime>, future: F) -> F::Output {
        CURRENT.scope(runtime, future).await
    }
}

/// The value of setting `name` in the current runtime.
#[must_use]
pub fn setting(name: &str) -> Option<String> {
    Runtime::current().settings.get(name)
}

/// Middleware: make `runtime` the current one for the rest of the request.
pub async fn scope_mw(
    axum::extract::State(runtime): axum::extract::State<Arc<Runtime>>,
    request: Request,
    next: Next,
) -> Response {
    Runtime::scope(runtime, next.run(request)).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pairs_are_all_that_is_visible() {
        let s = Settings::from_pairs(&[("A", "1")]);
        assert_eq!(s.get("A").as_deref(), Some("1"));
        assert_eq!(
            s.get("PATH"),
            None,
            "the process environment is not consulted"
        );
        assert_eq!(format!("{s:?}"), "Settings(..)");
    }

    #[tokio::test]
    async fn a_scope_changes_what_current_reads_and_only_inside_it() {
        let rt = Arc::new(Runtime::with_settings(Settings::from_pairs(&[("X", "in")])));
        assert_eq!(setting("X"), None);
        let inside = Runtime::scope(rt, async { setting("X") }).await;
        assert_eq!(inside.as_deref(), Some("in"));
        assert_eq!(setting("X"), None);
    }

    #[tokio::test]
    async fn two_scopes_at_once_do_not_see_each_other() {
        let a = Arc::new(Runtime::with_settings(Settings::from_pairs(&[("X", "a")])));
        let b = Arc::new(Runtime::with_settings(Settings::from_pairs(&[("X", "b")])));
        let (ra, rb) = tokio::join!(
            Runtime::scope(a, async {
                tokio::task::yield_now().await;
                setting("X")
            }),
            Runtime::scope(b, async {
                tokio::task::yield_now().await;
                setting("X")
            }),
        );
        assert_eq!((ra.as_deref(), rb.as_deref()), (Some("a"), Some("b")));
    }

    #[test]
    fn a_feed_is_configured_in_one_runtime_and_not_in_another() {
        let (a, b) = (Runtime::process(), Runtime::process());
        let thresholds = crate::feed_health::Thresholds::default();
        assert!(a.feed_health.set(("a".into(), thresholds)).is_ok());
        assert_eq!(
            crate::feed_health::configured(&a).map(|f| f.0),
            Some("a".to_string())
        );
        assert!(crate::feed_health::configured(&b).is_none());
        assert!(crate::adt_feed::configured(&b).is_none());
    }

    #[test]
    fn the_process_default_reads_the_process_environment() {
        assert_eq!(
            Runtime::process().settings().get("PATH"),
            std::env::var("PATH").ok()
        );
        let s = Settings::from_pairs(&[("K", "v")]);
        assert_eq!(s.lookup()("K").as_deref(), Some("v"));
        let l = Settings::from_lookup(Arc::new(|n| (n == "Z").then(|| "z".to_string())));
        assert_eq!(l.get("Z").as_deref(), Some("z"));
    }

    #[tokio::test]
    async fn two_runtimes_in_one_program_build_their_own_audit_chain() {
        // 32 bytes of hex that are not a pattern, built here so no key-shaped text is in the source.
        let key = {
            use sha2::{Digest, Sha256};
            Sha256::digest(b"runtime test key")
                .iter()
                .fold(String::new(), |mut hex, byte| {
                    use std::fmt::Write as _;
                    let _ = write!(hex, "{byte:02x}");
                    hex
                })
        };
        let key = key.as_str();
        let keyed = Arc::new(Runtime::with_settings(Settings::from_pairs(&[(
            "EPR_INTEGRITY_MAC_KEY",
            key,
        )])));
        let unkeyed = Arc::new(Runtime::with_settings(Settings::from_pairs(&[])));
        let (a, b) = tokio::join!(
            Runtime::scope(keyed.clone(), async { crate::audit::chain().keyed() }),
            Runtime::scope(unkeyed.clone(), async { crate::audit::chain().keyed() }),
        );
        assert!(a, "the runtime given a key has a keyed chain");
        assert!(
            !b,
            "the runtime given none does not, though the other has one"
        );
        // Built once per runtime, not once per call.
        let first = Runtime::scope(keyed.clone(), async { crate::audit::chain() }).await;
        let second = Runtime::scope(keyed, async { crate::audit::chain() }).await;
        assert!(Arc::ptr_eq(&first, &second));
    }

    #[tokio::test]
    async fn two_runtimes_in_one_program_have_their_own_referral_timeouts() {
        let with = Arc::new(Runtime::with_settings(Settings::from_pairs(&[(
            "EPR_REFERRAL_TIMEOUTS",
            r#"{"no_response_days":{"urgent":2}}"#,
        )])));
        let without = Arc::new(Runtime::with_settings(Settings::from_pairs(&[])));
        let (a, b) = tokio::join!(
            Runtime::scope(with, async {
                crate::referral_timeouts::current()
                    .untimed_no_response()
                    .len()
            }),
            Runtime::scope(without, async {
                crate::referral_timeouts::current()
                    .untimed_no_response()
                    .len()
            }),
        );
        assert_eq!((a, b), (3, 4), "one priority is timed in the first only");
    }

    #[tokio::test]
    async fn debug_hides_values_and_scope_mw_binds_runtime_per_request() {
        use axum::{Router, body::Body, middleware::from_fn_with_state, routing::get};
        use tower::ServiceExt;

        let settings = Settings::from_pairs(&[("SECRET_KEY", "super-secret")]);
        assert_eq!(format!("{settings:?}"), "Settings(..)");
        let rt = Arc::new(Runtime::with_settings(settings));
        assert_eq!(format!("{rt:?}"), "Runtime(..)");

        let app = Router::new()
            .route(
                "/check",
                get(|| async { setting("SECRET_KEY").unwrap_or_else(|| String::from("missing")) }),
            )
            .layer(from_fn_with_state(rt, scope_mw));
        let res = app
            .oneshot(
                Request::builder()
                    .uri("/check")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let bytes = axum::body::to_bytes(res.into_body(), 1024).await.unwrap();
        assert_eq!(&bytes[..], b"super-secret");
    }
}
