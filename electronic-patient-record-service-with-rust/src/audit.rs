//! The audit writer (plan task AU-1): one row per access, hash-chained.
//!
//! Each row's `digest` covers the previous row's `digest`, so removing,
//! reordering or editing any row breaks every digest after it. With a root key
//! configured (`EPR_INTEGRITY_MAC_KEY`, or a file named by `EPR_INTEGRITY_MAC_KEY_FILE`; 32+ bytes of hex) the digest is a keyed MAC
//! (`integrity-mac`), which someone holding only the database cannot recompute.
//! Without a key it is an unkeyed SHA-256, which detects accidents but not an
//! attacker who can write SQL and recompute it; [`Chain::keyed`] says which.
//!
//! The table itself refuses `UPDATE`, `DELETE` and `TRUNCATE` (see the
//! migration), so the chain is a second line of defence.

// RCA-ENF-3: this module is converted, so the arithmetic lints are denied here; the rest of the crate follows.
#![deny(
    clippy::arithmetic_side_effects,
    clippy::default_numeric_fallback,
    clippy::integer_division,
    clippy::modulo_arithmetic,
    clippy::as_conversions,
    clippy::string_slice
)]

use crate::pool::Db;
use integrity_mac::{KeyConfig, KeySet};
use sha2::{Digest, Sha256};
use sqlx::postgres::PgRow;
use sqlx::{AssertSqlSafe, PgPool, Row};
use std::fmt::Write as _;
use std::sync::Arc;

/// MAC domain for the audit chain.
const DOMAIN: &str = "audit-chain";
/// Postgres advisory-lock key serialising chain appends ("EPRA" in ASCII).
const LOCK_KEY: i64 = 0x4550_5241;
/// How a timestamp is read and written: microsecond precision, UTC, round-trips exactly.
const TS_FORMAT: &str = "YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"";

/// FHIR `AuditEvent.action`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Create.
    Create,
    /// Read.
    Read,
    /// Update.
    Update,
    /// Delete (never used for clinical data; kept for the vocabulary).
    Delete,
    /// Execute, such as a computation over supplied data.
    Execute,
}

impl Action {
    /// The single-letter FHIR code stored in the table.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Action::Create => "C",
            Action::Read => "R",
            Action::Update => "U",
            Action::Delete => "D",
            Action::Execute => "E",
        }
    }
}

/// One access to record.
#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    /// What was done.
    pub action: Action,
    /// 0 success, 4 minor failure, 8 serious failure, 12 major failure.
    pub outcome: i16,
    /// Who did it: the token `sub`, or `anonymous` when login is off.
    pub agent: String,
    /// The patient concerned, if any.
    pub patient_ref: Option<String>,
    /// The resource concerned, if any.
    pub resource_ref: Option<String>,
    /// Why (a purpose of use code), if known.
    pub purpose_of_use: Option<String>,
    /// Whether break-the-glass was used.
    pub break_glass: bool,
    /// The caller's network address, if known.
    pub network_address: Option<String>,
    /// Free structured detail. Never put clinical content here.
    pub detail: Option<serde_json::Value>,
}

impl Event {
    /// A successful event by `agent`, with every optional field empty.
    #[must_use]
    pub fn new(action: Action, agent: impl Into<String>) -> Self {
        Self {
            action,
            outcome: 0,
            agent: agent.into(),
            patient_ref: None,
            resource_ref: None,
            purpose_of_use: None,
            break_glass: false,
            network_address: None,
            detail: None,
        }
    }
}

/// Computes chain digests.
pub struct Chain {
    keys: Option<KeySet>,
}

impl Chain {
    /// A chain using `keys` when a key is configured, else unkeyed SHA-256.
    #[must_use]
    pub fn new(keys: KeySet) -> Self {
        Self {
            keys: keys.is_enabled().then_some(keys),
        }
    }

    /// An unkeyed chain.
    #[must_use]
    pub fn unkeyed() -> Self {
        Self { keys: None }
    }

    /// Whether digests are keyed MACs.
    #[must_use]
    pub fn keyed(&self) -> bool {
        self.keys.is_some()
    }

    /// A fingerprint of `value` for `domain`: a keyed MAC under the domain's own subkey when a key is configured, else
    /// `sha256:` of the domain and the value (IH-3). The same value always gives the same fingerprint under one key, so
    /// it still joins rows, and the value cannot be read back from it. A new active key gives new fingerprints.
    #[must_use]
    pub fn fingerprint(&self, domain: &str, value: &str) -> String {
        match self
            .keys
            .as_ref()
            .and_then(|k| k.tag(domain, value.as_bytes()))
        {
            Some(tag) => tag,
            None => {
                let mut h = Sha256::new();
                h.update(domain.as_bytes());
                h.update([0]);
                h.update(value.as_bytes());
                format!("sha256:{}", hex(&h.finalize()))
            }
        }
    }

    /// The digest of `event` recorded at `recorded_at` after a row whose digest was `prev`.
    #[must_use]
    pub fn digest(&self, prev: Option<&str>, recorded_at: &str, event: &Event) -> String {
        let preimage = preimage(prev, recorded_at, event);
        match self.keys.as_ref().and_then(|k| k.tag(DOMAIN, &preimage)) {
            Some(tag) => tag,
            None => format!("sha256:{}", hex(&Sha256::digest(&preimage))),
        }
    }

    /// Whether `stored` is the digest of the given inputs (constant-time for MACs).
    #[must_use]
    pub fn matches(
        &self,
        stored: &str,
        prev: Option<&str>,
        recorded_at: &str,
        event: &Event,
    ) -> bool {
        self.check(stored, prev, recorded_at, event) == RowCheck::Valid
    }

    /// Check `stored` against the given inputs, telling "the content does not match" apart from
    /// "this service cannot check it": a row MACed under a key (or by a scheme) that this process
    /// does not hold is neither confirmed nor refuted, and is not evidence of tampering.
    ///
    /// A `sha256:` row in a keyed chain is a [`RowCheck::Mismatch`]: someone without the key can
    /// write one, so accepting it would defeat the key. That also means rows written before a key
    /// was configured read as broken; see the audit spec.
    #[must_use]
    pub fn check(
        &self,
        stored: &str,
        prev: Option<&str>,
        recorded_at: &str,
        event: &Event,
    ) -> RowCheck {
        let preimage = preimage(prev, recorded_at, event);
        if stored.starts_with("sha256:") {
            let same = stored == format!("sha256:{}", hex(&Sha256::digest(&preimage)));
            return if !self.keyed() && same {
                RowCheck::Valid
            } else {
                RowCheck::Mismatch
            };
        }
        match &self.keys {
            Some(k) => match k.verify(DOMAIN, Some(stored), &preimage) {
                integrity_mac::MacVerdict::Valid => RowCheck::Valid,
                integrity_mac::MacVerdict::UnknownKey(id) if !id.is_empty() => {
                    RowCheck::KeyNotHeld(id)
                }
                integrity_mac::MacVerdict::UnknownScheme(s) => RowCheck::SchemeUnknown(s),
                _ => RowCheck::Mismatch,
            },
            // No key at all: a well-formed `[<scheme>.]<id>:<hex>` names a key we do not hold.
            None => match stored
                .split_once(':')
                .filter(|(p, h)| !p.is_empty() && !h.is_empty())
            {
                Some((prefix, _)) => match prefix.split_once('.') {
                    Some((scheme, _)) if scheme != integrity_mac::SCHEME => {
                        RowCheck::SchemeUnknown(scheme.to_string())
                    }
                    Some((_, id)) => RowCheck::KeyNotHeld(id.to_string()),
                    None => RowCheck::KeyNotHeld(prefix.to_string()),
                },
                None => RowCheck::Mismatch,
            },
        }
    }
}

/// What checking one row's digest found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RowCheck {
    /// The digest is right.
    Valid,
    /// The digest is wrong: the row's content changed (or the digest was written without the key).
    Mismatch,
    /// The digest was made with a key this process does not hold. Not a mismatch: it can be neither
    /// confirmed nor refuted. The fix is the key (`EPR_INTEGRITY_MAC_KEY`, or the old one in
    /// `EPR_INTEGRITY_MAC_KEYS_RETIRED`), not an investigation of the data.
    KeyNotHeld(String),
    /// The digest names a key-derivation scheme this build does not implement: the binary is older
    /// than the row. The fix is to upgrade it.
    SchemeUnknown(String),
}

/// Lower-case hexadecimal text of `bytes`, as the digests are written.
fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    })
}

/// Length-prefixed fields, so no value can be read as part of another.
fn preimage(prev: Option<&str>, recorded_at: &str, e: &Event) -> Vec<u8> {
    let mut out = String::from("epr-audit/1;");
    let mut field = |name: &str, value: &str| {
        let _ = write!(out, "{name}={}:{value};", value.len());
    };
    field("prev", prev.unwrap_or(""));
    field("at", recorded_at);
    field("action", e.action.code());
    field("outcome", &e.outcome.to_string());
    field("agent", &e.agent);
    field("patient", e.patient_ref.as_deref().unwrap_or(""));
    field("resource", e.resource_ref.as_deref().unwrap_or(""));
    field("purpose", e.purpose_of_use.as_deref().unwrap_or(""));
    field("break_glass", if e.break_glass { "1" } else { "0" });
    field("addr", e.network_address.as_deref().unwrap_or(""));
    // serde_json orders object keys, so the text is stable across a JSONB round trip.
    field(
        "detail",
        &e.detail
            .as_ref()
            .map_or_else(String::new, ToString::to_string),
    );
    out.into_bytes()
}

/// Key configuration: the variables are `EPR_INTEGRITY_MAC_KEY`, `EPR_INTEGRITY_MAC_KEY_FILE`,
/// `EPR_INTEGRITY_MAC_KEY_ID` and `EPR_INTEGRITY_MAC_KEYS_RETIRED` (derived by the crate).
const KEY_CONFIG: KeyConfig = KeyConfig::new("electronic-patient-record", "EPR");

/// What is wrong with the key's id, if anything: a character the stored form cannot hold, or the id of a retired key
/// that is a different key, whose rows would then be checked against the new one and read as broken.
fn key_id_problem(key: Option<&str>, id: Option<&str>, retired: Option<&str>) -> Option<String> {
    let key = key.map(str::trim).filter(|k| !k.is_empty())?;
    let name = KEY_CONFIG.key_id_env();
    let id = id.map(str::trim).filter(|i| !i.is_empty());
    if id.is_some_and(|i| i.contains([':', '.'])) {
        return Some(format!(
            "{name} must not contain ':' or '.'; k1 is used instead"
        ));
    }
    let active = id.unwrap_or("k1");
    retired?
        .split(',')
        .filter_map(|pair| pair.split_once(':'))
        .any(|(i, k)| i.trim() == active && !k.trim().eq_ignore_ascii_case(key))
        .then(|| {
            format!(
                "{} holds another key under the id of the current one ({active}): the rows it wrote will read as broken. Give the current key a new id in {name}",
                KEY_CONFIG.retired_keys_env()
            )
        })
}

/// The running service's chain, configured from its settings (see the private `KEY_CONFIG`). A key file that
/// cannot be read leaves the chain unkeyed and logs why; it never falls back to a stale inline key.
pub fn chain() -> std::sync::Arc<Chain> {
    let runtime = crate::runtime::Runtime::current();
    let built = runtime.chain.get_or_init(|| {
        let settings = runtime.settings();
        let source = integrity_mac::resolve_root_key(
            settings.get(&KEY_CONFIG.key_env()).as_deref(),
            settings.get(&KEY_CONFIG.key_file_env()).as_deref(),
        );
        if let Some(w) = &source.warning {
            tracing::warn!("{w}");
        }
        if let Some(e) = &source.error {
            tracing::error!("{e}");
        }
        let retired = settings.get(&KEY_CONFIG.retired_keys_env());
        let id = settings.get(&KEY_CONFIG.key_id_env());
        if let Some(problem) =
            key_id_problem(source.key.as_deref(), id.as_deref(), retired.as_deref())
        {
            tracing::error!("{problem}");
        }
        let chain = Chain::new(KeySet::load_with_domains(
            &KEY_CONFIG,
            source.key.as_deref(),
            retired.as_deref(),
            id.as_deref(),
            &[],
        ));
        if !chain.keyed() {
            tracing::warn!(
                "audit chain is UNKEYED (no usable {}): it detects accidents, not someone who can write SQL",
                KEY_CONFIG.key_env()
            );
        }
        Arc::new(chain)
    });
    Arc::clone(built)
}

/// Why an audit operation failed.
#[derive(Debug)]
pub struct AuditError(pub String, pub bool);

impl AuditError {
    /// Whether the database could not serve for now (the rule `store::unavailable` states), so the caller answers 503
    /// rather than a plain 500.
    #[must_use]
    pub fn unavailable(&self) -> bool {
        self.1
    }
}

impl std::fmt::Display for AuditError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "audit failed: {}", self.0)
    }
}

impl std::error::Error for AuditError {}

/// An audit failure from any displayable error, keeping only its text.
/// Count one more row of a verification. A count that no longer fits is an error, never a held or wrapped value
/// (RCA-AGG-3): the verdict would otherwise report fewer rows than were read.
fn bump(counter: &mut usize) -> Result<(), AuditError> {
    *counter = counter
        .checked_add(1)
        .ok_or_else(|| err("audit verification: row count overflows"))?;
    Ok(())
}

fn err<E: std::fmt::Display + 'static>(e: E) -> AuditError {
    let any: &dyn std::any::Any = &e;
    let unavailable = any
        .downcast_ref::<sqlx::Error>()
        .is_some_and(crate::store::unavailable);
    AuditError(e.to_string(), unavailable)
}

/// Who the current request's caller is, for the audit trail: their roles and organisations.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Actor {
    /// Role codes, sorted.
    pub roles: Vec<String>,
    /// Organisation tokens, sorted.
    pub organisations: Vec<String>,
}

tokio::task_local! {
    /// Set by the authorization middleware around each request, so every audit row written while
    /// handling it carries the caller's roles and organisations without each call site passing
    /// them. Rows written outside a request (tests, jobs) carry no `actor`.
    pub static ACTOR: Actor;
}

tokio::task_local! {
    /// The request's `x-request-id` (the request id middleware accepts the caller's, cleaned, or makes one),
    /// set before lockout and rate limiting so every audit row written while handling the request
    /// carries it under `detail.request_id`, and a log line and an audit row can be joined.
    /// Rows written outside a request (tests, jobs) carry none.
    pub static REQUEST_ID: String;
}

tokio::task_local! {
    /// The id of the break-the-glass grant the current request is being served under, once the access
    /// check has found one that lifted a refusal. Every audit row written afterwards in the request is
    /// flagged `break_glass` and names the grant, so the access, the flag and the review queue agree.
    pub static GLASS: std::sync::Mutex<Option<String>>;
}

/// Where a request came from and what it asked for, which only the middleware can know.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Origin {
    /// The client's address, as `axa` resolved it through `TRUSTED_PROXIES`.
    pub address: Option<String>,
    /// The FHIR RESTful interaction, when the route is one ([`crate::routes::interaction`]).
    pub interaction: Option<&'static str>,
    /// The permission basis the caller gave (`X-Permission-Basis`, WL-4), as its word. Absent says
    /// nothing about permission.
    pub permission: Option<String>,
}

tokio::task_local! {
    /// Set by the authorization middleware, so every audit row written while handling a request
    /// carries its address and interaction without each call site passing them. Rows written outside
    /// a request (tests, jobs, the HL7 feed) carry neither, and claim no BALP profile.
    pub static ORIGIN: Origin;
}

/// The server address named by `value`: an `http` or `https` URL with a host and no credentials.
/// Blank or absent is `None`.
///
/// # Errors
///
/// A message naming the setting when `value` is anything else.
pub fn server_from(value: Option<&str>) -> Result<Option<String>, String> {
    let Some(raw) = value.map(str::trim).filter(|v| !v.is_empty()) else {
        return Ok(None);
    };
    let refused = || format!("EPR_AUDIT_SERVER_ADDRESS `{raw}` is not an http or https URL");
    let url = url::Url::parse(raw).map_err(|_| refused())?;
    let plain = url.username().is_empty() && url.password().is_none();
    if matches!(url.scheme(), "http" | "https") && url.host().is_some() && plain {
        Ok(Some(raw.to_string()))
    } else {
        Err(refused())
    }
}

/// Read and check `EPR_AUDIT_SERVER_ADDRESS` once, at start-up.
///
/// # Errors
///
/// As [`server_from`].
pub fn init_server() -> Result<(), String> {
    let server = server_from(crate::runtime::setting("EPR_AUDIT_SERVER_ADDRESS").as_deref())?;
    let _ = crate::runtime::Runtime::current().audit_server.set(server);
    Ok(())
}

/// Record that the current request is served under break-the-glass grant `grant_id`. Outside a
/// request (tests, jobs) this does nothing.
pub fn note_break_glass(grant_id: &str) {
    let _ = GLASS.try_with(|g| {
        if let Ok(mut slot) = g.lock() {
            *slot = Some(grant_id.to_string());
        }
    });
}

/// `event` flagged and tagged when the request is served under a grant.
fn with_glass(event: &Event) -> Event {
    let mut event = event.clone();
    let Some(grant) = GLASS
        .try_with(|g| g.lock().ok().and_then(|slot| slot.clone()))
        .ok()
        .flatten()
    else {
        return event;
    };
    event.break_glass = true;
    match event.detail.take() {
        None => event.detail = Some(serde_json::json!({ "break_glass_grant": grant })),
        Some(serde_json::Value::Object(mut m)) => {
            m.insert("break_glass_grant".into(), grant.into());
            event.detail = Some(serde_json::Value::Object(m));
        }
        other => event.detail = other,
    }
    event
}

/// `event`'s detail with the current request's [`ACTOR`] added under `"actor"`. An existing
/// `actor` key is overwritten: the trail records what the token said, not what a handler wrote.
fn with_actor(event: &Event) -> Event {
    let mut event = event.clone();
    let Ok(actor) = ACTOR.try_with(Clone::clone) else {
        return event;
    };
    let value = serde_json::json!({ "roles": actor.roles, "organisations": actor.organisations });
    match event.detail.take() {
        None => event.detail = Some(serde_json::json!({ "actor": value })),
        Some(serde_json::Value::Object(mut m)) => {
            m.insert("actor".into(), value);
            event.detail = Some(serde_json::Value::Object(m));
        }
        other => event.detail = other,
    }
    event
}

/// `event`'s detail with the current request's [`REQUEST_ID`] added under `"request_id"`. As with the
/// actor, an existing key is overwritten: the id comes from the middleware, not from a handler.
fn with_request_id(event: &Event) -> Event {
    let mut event = event.clone();
    let Ok(id) = REQUEST_ID.try_with(Clone::clone) else {
        return event;
    };
    if id.is_empty() {
        return event;
    }
    match event.detail.take() {
        None => event.detail = Some(serde_json::json!({ "request_id": id })),
        Some(serde_json::Value::Object(mut m)) => {
            m.insert("request_id".into(), id.into());
            event.detail = Some(serde_json::Value::Object(m));
        }
        other => event.detail = other,
    }
    event
}

/// `event` with the current request's [`Origin`]: the address in `network_address`, and the interaction
/// and this server's address (`EPR_AUDIT_SERVER_ADDRESS`) under `detail`, so the row itself holds them and
/// the digest covers them. As with the actor, these come from the middleware, not from a handler.
fn with_origin(event: &Event) -> Event {
    let server = crate::runtime::Runtime::current()
        .audit_server
        .get()
        .cloned()
        .flatten();
    with_origin_and_server(event, server)
}

/// [`with_origin`], given the server address.
fn with_origin_and_server(event: &Event, server: Option<String>) -> Event {
    let mut event = event.clone();
    let Ok(origin) = ORIGIN.try_with(Clone::clone) else {
        return event;
    };
    if origin.address.is_some() {
        event.network_address = origin.address;
    }
    let held = [
        ("interaction", origin.interaction.map(str::to_string)),
        ("server", server),
        ("permission_basis", origin.permission),
    ];
    for (name, value) in held {
        let Some(value) = value else { continue };
        match event.detail.take() {
            None => event.detail = Some(serde_json::json!({ name: value })),
            Some(serde_json::Value::Object(mut m)) => {
                m.insert(name.into(), value.into());
                event.detail = Some(serde_json::Value::Object(m));
            }
            other => event.detail = other,
        }
    }
    event
}

/// Append `event` to the chain, in its own transaction, and return the new row's id.
///
/// Given a transaction instead of a connection, the append joins it (as a savepoint): the audit
/// row and the write it records commit or roll back together, so a write that cannot be audited
/// does not happen. The advisory lock is then held until that outer transaction ends, so do the
/// append last.
///
/// Appends are serialised by a transaction-scoped advisory lock, so two
/// concurrent callers cannot both extend the same predecessor.
///
/// # Errors
///
/// When the database refuses. Callers must treat that as a failure of the whole
/// request: an access that cannot be audited does not happen.
pub async fn append(
    db: impl Into<Db<'_>>,
    chain: &Chain,
    event: &Event,
) -> Result<i64, AuditError> {
    // Inside the count: an audit row that cannot be written because no connection could be had is the
    // failure this metric exists to show.
    let result = match db.into().acquire().await {
        Ok(mut conn) => append_row(&mut *conn, chain, event).await,
        Err(e) => Err(err(e)),
    };
    if result.is_err() {
        crate::metrics::AUDIT_APPEND_FAILURES.inc();
    }
    result
}

/// Write one audit row in its own transaction. Takes the chain's advisory lock so two writers cannot fork the chain, reads
/// the previous digest (or the newest archive anchor when every partition has been archived), stamps the row from the
/// database clock, computes the digest over the previous digest, the time and the event, and inserts it. The event is
/// first given the request's actor, request id, origin and break-glass flag.
///
/// # Errors
///
/// [`AuditError`] for any database failure. The caller then refuses the request.
async fn append_row(
    db: impl Into<Db<'_>>,
    chain: &Chain,
    event: &Event,
) -> Result<i64, AuditError> {
    let mut conn = db.into().acquire().await.map_err(err)?;
    let db = &mut *conn;
    let event = &with_glass(&with_origin(&with_request_id(&with_actor(event))));
    let mut tx = sqlx::Connection::begin(&mut *db).await.map_err(err)?;
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(LOCK_KEY)
        .execute(&mut *tx)
        .await
        .map_err(err)?;
    let prev = sqlx::query("SELECT digest FROM audit_events ORDER BY id DESC LIMIT 1")
        .fetch_optional(&mut *tx)
        .await
        .map_err(err)?
        .map(|r| r.try_get::<String, _>("digest"))
        .transpose()
        .map_err(err)?;
    // With every partition archived the table is empty, and the chain continues from the newest anchor.
    let prev = match prev {
        Some(p) => Some(p),
        None => newest_anchor(&mut *tx).await?.map(|(_, digest)| digest),
    };
    let at: String = sqlx::query(AssertSqlSafe(format!(
        "SELECT to_char(clock_timestamp() AT TIME ZONE 'UTC', '{TS_FORMAT}') AS ts"
    )))
    .fetch_optional(&mut *tx)
    .await
    .map_err(err)?
    .ok_or_else(|| AuditError("no timestamp".into(), false))?
    .try_get("ts")
    .map_err(err)?;
    let digest = chain.digest(prev.as_deref(), &at, event);
    let row = sqlx::query(AssertSqlSafe(format!(
        "INSERT INTO audit_events
                   (recorded_at, action, outcome, agent, patient_ref, resource_ref, purpose_of_use,
                    break_glass, network_address, detail, prev_digest, digest)
                 VALUES (to_timestamp($1, '{TS_FORMAT}') AT TIME ZONE 'UTC' AT TIME ZONE 'UTC',
                         $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
                 RETURNING id"
    )))
    .bind(at)
    .bind(event.action.code())
    .bind(event.outcome)
    .bind(event.agent.clone())
    .bind(event.patient_ref.clone())
    .bind(event.resource_ref.clone())
    .bind(event.purpose_of_use.clone())
    .bind(event.break_glass)
    .bind(event.network_address.clone())
    .bind(event.detail.clone())
    .bind(prev)
    .bind(digest)
    .fetch_optional(&mut *tx)
    .await
    .map_err(err)?
    .ok_or_else(|| AuditError("insert returned no row".into(), false))?;
    let id: i64 = row.try_get("id").map_err(err)?;
    // What was written by somebody who may not see it is marked for whoever may (H-108), with the write or not at all.
    if event.outcome == 0
        && matches!(event.action, Action::Create | Action::Update)
        && crate::written_unseen::noted()
    {
        crate::written_unseen::record(&mut tx, event)
            .await
            .map_err(err)?;
    }
    tx.commit().await.map_err(err)?;
    Ok(id)
}

/// The id and digest of the newest archived row (the newest anchor), or `None` when nothing is archived.
async fn newest_anchor(db: impl Into<Db<'_>>) -> Result<Option<(i64, String)>, AuditError> {
    let mut conn = db.into().acquire().await.map_err(err)?;
    let db = &mut *conn;
    sqlx::query(
        "SELECT last_id, last_digest FROM audit_archive_anchors ORDER BY last_id DESC LIMIT 1",
    )
    .fetch_optional(&mut *db)
    .await
    .map_err(err)?
    .map(|r| {
        Ok((
            r.try_get::<i64, _>("last_id").map_err(err)?,
            r.try_get::<String, _>("last_digest").map_err(err)?,
        ))
    })
    .transpose()
}

/// The result of verifying the whole chain.
#[derive(Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Every row's digest is correct and links to its predecessor.
    Intact {
        /// How many rows were checked.
        rows: usize,
    },
    /// The first row where the chain breaks.
    Broken {
        /// The id of that row.
        id: i64,
        /// What is wrong with it.
        reason: String,
    },
    /// No row is wrong, but some could not be checked because this process does not hold the key
    /// (or does not know the scheme) that made their digest. This is a **key problem, not
    /// evidence of tampering**; every row that could be checked, and every link, was fine.
    Unchecked {
        /// Rows read.
        rows: usize,
        /// How many of them could not be checked.
        unchecked: usize,
        /// The first row that could not be checked.
        first_id: i64,
        /// Why, once per cause, sorted: e.g. `key k1 is not held`.
        causes: Vec<String>,
    },
}

/// One audit row about a patient, with only the fields a patient may be shown. `detail`,
/// `network_address` and the digests are left out on purpose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatientLogRow {
    /// The row id; newest rows have the largest.
    pub id: i64,
    /// When, as `YYYY-MM-DDTHH:MM:SS.ffffffZ` (UTC).
    pub at: String,
    /// The FHIR action code: `C`, `R`, `U`, `D` or `E`.
    pub action: String,
    /// 0 success, 4 and above a refusal or failure.
    pub outcome: i16,
    /// Who did it: the token `sub`. The caller decides how much of this to reveal.
    pub agent: String,
    /// What was accessed, as recorded (`Patient`, `Consent`, `PatientIdentity/Read`, …).
    pub resource: Option<String>,
    /// The declared purpose of use.
    pub purpose: Option<String>,
    /// Whether the access was a break-the-glass override.
    pub break_glass: bool,
    /// The caller's roles when the row was written. Empty for rows from before roles were
    /// recorded, and for rows written outside a request.
    pub roles: Vec<String>,
    /// The caller's organisations, as for `roles`.
    pub organisations: Vec<String>,
}

/// The string values of `actor[key]`, or none if it is absent or not a list of strings.
fn strings(actor: &serde_json::Value, key: &str) -> Vec<String> {
    actor
        .get(key)
        .and_then(serde_json::Value::as_array)
        .map_or_else(Vec::new, |a| {
            a.iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
}

/// Narrowing for [`patient_log`]. Every field narrows; none set is the whole log.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct PatientLogFilter {
    /// Older than this row id (the previous page's `next`).
    pub before: Option<i64>,
    /// Not before this instant, inclusive: `YYYY-MM-DD` or `YYYY-MM-DDTHH:MM:SSZ`.
    pub from: Option<String>,
    /// Before this instant, exclusive, same formats.
    pub to: Option<String>,
    /// Only rows made by this agent (`Some(true)`, the caller's own) or only by anyone else.
    pub by_caller: Option<bool>,
    /// Only refused attempts (`Some(true)`) or only the ones that succeeded.
    pub refused: Option<bool>,
    /// Only rows made for this purpose of use, by its code, exactly.
    pub purpose: Option<String>,
}

/// The newest audit rows naming `Patient/<patient_id>`, newest first, at most `limit`, narrowed
/// by `filter`. `caller` is the agent the `by_caller` filter compares against.
///
/// # Errors
///
/// [`SearchError::BadQuery`] when `from` or `to` is not a date or an instant; otherwise when the
/// rows cannot be read.
pub async fn patient_log(
    db: &PgPool,
    patient_id: &str,
    caller: &str,
    filter: &PatientLogFilter,
    limit: i64,
) -> Result<Vec<PatientLogRow>, SearchError> {
    for (name, v) in [("from", &filter.from), ("to", &filter.to)] {
        if let Some(v) = v
            && !valid_instant(db, v).await
        {
            return Err(SearchError::BadQuery(format!(
                "{name} must be YYYY-MM-DD or YYYY-MM-DDTHH:MM:SSZ"
            )));
        }
    }
    let rows = sqlx::query(AssertSqlSafe(format!(
                "SELECT id, to_char(recorded_at AT TIME ZONE 'UTC', '{TS_FORMAT}') AS ts,
                        action::text AS action, outcome, agent, resource_ref, purpose_of_use, break_glass,
                        detail->'actor' AS actor
                 FROM audit_events_all
                 WHERE lower(patient_ref) = lower($1) AND ($2::bigint IS NULL OR id < $2)
                   AND ($4::text IS NULL OR recorded_at >= $4::timestamptz)
                   AND ($5::text IS NULL OR recorded_at < $5::timestamptz)
                   AND ($6::bool IS NULL OR (agent = $7) = $6)
                   AND ($8::bool IS NULL OR (outcome <> 0) = $8)
                   AND ($9::text IS NULL OR purpose_of_use = $9)
                 ORDER BY id DESC LIMIT $3"
            )))
.bind(format!("Patient/{}", patient_id.to_lowercase()))
.bind(filter.before)
.bind(limit)
.bind(filter.from.clone())
.bind(filter.to.clone())
.bind(filter.by_caller)
.bind(caller.to_string())
.bind(filter.refused)
.bind(filter.purpose.clone())
.fetch_all(db)
        .await
        .map_err(|e| SearchError::Audit(err(e)))?;
    rows.iter()
        .map(|r| {
            let actor: Option<serde_json::Value> = r.try_get("actor").map_err(err)?;
            let actor = actor.unwrap_or(serde_json::Value::Null); // no actor recorded: no roles, no organisations
            Ok(PatientLogRow {
                id: r.try_get("id").map_err(err)?,
                at: r.try_get("ts").map_err(err)?,
                action: r.try_get("action").map_err(err)?,
                outcome: r.try_get("outcome").map_err(err)?,
                agent: r.try_get("agent").map_err(err)?,
                resource: r.try_get("resource_ref").map_err(err)?,
                purpose: r.try_get("purpose_of_use").map_err(err)?,
                break_glass: r.try_get("break_glass").map_err(err)?,
                roles: strings(&actor, "roles"),
                organisations: strings(&actor, "organisations"),
            })
        })
        .collect::<Result<Vec<_>, AuditError>>()
        .map_err(SearchError::Audit)
}

/// Criteria for [`search`]. Every field narrows; none set returns the newest rows.
#[derive(Debug, Default, Clone, PartialEq, Eq, serde::Deserialize)]
pub struct AuditQuery {
    /// Who did it: the token `sub`, exactly.
    pub agent: Option<String>,
    /// The patient: a bare id, matched case-insensitively against `Patient/<id>`.
    pub patient: Option<String>,
    /// `C`, `R`, `U`, `D` or `E`.
    pub action: Option<String>,
    /// 0, 4, 8 or 12.
    pub outcome: Option<i16>,
    /// A purpose-of-use code, exactly.
    pub purpose: Option<String>,
    /// Only break-the-glass rows (`true`) or only the others (`false`).
    pub break_glass: Option<bool>,
    /// Not before this instant: `YYYY-MM-DD` or `YYYY-MM-DDTHH:MM:SSZ`, inclusive.
    pub from: Option<String>,
    /// Before this instant, same formats, exclusive.
    pub to: Option<String>,
    /// After this instant, exclusive. A bare date means after the end of that day.
    pub after: Option<String>,
    /// Up to and including this instant. A bare date means up to the end of that day.
    pub through: Option<String>,
    /// Rows older than this id (the previous page's `next`).
    pub before: Option<i64>,
}

impl AuditQuery {
    /// Criteria from raw `key=value` pairs, for a caller that cannot use a typed query (a struct
    /// with `#[serde(flatten)]` cannot read numbers or booleans from a query string). Unknown keys
    /// are ignored; a value that does not parse is an error naming the key.
    ///
    /// # Errors
    ///
    /// A message naming the key whose value is not a number or a boolean as required.
    pub fn from_pairs(pairs: &[(String, String)]) -> Result<AuditQuery, String> {
        let mut q = AuditQuery::default();
        for (key, value) in pairs {
            let text = || Some(value.clone());
            match key.as_str() {
                "agent" => q.agent = text(),
                "patient" => q.patient = text(),
                "action" => q.action = text(),
                "purpose" => q.purpose = text(),
                "from" => q.from = text(),
                "to" => q.to = text(),
                "after" => q.after = text(),
                "through" => q.through = text(),
                "outcome" if !value.is_empty() => {
                    q.outcome = Some(value.parse().map_err(|_| "outcome must be 0, 4, 8 or 12")?);
                }
                "break_glass" if !value.is_empty() => {
                    q.break_glass = Some(
                        value
                            .parse()
                            .map_err(|_| "break_glass must be true or false")?,
                    );
                }
                "before" if !value.is_empty() => {
                    q.before = Some(value.parse().map_err(|_| "before must be a row id")?);
                }
                _ => {}
            }
        }
        Ok(q)
    }

    /// The same query with blank text criteria removed, so `?agent=` (an empty form field) means
    /// "no criterion" rather than "no row".
    #[must_use]
    pub fn normalized(&self) -> AuditQuery {
        let keep = |v: &Option<String>| v.clone().filter(|s| !s.trim().is_empty());
        AuditQuery {
            agent: keep(&self.agent),
            patient: keep(&self.patient),
            action: keep(&self.action),
            outcome: self.outcome,
            purpose: keep(&self.purpose),
            break_glass: self.break_glass,
            from: keep(&self.from),
            to: keep(&self.to),
            after: keep(&self.after),
            through: keep(&self.through),
            before: self.before,
        }
    }

    /// The names of the criteria that were set, for the audit row of the search itself (the values
    /// are identifiers and stay out of it).
    #[must_use]
    pub fn used(&self) -> Vec<&'static str> {
        [
            ("agent", self.agent.is_some()),
            ("patient", self.patient.is_some()),
            ("action", self.action.is_some()),
            ("outcome", self.outcome.is_some()),
            ("purpose", self.purpose.is_some()),
            ("break_glass", self.break_glass.is_some()),
            ("from", self.from.is_some()),
            ("to", self.to.is_some()),
            ("after", self.after.is_some()),
            ("through", self.through.is_some()),
            ("before", self.before.is_some()),
        ]
        .into_iter()
        .filter_map(|(k, set)| set.then_some(k))
        .collect()
    }
}

/// One audit row as an auditor sees it. The digests are left out: use the verify endpoint.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct AuditRow {
    /// Row id.
    pub id: i64,
    /// When, UTC with microseconds.
    pub at: String,
    /// `C`, `R`, `U`, `D` or `E`.
    pub action: String,
    /// 0, 4, 8 or 12.
    pub outcome: i16,
    /// The token `sub`.
    pub agent: String,
    /// `Patient/<id>` when the access named one.
    pub patient: Option<String>,
    /// What was accessed.
    pub resource: Option<String>,
    /// The declared purpose of use.
    pub purpose: Option<String>,
    /// Whether break-the-glass was used.
    pub break_glass: bool,
    /// Caller's address, when recorded.
    pub network_address: Option<String>,
    /// Structured detail; never holds demographics or consent content by rule.
    pub detail: Option<serde_json::Value>,
    /// This row's digest, and the previous row's. Only an export carries them, so an auditor can
    /// re-verify the chain elsewhere; a search leaves them out.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub digest: Option<String>,
    /// The previous row's digest (`None` for the first row, and for a search).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prev_digest: Option<String>,
}

/// Whether `v` is `YYYY-MM-DD` or `YYYY-MM-DDTHH:MM:SSZ` and a real time to the database.
async fn valid_instant(db: &PgPool, v: &str) -> bool {
    let shaped = v.get(..10).is_some_and(|head| {
        head.bytes().enumerate().all(|(i, b)| {
            if i == 4 || i == 7 {
                b == b'-'
            } else {
                b.is_ascii_digit()
            }
        })
    }) && (v.len() == 10 || (v.as_bytes().get(10) == Some(&b'T') && v.ends_with('Z')));
    shaped
        && sqlx::query("SELECT $1::timestamptz AS t")
            .bind(v.to_string())
            .fetch_optional(db)
            .await
            .is_ok()
}

/// Why a search failed.
#[derive(Debug)]
pub enum SearchError {
    /// The criteria were not understood; the message says which.
    BadQuery(String),
    /// The rows could not be read.
    Audit(AuditError),
}

/// The interval to add to a bound so that day-precision and instant-precision both mean what a
/// reader expects: a bare `YYYY-MM-DD` covers the whole day, an instant is exact.
fn end_offset(value: Option<&str>, day: &str, instant: &str) -> String {
    match value {
        Some(v) if v.len() == 10 => day.to_string(),
        _ => instant.to_string(),
    }
}

/// The most rows [`search`] returns.
pub const SEARCH_LIMIT: i64 = 50;

/// Newest-first rows matching `q`, at most [`SEARCH_LIMIT`] + 1 (the extra row tells the caller
/// there is another page).
///
/// # Errors
///
/// [`SearchError::BadQuery`] for an unknown action, outcome or date; [`SearchError::Audit`] when
/// the rows cannot be read.
pub async fn search(db: &PgPool, q: &AuditQuery) -> Result<Vec<AuditRow>, SearchError> {
    search_with(db, q, SEARCH_LIMIT + 1, false).await
}

/// The most rows an export returns (one more is read to know there is another page).
pub const EXPORT_LIMIT: i64 = 10_000;

/// The rows an export reads: one more than it returns, which is how the caller is told that there are more. Without it a
/// cut-short export would look complete.
const EXPORT_READ: i64 = EXPORT_LIMIT + 1;

/// [`search`] for an export: up to [`EXPORT_LIMIT`] + 1 rows, with the digests.
///
/// # Errors
///
/// As [`search`].
pub async fn export(db: &PgPool, q: &AuditQuery) -> Result<Vec<AuditRow>, SearchError> {
    search_with(db, q, EXPORT_READ, true).await
}

/// Whether the criteria can be searched with: an unknown `action` or `outcome`, or a time that is none, is refused. The
/// search checks before it reads, and an export job when it is asked for, so that it is not queued only to fail (AD-59).
///
/// # Errors
///
/// [`SearchError::BadQuery`] naming the criterion.
pub async fn check_criteria(db: &PgPool, q: &AuditQuery) -> Result<(), SearchError> {
    if let Some(a) = &q.action
        && !matches!(a.as_str(), "C" | "R" | "U" | "D" | "E")
    {
        return Err(SearchError::BadQuery(
            "action must be one of C, R, U, D, E".into(),
        ));
    }
    if let Some(o) = q.outcome
        && !matches!(o, 0 | 4 | 8 | 12)
    {
        return Err(SearchError::BadQuery(
            "outcome must be 0, 4, 8 or 12".into(),
        ));
    }
    for (name, v) in [
        ("from", &q.from),
        ("to", &q.to),
        ("after", &q.after),
        ("through", &q.through),
    ] {
        if let Some(v) = v
            && !valid_instant(db, v).await
        {
            return Err(SearchError::BadQuery(format!(
                "{name} must be YYYY-MM-DD or YYYY-MM-DDTHH:MM:SSZ"
            )));
        }
    }
    Ok(())
}

/// The search behind [`search`] and [`export`]: validate the criteria (an unknown `action` or `outcome` is a
/// [`SearchError::BadQuery`]), then read at most `limit` rows newest first. `digests` adds each row's digest and previous
/// digest, which an export needs and a search leaves out.
async fn search_with(
    db: &PgPool,
    q: &AuditQuery,
    limit: i64,
    digests: bool,
) -> Result<Vec<AuditRow>, SearchError> {
    let q = &q.normalized();
    check_criteria(db, q).await?;
    let rows = sqlx::query(AssertSqlSafe(format!(
        "SELECT id, to_char(recorded_at AT TIME ZONE 'UTC', '{TS_FORMAT}') AS ts,
                        action::text AS action, outcome, agent, patient_ref, resource_ref,
                        purpose_of_use, break_glass, network_address, detail,
                        digest, prev_digest
                 FROM audit_events_all
                 WHERE ($1::text IS NULL OR agent = $1)
                   AND ($2::text IS NULL OR lower(patient_ref) = 'patient/' || lower($2))
                   AND ($3::text IS NULL OR action::text = $3)
                   AND ($4::smallint IS NULL OR outcome = $4)
                   AND ($5::text IS NULL OR purpose_of_use = $5)
                   AND ($6::boolean IS NULL OR break_glass = $6)
                   AND ($7::text IS NULL OR recorded_at >= $7::timestamptz)
                   AND ($8::text IS NULL OR recorded_at < $8::timestamptz)
                   AND ($9::bigint IS NULL OR id < $9)
                   AND ($10::text IS NULL OR recorded_at >= $10::timestamptz + $11::interval)
                   AND ($12::text IS NULL OR recorded_at < $12::timestamptz + $13::interval)
                 ORDER BY id DESC LIMIT $14"
    )))
    .bind(q.agent.clone())
    .bind(q.patient.clone())
    .bind(q.action.clone())
    .bind(q.outcome)
    .bind(q.purpose.clone())
    .bind(q.break_glass)
    .bind(q.from.clone())
    .bind(q.to.clone())
    .bind(q.before)
    // gt: after the end of a bare day, or after an instant (the microsecond is the column's resolution,
    // so "after 12:00:00" starts at 12:00:00.000001).
    .bind(q.after.clone())
    .bind(end_offset(q.after.as_deref(), "1 day", "1 microsecond"))
    // le: before the start of the next day, or before an instant plus one microsecond.
    .bind(q.through.clone())
    .bind(end_offset(q.through.as_deref(), "1 day", "1 microsecond"))
    .bind(limit)
    .fetch_all(db)
    .await
    .map_err(|e| SearchError::Audit(err(e)))?;
    rows.iter()
        .map(|r| {
            let e = |x| SearchError::Audit(err(x));
            Ok(AuditRow {
                id: r.try_get("id").map_err(e)?,
                at: r.try_get("ts").map_err(e)?,
                action: r.try_get("action").map_err(e)?,
                outcome: r.try_get("outcome").map_err(e)?,
                agent: r.try_get("agent").map_err(e)?,
                patient: r.try_get("patient_ref").map_err(e)?,
                resource: r.try_get("resource_ref").map_err(e)?,
                purpose: r.try_get("purpose_of_use").map_err(e)?,
                break_glass: r.try_get("break_glass").map_err(e)?,
                network_address: r.try_get("network_address").map_err(e)?,
                detail: r.try_get("detail").map_err(e)?,
                digest: if digests {
                    Some(r.try_get("digest").map_err(e)?)
                } else {
                    None
                },
                prev_digest: if digests {
                    r.try_get("prev_digest").map_err(e)?
                } else {
                    None
                },
            })
        })
        .collect()
}

/// A row's id and digest: the chain's head at some moment. Published somewhere the database's
/// owner cannot write, it is what lets a later check notice that the newest rows were removed.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Head {
    /// The row's id.
    pub id: i64,
    /// The row's stored digest.
    pub digest: String,
}

/// Rows read per query by [`verify`], so memory does not grow with the table.
pub const VERIFY_BATCH: i64 = 1000;

/// Recompute every digest in id order.
///
/// The table is read in batches of [`VERIFY_BATCH`] by keyset, so a long chain is not held in
/// memory. A chain can only show that no row was edited or removed *before the last row*: the
/// removal of the newest rows leaves a shorter, still-consistent chain. Detecting that needs the
/// latest digest recorded somewhere an attacker with database access cannot write.
///
/// # Errors
///
/// When the rows cannot be read.
pub async fn verify(db: &PgPool, chain: &Chain) -> Result<Verdict, AuditError> {
    verify_in_batches(db, chain, VERIFY_BATCH).await
}

/// [`verify`] with a chosen batch size (the tests use a small one to cross batch boundaries).
///
/// # Errors
///
/// When the rows cannot be read.
pub async fn verify_in_batches(
    db: &PgPool,
    chain: &Chain,
    batch: i64,
) -> Result<Verdict, AuditError> {
    Ok(verify_against(db, chain, batch, None).await?.0)
}

/// [`verify_in_batches`] that also returns the chain's head and, given a `checkpoint` published
/// earlier, checks that the row it names still exists with the same digest. A missing row means
/// newer rows were removed (or the checkpoint is from another database); a different digest means
/// the row was rewritten. Both are [`Verdict::Broken`] at the checkpoint's id.
///
/// The head is the newest row *checked*, so it never includes the row a caller appends to record
/// the verification itself.
///
/// # Errors
///
/// When the rows cannot be read.
pub async fn verify_against(
    db: &PgPool,
    chain: &Chain,
    batch: i64,
    checkpoint: Option<&Head>,
) -> Result<(Verdict, Option<Head>), AuditError> {
    for _ in 0..VERIFY_TRIES {
        let before = newest_anchor(db).await?;
        let found = verify_live(db, chain, batch, checkpoint).await?;
        let after = newest_anchor(db).await?;
        if stands(&found.0, before.as_ref(), after.as_ref()) {
            return Ok(found);
        }
    }
    verify_live(db, chain, batch, checkpoint).await
}

/// Whether what one pass found can be told, by the newest anchor before it and after it. A partition archived while the check
/// ran takes rows away between two reads, which looks like a removal, so a break found then is looked for again. One
/// transaction for the whole check would hold the archive step, and every write behind it, for as long.
fn stands(found: &Verdict, before: Option<&(i64, String)>, after: Option<&(i64, String)>) -> bool {
    !matches!(found, Verdict::Broken { .. }) || before == after
}

/// How often [`verify_against`] starts again because rows were archived while it ran.
const VERIFY_TRIES: usize = 3;

/// What an earlier checkpoint says when its row is not there.
fn checkpoint_missing(c: &Head) -> Verdict {
    Verdict::Broken {
        id: c.id,
        reason: format!(
            "the checkpoint row {} is missing: newer rows were removed, or the checkpoint is from another database",
            c.id
        ),
    }
}

/// The stored digest of an archived row, or `None` when no archived partition holds it (AD-19).
///
/// # Errors
///
/// When the anchors or the archive cannot be read.
async fn archived_digest(db: &PgPool, id: i64) -> Result<Option<String>, AuditError> {
    let partition: Option<String> = sqlx::query_scalar(
        "SELECT partition FROM audit_archive_anchors WHERE first_id <= $1 AND last_id >= $1 LIMIT 1",
    )
    .bind(id)
    .fetch_optional(db)
    .await
    .map_err(err)?;
    let Some(partition) = partition.filter(|p| plain_name(p)) else {
        return Ok(None);
    };
    // An archived table that is gone holds no row; it is not a failure to read.
    let there: Option<bool> = sqlx::query_scalar("SELECT to_regclass($1) IS NOT NULL")
        .bind(format!("audit_archive.{partition}"))
        .fetch_optional(db)
        .await
        .map_err(err)?;
    if there != Some(true) {
        return Ok(None);
    }
    sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT digest FROM audit_archive.{partition} WHERE id = $1"
    )))
    .bind(id)
    .fetch_optional(db)
    .await
    .map_err(err)
}

/// One pass of [`verify_against`].
///
/// # Errors
///
/// When the rows cannot be read.
async fn verify_live(
    db: &PgPool,
    chain: &Chain,
    batch: i64,
    checkpoint: Option<&Head>,
) -> Result<(Verdict, Option<Head>), AuditError> {
    let missing = checkpoint_missing;
    let mut checkpoint = checkpoint;
    let mut head: Option<Head> = None;
    let mut unchecked: usize = 0;
    let mut first_unchecked: Option<i64> = None;
    let mut causes = std::collections::BTreeSet::new();
    // Rows moved to the archive are not re-read: the check starts at the newest anchor.
    let (mut last_id, mut previous) = match newest_anchor(db).await? {
        Some((id, digest)) => (id, Some(digest)),
        None => (0, None),
    };
    // A checkpoint that was archived since is looked up there. `verify_archive` checks the rest of the archive.
    if let Some(c) = checkpoint
        && previous.is_some()
        && c.id <= last_id
    {
        match archived_digest(db, c.id).await? {
            Some(digest) if digest == c.digest => checkpoint = None,
            Some(_) => {
                return Ok((
                    Verdict::Broken {
                        id: c.id,
                        reason: "does not match the published checkpoint".into(),
                    },
                    None,
                ));
            }
            None => return Ok((missing(c), None)),
        }
    }
    let mut checked: usize = 0;
    loop {
        let rows = sqlx::query(AssertSqlSafe(format!(
                    "SELECT id, to_char(recorded_at AT TIME ZONE 'UTC', '{TS_FORMAT}') AS ts, action::text AS action,
                            outcome, agent, patient_ref, resource_ref, purpose_of_use, break_glass,
                            network_address, detail, prev_digest, digest
                     FROM audit_events WHERE id > $1 ORDER BY id LIMIT $2"
                )))
.bind(last_id)
.bind(batch)
.fetch_all(db)
            .await
            .map_err(err)?;
        if rows.is_empty() {
            if let Some(c) = checkpoint
                && head.as_ref().is_none_or(|h| h.id < c.id)
            {
                return Ok((missing(c), head));
            }
            let verdict = match first_unchecked {
                None => Verdict::Intact { rows: checked },
                Some(first_id) => Verdict::Unchecked {
                    rows: checked,
                    unchecked,
                    first_id,
                    causes: causes.into_iter().collect(),
                },
            };
            return Ok((verdict, head));
        }
        for r in &rows {
            bump(&mut checked)?;
            let id: i64 = r.try_get("id").map_err(err)?;
            last_id = id;
            if let Some(c) = checkpoint
                && id > c.id
                && head.as_ref().is_none_or(|h| h.id < c.id)
            {
                return Ok((missing(c), head));
            }
            let stored_prev: Option<String> = r.try_get("prev_digest").map_err(err)?;
            let digest: String = r.try_get("digest").map_err(err)?;
            if stored_prev != previous {
                return Ok((
                    Verdict::Broken {
                        id,
                        reason: "does not link to the previous row".into(),
                    },
                    head,
                ));
            }
            let event = event_from_row(r)?;
            let ts: String = r.try_get("ts").map_err(err)?;
            match chain.check(&digest, previous.as_deref(), &ts, &event) {
                RowCheck::Valid => {}
                RowCheck::Mismatch => {
                    return Ok((
                        Verdict::Broken {
                            id,
                            reason: format!("digest of row {checked} does not match its content"),
                        },
                        head,
                    ));
                }
                // The link to the previous row was already checked from the stored digests, so
                // the scan goes on: a break further down is still found.
                RowCheck::KeyNotHeld(key) => {
                    bump(&mut unchecked)?;
                    first_unchecked.get_or_insert(id);
                    causes.insert(format!("key {key} is not held"));
                }
                RowCheck::SchemeUnknown(scheme) => {
                    bump(&mut unchecked)?;
                    first_unchecked.get_or_insert(id);
                    causes.insert(format!("scheme {scheme} is not understood by this build"));
                }
            }
            if let Some(c) = checkpoint
                && c.id == id
                && c.digest != digest
            {
                return Ok((
                    Verdict::Broken {
                        id,
                        reason: "does not match the published checkpoint".into(),
                    },
                    head,
                ));
            }
            head = Some(Head {
                id,
                digest: digest.clone(),
            });
            previous = Some(digest);
        }
    }
}

/// The action a stored letter names.
fn action_of(letter: &str) -> Action {
    match letter {
        "C" => Action::Create,
        "R" => Action::Read,
        "U" => Action::Update,
        "D" => Action::Delete,
        _ => Action::Execute,
    }
}

/// Whether an archived partition's name may stand in SQL: lower-case letters, digits and underscores, and something.
fn plain_name(partition: &str) -> bool {
    !partition.is_empty()
        && partition
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// The event a stored row records, for recomputing its digest.
fn event_from_row(r: &PgRow) -> Result<Event, AuditError> {
    Ok(Event {
        action: action_of(r.try_get::<String, _>("action").map_err(err)?.as_str()),
        outcome: r.try_get("outcome").map_err(err)?,
        agent: r.try_get("agent").map_err(err)?,
        patient_ref: r.try_get("patient_ref").map_err(err)?,
        resource_ref: r.try_get("resource_ref").map_err(err)?,
        purpose_of_use: r.try_get("purpose_of_use").map_err(err)?,
        break_glass: r.try_get("break_glass").map_err(err)?,
        network_address: r.try_get("network_address").map_err(err)?,
        detail: r.try_get("detail").map_err(err)?,
    })
}

/// Check every archived partition against its anchor (OS-13): the anchors link head to tail, and each
/// archived table still has the anchor's row count, first and last id and last digest, with its own
/// chain recomputed from the anchor's `first_prev_digest`. [`verify_against`] starts at the newest anchor
/// and does not re-read the archive; this is the check that does. [`Verdict::Broken`] carries the anchor's
/// first id when a table is missing or does not match its anchor.
///
/// # Errors
///
/// When the anchors or the archive cannot be read.
pub async fn verify_archive(db: &PgPool, chain: &Chain, batch: i64) -> Result<Verdict, AuditError> {
    let anchors = sqlx::query(
        "SELECT partition, first_id, last_id, row_count, first_prev_digest, last_digest
             FROM audit_archive_anchors ORDER BY first_id",
    )
    .fetch_all(db)
    .await
    .map_err(err)?;
    let mut checked: usize = 0;
    let mut unchecked: usize = 0;
    let mut first_unchecked: Option<i64> = None;
    let mut causes = std::collections::BTreeSet::new();
    let mut linked_to: Option<String> = None;
    for a in &anchors {
        let partition: String = a.try_get("partition").map_err(err)?;
        let first_id: i64 = a.try_get("first_id").map_err(err)?;
        let last_id: i64 = a.try_get("last_id").map_err(err)?;
        let row_count: i64 = a.try_get("row_count").map_err(err)?;
        let first_prev: Option<String> = a.try_get("first_prev_digest").map_err(err)?;
        let last_digest: String = a.try_get("last_digest").map_err(err)?;
        let broken = |reason: String| Verdict::Broken {
            id: first_id,
            reason: format!("archived partition {partition}: {reason}"),
        };
        if first_prev != linked_to {
            return Ok(broken("does not link to the previous anchor".into()));
        }
        // The name came from our own anchors, but it is still a name in SQL: refuse anything else.
        if !plain_name(&partition) {
            return Ok(broken(
                "the anchor's partition name is not a plain name".into(),
            ));
        }
        // An id before the first possible one is not an id (RCA-DECL-5): the anchor is broken, not repaired.
        let Some(mut after) = first_id.checked_sub(1) else {
            return Ok(broken("the anchor's first id is not valid".into()));
        };
        let mut previous = first_prev.clone();
        let mut count: i64 = 0;
        let mut newest: Option<(i64, String)> = None;
        loop {
            let rows = sqlx::query(AssertSqlSafe(format!(
                        "SELECT id, to_char(recorded_at AT TIME ZONE 'UTC', '{TS_FORMAT}') AS ts,
                                action::text AS action, outcome, agent, patient_ref, resource_ref,
                                purpose_of_use, break_glass, network_address, detail, prev_digest, digest
                         FROM audit_archive.{partition} WHERE id > $1 ORDER BY id LIMIT $2"
                    )))
.bind(after)
.bind(batch)
.fetch_all(db)
                .await;
            let Ok(rows) = rows else {
                return Ok(broken("the table is missing or cannot be read".into()));
            };
            if rows.is_empty() {
                break;
            }
            for r in &rows {
                count = count
                    .checked_add(1)
                    .ok_or_else(|| err("audit verification: archived row count overflows"))?;
                let id: i64 = r.try_get("id").map_err(err)?;
                after = id;
                let stored_prev: Option<String> = r.try_get("prev_digest").map_err(err)?;
                let digest: String = r.try_get("digest").map_err(err)?;
                if stored_prev != previous {
                    return Ok(Verdict::Broken {
                        id,
                        reason: format!(
                            "archived partition {partition}: does not link to the previous row"
                        ),
                    });
                }
                let ts: String = r.try_get("ts").map_err(err)?;
                match chain.check(&digest, previous.as_deref(), &ts, &event_from_row(r)?) {
                    RowCheck::Valid => {}
                    RowCheck::Mismatch => {
                        return Ok(Verdict::Broken {
                            id,
                            reason: format!(
                                "archived partition {partition}: digest does not match its content"
                            ),
                        });
                    }
                    RowCheck::KeyNotHeld(key) => {
                        bump(&mut unchecked)?;
                        first_unchecked.get_or_insert(id);
                        causes.insert(format!("key {key} is not held"));
                    }
                    RowCheck::SchemeUnknown(scheme) => {
                        bump(&mut unchecked)?;
                        first_unchecked.get_or_insert(id);
                        causes.insert(format!("scheme {scheme} is not understood by this build"));
                    }
                }
                previous = Some(digest.clone());
                newest = Some((id, digest));
            }
        }
        if count != row_count {
            return Ok(broken(format!(
                "holds {count} rows, the anchor says {row_count}"
            )));
        }
        match newest {
            Some((id, digest)) if id == last_id && digest == last_digest => {}
            _ => {
                return Ok(broken(
                    "its last row is not the one the anchor recorded".into(),
                ));
            }
        }
        checked = usize::try_from(count)
            .ok()
            .and_then(|c| checked.checked_add(c))
            .ok_or_else(|| err("audit verification: checked row count overflows"))?;
        linked_to = Some(last_digest);
    }
    Ok(match first_unchecked {
        None => Verdict::Intact { rows: checked },
        Some(first_id) => Verdict::Unchecked {
            rows: checked,
            unchecked,
            first_id,
            causes: causes.into_iter().collect(),
        },
    })
}

#[cfg(test)]
mod tests {
    /// 32 bytes of hex that are not a pattern, built here so no key-shaped text is in the source.
    fn test_key(of: &str) -> String {
        hex(&Sha256::digest(of.as_bytes()))
    }

    /// RV-73: after a change of key, the rows the old key wrote still verify, and new ones carry the new id.
    #[tokio::test]
    async fn a_changed_key_takes_its_own_id_so_that_older_rows_still_verify() {
        use crate::runtime::{Runtime, Settings};
        let (old, new) = (test_key("old"), test_key("new"));
        let retired = format!("k1:{old}");
        let event = Event::new(Action::Read, "user-1");
        let at = "2027-01-01T00:00:00.000000Z";
        let under = async |pairs: &[(&str, &str)], check: &dyn Fn(&Chain) -> Option<String>| {
            let runtime = std::sync::Arc::new(Runtime::with_settings(Settings::from_pairs(pairs)));
            Runtime::scope(runtime, async { check(&chain()) }).await
        };
        let written = under(&[("EPR_INTEGRITY_MAC_KEY", &old)], &|c| {
            Some(c.digest(None, at, &event))
        })
        .await
        .unwrap();
        let next = under(
            &[
                ("EPR_INTEGRITY_MAC_KEY", &new),
                ("EPR_INTEGRITY_MAC_KEY_ID", "k2"),
                ("EPR_INTEGRITY_MAC_KEYS_RETIRED", &retired),
            ],
            &|c| {
                assert!(c.matches(&written, None, at, &event), "an older row");
                Some(c.digest(None, at, &event))
            },
        )
        .await
        .unwrap();
        assert!(next.contains(".k2:"), "{next}");
    }

    /// RV-73: a key that reuses the id of a retired one is said, not left for the chain check to call tampering.
    #[test]
    fn a_new_key_under_a_retired_keys_id_is_a_problem_that_is_named() {
        let (old, new) = (test_key("old"), test_key("new"));
        let retired = format!("k1:{old}");
        let problem =
            |id: Option<&str>, retired: &str| key_id_problem(Some(&new), id, Some(retired));
        assert!(
            problem(None, &retired)
                .unwrap()
                .contains("EPR_INTEGRITY_MAC_KEY_ID")
        );
        assert!(problem(Some("k1"), &retired).is_some());
        assert!(problem(Some("k.2"), &retired).unwrap().contains("must not"));
        assert_eq!(problem(Some("k2"), &retired), None);
        assert_eq!(problem(None, &format!("k1:{new}")), None, "the same key");
        assert_eq!(
            key_id_problem(None, None, Some(&retired)),
            None,
            "no key is set"
        );
    }

    #[test]
    fn a_break_is_looked_for_again_only_when_rows_were_archived_meanwhile() {
        let broken = Verdict::Broken {
            id: 7,
            reason: "a row is missing".into(),
        };
        let intact = Verdict::Intact { rows: 3 };
        let (old, new) = ((4, "a".to_string()), (9, "b".to_string()));
        assert!(stands(&broken, None, None));
        assert!(stands(&broken, Some(&old), Some(&old)));
        assert!(!stands(&broken, None, Some(&new)));
        assert!(!stands(&broken, Some(&old), Some(&new)));
        assert!(stands(&intact, Some(&old), Some(&old)));
        assert!(stands(&intact, Some(&old), Some(&new)));
    }

    #[test]
    fn a_row_count_that_no_longer_fits_is_an_error_not_a_held_value() {
        let mut n = 0_usize;
        bump(&mut n).unwrap();
        assert_eq!(n, 1);
        let mut full = usize::MAX;
        assert_eq!(
            bump(&mut full).unwrap_err().0,
            "audit verification: row count overflows"
        );
        assert_eq!(
            full,
            usize::MAX,
            "the count is not changed by a failed update"
        );
    }

    use super::*;

    const KEY: &str = "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08";

    fn keyed() -> Chain {
        Chain::new(KeySet::load(&KeyConfig::new("t", "T"), Some(KEY), None))
    }

    fn ev() -> Event {
        let mut e = Event::new(Action::Read, "user-1");
        e.patient_ref = Some("Patient/1".into());
        e
    }

    #[test]
    fn digest_is_deterministic_and_covers_every_input() {
        let c = Chain::unkeyed();
        let base = c.digest(None, "2026-01-01T00:00:00.000000Z", &ev());
        assert_eq!(base, c.digest(None, "2026-01-01T00:00:00.000000Z", &ev()));
        assert_ne!(
            base,
            c.digest(Some("x"), "2026-01-01T00:00:00.000000Z", &ev())
        );
        assert_ne!(base, c.digest(None, "2026-01-01T00:00:00.000001Z", &ev()));
        let mut e = ev();
        e.agent = "user-2".into();
        assert_ne!(base, c.digest(None, "2026-01-01T00:00:00.000000Z", &e));
        let mut e = ev();
        e.break_glass = true;
        assert_ne!(base, c.digest(None, "2026-01-01T00:00:00.000000Z", &e));
        let mut e = ev();
        e.detail = Some(serde_json::json!({"k": 1_i32}));
        assert_ne!(base, c.digest(None, "2026-01-01T00:00:00.000000Z", &e));
    }

    #[test]
    fn fields_cannot_bleed_into_each_other() {
        let c = Chain::unkeyed();
        let mut a = Event::new(Action::Read, "ab");
        a.patient_ref = Some("c".into());
        let mut b = Event::new(Action::Read, "a");
        b.patient_ref = Some("bc".into());
        assert_ne!(c.digest(None, "t", &a), c.digest(None, "t", &b));
    }

    #[test]
    fn a_fingerprint_is_stable_per_key_and_domain_and_hides_the_value() {
        // IH-3: the same value gives the same fingerprint, a different domain or key a different one, and the
        // value does not appear in it.
        let (keyed, unkeyed) = (keyed(), Chain::unkeyed());
        let v = "20261117093000-9434765919";
        let a = keyed.fingerprint("feed-control-id", v);
        assert_eq!(a, keyed.fingerprint("feed-control-id", v));
        assert!(a.starts_with("d1.k1:"), "{a}");
        assert!(!a.contains("9434765919"));
        assert_ne!(a, keyed.fingerprint("another-domain", v));
        assert_ne!(
            a,
            keyed.fingerprint("feed-control-id", "20261117093000-9434765910")
        );
        let u = unkeyed.fingerprint("feed-control-id", v);
        assert!(u.starts_with("sha256:"), "{u}");
        assert_ne!(u, a);
        assert_ne!(u, unkeyed.fingerprint("another-domain", v));
        assert!(!u.contains("9434765919"));
    }

    #[test]
    fn keyed_digest_is_a_mac_and_verifies() {
        let c = keyed();
        assert!(c.keyed());
        let d = c.digest(None, "t", &ev());
        assert!(d.starts_with("d1.k1:"), "{d}");
        assert!(c.matches(&d, None, "t", &ev()));
        let mut other = ev();
        other.agent = "someone-else".into();
        assert!(!c.matches(&d, None, "t", &other));
    }

    #[test]
    fn an_unkeyed_digest_does_not_pass_as_keyed() {
        let unkeyed = Chain::unkeyed().digest(None, "t", &ev());
        assert!(!keyed().matches(&unkeyed, None, "t", &ev()));
    }

    #[test]
    fn a_key_that_is_too_short_leaves_the_chain_unkeyed() {
        let c = Chain::new(KeySet::load(&KeyConfig::new("t", "T"), Some("abcd"), None));
        assert!(!c.keyed());
    }

    #[test]
    fn the_key_variables_are_the_documented_ones() {
        assert_eq!(KEY_CONFIG.key_env(), "EPR_INTEGRITY_MAC_KEY");
        assert_eq!(KEY_CONFIG.key_file_env(), "EPR_INTEGRITY_MAC_KEY_FILE");
    }

    fn actor() -> Actor {
        Actor {
            roles: vec!["clinician".into()],
            organisations: vec!["riverside".into()],
        }
    }

    #[test]
    fn the_request_id_is_added_to_the_detail_and_overwrites_a_handlers_claim() {
        let mut e = Event::new(Action::Read, "a".to_string());
        e.detail = Some(serde_json::json!({"n": 1_i32, "request_id": "forged"}));
        let out = REQUEST_ID.sync_scope("req-1".to_string(), || with_request_id(&e));
        let d = out.detail.unwrap();
        assert_eq!(d["request_id"], "req-1");
        assert_eq!(d["n"], 1_i32);
        let bare = Event::new(Action::Read, "a".to_string());
        let out = REQUEST_ID.sync_scope("req-2".to_string(), || with_request_id(&bare));
        assert_eq!(out.detail.unwrap()["request_id"], "req-2");
        // Outside a request nothing is added.
        assert_eq!(with_request_id(&e), e);
    }

    #[test]
    fn the_request_actor_is_added_to_the_detail_and_overwrites_a_handlers_claim() {
        let mut e = ev();
        e.detail = Some(serde_json::json!({"n": 1_i32, "actor": {"roles": ["admin"]}}));
        let out = ACTOR.sync_scope(actor(), || with_actor(&e));
        let d = out.detail.unwrap();
        assert_eq!(d["n"], 1_i32);
        assert_eq!(d["actor"]["roles"], serde_json::json!(["clinician"]));
        assert_eq!(
            d["actor"]["organisations"],
            serde_json::json!(["riverside"])
        );
        // No detail: one is made.
        let mut bare = ev();
        bare.detail = None;
        let out = ACTOR.sync_scope(actor(), || with_actor(&bare));
        assert_eq!(out.detail.unwrap()["actor"]["roles"][0], "clinician");
    }

    #[test]
    fn outside_a_request_the_event_is_unchanged() {
        let e = ev();
        assert_eq!(with_actor(&e), e);
    }

    #[test]
    fn a_row_holds_the_origin_of_its_request_and_the_server() {
        let origin = Origin {
            address: Some("192.0.2.7".into()),
            interaction: Some("read"),
            permission: Some("could-not-ask:unconscious".into()),
        };
        let mut e = Event::new(Action::Read, "a");
        e.detail = Some(serde_json::json!({ "interaction": "forged", "n": 1_i32 }));
        let out = ORIGIN.sync_scope(origin, || {
            with_origin_and_server(&e, Some("https://e.example".into()))
        });
        assert_eq!(out.network_address.as_deref(), Some("192.0.2.7"));
        let d = out.detail.unwrap();
        assert_eq!(d["interaction"], "read", "a handler cannot write it");
        assert_eq!(d["server"], "https://e.example");
        assert_eq!(d["permission_basis"], "could-not-ask:unconscious");
        assert_eq!(d["n"], 1_i32);
    }

    #[test]
    fn outside_a_request_a_row_holds_no_origin() {
        let e = Event::new(Action::Read, "a");
        assert_eq!(
            with_origin_and_server(&e, Some("https://e.example".into())),
            e
        );
    }

    #[test]
    fn every_stored_letter_is_read_as_the_action_that_wrote_it() {
        for action in [
            Action::Create,
            Action::Read,
            Action::Update,
            Action::Delete,
            Action::Execute,
        ] {
            assert_eq!(action_of(action.code()), action);
        }
    }

    #[test]
    fn an_anchors_partition_name_is_plain_or_never_reaches_sql() {
        assert!(plain_name("audit_events_2026_10"));
        for bad in ["", "a b", "a\"", "a;drop", "A", "a.b", "a-b", "é"] {
            assert!(!plain_name(bad), "{bad}");
        }
    }

    #[test]
    fn an_export_reads_one_row_more_than_it_returns() {
        assert_eq!((EXPORT_LIMIT, EXPORT_READ), (10_000, 10_001));
    }

    #[test]
    fn an_audit_failure_says_what_failed_and_whether_to_try_again() {
        let away = AuditError("no connection".into(), true);
        assert!(away.unavailable());
        assert_eq!(away.to_string(), "audit failed: no connection");
        assert!(!AuditError("bad row".into(), false).unavailable());
    }

    /// A stored digest with half of a key's name or half of a digest names no key: it does not match, and is not excused
    /// as a key that is not held.
    #[test]
    fn half_a_keyed_digest_is_a_mismatch() {
        let event = ev();
        let at = "2026-11-25T00:00:00.000000Z";
        for half in [":ab", "k1:", ":"] {
            assert!(
                matches!(
                    Chain::unkeyed().check(half, None, at, &event),
                    RowCheck::Mismatch
                ),
                "{half}"
            );
        }
    }

    #[tokio::test]
    async fn a_server_address_that_is_wrong_stops_the_start() {
        use crate::runtime::{Runtime, Settings};
        for (value, good) in [("https://epr.example", true), ("ftp://epr.example", false)] {
            let runtime = Arc::new(Runtime::with_settings(Settings::from_pairs(&[(
                "EPR_AUDIT_SERVER_ADDRESS",
                value,
            )])));
            let started = Runtime::scope(runtime, async { init_server() }).await;
            assert_eq!(started.is_ok(), good, "{value}");
        }
    }

    #[test]
    fn the_server_address_is_blank_or_a_plain_http_url() {
        assert_eq!(server_from(None), Ok(None));
        assert_eq!(server_from(Some("  ")), Ok(None));
        assert_eq!(
            server_from(Some("https://epr.example.org/fhir")),
            Ok(Some("https://epr.example.org/fhir".into()))
        );
        for bad in [
            "epr.example.org",
            "ftp://e.example",
            "https://u:p@e.example",
            "https://u@e.example",
            "https://:p@e.example",
        ] {
            let e = server_from(Some(bad)).unwrap_err();
            assert!(
                e.contains("EPR_AUDIT_SERVER_ADDRESS") && e.contains(bad),
                "{e}"
            );
        }
    }

    /// A chain whose only key has the id `id`.
    fn keyed_as(id: &str) -> Chain {
        Chain::new(KeySet::load_with_domains(
            &KeyConfig::new("t", "T"),
            Some(KEY),
            None,
            Some(id),
            &[],
        ))
    }

    #[test]
    fn a_row_under_a_key_we_do_not_hold_is_not_a_mismatch() {
        let e = ev();
        let digest = keyed_as("k1").digest(None, "2026-01-01T00:00:00.000000Z", &e);
        assert!(digest.starts_with("d1.k1:"), "{digest}");
        let check = |c: &Chain, d: &str| c.check(d, None, "2026-01-01T00:00:00.000000Z", &e);
        assert_eq!(check(&keyed_as("k1"), &digest), RowCheck::Valid);
        // Another key id: cannot be checked, which is not evidence of tampering.
        assert_eq!(
            check(&keyed_as("k2"), &digest),
            RowCheck::KeyNotHeld("k1".into())
        );
        // No key at all: the same.
        assert_eq!(
            check(&Chain::unkeyed(), &digest),
            RowCheck::KeyNotHeld("k1".into())
        );
        // A scheme this build does not know.
        let future = digest.replacen("d1.", "d9.", 1);
        assert_eq!(
            check(&keyed_as("k1"), &future),
            RowCheck::SchemeUnknown("d9".into())
        );
        assert_eq!(
            check(&Chain::unkeyed(), &future),
            RowCheck::SchemeUnknown("d9".into())
        );
    }

    #[test]
    fn a_wrong_mac_under_a_held_key_and_garbage_are_still_mismatches() {
        let e = ev();
        let at = "2026-01-01T00:00:00.000000Z";
        let c = keyed_as("k1");
        let digest = c.digest(None, at, &e);
        let mut other = e.clone();
        other.agent = "someone-else".into();
        assert_eq!(c.check(&digest, None, at, &other), RowCheck::Mismatch);
        for junk in ["", "nonsense", "d1.k1:", ":abcd", "d1.k1:zz"] {
            assert_eq!(c.check(junk, None, at, &e), RowCheck::Mismatch, "{junk:?}");
        }
        assert_eq!(
            Chain::unkeyed().check("nonsense", None, at, &e),
            RowCheck::Mismatch
        );
        // An unkeyed digest in a keyed chain is a downgrade someone without the key can write.
        let plain = Chain::unkeyed().digest(None, at, &e);
        assert_eq!(c.check(&plain, None, at, &e), RowCheck::Mismatch);
    }

    #[test]
    fn a_request_served_under_a_grant_flags_and_names_it_on_every_row() {
        let e = Event::new(Action::Read, "dr");
        // Outside a request, or before a grant was found: unchanged.
        assert_eq!(with_glass(&e), e);
        let flagged = GLASS.sync_scope(std::sync::Mutex::new(None), || {
            let before = with_glass(&e);
            note_break_glass("grant-1");
            (before, with_glass(&e))
        });
        assert!(!flagged.0.break_glass);
        assert!(flagged.1.break_glass);
        assert_eq!(flagged.1.detail.unwrap()["break_glass_grant"], "grant-1");
    }
}
