//! A migrated database for tests that need exclusive control of their data.

use sqlx::{AssertSqlSafe, PgPool};

/// One test owns every row, including any work a competing worker could take.
pub(crate) struct Scratch {
    pub(crate) db: PgPool,
    /// The same database, for an app booted against it.
    pub(crate) url: String,
    admin: PgPool,
    name: String,
}

impl Scratch {
    pub(crate) async fn new() -> Self {
        let url = std::env::var("DB_URL").expect("DB_URL must be set for --ignored tests");
        let options: sqlx::postgres::PgConnectOptions = url.parse().expect("a database URL");
        let name = format!("epr_scratch_{}", uuid::Uuid::new_v4().simple());
        let admin = PgPool::connect_with(options.clone())
            .await
            .expect("connect admin");
        sqlx::raw_sql(AssertSqlSafe(format!("CREATE DATABASE {name}")))
            .execute(&admin)
            .await
            .expect("create scratch db");
        let (server, query) = url.split_once('?').unwrap_or((&url, ""));
        let (server, _) = server.rsplit_once('/').expect("a database URL");
        let mut scratch_url = format!("{server}/{name}");
        if !query.is_empty() {
            scratch_url = format!("{scratch_url}?{query}");
        }
        let db = PgPool::connect_with(options.database(&name))
            .await
            .expect("connect scratch");
        electronic_patient_record::MIGRATOR
            .run(&db)
            .await
            .expect("migrate");
        Self {
            db,
            url: scratch_url,
            admin,
            name,
        }
    }

    pub(crate) async fn finish(self) {
        self.db.close().await;
        sqlx::raw_sql(AssertSqlSafe(format!(
            "DROP DATABASE IF EXISTS {} WITH (FORCE)",
            self.name
        )))
        .execute(&self.admin)
        .await
        .expect("drop scratch db");
    }
}
