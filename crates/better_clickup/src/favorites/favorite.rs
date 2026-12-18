//! One Favorite: a Folder or a List, with what it was called and where it sat when it was
//! marked, which is what shows of it until the content of its Space loads.

use clickup::{List, Space, SpaceContent};

use crate::session::SelectedList;

/// A Folder or a List the user marked as a Favorite.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Favorite {
    Folder(FavoriteFolder),
    List(FavoriteList),
}

/// A Folder marked as a Favorite, with the Space it sits in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FavoriteFolder {
    pub id: String,
    pub name: String,
    pub space_id: String,
    pub space_name: String,
}

/// A List marked as a Favorite, with the Space it sits in and its Folder, for a List in one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FavoriteList {
    pub list: List,
    pub space_id: String,
    pub space_name: String,
    pub folder_name: Option<String>,
}

impl Favorite {
    /// The identifier of the Folder or the List in ClickUp.
    pub fn id(&self) -> &str {
        match self {
            Self::Folder(folder) => &folder.id,
            Self::List(favorite) => &favorite.list.id,
        }
    }

    pub fn name(&self) -> &str {
        match self {
            Self::Folder(folder) => &folder.name,
            Self::List(favorite) => &favorite.list.name,
        }
    }

    /// The identifier of the Space the Folder or the List sits in.
    pub fn space_id(&self) -> &str {
        match self {
            Self::Folder(folder) => &folder.space_id,
            Self::List(favorite) => &favorite.space_id,
        }
    }

    /// The Favorite as it stands now among the `spaces` of its Workspace: renamed or moved to
    /// another Folder as the content of its Space has it once `content_of` gives that content,
    /// as it was marked until then. None once it is gone: its Space is not among `spaces`, or
    /// the loaded content of its Space no longer holds it.
    pub fn current<'a>(
        &self,
        spaces: &[Space],
        content_of: impl Fn(&str) -> Option<&'a SpaceContent>,
    ) -> Option<Self> {
        let space = spaces.iter().find(|space| space.id == self.space_id())?;
        let Some(content) = content_of(&space.id) else {
            return Some(self.in_space(space));
        };
        match self {
            Self::Folder(folder) => content
                .folders
                .iter()
                .find(|found| found.id == folder.id)
                .map(|found| {
                    Self::Folder(FavoriteFolder {
                        id: found.id.clone(),
                        name: found.name.clone(),
                        space_id: space.id.clone(),
                        space_name: space.name.clone(),
                    })
                }),
            Self::List(favorite) => {
                find_list(content, &favorite.list.id).map(|(list, folder_name)| {
                    Self::List(FavoriteList {
                        list: list.clone(),
                        space_id: space.id.clone(),
                        space_name: space.name.clone(),
                        folder_name: folder_name.map(str::to_owned),
                    })
                })
            }
        }
    }

    /// The Favorite as it was marked, in `space` as it is called now.
    fn in_space(&self, space: &Space) -> Self {
        let mut favorite = self.clone();
        match &mut favorite {
            Self::Folder(folder) => folder.space_name.clone_from(&space.name),
            Self::List(list) => list.space_name.clone_from(&space.name),
        }
        favorite
    }
}

impl FavoriteList {
    /// The List, as opening it selects it.
    pub fn selected(&self) -> SelectedList {
        SelectedList {
            list: self.list.clone(),
            space_name: self.space_name.clone(),
            folder_name: self.folder_name.clone(),
        }
    }
}

/// The List `list_id` of `content`, with the name of its Folder for a List in one.
fn find_list<'a>(content: &'a SpaceContent, list_id: &str) -> Option<(&'a List, Option<&'a str>)> {
    let in_folders = content.folders.iter().flat_map(|folder| {
        folder
            .lists
            .iter()
            .map(move |list| (list, Some(folder.name.as_str())))
    });
    let folderless = content.folderless_lists.iter().map(|list| (list, None));
    in_folders
        .chain(folderless)
        .find(|(list, _)| list.id == list_id)
}

#[cfg(test)]
pub(super) mod fixtures {
    use clickup::List;

    use super::{Favorite, FavoriteFolder, FavoriteList};

    /// The Folder `name` of the Space "Product", which takes its name as identifier.
    pub fn folder(name: &str) -> Favorite {
        Favorite::Folder(FavoriteFolder {
            id: name.to_owned(),
            name: name.to_owned(),
            space_id: "Product".to_owned(),
            space_name: "Product".to_owned(),
        })
    }

    /// The List `name` of the Space "Product", in no Folder, which takes its name as
    /// identifier.
    pub fn list(name: &str) -> Favorite {
        Favorite::List(FavoriteList {
            list: List {
                id: name.to_owned(),
                name: name.to_owned(),
                color: None,
            },
            space_id: "Product".to_owned(),
            space_name: "Product".to_owned(),
            folder_name: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use clickup::{Folder, List, Space, SpaceContent};

    use super::Favorite;
    use super::fixtures::{folder, list};

    fn product(name: &str) -> Space {
        Space {
            id: "Product".to_owned(),
            name: name.to_owned(),
            private: false,
            color: None,
            avatar_url: None,
        }
    }

    fn named_list(id: &str, name: &str) -> List {
        List {
            id: id.to_owned(),
            name: name.to_owned(),
            color: None,
        }
    }

    /// The content of "Product": the Folder "JA_ELAMAP" named `folder_name`, which holds the
    /// List "QA" named `list_name`.
    fn content(folder_name: &str, list_name: &str) -> SpaceContent {
        SpaceContent {
            folders: vec![Folder {
                id: "JA_ELAMAP".to_owned(),
                name: folder_name.to_owned(),
                lists: vec![named_list("QA", list_name)],
            }],
            folderless_lists: Vec::new(),
        }
    }

    #[test]
    fn shows_as_it_was_marked_until_the_content_of_its_space_loads() {
        let marked = folder("JA_ELAMAP");

        let current = marked.current(&[product("Product")], |_| None);

        assert_eq!(current, Some(marked));
    }

    #[test]
    fn takes_the_name_its_space_has_now() {
        let current = list("QA").current(&[product("Products")], |_| None);

        let Some(Favorite::List(current)) = current else {
            panic!("the List is a Favorite still");
        };
        assert_eq!(current.space_name, "Products");
    }

    #[test]
    fn a_folder_renamed_in_clickup_shows_its_new_name() {
        let content = content("JA ELAMAP", "QA");

        let current = folder("JA_ELAMAP").current(&[product("Product")], |_| Some(&content));

        assert_eq!(current.as_ref().map(Favorite::name), Some("JA ELAMAP"));
    }

    #[test]
    fn a_list_shows_the_folder_it_sits_in_now() {
        let content = content("JA_ELAMAP", "Testing");

        let current = list("QA").current(&[product("Product")], |_| Some(&content));

        let Some(Favorite::List(current)) = current else {
            panic!("the List is a Favorite still");
        };
        assert_eq!(current.list.name, "Testing");
        assert_eq!(current.folder_name.as_deref(), Some("JA_ELAMAP"));
    }

    #[test]
    fn a_folder_gone_from_the_loaded_content_of_its_space_is_gone() {
        let content = content("JA_ELAMAP", "QA");

        let current = folder("Molang").current(&[product("Product")], |_| Some(&content));

        assert_eq!(current, None);
    }

    #[test]
    fn a_list_gone_from_the_loaded_content_of_its_space_is_gone() {
        let content = content("JA_ELAMAP", "QA");

        let current = list("Development").current(&[product("Product")], |_| Some(&content));

        assert_eq!(current, None);
    }

    #[test]
    fn a_favorite_of_a_space_that_is_gone_is_gone() {
        assert_eq!(folder("JA_ELAMAP").current(&[], |_| None), None);
    }
}
