//! The Sessions: each kept by the hash of its Session Token, with its user, its sealed ClickUp
//! credential and the time of its last use.

use std::time::SystemTime;

use super::{Store, unix_millis};

pub(super) const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS sessions (
    token_hash TEXT PRIMARY KEY NOT NULL,
    user_id TEXT NOT NULL,
    sealed_credential BLOB NOT NULL,
    last_used_at INTEGER NOT NULL
) STRICT";

impl Store {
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

    /// Whether the ClickUp user `user_id` has a Session last used after `earliest_live_use`.
    pub(crate) async fn has_live_session(
        &self,
        user_id: &str,
        earliest_live_use: SystemTime,
    ) -> Result<bool, sqlx::Error> {
        sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM sessions WHERE user_id = ? AND last_used_at > ?)",
        )
        .bind(user_id)
        .bind(unix_millis(earliest_live_use))
        .fetch_one(&self.pool)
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
