//! The store: the Sessions and their encrypted ClickUp credential, in SQLite.

use std::time::Duration;

use sqlx::SqlitePool;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};

use crate::config::StoreLocation;

const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS sessions (
    token_hash TEXT PRIMARY KEY NOT NULL,
    sealed_credential BLOB NOT NULL
) STRICT";

/// The Sessions, each kept by the hash of its Session Token with its sealed ClickUp credential.
pub(crate) struct Store {
    pool: SqlitePool,
}

impl Store {
    /// Opens the store at `location`, creating it and its tables when missing.
    pub(crate) async fn open(location: &StoreLocation) -> Result<Self, sqlx::Error> {
        let pool = match location {
            StoreLocation::File(path) => {
                let options = SqliteConnectOptions::new()
                    .filename(path)
                    .create_if_missing(true);
                SqlitePool::connect_with(options).await?
            }
            StoreLocation::InMemory => in_memory_pool().await?,
        };
        sqlx::query(SCHEMA).execute(&pool).await?;
        Ok(Self { pool })
    }

    /// Records a Session.
    pub(crate) async fn insert_session(
        &self,
        token_hash: &str,
        sealed_credential: &[u8],
    ) -> Result<(), sqlx::Error> {
        sqlx::query("INSERT INTO sessions (token_hash, sealed_credential) VALUES (?, ?)")
            .bind(token_hash)
            .bind(sealed_credential)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// The sealed credential of the Session whose Session Token has this hash, if there is one.
    pub(crate) async fn sealed_credential(
        &self,
        token_hash: &str,
    ) -> Result<Option<Vec<u8>>, sqlx::Error> {
        sqlx::query_scalar("SELECT sealed_credential FROM sessions WHERE token_hash = ?")
            .bind(token_hash)
            .fetch_optional(&self.pool)
            .await
    }
}

/// A pool over one in-memory database. Each SQLite connection to memory is a database of its
/// own, so the pool holds a single connection and never closes it.
async fn in_memory_pool() -> Result<SqlitePool, sqlx::Error> {
    SqlitePoolOptions::new()
        .max_connections(1)
        .min_connections(1)
        .idle_timeout(None::<Duration>)
        .max_lifetime(None::<Duration>)
        .connect_with(SqliteConnectOptions::new().in_memory(true))
        .await
}
