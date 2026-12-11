//! A webhook, through which ClickUp tells of each change in a Workspace.

/// A webhook as ClickUp lists it: whether it still delivers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegisteredWebhook {
    /// Identifier of the webhook in ClickUp, which every delivery carries.
    pub id: String,
    /// Whether ClickUp stopped delivering it after too many failures. It delivers again once
    /// reactivated.
    pub suspended: bool,
}

/// A webhook ClickUp created. It has no `Debug` form, so its secret cannot end up in a log.
#[derive(Clone, PartialEq, Eq)]
pub struct Webhook {
    /// Identifier of the webhook in ClickUp, which every delivery carries.
    pub id: String,
    /// The key ClickUp signs each delivery with: the `X-Signature` header holds the HMAC-SHA256
    /// of the body under this key, in hexadecimal.
    pub secret: String,
}
