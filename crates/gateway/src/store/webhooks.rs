//! The webhooks registered at ClickUp, one per user and Workspace, each with its sealed secret
//! and the sealed credential to delete it with.

use super::Store;

pub(super) const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS webhooks (
    webhook_id TEXT PRIMARY KEY NOT NULL,
    user_id TEXT NOT NULL,
    workspace_id TEXT NOT NULL,
    sealed_secret BLOB NOT NULL,
    sealed_credential BLOB NOT NULL,
    UNIQUE (user_id, workspace_id)
) STRICT";

/// A webhook registered at ClickUp for one user and one Workspace, with its sealed secret.
pub(crate) struct StoredWebhook {
    pub(crate) webhook_id: String,
    pub(crate) user_id: String,
    pub(crate) workspace_id: String,
    pub(crate) sealed_secret: Vec<u8>,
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
