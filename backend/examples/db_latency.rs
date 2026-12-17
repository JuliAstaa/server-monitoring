//! Diagnostic: how long connecting to the configured database takes.
//! Reads DATABASE_URL from `backend/.env` (or the environment) and never prints it.
//!
//!     cargo run --release --example db_latency

use std::time::Instant;

use sqlx::{Connection, PgConnection};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();
    let url =
        std::env::var("DATABASE_URL").map_err(|_| anyhow::anyhow!("DATABASE_URL is not set"))?;
    for i in 1..=3 {
        let t = Instant::now();
        let mut conn = PgConnection::connect(&url).await?;
        let connect = t.elapsed();
        let t = Instant::now();
        sqlx::query("SELECT 1").execute(&mut conn).await?;
        let query = t.elapsed();
        println!("attempt {i}: connect {connect:.0?}, SELECT 1 {query:.0?}");
        conn.close().await?;
    }
    Ok(())
}
