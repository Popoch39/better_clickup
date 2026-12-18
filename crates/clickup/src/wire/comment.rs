//! Payloads of the Comments of a Task.

use serde::{Deserialize, Serialize};

use super::task::UserId;
use super::user::WireUser;
use super::{EpochMillis, Id};
use crate::model::{
    Attachment, Comment, CommentAssignment, CommentBody, Mention, Mentioned, PostedComment,
};

/// Body of `GET /v2/task/{task_id}/comment`: one page of Comments, newest first.
#[derive(Deserialize)]
pub(crate) struct CommentsPage {
    #[serde(default)]
    pub(crate) comments: Vec<WireComment>,
}

/// Body of `POST /v2/task/{task_id}/comment` and `POST /v2/comment/{comment_id}/reply`: a Comment
/// in plain text, which notifies only the people ClickUp notifies by default and those it
/// Mentions. A Comment that Mentions someone goes in the rich-text `comment` array too, each
/// Mention a `tag` part, as ClickUp's formatting guide writes them; the plain text stays
/// alongside, as the documented field.
#[derive(Serialize)]
pub(crate) struct CreateCommentRequest<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    comment: Option<Vec<WrittenPart<'a>>>,
    comment_text: &'a str,
    notify_all: bool,
}

impl<'a> CreateCommentRequest<'a> {
    pub(crate) fn of(body: &'a CommentBody) -> Self {
        Self {
            comment: written_parts(body),
            comment_text: &body.text,
            notify_all: false,
        }
    }
}

/// A part of the rich text of a Comment the app writes: a run of text, or a Mention.
#[derive(Serialize)]
#[serde(untagged)]
enum WrittenPart<'a> {
    Text {
        text: &'a str,
    },
    Member {
        #[serde(rename = "type")]
        kind: &'static str,
        user: WrittenRef<'a>,
    },
    UserGroup {
        #[serde(rename = "type")]
        kind: &'static str,
        group: WrittenRef<'a>,
    },
}

/// Whom a Mention names, by identifier: a number for a member, as ClickUp gives them.
#[derive(Serialize)]
struct WrittenRef<'a> {
    id: WrittenId<'a>,
}

#[derive(Serialize)]
#[serde(untagged)]
enum WrittenId<'a> {
    Number(u64),
    Text(&'a str),
}

impl<'a> WrittenId<'a> {
    fn of(id: &'a str) -> Self {
        id.parse().map_or(Self::Text(id), Self::Number)
    }
}

/// The parts of `body`, its text cut around its Mentions; none when it Mentions nobody ClickUp
/// can tell, so that it goes in plain text. A Mention without identifier stays in the text.
fn written_parts(body: &CommentBody) -> Option<Vec<WrittenPart<'_>>> {
    let mut parts = Vec::with_capacity(body.mentions.len() * 2 + 1);
    let mut written = 0;
    for mention in &body.mentions {
        let part = match &mention.mentioned {
            Mentioned::User(id) => WrittenPart::Member {
                kind: "tag",
                user: WrittenRef {
                    id: WrittenId::of(id),
                },
            },
            Mentioned::UserGroup(id) => WrittenPart::UserGroup {
                kind: "tag",
                group: WrittenRef {
                    id: WrittenId::of(id),
                },
            },
            Mentioned::Unidentified => continue,
        };
        let Some(before) = body.text.get(written..mention.range.start) else {
            continue;
        };
        if !before.is_empty() {
            parts.push(WrittenPart::Text { text: before });
        }
        parts.push(part);
        written = mention.range.end;
    }
    if parts.is_empty() {
        return None;
    }
    let rest = body.text.get(written..).unwrap_or_default();
    if !rest.is_empty() {
        parts.push(WrittenPart::Text { text: rest });
    }
    Some(parts)
}

/// Body of `PUT /v2/comment/{comment_id}`: the new text, in plain text since the documented
/// edit takes no other form, with the assignee and the resolved state the Comment had. ClickUp
/// requires both, so they are sent back unchanged; none of an unassigned Comment.
#[derive(Serialize)]
pub(crate) struct EditCommentRequest<'a> {
    comment_text: &'a str,
    assignee: Option<UserId<'a>>,
    resolved: bool,
}

impl<'a> EditCommentRequest<'a> {
    /// The edit of `comment` to say `text`, leaving its assignment as it is.
    pub(crate) fn new(comment: &'a Comment, text: &'a str) -> Self {
        let assignment = comment.assignment.as_ref();
        Self {
            comment_text: text,
            assignee: assignment.map(|assignment| UserId(&assignment.assignee.id)),
            resolved: assignment.is_some_and(|assignment| assignment.resolved),
        }
    }
}

/// What ClickUp answers a posted Comment with: its identifier and its date, not the Comment.
#[derive(Deserialize)]
pub(crate) struct CommentCreated {
    id: Id,
    date: Option<EpochMillis>,
}

impl From<CommentCreated> for PostedComment {
    fn from(created: CommentCreated) -> Self {
        Self {
            date: created.date.as_ref().and_then(EpochMillis::instant),
            id: created.id.into(),
        }
    }
}

/// What ClickUp answers a posted reply with. Documented as an empty object, the identifier and
/// the date of the reply come in it only when ClickUp gives them.
#[derive(Deserialize)]
pub(crate) struct ReplyCreated {
    id: Option<Id>,
    date: Option<EpochMillis>,
}

impl ReplyCreated {
    /// The reply as ClickUp took it, when ClickUp told its identifier.
    pub(crate) fn into_posted(self) -> Option<PostedComment> {
        let id = self.id?;
        Some(PostedComment {
            date: self.date.as_ref().and_then(EpochMillis::instant),
            id: id.into(),
        })
    }
}

#[derive(Deserialize)]
pub(crate) struct WireComment {
    id: Id,
    /// The text without its formatting, the names of its images included.
    comment_text: Option<String>,
    /// The text in its parts: runs of text, and the images and files laid in it.
    comment: Option<Vec<WireCommentPart>>,
    user: WireUser,
    date: Option<EpochMillis>,
    reply_count: Option<Count>,
    /// The member an Assigned Comment is assigned to; none for another Comment.
    assignee: Option<WireUser>,
    assigned_by: Option<WireUser>,
    /// Sent only for an Assigned Comment.
    resolved: Option<bool>,
}

impl WireComment {
    /// The identifier, as ClickUp expects it back to page past this Comment.
    pub(crate) fn id_text(&self) -> String {
        self.id.to_text()
    }

    /// The date as ClickUp sent it, to page past this Comment.
    pub(crate) fn date_text(&self) -> Option<String> {
        self.date.as_ref().map(EpochMillis::to_text)
    }
}

/// A count, which ClickUp sends in a string (`"2"`) or, to be lenient, as a number.
#[derive(Deserialize)]
#[serde(untagged)]
enum Count {
    Number(u32),
    Text(String),
}

impl Count {
    /// The count; one that does not read counts nothing.
    fn value(&self) -> u32 {
        match self {
            Self::Number(count) => *count,
            Self::Text(text) => text.trim().parse().unwrap_or(0),
        }
    }
}

/// A part of the text of a Comment: a run of text, a Mention, or an image or a file laid in it,
/// whose name is its text.
#[derive(Deserialize)]
struct WireCommentPart {
    text: Option<String>,
    #[serde(rename = "type")]
    kind: Option<String>,
    image: Option<WireCommentFile>,
    attachment: Option<WireCommentFile>,
    /// The member a `tag` part Mentions, `{"id": 7, "username": "Theo"}` as ClickUp was seen to
    /// send it.
    user: Option<WireMentioned>,
    /// The User group a `tag` part Mentions. Never seen on a real Workspace: the shape is
    /// assumed to follow the user's, with a `name`.
    group: Option<WireMentioned>,
}

/// Whom a Mention names, as far as ClickUp tells.
#[derive(Deserialize)]
struct WireMentioned {
    id: Option<Id>,
    #[serde(alias = "name")]
    username: Option<String>,
}

/// An image or a file laid in a Comment.
#[derive(Deserialize)]
struct WireCommentFile {
    id: Option<Id>,
    name: Option<String>,
    title: Option<String>,
    /// The extension of the file, or its media type (`image/png`).
    extension: Option<String>,
    url: Option<String>,
    thumbnail_large: Option<String>,
    thumbnail_medium: Option<String>,
}

impl WireCommentPart {
    /// Whether the part is a Mention.
    fn is_mention(&self) -> bool {
        self.kind.as_deref() == Some("tag")
    }

    /// The Mention the part is, with the name it shows and its text, unless it is none.
    fn mention(&self) -> Option<(Mentioned, String, String)> {
        if !self.is_mention() {
            return None;
        }
        let text = self.text.as_deref().unwrap_or_default();
        let identified = |who: &WireMentioned| who.id.as_ref().map(Id::to_text);
        let (mentioned, given_name) = match (&self.user, &self.group) {
            (Some(user), _) => (
                identified(user).map_or(Mentioned::Unidentified, Mentioned::User),
                user.username.clone(),
            ),
            (None, Some(group)) => (
                identified(group).map_or(Mentioned::Unidentified, Mentioned::UserGroup),
                group.username.clone(),
            ),
            (None, None) => (Mentioned::Unidentified, None),
        };
        let name = given_name
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| text.trim().trim_start_matches('@').to_owned());
        let text = if text.is_empty() {
            format!("@{name}")
        } else {
            text.to_owned()
        };
        Some((mentioned, name, text))
    }

    /// Whether the part is an image or a file rather than text.
    fn is_file(&self) -> bool {
        matches!(self.kind.as_deref(), Some("image" | "attachment"))
            || self.image.is_some()
            || self.attachment.is_some()
    }

    /// The image the part lays in the Comment, if it is one that can be previewed.
    fn image(&self) -> Option<Attachment> {
        let file = self.image.as_ref().or(self.attachment.as_ref())?;
        file.to_attachment().filter(Attachment::is_image)
    }
}

impl WireCommentFile {
    /// The file as an Attachment, unless ClickUp gave no address for it.
    fn to_attachment(&self) -> Option<Attachment> {
        let url = self.url.clone().filter(|url| !url.is_empty())?;
        let name = self
            .name
            .clone()
            .or_else(|| self.title.clone())
            .unwrap_or_default();
        let extension = self
            .extension
            .as_deref()
            .and_then(normalized_extension)
            .or_else(|| extension_of(&name))
            .or_else(|| extension_of(url.split(['?', '#']).next().unwrap_or_default()));
        Some(Attachment {
            id: self.id.as_ref().map_or_else(|| url.clone(), Id::to_text),
            name,
            extension,
            thumbnail_url: self
                .thumbnail_large
                .clone()
                .or_else(|| self.thumbnail_medium.clone())
                .filter(|url| !url.is_empty()),
            url,
        })
    }
}

/// An extension as ClickUp gives it, `png`, `.PNG` or `image/png`, in lower case and without
/// its dot; none when it is blank.
fn normalized_extension(extension: &str) -> Option<String> {
    let extension = extension.rsplit('/').next().unwrap_or(extension);
    let extension = extension.trim().trim_start_matches('.').to_lowercase();
    (!extension.is_empty()).then_some(extension)
}

/// The extension at the end of the file name or path `name`, if it has one.
fn extension_of(name: &str) -> Option<String> {
    let (_, extension) = name.rsplit_once('.')?;
    normalized_extension(extension).filter(|extension| !extension.contains('/'))
}

impl From<WireComment> for Comment {
    fn from(comment: WireComment) -> Self {
        let mut body = match comment.comment {
            Some(parts) => Body::of(parts),
            None => Body {
                text: comment.comment_text.unwrap_or_default(),
                ..Body::default()
            },
        };
        // ClickUp ends the text with a line break.
        body.trim_end();
        let assignment = comment.assignee.map(|assignee| CommentAssignment {
            assignee: assignee.into(),
            assigned_by: comment.assigned_by.map(Into::into),
            resolved: comment.resolved.unwrap_or(false),
        });
        Self {
            date: comment.date.as_ref().and_then(EpochMillis::instant),
            reply_count: comment.reply_count.as_ref().map_or(0, Count::value),
            id: comment.id.into(),
            author: comment.user.into(),
            text: body.text,
            images: body.images,
            mentions: body.mentions,
            assignment,
        }
    }
}

/// What the parts of a Comment say: the text, without the names of its images; the images
/// among them, each once; and the Mentions, where they sit in the text. A file that is no image
/// keeps its name in the text.
#[derive(Default)]
struct Body {
    text: String,
    images: Vec<Attachment>,
    mentions: Vec<Mention>,
}

impl Body {
    fn of(parts: Vec<WireCommentPart>) -> Self {
        let mut body = Self::default();
        for part in parts {
            if let Some((mentioned, name, text)) = part.mention() {
                let start = body.text.len();
                body.text.push_str(&text);
                body.mentions.push(Mention {
                    mentioned,
                    name,
                    range: start..body.text.len(),
                });
                continue;
            }
            match part.is_file().then(|| part.image()).flatten() {
                Some(image) => {
                    if !body.images.iter().any(|known| known.id == image.id) {
                        body.images.push(image);
                    }
                }
                None => body.text.push_str(part.text.as_deref().unwrap_or_default()),
            }
        }
        body
    }

    /// Drops the blank end of the text, and of a Mention that reached into it.
    fn trim_end(&mut self) {
        let end = self.text.trim_end().len();
        self.text.truncate(end);
        self.mentions.retain_mut(|mention| {
            mention.range.end = mention.range.end.min(end);
            mention.range.start < mention.range.end
        });
    }
}
