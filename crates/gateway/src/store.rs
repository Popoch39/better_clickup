//! The store: the Sessions and their encrypted ClickUp credential, in SQLite.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use sqlx::SqlitePool;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};

use crate::config::StoreLocation;

const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS sessions (
    token_hash TEXT PRIMARY KEY NOT NULL,
    user_id TEXT NOT NULL,
    sealed_credential BLOB NOT NULL,
    last_used_at INTEGER NOT NULL
) STRICT";

const WEBHOOKS_SCHEMA: &str = "CREATE TABLE IF NOT EXISTS webhooks (
    webhook_id TEXT PRIMARY KEY NOT NULL,
    user_id TEXT NOT NULL,
    workspace_id TEXT NOT NULL,
    sealed_secret BLOB NOT NULL,
    sealed_credential BLOB NOT NULL,
    UNIQUE (user_id, workspace_id)
) STRICT";

/// The webhooks no longer used but not yet deleted at ClickUp, each with the sealed credential to
/// delete it with.
const RETIRED_WEBHOOKS_SCHEMA: &str = "CREATE TABLE IF NOT EXISTS retired_webhooks (
    webhook_id TEXT PRIMARY KEY NOT NULL,
    sealed_credential BLOB NOT NULL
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
                    .create_if_missing(true)
                    // Overwrites deleted rows with zeros, so that a deleted Session leaves no
                    // sealed credential in the free pages of the file.
                    .pragma("secure_delete", "ON");
                SqlitePool::connect_with(options).await?
            }
            StoreLocation::InMemory => in_memory_pool().await?,
        };
        sqlx::query(SCHEMA).execute(&pool).await?;
        sqlx::query(WEBHOOKS_SCHEMA).execute(&pool).await?;
        sqlx::query(RETIRED_WEBHOOKS_SCHEMA).execute(&pool).await?;
        Ok(Self { pool })
    }

    /// Records a Session of the ClickUp user `user_id`, used for the first time `now`.
    pub(crate) async fn insert_session(
        &self,
        token_hash: &str,
        user_id: &str,
        sealed_credential: &[u8],
        now: SystemTime,
    ) -> Result<(), sqlx::Error> {
        sqlx::query(
            "INSERT INTO sessions (token_hash, user_id, sealed_credential, last_used_at) \
             VALUES (?, ?, ?, ?)",
        )
        .bind(token_hash)
        .bind(user_id)
        .bind(sealed_credential)
        .bind(unix_millis(now))
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Deletes every Session last used no later than `earliest_live_use`, with its sealed
    /// credential. Returns the ClickUp user of each, once per user.
    pub(crate) async fn delete_expired_sessions(
        &self,
        earliest_live_use: SystemTime,
    ) -> Result<Vec<String>, sqlx::Error> {
        let mut user_ids: Vec<String> =
            sqlx::query_scalar("DELETE FROM sessions WHERE last_used_at <= ? RETURNING user_id")
                .bind(unix_millis(earliest_live_use))
                .fetch_all(&self.pool)
                .await?;
        user_ids.sort_unstable();
        user_ids.dedup();
        Ok(user_ids)
    }

    /// Deletes the Session whose Session Token has this hash, with its sealed credential. Returns
    /// the ClickUp user it was a Session of, if there was one.
    pub(crate) async fn delete_session(
        &self,
        token_hash: &str,
    ) -> Result<Option<String>, sqlx::Error> {
        sqlx::query_scalar("DELETE FROM sessions WHERE token_hash = ? RETURNING user_id")
            .bind(token_hash)
            .fetch_optional(&self.pool)
            .await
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

/// A webhook registered at ClickUp for one user and one Workspace, with its sealed secret.
pub(crate) struct StoredWebhook {
    pub(crate) webhook_id: String,
    pub(crate) user_id: String,
    pub(crate) workspace_id: String,
    pub(crate) sealed_secret: Vec<u8>,
}

/// The two statements that retire webhooks, each selecting them with one parameter: one copies
/// them to the retired webhooks, the other deletes them and returns them.
struct Retirement {
    copy: &'static str,
    delete: &'static str,
}

const RETIRE_WEBHOOKS_OF_USER: Retirement = Retirement {
    copy: "INSERT OR REPLACE INTO retired_webhooks (webhook_id, sealed_credential) \
           SELECT webhook_id, sealed_credential FROM webhooks WHERE user_id = ?",
    delete: "DELETE FROM webhooks WHERE user_id = ? RETURNING webhook_id, sealed_credential",
};

const RETIRE_WEBHOOK: Retirement = Retirement {
    copy: "INSERT OR REPLACE INTO retired_webhooks (webhook_id, sealed_credential) \
           SELECT webhook_id, sealed_credential FROM webhooks WHERE webhook_id = ?",
    delete: "DELETE FROM webhooks WHERE webhook_id = ? RETURNING webhook_id, sealed_credential",
};

/// A webhook to delete at ClickUp, with the sealed credential of the user it belongs to.
pub(crate) struct RetiredWebhook {
    pub(crate) webhook_id: String,
    pub(crate) sealed_credential: Vec<u8>,
}

impl Store {
    /// Records a webhook, with the sealed credential it is to be deleted with.
    pub(crate) async fn insert_webhook(
        &self,
        webhook: &StoredWebhook,
        sealed_credential: &[u8],
    ) -> Result<(), sqlx::Error> {
        sqlx::query(
            "INSERT INTO webhooks (webhook_id, user_id, workspace_id, sealed_secret, \
             sealed_credential) VALUES (?, ?, ?, ?, ?)",
        )
        .bind(&webhook.webhook_id)
        .bind(&webhook.user_id)
        .bind(&webhook.workspace_id)
        .bind(&webhook.sealed_secret)
        .bind(sealed_credential)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Every webhook recorded.
    pub(crate) async fn webhooks(&self) -> Result<Vec<StoredWebhook>, sqlx::Error> {
        let rows: Vec<(String, String, String, Vec<u8>)> =
            sqlx::query_as("SELECT webhook_id, user_id, workspace_id, sealed_secret FROM webhooks")
                .fetch_all(&self.pool)
                .await?;
        Ok(rows
            .into_iter()
            .map(
                |(webhook_id, user_id, workspace_id, sealed_secret)| StoredWebhook {
                    webhook_id,
                    user_id,
                    workspace_id,
                    sealed_secret,
                },
            )
            .collect())
    }

    /// Moves every webhook of `user_id` to the webhooks to delete at ClickUp, and returns them.
    pub(crate) async fn retire_webhooks_of(
        &self,
        user_id: &str,
    ) -> Result<Vec<RetiredWebhook>, sqlx::Error> {
        self.retire(&RETIRE_WEBHOOKS_OF_USER, user_id).await
    }

    /// Moves the webhook `webhook_id` to the webhooks to delete at ClickUp, and returns it, if it
    /// is recorded.
    pub(crate) async fn retire_webhook(
        &self,
        webhook_id: &str,
    ) -> Result<Option<RetiredWebhook>, sqlx::Error> {
        let mut retired = self.retire(&RETIRE_WEBHOOK, webhook_id).await?;
        Ok(retired.pop())
    }

    /// Moves the webhooks `retirement` selects with `value` to the webhooks to delete at ClickUp,
    /// and returns them.
    async fn retire(
        &self,
        retirement: &Retirement,
        value: &str,
    ) -> Result<Vec<RetiredWebhook>, sqlx::Error> {
        let mut transaction = self.pool.begin().await?;
        sqlx::query(retirement.copy)
            .bind(value)
            .execute(&mut *transaction)
            .await?;
        let retired: Vec<(String, Vec<u8>)> = sqlx::query_as(retirement.delete)
            .bind(value)
            .fetch_all(&mut *transaction)
            .await?;
        transaction.commit().await?;
        Ok(retired.into_iter().map(RetiredWebhook::from).collect())
    }

    /// Every webhook retired but not yet deleted at ClickUp.
    pub(crate) async fn retired_webhooks(&self) -> Result<Vec<RetiredWebhook>, sqlx::Error> {
        let retired: Vec<(String, Vec<u8>)> =
            sqlx::query_as("SELECT webhook_id, sealed_credential FROM retired_webhooks")
                .fetch_all(&self.pool)
                .await?;
        Ok(retired.into_iter().map(RetiredWebhook::from).collect())
    }

    /// Forgets the retired webhook `webhook_id`, once deleted at ClickUp.
    pub(crate) async fn forget_retired_webhook(&self, webhook_id: &str) -> Result<(), sqlx::Error> {
        sqlx::query("DELETE FROM retired_webhooks WHERE webhook_id = ?")
            .bind(webhook_id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// The id of the webhook recorded for `user_id` in `workspace_id`, if there is one.
    pub(crate) async fn webhook_of(
        &self,
        user_id: &str,
        workspace_id: &str,
    ) -> Result<Option<String>, sqlx::Error> {
        sqlx::query_scalar("SELECT webhook_id FROM webhooks WHERE user_id = ? AND workspace_id = ?")
            .bind(user_id)
            .bind(workspace_id)
            .fetch_optional(&self.pool)
            .await
    }

    /// Forgets the webhook `webhook_id`, which ClickUp no longer knows.
    pub(crate) async fn forget_webhook(&self, webhook_id: &str) -> Result<(), sqlx::Error> {
        sqlx::query("DELETE FROM webhooks WHERE webhook_id = ?")
            .bind(webhook_id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// The webhook ClickUp knows as `webhook_id`, if it is recorded.
    pub(crate) async fn webhook(
        &self,
        webhook_id: &str,
    ) -> Result<Option<StoredWebhook>, sqlx::Error> {
        let row: Option<(String, String, Vec<u8>)> = sqlx::query_as(
            "SELECT user_id, workspace_id, sealed_secret FROM webhooks WHERE webhook_id = ?",
        )
        .bind(webhook_id)
        .fetch_optional(&self.pool)
        .await?;
        Ok(
            row.map(|(user_id, workspace_id, sealed_secret)| StoredWebhook {
                webhook_id: webhook_id.to_owned(),
                user_id,
                workspace_id,
                sealed_secret,
            }),
        )
    }
}

impl From<(String, Vec<u8>)> for RetiredWebhook {
    fn from((webhook_id, sealed_credential): (String, Vec<u8>)) -> Self {
        Self {
            webhook_id,
            sealed_credential,
        }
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
