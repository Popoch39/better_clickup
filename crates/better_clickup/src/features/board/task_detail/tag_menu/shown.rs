//! Which tags the tag menu lists for a query: the tags of the Task first, then the other tags of
//! its Space, each kept when the query is part of its name.

use clickup::Tag;
use gpui_kit::SharedString;

use crate::features::board::state::SpaceTags;

/// How far the tags of the Space are loaded.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum TagsState {
    #[default]
    Loading,
    Loaded,
    Failed,
}

/// A tag the menu lists, with its colour.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShownTag {
    pub name: String,
    pub color: Option<String>,
}

impl ShownTag {
    /// The tag as the Task is given it.
    pub fn tag(&self) -> Tag {
        Tag {
            name: self.name.clone(),
            foreground: None,
            background: self.color.clone(),
        }
    }
}

/// The tags the menu lists, as of the last change of the Task, the tags of its Space or the query.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Shown {
    tagged: Vec<ShownTag>,
    others: Vec<ShownTag>,
    state: TagsState,
    query: SharedString,
}

impl Shown {
    /// Lists `task_tags`, then the tags of the Space not among them, those whose name holds
    /// `query` whatever its case and the spaces around it. A tag of the Task keeps its own
    /// colour, or takes the one its Space gives it. A Task whose Space is not known has none to
    /// pick from.
    pub fn of(task_tags: &[Tag], space_tags: Option<&SpaceTags>, query: &str) -> Self {
        let needle = query.trim().to_lowercase();
        let kept = |name: &str| needle.is_empty() || name.to_lowercase().contains(&needle);
        let known: &[Tag] = match space_tags {
            Some(SpaceTags::Loaded { tags, .. }) => tags,
            _ => &[],
        };
        let color_of = |name: &str| {
            known
                .iter()
                .find(|tag| tag.name.eq_ignore_ascii_case(name))
                .and_then(|tag| tag.background.clone())
        };
        let tagged = task_tags
            .iter()
            .filter(|tag| kept(&tag.name))
            .map(|tag| ShownTag {
                name: tag.name.clone(),
                color: tag.background.clone().or_else(|| color_of(&tag.name)),
            })
            .collect();
        let on_task = |tag: &&Tag| {
            task_tags
                .iter()
                .any(|own| own.name.eq_ignore_ascii_case(&tag.name))
        };
        let others = known
            .iter()
            .filter(|tag| !on_task(tag) && kept(&tag.name))
            .map(|tag| ShownTag {
                name: tag.name.clone(),
                color: tag.background.clone(),
            })
            .collect();
        let state = match space_tags {
            Some(SpaceTags::Loaded { .. }) => TagsState::Loaded,
            Some(SpaceTags::Loading { .. }) => TagsState::Loading,
            Some(SpaceTags::Failed { .. }) | None => TagsState::Failed,
        };
        Self {
            tagged,
            others,
            state,
            query: query.trim().to_owned().into(),
        }
    }

    pub fn tagged(&self) -> &[ShownTag] {
        &self.tagged
    }

    /// The tags of the Space the Task does not have.
    pub fn others(&self) -> &[ShownTag] {
        &self.others
    }

    pub fn state(&self) -> TagsState {
        self.state
    }

    pub fn query(&self) -> &SharedString {
        &self.query
    }

    /// How many tags are listed, in both groups.
    pub fn len(&self) -> usize {
        self.tagged.len() + self.others.len()
    }

    /// The tag listed at `index`, counting from the first tag of the Task down.
    pub fn get(&self, index: usize) -> Option<&ShownTag> {
        match index.checked_sub(self.tagged.len()) {
            None => self.tagged.get(index),
            Some(other) => self.others.get(other),
        }
    }

    /// Where the tag named `name` is listed, if it is.
    pub fn position(&self, name: &str) -> Option<usize> {
        self.tagged
            .iter()
            .chain(&self.others)
            .position(|tag| tag.name == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tag(name: &str, color: &str) -> Tag {
        Tag {
            name: name.to_owned(),
            foreground: None,
            background: Some(color.to_owned()),
        }
    }

    /// A tag of the Task that does not say its colour.
    fn uncoloured(name: &str) -> Tag {
        Tag {
            name: name.to_owned(),
            foreground: None,
            background: None,
        }
    }

    fn names(tags: &[ShownTag]) -> Vec<&str> {
        tags.iter().map(|tag| tag.name.as_str()).collect()
    }

    /// The Task tagged "bug"; its Space has "bug", "docs" and "design".
    fn shown(query: &str) -> Shown {
        let space = SpaceTags::Loaded {
            space_id: "1".to_owned(),
            tags: vec![
                tag("bug", "#f00"),
                tag("docs", "#0f0"),
                tag("design", "#00f"),
            ],
        };
        Shown::of(&[uncoloured("bug")], Some(&space), query)
    }

    #[test]
    fn the_others_are_the_tags_of_the_space_the_task_does_not_have() {
        assert_eq!(names(shown("").others()), ["docs", "design"]);
    }

    #[test]
    fn a_tag_of_the_task_takes_the_colour_of_its_space() {
        assert_eq!(shown("").tagged()[0].color.as_deref(), Some("#f00"));
    }

    #[test]
    fn a_query_keeps_the_tags_whose_name_holds_it_whatever_its_case() {
        let shown = shown(" D ");
        assert_eq!(
            (names(shown.tagged()), names(shown.others())),
            (vec![], vec!["docs", "design"])
        );
    }

    #[test]
    fn tags_are_counted_from_the_first_of_the_task_down() {
        assert_eq!(
            shown("").get(2).map(|tag| tag.name.as_str()),
            Some("design")
        );
    }

    #[test]
    fn a_task_whose_space_is_not_known_lists_its_own_tags_alone() {
        let shown = Shown::of(&[uncoloured("bug")], None, "");
        assert_eq!((shown.len(), shown.state()), (1, TagsState::Failed));
    }
}
