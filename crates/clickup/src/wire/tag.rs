//! Payloads of the tags of a Space.

use serde::Deserialize;

use crate::model::Tag;

/// Body of `GET /v2/space/{space_id}/tag`: the tags of the Space.
#[derive(Deserialize)]
pub(crate) struct TagsEnvelope {
    #[serde(default)]
    tags: Vec<WireTag>,
}

impl TagsEnvelope {
    pub(crate) fn into_tags(self) -> Vec<Tag> {
        self.tags.into_iter().map(Tag::from).collect()
    }
}

/// A tag, as a Space lists it and as a Task wears it.
#[derive(Deserialize)]
pub(crate) struct WireTag {
    pub(crate) name: String,
    tag_fg: Option<String>,
    tag_bg: Option<String>,
}

impl From<WireTag> for Tag {
    fn from(tag: WireTag) -> Self {
        Self {
            name: tag.name,
            foreground: tag.tag_fg,
            background: tag.tag_bg,
        }
    }
}
