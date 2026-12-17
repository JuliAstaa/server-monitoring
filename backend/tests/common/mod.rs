//! Shared by the database-backed integration tests.
#![allow(dead_code)]

// Database names here are generated (calm_t_ + UUID hex), never user input.
use sqlx::{AssertSqlSafe, Connection, PgConnection, PgPool};

pub struct TestDb {
    admin_url: String,
    name: String,
    pub url: String,
}

impl TestDb {
    /// A fresh, migrated database, or `None` when `TEST_DATABASE_URL` is unset.
    pub async fn create() -> Option<Self> {
        let admin_url = std::env::var("TEST_DATABASE_URL").ok()?;
        let name = format!("calm_t_{}", uuid::Uuid::now_v7().simple());
        let mut admin = PgConnection::connect(&admin_url)
            .await
            .expect("TEST_DATABASE_URL reachable");
        sqlx::raw_sql(AssertSqlSafe(format!("CREATE DATABASE {name}")))
            .execute(&mut admin)
            .await
            .unwrap();
        let base = admin_url.rsplit_once('/').unwrap().0;
        let url = format!("{base}/{name}");
        let pool = PgPool::connect(&url).await.unwrap();
        calm_backend::store::MIGRATOR.run(&pool).await.unwrap();
        pool.close().await;
        Some(Self {
            admin_url,
            name,
            url,
        })
    }

    pub async fn drop_db(self) {
        if let Ok(mut admin) = PgConnection::connect(&self.admin_url).await {
            let _ = sqlx::raw_sql(AssertSqlSafe(format!(
                "DROP DATABASE IF EXISTS {} WITH (FORCE)",
                self.name
            )))
            .execute(&mut admin)
            .await;
        }
    }
}

#[macro_export]
macro_rules! test_db {
    () => {
        match common::TestDb::create().await {
            Some(db) => db,
            None => {
                eprintln!("TEST_DATABASE_URL not set: skipped");
                return;
            }
        }
    };
}
