//! The store: the Sessions and their encrypted ClickUp credential, in SQLite.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use sqlx::SqlitePool;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};

use crate::config::StoreLocation;

const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS sessions (
    token_hash TEXT PRIMARY KEY NOT NULL,
    sealed_credential BLOB NOT NULL,
    last_used_at INTEGER NOT NULL
) STRICT";

/// The Sessions, each kept by the hash of its Session Token with its sealed ClickUp credential and
/// the time of its last use.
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

    /// Records a Session, used for the first time `now`.
    pub(crate) async fn insert_session(
        &self,
        token_hash: &str,
        sealed_credential: &[u8],
        now: SystemTime,
    ) -> Result<(), sqlx::Error> {
        sqlx::query(
            "INSERT INTO sessions (token_hash, sealed_credential, last_used_at) VALUES (?, ?, ?)",
        )
        .bind(token_hash)
        .bind(sealed_credential)
        .bind(unix_millis(now))
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Deletes every Session last used no later than `earliest_live_use`, with its sealed
    /// credential. Returns how many there were.
    pub(crate) async fn delete_expired_sessions(
        &self,
        earliest_live_use: SystemTime,
    ) -> Result<u64, sqlx::Error> {
        let deleted = sqlx::query("DELETE FROM sessions WHERE last_used_at <= ?")
            .bind(unix_millis(earliest_live_use))
            .execute(&self.pool)
            .await?;
        Ok(deleted.rows_affected())
    }

    /// Deletes the Session whose Session Token has this hash, with its sealed credential. Returns
    /// whether there was one.
    pub(crate) async fn delete_session(&self, token_hash: &str) -> Result<bool, sqlx::Error> {
        let deleted = sqlx::query("DELETE FROM sessions WHERE token_hash = ?")
            .bind(token_hash)
            .execute(&self.pool)
            .await?;
        Ok(deleted.rows_affected() > 0)
    }

    /// Records a use of the Session whose Session Token has this hash at `now`, and returns its
    /// sealed credential. None when there is no such Session, or when its last use is not after
    /// `earliest_live_use`: an expired Session is left as it is.
    pub(crate) async fn use_session(
        &self,
        token_hash: &str,
        now: SystemTime,
        earliest_live_use: SystemTime,
    ) -> Result<Option<Vec<u8>>, sqlx::Error> {
        sqlx::query_scalar(
            "UPDATE sessions SET last_used_at = ? \
             WHERE token_hash = ? AND last_used_at > ? \
             RETURNING sealed_credential",
        )
        .bind(unix_millis(now))
        .bind(token_hash)
        .bind(unix_millis(earliest_live_use))
        .fetch_optional(&self.pool)
        .await
    }
}

/// `time` as milliseconds since the Unix epoch, the way the store keeps it.
fn unix_millis(time: SystemTime) -> i64 {
    time.duration_since(UNIX_EPOCH).map_or(0, |since| {
        i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
    })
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
