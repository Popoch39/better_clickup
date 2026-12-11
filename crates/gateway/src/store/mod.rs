//! The store: the Sessions with their encrypted ClickUp credential, the users' webhooks and the
//! webhooks retired but not yet deleted at ClickUp, in SQLite. One module per table.

mod retired_webhooks;
mod sessions;
mod webhooks;

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use sqlx::SqlitePool;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};

use crate::config::StoreLocation;

pub(crate) use retired_webhooks::RetiredWebhook;
pub(crate) use webhooks::StoredWebhook;

/// The Sessions, each kept by the hash of its Session Token with its sealed ClickUp credential and
/// the time of its last use, and the webhooks of their users.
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
                    .create_if_missing(true)
                    // Overwrites deleted rows with zeros, so that a deleted Session leaves no
                    // sealed credential in the free pages of the file.
                    .pragma("secure_delete", "ON");
                SqlitePool::connect_with(options).await?
            }
            StoreLocation::InMemory => in_memory_pool().await?,
        };
        sqlx::query(sessions::SCHEMA).execute(&pool).await?;
        sqlx::query(webhooks::SCHEMA).execute(&pool).await?;
        sqlx::query(retired_webhooks::SCHEMA).execute(&pool).await?;
        Ok(Self { pool })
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
