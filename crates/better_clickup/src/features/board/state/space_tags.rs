//! The tags the open Task can be given: those of its Space, as far as they are loaded.

use clickup::Tag;

/// The tags of one Space, loaded once the tag menu of one of its Tasks opens.
pub enum SpaceTags {
    Loading {
        space_id: String,
    },
    /// In the order ClickUp gives them.
    Loaded {
        space_id: String,
        tags: Vec<Tag>,
    },
    Failed {
        space_id: String,
    },
}

impl SpaceTags {
    /// The Space whose tags these are.
    pub fn space_id(&self) -> &str {
        match self {
            Self::Loading { space_id }
            | Self::Loaded { space_id, .. }
            | Self::Failed { space_id } => space_id,
        }
    }
}
