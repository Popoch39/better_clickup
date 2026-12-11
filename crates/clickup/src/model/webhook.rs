//! A webhook, through which ClickUp tells of each change in a Workspace.

/// A webhook ClickUp created. It has no `Debug` form, so its secret cannot end up in a log.
#[derive(Clone, PartialEq, Eq)]
pub struct Webhook {
    /// Identifier of the webhook in ClickUp, which every delivery carries.
    pub id: String,
    /// The key ClickUp signs each delivery with: the `X-Signature` header holds the HMAC-SHA256
    /// of the body under this key, in hexadecimal.
    pub secret: String,
}
