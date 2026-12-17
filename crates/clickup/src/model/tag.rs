//! The tags of a Space, which its Tasks can be given.

/// A tag of a Space, with the colours ClickUp shows it in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tag {
    /// Name of the tag, which names it on the Tasks that have it.
    pub name: String,
    /// Colour of the text of the tag, as ClickUp gives it (a hex code such as `#ffffff`).
    pub foreground: Option<String>,
    /// Colour of the tag behind its text, as ClickUp gives it.
    pub background: Option<String>,
}
