//! The webhooks retired: no longer used, but not yet deleted at ClickUp.

use super::Store;

/// The webhooks no longer used but not yet deleted at ClickUp, each with the sealed credential to
/// delete it with.
pub(super) const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS retired_webhooks (
    webhook_id TEXT PRIMARY KEY NOT NULL,
    sealed_credential BLOB NOT NULL
) STRICT";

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
}

impl From<(String, Vec<u8>)> for RetiredWebhook {
    fn from((webhook_id, sealed_credential): (String, Vec<u8>)) -> Self {
        Self {
            webhook_id,
            sealed_credential,
        }
    }
}
