//! DB-gated: the real binary's `start` command, the path a deployment runs (`App::run`, the settings checks and the
//! background loops they start). It boots against a scratch database with the optional parts switched on (the MLLP
//! listener, the outbox relay, task reminders, the request limit and the lockout), answers `/_health/ready`, and stops
//! cleanly on SIGTERM. Only the child process gets these settings; the test's own environment is not written.
//!
//! ```text
//! DB_URL=postgres://loco:loco@localhost:5543/electronic_patient_record_test \
//!   cargo test --test main start_binary:: -- --ignored --test-threads=1
//! ```

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use sqlx::{AssertSqlSafe, PgPool};

const BINARY: &str = env!("CARGO_BIN_EXE_electronic-patient-record");

/// A port that was free a moment ago.
fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

/// The status line of `GET path`, or `None` if nothing answers yet.
fn status(port: u16, path: &str) -> Option<String> {
    let mut s = TcpStream::connect(("127.0.0.1", port)).ok()?;
    s.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
    write!(
        s,
        "GET {path} HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n"
    )
    .ok()?;
    let mut out = String::new();
    s.read_to_string(&mut out).ok()?;
    out.lines().next().map(String::from)
}

/// Start on `database` without migrating, and say whether it became ready. If not, what it said as it ended.
async fn starts_on(database: &str, allow_newer: Option<&str>) -> Result<(), String> {
    let port = free_port();
    let mut command = Command::new(BINARY);
    command
        .args([
            "start",
            "--binding",
            "127.0.0.1",
            "--port",
            &port.to_string(),
        ])
        .env_clear()
        .env("APP_ENV", "test")
        .env("DB_URL", database)
        .env("DB_AUTO_MIGRATE", "false")
        .env("EPR_REQUIRE_AUTH", "false")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(value) = allow_newer {
        command.env("EPR_START_ON_NEWER_DATABASE", value);
    }
    if let Some(profile) = std::env::var_os("LLVM_PROFILE_FILE") {
        command.env("LLVM_PROFILE_FILE", profile);
    }
    let mut child = command.spawn().expect("the binary starts");
    let deadline = Instant::now() + Duration::from_secs(60);
    let mut ready = false;
    while Instant::now() < deadline && child.try_wait().unwrap().is_none() {
        if status(port, "/_health/ready").is_some_and(|s| s.contains("200")) {
            ready = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    let _ = child.kill();
    let out = child.wait_with_output().unwrap();
    if ready {
        return Ok(());
    }
    Err(format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    ))
}

/// The groups the first `ClientHello` to reach `listener` offers. Nothing is answered.
fn offered_groups(listener: &TcpListener) -> Vec<rustls::NamedGroup> {
    let (mut stream, _) = listener.accept().expect("a connection");
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    let mut acceptor = rustls::server::Acceptor::default();
    loop {
        assert!(
            acceptor.read_tls(&mut stream).expect("a TLS record") > 0,
            "closed before a whole ClientHello"
        );
        match acceptor.accept() {
            Ok(Some(accepted)) => {
                return accepted
                    .client_hello()
                    .named_groups()
                    .expect("supported groups")
                    .to_vec();
            }
            Ok(None) => {}
            Err((error, _)) => panic!("not a ClientHello: {error}"),
        }
    }
}

/// The status line of `GET path` sent with `Authorization: Bearer token`, or the error that ended the exchange.
fn status_with_bearer(port: u16, path: &str, token: &str) -> Result<String, String> {
    let mut s = TcpStream::connect(("127.0.0.1", port)).map_err(|e| e.to_string())?;
    s.set_read_timeout(Some(Duration::from_secs(10)))
        .map_err(|e| e.to_string())?;
    write!(
        s,
        "GET {path} HTTP/1.1\r\nHost: x\r\nAuthorization: Bearer {token}\r\nConnection: close\r\n\r\n"
    )
    .map_err(|e| e.to_string())?;
    let mut out = String::new();
    s.read_to_string(&mut out).map_err(|e| e.to_string())?;
    out.lines()
        .next()
        .map(String::from)
        .ok_or_else(|| "closed with no answer".to_string())
}

/// A compact JWS the size an ML-DSA-65 signature makes: a header, a claims set of a Keycloak access token's size and
/// a signature of 3309 bytes (FIPS 204), each base64url-encoded. The bytes are filler: only the size is under test.
fn token_of_ml_dsa_65_size() -> String {
    let b64 = |bytes: usize| "A".repeat(bytes.div_ceil(3) * 4);
    format!("{}.{}.{}", b64(120), b64(1500), b64(3309))
}

/// PQ-7: a signed token of post-quantum size reaches the verifier through the real binary's HTTP server, and is
/// refused there as a token (401), not by a header limit (431) or a dropped connection. The limit is named too: a
/// bearer of 1 MiB is refused before the verifier.
#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn a_token_of_post_quantum_size_reaches_the_verifier() {
    let url = std::env::var("DB_URL").expect("DB_URL must be set for --ignored tests");
    let (base, _) = url.rsplit_once('/').expect("a database URL");
    let name = format!("epr_pq7_{}", std::process::id());
    let admin = PgPool::connect(&url).await.expect("connect admin");
    let drop = format!("DROP DATABASE IF EXISTS {name} WITH (FORCE)");
    for sql in [drop.clone(), format!("CREATE DATABASE {name}")] {
        sqlx::raw_sql(AssertSqlSafe(sql))
            .execute(&admin)
            .await
            .unwrap();
    }
    let port = free_port();
    let mut command = Command::new(BINARY);
    command
        .args(["start", "--binding", "127.0.0.1", "--port"])
        .arg(port.to_string())
        .env_clear()
        .env("APP_ENV", "test")
        .env("DB_URL", format!("{base}/{name}"))
        .env("DB_AUTO_MIGRATE", "true")
        .env("EPR_REQUIRE_AUTH", "true")
        // Nothing listens there: a token that reaches the verifier is refused, never accepted.
        .env("EPR_KEYCLOAK_URL", "http://127.0.0.1:1")
        .env("EPR_KEYCLOAK_REALM", "epr")
        .env("EPR_KEYCLOAK_AUDIENCES", "epr-api")
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if let Some(profile) = std::env::var_os("LLVM_PROFILE_FILE") {
        command.env("LLVM_PROFILE_FILE", profile);
    }
    let mut child = command.spawn().expect("the binary starts");
    let deadline = Instant::now() + Duration::from_secs(90);
    let mut ready = false;
    while Instant::now() < deadline && child.try_wait().unwrap().is_none() {
        if status(port, "/_health/ready").is_some_and(|s| s.contains("200")) {
            ready = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    let token = token_of_ml_dsa_65_size();
    let pq = status_with_bearer(port, "/api/patients?family=x", &token);
    let short = status_with_bearer(port, "/api/patients?family=x", "AAAA.AAAA.AAAA");
    let huge = status_with_bearer(port, "/api/patients?family=x", &"A".repeat(1 << 20));
    let _ = child.kill();
    let _ = child.wait();
    sqlx::raw_sql(AssertSqlSafe(drop))
        .execute(&admin)
        .await
        .unwrap();

    assert!(ready, "the binary did not become ready");
    assert!((6_000..7_000).contains(&token.len()), "{}", token.len());
    // The same answer as a short token: the size changed nothing.
    assert!(
        short.as_ref().is_ok_and(|s| s.contains(" 401 ")),
        "{short:?}"
    );
    assert!(pq.as_ref().is_ok_and(|s| s.contains(" 401 ")), "{pq:?}");
    assert!(
        !huge.as_ref().is_ok_and(|s| s.contains(" 401 ")),
        "a bearer of 1 MiB reached the verifier: {huge:?}"
    );
}

/// QI-50: a request is logged as one JSON line carrying its request id, with the route's template as the path. Neither
/// the query string (a searched name) nor the id in the path reaches the log. JSON is chosen here with `LOG_FORMAT`;
/// it is `axa`'s default in production, which this test does not start.
#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn a_request_is_logged_as_json_with_its_request_id_and_without_its_query_or_id() {
    let url = std::env::var("DB_URL").expect("DB_URL must be set for --ignored tests");
    let (base, _) = url.rsplit_once('/').expect("a database URL");
    let name = format!("epr_logs_{}", std::process::id());
    let admin = PgPool::connect(&url).await.expect("connect admin");
    let drop = format!("DROP DATABASE IF EXISTS {name} WITH (FORCE)");
    for sql in [drop.clone(), format!("CREATE DATABASE {name}")] {
        sqlx::raw_sql(AssertSqlSafe(sql))
            .execute(&admin)
            .await
            .unwrap();
    }
    let log_path = std::env::temp_dir().join(format!("{name}.log"));
    let log = std::fs::File::create(&log_path).unwrap();
    let port = free_port();
    let mut command = Command::new(BINARY);
    command
        .args(["start", "--binding", "127.0.0.1", "--port"])
        .arg(port.to_string())
        .env_clear()
        .env("APP_ENV", "test")
        .env("DB_URL", format!("{base}/{name}"))
        .env("DB_AUTO_MIGRATE", "true")
        .env("EPR_REQUIRE_AUTH", "false")
        .env("LOG_ENABLE", "true")
        .env("LOG_FORMAT", "json")
        .env("LOG_LEVEL", "info")
        .stdout(Stdio::from(log.try_clone().unwrap()))
        .stderr(Stdio::from(log));
    if let Some(profile) = std::env::var_os("LLVM_PROFILE_FILE") {
        command.env("LLVM_PROFILE_FILE", profile);
    }
    let mut child = command.spawn().expect("the binary starts");
    let deadline = Instant::now() + Duration::from_secs(90);
    let mut ready = false;
    while Instant::now() < deadline && child.try_wait().unwrap().is_none() {
        if status(port, "/_health/ready").is_some_and(|s| s.contains("200")) {
            ready = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    let (marker, id, query) = (
        "qi50-trace-7f3a",
        "6f1c2d3e-4b5a-4c6d-8e7f-0a1b2c3d4e5f",
        "QiFiftySearchedName",
    );
    let answered = TcpStream::connect(("127.0.0.1", port)).and_then(|mut s| {
        s.set_read_timeout(Some(Duration::from_secs(5)))?;
        write!(
            s,
            "GET /api/patients/{id}?family={query} HTTP/1.1\r\nHost: x\r\nx-request-id: {marker}\r\nConnection: close\r\n\r\n"
        )?;
        let mut out = String::new();
        s.read_to_string(&mut out)?;
        Ok(out)
    });
    tokio::time::sleep(Duration::from_millis(500)).await;
    let _ = child.kill();
    let _ = child.wait();
    let text = std::fs::read_to_string(&log_path).unwrap_or_default();
    let _ = std::fs::remove_file(&log_path);
    sqlx::raw_sql(AssertSqlSafe(drop))
        .execute(&admin)
        .await
        .unwrap();

    assert!(ready, "the binary did not become ready: {text}");
    assert!(answered.is_ok(), "{answered:?}");
    let ours: Vec<serde_json::Value> = text
        .lines()
        .filter(|l| l.contains(marker))
        .map(|l| {
            serde_json::from_str(l).unwrap_or_else(|e| panic!("not one JSON object ({e}): {l}"))
        })
        .collect();
    assert!(!ours.is_empty(), "no line carries the request id: {text}");
    for line in &ours {
        assert_eq!(line["span"]["request_id"], marker, "{line}");
        assert_eq!(line["span"]["path"], "/api/patients/{id}", "{line}");
    }
    assert!(
        !text.contains(query),
        "the query string reached the log: {text}"
    );
    assert!(
        !text.contains(id),
        "the id in the path reached the log: {text}"
    );
}

/// The value of the counter `name` at `/metrics`, or `None` if nothing answers or it is not there.
fn metric(port: u16, name: &str) -> Option<u64> {
    let mut s = TcpStream::connect(("127.0.0.1", port)).ok()?;
    s.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
    write!(
        s,
        "GET /metrics HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n"
    )
    .ok()?;
    let mut out = String::new();
    s.read_to_string(&mut out).ok()?;
    out.lines()
        .find_map(|l| l.strip_prefix(name)?.strip_prefix(' '))
        .and_then(|v| v.trim().parse().ok())
}

/// PQ-5: the real binary's key fetch is counted at `/metrics`, as classical from a key server without the hybrid and as
/// hybrid from one with it. The certificate is not one the binary trusts: the key exchange is complete before that is
/// looked at, so no key is taken and the count still moves.
#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn the_key_fetch_is_counted_by_its_key_exchange() {
    use rustls::crypto::aws_lc_rs::kx_group::{X25519, X25519MLKEM768};
    let url = std::env::var("DB_URL").expect("DB_URL must be set for --ignored tests");
    let (base, _) = url.rsplit_once('/').expect("a database URL");
    let name = format!("epr_pq5_{}", std::process::id());
    let admin = PgPool::connect(&url).await.expect("connect admin");
    let drop = format!("DROP DATABASE IF EXISTS {name} WITH (FORCE)");
    for sql in [drop.clone(), format!("CREATE DATABASE {name}")] {
        sqlx::raw_sql(AssertSqlSafe(sql))
            .execute(&admin)
            .await
            .unwrap();
    }
    let certs = crate::mllp_feed::Certs::make();
    let (hybrid, classical) = (
        "epr_outbound_tls_hybrid_total",
        "epr_outbound_tls_classical_total",
    );
    let mut seen = Vec::new();
    for (groups, moves, stays) in [
        (vec![X25519], classical, hybrid),
        (vec![X25519MLKEM768, X25519], hybrid, classical),
    ] {
        let tls = crate::mllp_feed::tls_server_taking(&certs, groups, &[&rustls::version::TLS13]);
        let keys = TcpListener::bind("127.0.0.1:0").unwrap();
        let keys_url = format!("https://{}/keys", keys.local_addr().unwrap());
        // Ends with the test's process. Each fetch is refused by the client at the certificate.
        std::thread::spawn(move || {
            for stream in keys.incoming().flatten() {
                let mut stream = stream;
                let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                if let Ok(mut connection) = rustls::ServerConnection::new(tls.clone()) {
                    let _ = connection.complete_io(&mut stream);
                }
            }
        });
        let port = free_port();
        let mut command = Command::new(BINARY);
        command
            .args(["start", "--binding", "127.0.0.1", "--port"])
            .arg(port.to_string())
            .env_clear()
            .env("APP_ENV", "test")
            .env("DB_URL", format!("{base}/{name}"))
            .env("DB_AUTO_MIGRATE", "true")
            .env("EPR_REQUIRE_AUTH", "true")
            .env("EPR_METRICS", "true")
            .env("EPR_PASETO_KEYS_URL", keys_url)
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        if let Some(profile) = std::env::var_os("LLVM_PROFILE_FILE") {
            command.env("LLVM_PROFILE_FILE", profile);
        }
        let mut child = command.spawn().expect("the binary starts");
        let deadline = Instant::now() + Duration::from_secs(90);
        let mut counts = (None, None);
        while Instant::now() < deadline && child.try_wait().unwrap().is_none() {
            counts = (metric(port, moves), metric(port, stays));
            if counts.0.is_some_and(|n| n > 0) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
        let _ = child.kill();
        let _ = child.wait();
        seen.push((moves, counts));
    }
    sqlx::raw_sql(AssertSqlSafe(drop))
        .execute(&admin)
        .await
        .unwrap();
    for (moves, (moved, stayed)) in seen {
        assert!(moved.is_some_and(|n| n > 0), "{moves}: {moved:?}");
        assert_eq!(stayed, Some(0), "the other count, when {moves} moves");
    }
}

/// PQ-3: the real binary offers the hybrid when it fetches the sign-in keys, so `axa` or the verifier installing ring
/// first would fail here. The database connection is not seen here; `service-pq-tls-db` covers it (PQ-11).
#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn the_key_fetch_offers_the_hybrid_key_exchange() {
    let url = std::env::var("DB_URL").expect("DB_URL must be set for --ignored tests");
    let (base, _) = url.rsplit_once('/').expect("a database URL");
    let name = format!("epr_pq_{}", std::process::id());
    let admin = PgPool::connect(&url).await.expect("connect admin");
    let drop = format!("DROP DATABASE IF EXISTS {name} WITH (FORCE)");
    for sql in [drop.clone(), format!("CREATE DATABASE {name}")] {
        sqlx::raw_sql(AssertSqlSafe(sql))
            .execute(&admin)
            .await
            .unwrap();
    }
    let keys = TcpListener::bind("127.0.0.1:0").unwrap();
    let keys_url = format!("https://{}/keys", keys.local_addr().unwrap());
    let mut command = Command::new(BINARY);
    command
        .args(["start", "--binding", "127.0.0.1", "--port"])
        .arg(free_port().to_string())
        .env_clear()
        .env("APP_ENV", "test")
        .env("DB_URL", format!("{base}/{name}"))
        .env("DB_AUTO_MIGRATE", "true")
        .env("EPR_REQUIRE_AUTH", "true")
        .env("EPR_PASETO_KEYS_URL", keys_url)
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if let Some(profile) = std::env::var_os("LLVM_PROFILE_FILE") {
        command.env("LLVM_PROFILE_FILE", profile);
    }
    let mut child = command.spawn().expect("the binary starts");
    let hello = tokio::time::timeout(
        Duration::from_secs(60),
        tokio::task::spawn_blocking(move || offered_groups(&keys)),
    )
    .await;
    let _ = child.kill();
    let _ = child.wait();
    sqlx::raw_sql(AssertSqlSafe(drop))
        .execute(&admin)
        .await
        .unwrap();

    let groups = hello.expect("the keys were asked for").unwrap();
    assert_eq!(
        groups.first(),
        Some(&rustls::NamedGroup::X25519MLKEM768),
        "{groups:?}"
    );
    assert!(groups.contains(&rustls::NamedGroup::X25519), "{groups:?}");
}

/// H-074: production does not migrate at start, so a build could be started on a database it was not made for.
#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn start_refuses_a_database_it_was_not_made_for() {
    let url = std::env::var("DB_URL").expect("DB_URL must be set for --ignored tests");
    let (base, _) = url.rsplit_once('/').expect("a database URL");
    let name = format!("epr_schema_{}", std::process::id());
    let admin = PgPool::connect(&url).await.expect("connect admin");
    let drop = format!("DROP DATABASE IF EXISTS {name} WITH (FORCE)");
    for sql in [drop.clone(), format!("CREATE DATABASE {name}")] {
        sqlx::raw_sql(AssertSqlSafe(sql))
            .execute(&admin)
            .await
            .unwrap();
    }
    let scratch = format!("{base}/{name}");
    let empty = starts_on(&scratch, Some("true")).await;
    let db = PgPool::connect(&scratch).await.unwrap();
    electronic_patient_record::MIGRATOR.run(&db).await.unwrap();
    let same = starts_on(&scratch, None).await;
    sqlx::raw_sql(
        "INSERT INTO _sqlx_migrations (version, description, success, checksum, execution_time)
         VALUES (99990101000000, 'from a newer build', true, '', 0)",
    )
    .execute(&db)
    .await
    .unwrap();
    let newer = starts_on(&scratch, None).await;
    let allowed = starts_on(&scratch, Some("true")).await;
    let wrong = starts_on(&scratch, Some("yes")).await;
    db.close().await;
    sqlx::raw_sql(AssertSqlSafe(drop))
        .execute(&admin)
        .await
        .unwrap();

    assert!(
        empty
            .as_ref()
            .is_err_and(|e| e.contains("older than this build")),
        "{empty:?}"
    );
    assert_eq!(same, Ok(()));
    assert!(
        newer
            .as_ref()
            .is_err_and(|e| e.contains("newer than this build")),
        "{newer:?}"
    );
    assert_eq!(allowed, Ok(()));
    assert!(
        wrong
            .as_ref()
            .is_err_and(|e| e.contains("must be true or false")),
        "{wrong:?}"
    );
}

#[tokio::test]
#[ignore = "needs Postgres: set DB_URL"]
async fn start_serves_with_every_optional_part_on_and_stops_on_sigterm() {
    let url = std::env::var("DB_URL").expect("DB_URL must be set for --ignored tests");
    let (base, _) = url.rsplit_once('/').expect("a database URL");
    let name = format!("epr_start_{}", std::process::id());
    let admin = PgPool::connect(&url).await.expect("connect admin");
    sqlx::raw_sql(AssertSqlSafe(format!(
        "DROP DATABASE IF EXISTS {name} WITH (FORCE)"
    )))
    .execute(&admin)
    .await
    .unwrap();
    sqlx::raw_sql(AssertSqlSafe(format!("CREATE DATABASE {name}")))
        .execute(&admin)
        .await
        .expect("create scratch db");

    let (port, mllp) = (free_port(), free_port());
    let mut command = Command::new(BINARY);
    command
        .args([
            "start",
            "--binding",
            "127.0.0.1",
            "--port",
            &port.to_string(),
        ])
        .env_clear()
        .env("APP_ENV", "test")
        .env("DB_URL", format!("{base}/{name}"))
        .env("EPR_REQUIRE_AUTH", "false")
        .env("EPR_MLLP_BIND", format!("127.0.0.1:{mllp}"))
        .env("EPR_OUTBOX_INTERVAL_SECS", "3600")
        .env("EPR_TASK_REMINDER_MINUTES", "60")
        .env("EPR_RATE_LIMIT_PER_MINUTE", "1000")
        .env("LOCKOUT_CLIENT_ADDRESS_AFTER_COUNT", "50")
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    // The one variable kept from the test's own environment, so a coverage run records what the child does.
    if let Some(profile) = std::env::var_os("LLVM_PROFILE_FILE") {
        command.env("LLVM_PROFILE_FILE", profile);
    }
    let mut child = command.spawn().expect("the binary starts");

    let deadline = Instant::now() + Duration::from_secs(90);
    let mut ready = None;
    while Instant::now() < deadline {
        if let Some(s) = status(port, "/_health/ready") {
            ready = Some(s);
            break;
        }
        if child.try_wait().unwrap().is_some() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    let exited_early = child.try_wait().unwrap();
    let ready_line = ready.clone().unwrap_or_else(String::new);
    let listening = TcpStream::connect(("127.0.0.1", mllp)).is_ok();

    // Stop it as a deployment does: SIGTERM, then it must exit by itself.
    let _ = Command::new("kill")
        .args(["-TERM", &child.id().to_string()])
        .status();
    let stop_by = Instant::now() + Duration::from_secs(30);
    let mut code = None;
    while Instant::now() < stop_by {
        if let Some(c) = child.try_wait().unwrap() {
            code = Some(c);
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    if code.is_none() {
        let _ = child.kill();
        let _ = child.wait();
    }
    let _ = sqlx::raw_sql(AssertSqlSafe(format!(
        "DROP DATABASE IF EXISTS {name} WITH (FORCE)"
    )))
    .execute(&admin)
    .await;

    assert!(exited_early.is_none(), "it exited early: {exited_early:?}");
    assert!(ready_line.contains("200"), "not ready: {ready_line:?}");
    assert!(listening, "the MLLP listener is not accepting");
    assert!(code.is_some(), "it did not stop on SIGTERM within 30 s");
}
