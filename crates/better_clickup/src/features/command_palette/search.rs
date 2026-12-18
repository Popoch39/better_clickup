//! What a query finds in the Command palette: the matching names, the likeliest first, grouped
//! by kind. No gpui and no network: the view hands in what the Session has in memory.

use std::collections::HashMap;
use std::sync::Arc;

use clickup::{Folder, List, Space, SpaceContent, Status, Workspace, WorkspaceOverview};

use super::task_index::IndexedTask;
use crate::favorites::Favorite;
use crate::fold::fold;
use crate::session::{SelectedList, SidebarRow};

/// How many results each group shows at most: the user refines by typing, not by scrolling.
const MAX_FAVORITES: usize = 5;
const MAX_TASKS: usize = 5;
const MAX_LISTS: usize = 5;
const MAX_FOLDERS: usize = 3;
const MAX_SPACES: usize = 3;
const MAX_WORKSPACES: usize = 3;
/// The actions the palette offers.
const ACTIONS: [PaletteAction; 1] = [PaletteAction::GoToInbox];

/// How many of the Tasks and of the Lists opened most recently show before anything is typed.
const MAX_RECENT_TASKS: usize = 3;
const MAX_RECENT_LISTS: usize = 2;

/// Everything the Command palette searches, gathered once from what the Session has in memory.
#[derive(Default)]
pub struct Catalog {
    /// The Tasks of the Workspace shown that the Task index has loaded, the most recently
    /// updated first.
    tasks: Vec<Arc<IndexedTask>>,
    /// The names of the Spaces of the Workspace shown, by identifier: a Task tells the
    /// identifier of its Space alone.
    space_names: HashMap<String, String>,
    /// The Lists of the Workspace shown, in the order of its hierarchy.
    lists: Vec<Entry<SelectedList>>,
    /// The Folders of the Workspace shown, in the order of its hierarchy.
    folders: Vec<Entry<FoundFolder>>,
    /// The Spaces of the Workspace shown, in the order ClickUp returns them.
    spaces: Vec<Entry<FoundSpace>>,
    /// Every Workspace of the Authorized User, in the order ClickUp returns them.
    workspaces: Vec<Entry<Workspace>>,
    /// The Folders and the Lists marked as Favorites in the Workspace shown, as results, the
    /// first marked first. They show in a group of their own, and not again with the others.
    favorites: Vec<Entry<SearchResult>>,
    /// The Tasks opened most recently in the Session, by identifier, the most recent first.
    recent_task_ids: Vec<String>,
    /// The Lists opened most recently in the Session, the most recent first.
    recent_lists: Vec<SelectedList>,
    /// What the palette can do, beside going to what it finds.
    actions: Vec<Entry<PaletteAction>>,
}

/// Something that can be found, with its name folded once, when it enters the catalog: a
/// keystroke then folds the query only.
struct Entry<T> {
    folded_name: String,
    item: T,
}

impl<T> Entry<T> {
    /// `name` reads the name `item` is found by.
    fn new(item: T, name: impl Fn(&T) -> &str) -> Self {
        Self {
            folded_name: fold(name(&item)),
            item,
        }
    }
}

/// A query as it is matched: its words, folded, a space between two.
struct Query {
    text: String,
}

/// How well a query matches a name, the best first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Rank {
    /// The query starts the name.
    StartsName,
    /// A word of the query starts a word of the name.
    StartsWord,
    /// Every word of the query is somewhere in the name.
    Elsewhere,
}

impl Rank {
    /// How many ranks there are.
    const COUNT: usize = 3;
}

impl Query {
    fn new(text: &str) -> Self {
        let folded = fold(text);
        let words: Vec<&str> = folded.split_whitespace().collect();
        Self {
            text: words.join(" "),
        }
    }

    fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    fn words(&self) -> impl Iterator<Item = &str> {
        self.text.split(' ')
    }

    /// How well the query matches `folded_name`; none unless every word appears in it, in
    /// any order.
    fn rank(&self, folded_name: &str) -> Option<Rank> {
        if !self.words().all(|word| folded_name.contains(word)) {
            return None;
        }
        let rank = if folded_name.starts_with(&self.text) {
            Rank::StartsName
        } else if self.words().any(|word| starts_a_word(word, folded_name)) {
            Rank::StartsWord
        } else {
            Rank::Elsewhere
        };
        Some(rank)
    }

    /// How well the query matches `task`, by its name or by its custom Task id, whichever
    /// matches best.
    fn rank_task(&self, task: &IndexedTask) -> Option<Rank> {
        let by_name = self.rank(task.folded_name());
        let by_custom_id = task
            .folded_custom_id()
            .and_then(|custom_id| self.rank(custom_id));
        by_name.into_iter().chain(by_custom_id).min()
    }
}

/// Whether `word` is in `name` where a word of it starts: at its start, or after anything that
/// is not a letter or a digit.
fn starts_a_word(word: &str, name: &str) -> bool {
    name.match_indices(word).any(|(index, _)| {
        name[..index]
            .chars()
            .next_back()
            .is_none_or(|before| !before.is_alphanumeric())
    })
}

impl Catalog {
    /// What can be found while `shown` is the Workspace shown among `workspaces`.
    /// `content_of` gives the content of a Space, by identifier, once it is loaded: until
    /// then the Space is found, and its Folders and Lists are not.
    pub fn new<'a>(
        workspaces: &[WorkspaceOverview],
        shown: Option<&WorkspaceOverview>,
        content_of: impl Fn(&str) -> Option<&'a SpaceContent>,
    ) -> Self {
        let spaces = shown
            .and_then(|shown| shown.spaces.as_deref().ok())
            .unwrap_or_default();
        let contents = || {
            spaces
                .iter()
                .filter_map(|space| Some((space, content_of(&space.id)?)))
        };
        let lists = contents()
            .flat_map(|(space, content)| lists_of(space, content))
            .map(|selected| Entry::new(selected, |selected| &selected.list.name))
            .collect();
        let folders = contents()
            .flat_map(|(space, content)| folders_of(space, content))
            .map(|folder| Entry::new(folder, |folder| &folder.name))
            .collect();
        let space_names = spaces
            .iter()
            .map(|space| (space.id.clone(), space.name.clone()))
            .collect();
        let workspace_name = shown.map(|shown| shown.workspace.name.as_str());
        let spaces = spaces
            .iter()
            .map(|space| FoundSpace {
                space: space.clone(),
                workspace_name: workspace_name.unwrap_or_default().to_owned(),
            })
            .map(|found| Entry::new(found, |found| &found.space.name))
            .collect();
        let workspaces = workspaces
            .iter()
            .map(|overview| Entry::new(overview.workspace.clone(), |workspace| &workspace.name))
            .collect();
        Self {
            tasks: Vec::new(),
            space_names,
            lists,
            folders,
            spaces,
            workspaces,
            favorites: Vec::new(),
            recent_task_ids: Vec::new(),
            recent_lists: Vec::new(),
            actions: actions(),
        }
    }

    /// Offers the `favorites` of the Workspace shown first, the first marked first, whether
    /// anything is typed or not.
    pub fn set_favorites(&mut self, favorites: &[Favorite]) {
        self.favorites = favorites
            .iter()
            .map(|favorite| Entry::new(favorite_result(favorite), SearchResult::name))
            .collect();
    }

    /// Whether the Folder or the List `id` is a Favorite, whose result shows in the group of
    /// the Favorites.
    fn is_favorite(&self, id: &str) -> bool {
        self.favorites
            .iter()
            .any(|entry| entry.item.id() == Some(id))
    }

    /// Searches `tasks` as well: the Tasks the Task index has loaded, the most recently
    /// updated first.
    pub fn set_tasks(&mut self, tasks: &[Arc<IndexedTask>]) {
        self.tasks.clear();
        self.tasks.extend_from_slice(tasks);
    }

    /// Offers the Tasks `task_ids` and the `lists` opened most recently, the most recent
    /// first, before anything is typed.
    pub fn set_recent<'a>(
        &mut self,
        task_ids: impl IntoIterator<Item = &'a str>,
        lists: impl IntoIterator<Item = &'a SelectedList>,
    ) {
        self.recent_task_ids = task_ids.into_iter().map(str::to_owned).collect();
        self.recent_lists = lists.into_iter().cloned().collect();
    }

    /// The results of `query`, grouped by kind.
    pub fn search(&self, query: &str) -> Results {
        let query = Query::new(query);
        if query.is_empty() {
            return self.recent();
        }
        let ranked_tasks = self
            .tasks
            .iter()
            .filter_map(|task| Some((query.rank_task(task)?, task.as_ref())));
        let tasks = best_first(ranked_tasks, MAX_TASKS)
            .map(|task| SearchResult::Task(self.found_task(task)));
        let favorites = matching(&query, &self.favorites, MAX_FAVORITES).cloned();
        let other_lists = self
            .lists
            .iter()
            .filter(|entry| !self.is_favorite(&entry.item.list.id));
        let lists =
            matching(&query, other_lists, MAX_LISTS).map(|list| SearchResult::List(list.clone()));
        let other_folders = self
            .folders
            .iter()
            .filter(|entry| !self.is_favorite(&entry.item.id));
        let folders = matching(&query, other_folders, MAX_FOLDERS)
            .map(|folder| SearchResult::Folder(folder.clone()));
        let spaces = matching(&query, &self.spaces, MAX_SPACES)
            .map(|found| SearchResult::Space(found.clone()));
        let workspaces = matching(&query, &self.workspaces, MAX_WORKSPACES)
            .map(|workspace| SearchResult::Workspace(workspace.clone()));
        let actions = matching(&query, &self.actions, ACTIONS.len())
            .map(|action| SearchResult::Action(*action));
        // In the order the groups show.
        let groups = [
            ResultGroup::new(GroupKind::Favorites, favorites),
            ResultGroup::new(GroupKind::Tasks, tasks),
            ResultGroup::new(GroupKind::Lists, lists),
            ResultGroup::new(GroupKind::Folders, folders),
            ResultGroup::new(GroupKind::Spaces, spaces),
            ResultGroup::new(GroupKind::Workspaces, workspaces),
            ResultGroup::new(GroupKind::Actions, actions),
        ];
        Results::new(groups)
    }

    /// What shows before anything is typed: the Favorites, the first marked first, then the
    /// Tasks and the Lists opened most recently, the most recent first. A Task the index no
    /// longer has is left out, and so is a List that shows with the Favorites.
    fn recent(&self) -> Results {
        let favorites = self
            .favorites
            .iter()
            .take(MAX_FAVORITES)
            .map(|entry| entry.item.clone());
        let tasks = self
            .recent_task_ids
            .iter()
            .filter_map(|task_id| self.indexed_task(task_id))
            .take(MAX_RECENT_TASKS)
            .map(|task| SearchResult::Task(self.found_task(task)));
        let lists = self
            .recent_lists
            .iter()
            .filter(|recent| !self.is_favorite(&recent.list.id))
            .take(MAX_RECENT_LISTS)
            .map(|list| SearchResult::List(list.clone()));
        Results::new([
            ResultGroup::new(GroupKind::Favorites, favorites),
            ResultGroup::new(GroupKind::RecentTasks, tasks),
            ResultGroup::new(GroupKind::Lists, lists),
        ])
    }

    /// The Task `task_id`, when the index has it.
    fn indexed_task(&self, task_id: &str) -> Option<&IndexedTask> {
        self.tasks
            .iter()
            .find(|indexed| indexed.task().id == task_id)
            .map(AsRef::as_ref)
    }

    /// `task` as a result: what its row shows, and the List choosing it opens. A Space the
    /// Workspace shown does not list gives no name.
    fn found_task(&self, task: &IndexedTask) -> FoundTask {
        let task = task.task();
        let space_name = self.space_names.get(&task.space_id);
        FoundTask {
            id: task.id.clone(),
            custom_id: task.custom_id.clone(),
            name: task.name.clone(),
            status: task.status.clone(),
            list: SelectedList {
                list: task.list.clone(),
                space_name: space_name.cloned().unwrap_or_default(),
                folder_name: task.folder.as_ref().map(|folder| folder.name.clone()),
            },
        }
    }
}

/// What the palette can do, as entries to find by their names.
fn actions() -> Vec<Entry<PaletteAction>> {
    ACTIONS
        .into_iter()
        .map(|action| Entry::new(action, |action| action.name()))
        .collect()
}

/// The `limit` items of `entries` that `query` matches best, the best matches first. Equal
/// matches keep the order of `entries`.
fn matching<'a, T: 'a>(
    query: &Query,
    entries: impl IntoIterator<Item = &'a Entry<T>>,
    limit: usize,
) -> impl Iterator<Item = &'a T> {
    best_first(
        entries
            .into_iter()
            .filter_map(|entry| Some((query.rank(&entry.folded_name)?, &entry.item))),
        limit,
    )
}

/// `favorite` as a result, which goes to it as any List or Folder found does.
fn favorite_result(favorite: &Favorite) -> SearchResult {
    match favorite {
        Favorite::List(favorite) => SearchResult::List(favorite.selected()),
        Favorite::Folder(folder) => SearchResult::Folder(FoundFolder {
            id: folder.id.clone(),
            name: folder.name.clone(),
            space_id: folder.space_id.clone(),
            space_name: folder.space_name.clone(),
        }),
    }
}

/// The `limit` best items of `ranked`, the best matches first. Equal matches keep their order.
///
/// One pass that keeps at most `limit` items of each rank, rather than sorting every match: a
/// short query matches most of the Tasks, and only a few show. It stops as soon as the best rank
/// is full, as no later item can come before those.
fn best_first<'a, T: 'a>(
    ranked: impl Iterator<Item = (Rank, &'a T)>,
    limit: usize,
) -> impl Iterator<Item = &'a T> {
    let mut kept: [Vec<&T>; Rank::COUNT] = Default::default();
    for (rank, item) in ranked {
        let of_rank = &mut kept[rank as usize];
        if of_rank.len() < limit {
            of_rank.push(item);
        }
        if kept[0].len() >= limit {
            break;
        }
    }
    kept.into_iter().flatten().take(limit)
}

/// The Lists of `space`, with where each one sits.
fn lists_of<'a>(
    space: &'a Space,
    content: &'a SpaceContent,
) -> impl Iterator<Item = SelectedList> + 'a {
    let selected = |list: &List, folder: Option<&Folder>| SelectedList {
        list: list.clone(),
        space_name: space.name.clone(),
        folder_name: folder.map(|folder| folder.name.clone()),
    };
    let in_folders = content.folders.iter().flat_map(move |folder| {
        folder
            .lists
            .iter()
            .map(move |list| selected(list, Some(folder)))
    });
    let folderless = content
        .folderless_lists
        .iter()
        .map(move |list| selected(list, None));
    in_folders.chain(folderless)
}

/// The Folders of `space`, with the Space each one sits in.
fn folders_of<'a>(
    space: &'a Space,
    content: &'a SpaceContent,
) -> impl Iterator<Item = FoundFolder> + 'a {
    content.folders.iter().map(|folder| FoundFolder {
        id: folder.id.clone(),
        name: folder.name.clone(),
        space_id: space.id.clone(),
        space_name: space.name.clone(),
    })
}

/// What a query found, by group, in the order the groups show.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Results {
    groups: Vec<ResultGroup>,
}

impl Results {
    /// `groups`, in their order, but for those that found nothing.
    fn new(groups: impl IntoIterator<Item = ResultGroup>) -> Self {
        Self {
            groups: groups
                .into_iter()
                .filter(|group| !group.results.is_empty())
                .collect(),
        }
    }

    /// The groups that found something.
    pub fn groups(&self) -> &[ResultGroup] {
        &self.groups
    }

    /// How many results show, every group together.
    pub fn count(&self) -> usize {
        self.groups.iter().map(|group| group.results.len()).sum()
    }

    /// The result at `index`, counting from the first one down across the groups.
    pub fn get(&self, index: usize) -> Option<&SearchResult> {
        self.groups
            .iter()
            .flat_map(|group| &group.results)
            .nth(index)
    }
}

/// The results of one kind, the likeliest first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResultGroup {
    pub kind: GroupKind,
    pub results: Vec<SearchResult>,
}

impl ResultGroup {
    fn new(kind: GroupKind, results: impl Iterator<Item = SearchResult>) -> Self {
        Self {
            kind,
            results: results.collect(),
        }
    }
}

/// The kinds of results, in the order their groups show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupKind {
    /// The Folders and the Lists marked as Favorites, whether anything is typed or not.
    Favorites,
    /// The Tasks opened most recently, before anything is typed.
    RecentTasks,
    Tasks,
    Lists,
    Folders,
    Spaces,
    Workspaces,
    /// What the palette can do, such as going to the Inbox.
    Actions,
}

/// Something the palette does, other than going to what it finds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaletteAction {
    GoToInbox,
}

impl PaletteAction {
    pub fn name(self) -> &'static str {
        match self {
            Self::GoToInbox => "Go to Inbox",
        }
    }
}

/// Something a query found, which the user can go to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SearchResult {
    Task(FoundTask),
    List(SelectedList),
    Folder(FoundFolder),
    Space(FoundSpace),
    Workspace(Workspace),
    Action(PaletteAction),
}

/// A Task a query found: what its row shows, and what choosing it opens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundTask {
    pub id: String,
    /// The custom Task id, such as `NW-142`, for a Task that has one.
    pub custom_id: Option<String>,
    pub name: String,
    /// The Status the Task is at, which its ring shows.
    pub status: Status,
    /// The List the Task belongs to, whose Board view shows it.
    pub list: SelectedList,
}

/// A Folder as a query finds it, with the Space it sits in: the one to expand to show it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundFolder {
    pub id: String,
    pub name: String,
    pub space_id: String,
    pub space_name: String,
}

/// A Space as a query finds it, with the Workspace it sits in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundSpace {
    pub space: Space,
    pub workspace_name: String,
}

impl FoundFolder {
    /// The row of the Folder in the sidebar, which going to the Folder reveals.
    pub fn row(&self) -> SidebarRow {
        SidebarRow::Folder {
            space_id: self.space_id.clone(),
            folder_id: self.id.clone(),
        }
    }
}

impl SearchResult {
    /// The identifier of the List or the Folder found; none for another kind, which cannot be
    /// a Favorite.
    fn id(&self) -> Option<&str> {
        match self {
            Self::List(selected) => Some(&selected.list.id),
            Self::Folder(folder) => Some(&folder.id),
            Self::Task(_) | Self::Space(_) | Self::Workspace(_) | Self::Action(_) => None,
        }
    }

    pub fn name(&self) -> &str {
        match self {
            Self::Task(task) => &task.name,
            Self::List(selected) => &selected.list.name,
            Self::Folder(folder) => &folder.name,
            Self::Space(found) => &found.space.name,
            Self::Workspace(workspace) => &workspace.name,
            Self::Action(action) => action.name(),
        }
    }

    /// Where the result sits, to tell two of the same name apart: the List of a Task, then its
    /// custom Task id when it has one; the Space of a List, then its Folder when it has one;
    /// the Space of a Folder; the Workspace of a Space.
    pub fn location(&self) -> Option<String> {
        match self {
            Self::Task(task) => Some(match &task.custom_id {
                Some(custom_id) => format!("{} \u{b7} {custom_id}", task.list.list.name),
                None => task.list.list.name.clone(),
            }),
            Self::List(selected) => Some(match &selected.folder_name {
                Some(folder_name) => format!("{} \u{203a} {folder_name}", selected.space_name),
                None => selected.space_name.clone(),
            }),
            Self::Folder(folder) => Some(folder.space_name.clone()),
            Self::Space(found) => Some(found.workspace_name.clone()),
            Self::Workspace(_) | Self::Action(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use clickup::{
        Folder, List, Space, SpaceContent, TaskFolder, Workspace, WorkspaceOverview, WorkspaceTask,
    };

    use super::{
        Catalog, FoundTask, GroupKind, PaletteAction, Rank, Results, SearchResult, best_first,
    };
    use crate::favorites::{Favorite, FavoriteFolder, FavoriteList};
    use crate::features::command_palette::fixtures::{last_page, task};
    use crate::features::command_palette::task_index::TaskIndex;
    use crate::session::{SelectedList, SidebarRow};

    /// A hierarchy as the Session holds it: the Workspaces with their Spaces, and the content of
    /// the Spaces that was loaded.
    #[derive(Default)]
    struct Hierarchy {
        workspaces: Vec<WorkspaceOverview>,
        contents: HashMap<String, SpaceContent>,
        /// The Tasks the index has loaded.
        tasks: Vec<WorkspaceTask>,
        /// The Tasks, by identifier, and the Lists opened most recently, the most recent first.
        recent_tasks: Vec<String>,
        recent_lists: Vec<SelectedList>,
        /// The Folders and the Lists marked as Favorites, the first marked first.
        favorites: Vec<Favorite>,
    }

    impl Hierarchy {
        /// Adds a Workspace of this name, with these Spaces by name. A Space takes its name as
        /// identifier.
        fn workspace(mut self, name: &str, spaces: &[&str]) -> Self {
            self.workspaces.push(WorkspaceOverview {
                workspace: Workspace {
                    id: name.to_owned(),
                    name: name.to_owned(),
                    color: None,
                    avatar_url: None,
                },
                spaces: Ok(spaces.iter().map(|name| space(name)).collect()),
            });
            self
        }

        /// Loads the content of the Space `space`: Folders with their Lists, then the Lists in
        /// no Folder.
        fn content(mut self, space: &str, folders: &[(&str, &[&str])], lists: &[&str]) -> Self {
            let content = SpaceContent {
                folders: folders
                    .iter()
                    .map(|(name, lists)| Folder {
                        id: (*name).to_owned(),
                        name: (*name).to_owned(),
                        lists: lists.iter().map(|name| list(name)).collect(),
                    })
                    .collect(),
                folderless_lists: lists.iter().map(|name| list(name)).collect(),
            };
            self.contents.insert(space.to_owned(), content);
            self
        }

        /// Loads these Tasks in the index of the Workspace shown.
        fn tasks(mut self, tasks: Vec<WorkspaceTask>) -> Self {
            self.tasks = tasks;
            self
        }

        /// Notes that the Tasks `task_ids` and the Lists `list_names` of the Space "Product" in
        /// no Folder were opened, the most recent first.
        fn recent(mut self, task_ids: &[&str], list_names: &[&str]) -> Self {
            self.recent_tasks = task_ids.iter().map(|id| (*id).to_owned()).collect();
            self.recent_lists = list_names.iter().map(|name| in_product(name)).collect();
            self
        }

        /// Marks these Favorites, the first first.
        fn favorites(mut self, favorites: Vec<Favorite>) -> Self {
            self.favorites = favorites;
            self
        }

        /// What the Command palette searches while the first Workspace is the one shown.
        fn catalog(&self) -> Catalog {
            let mut index = TaskIndex::default();
            index.show_workspace(Some("shown"));
            index.apply_page(last_page(self.tasks.clone()));
            let mut catalog = Catalog::new(&self.workspaces, self.workspaces.first(), |space_id| {
                self.contents.get(space_id)
            });
            catalog.set_tasks(index.tasks());
            catalog.set_recent(
                self.recent_tasks.iter().map(String::as_str),
                &self.recent_lists,
            );
            catalog.set_favorites(&self.favorites);
            catalog
        }

        fn search(&self, query: &str) -> Results {
            self.catalog().search(query)
        }
    }

    fn space(name: &str) -> Space {
        Space {
            id: name.to_owned(),
            name: name.to_owned(),
            private: false,
            color: None,
            avatar_url: None,
        }
    }

    fn list(name: &str) -> List {
        List {
            id: name.to_owned(),
            name: name.to_owned(),
            color: None,
        }
    }

    /// The List `name` of the Space "Product", in no Folder.
    fn in_product(name: &str) -> SelectedList {
        SelectedList {
            list: list(name),
            space_name: "Product".to_owned(),
            folder_name: None,
        }
    }

    /// The Folder `name` of the Space "Product", marked as a Favorite.
    fn favorite_folder(name: &str) -> Favorite {
        Favorite::Folder(FavoriteFolder {
            id: name.to_owned(),
            name: name.to_owned(),
            space_id: "Product".to_owned(),
            space_name: "Product".to_owned(),
        })
    }

    /// The List `name` of the Space "Product", in no Folder, marked as a Favorite.
    fn favorite_list(name: &str) -> Favorite {
        Favorite::List(FavoriteList {
            list: list(name),
            space_id: "Product".to_owned(),
            space_name: "Product".to_owned(),
            folder_name: None,
        })
    }

    fn kinds(results: &Results) -> Vec<GroupKind> {
        results.groups().iter().map(|group| group.kind).collect()
    }

    /// A Workspace with one Space, whose content is these Lists in no Folder.
    fn lists(names: &[&str]) -> Hierarchy {
        Hierarchy::default()
            .workspace("Northwind", &["Product"])
            .content("Product", &[], names)
    }

    /// The names of the results of the group `kind`, in the order shown.
    fn names(results: &Results, kind: GroupKind) -> Vec<&str> {
        results
            .groups()
            .iter()
            .filter(|group| group.kind == kind)
            .flat_map(|group| &group.results)
            .map(|result| result.name())
            .collect()
    }

    #[test]
    fn typing_inbox_offers_to_go_to_the_inbox() {
        let results = lists(&["Sprint 14"]).search("inbox");

        assert_eq!(names(&results, GroupKind::Actions), ["Go to Inbox"]);
        assert_eq!(
            results.get(0),
            Some(&SearchResult::Action(PaletteAction::GoToInbox))
        );
    }

    #[test]
    fn finds_the_lists_whose_name_contains_the_query() {
        let results = lists(&["Sprint 14", "Backlog", "Sprint 15"]).search("Sprint");

        assert_eq!(
            names(&results, GroupKind::Lists),
            ["Sprint 14", "Sprint 15"]
        );
    }

    #[test]
    fn a_group_with_no_match_is_not_shown() {
        let results = lists(&["Sprint 14", "Backlog"]).search("roadmap");

        assert_eq!(results.groups(), []);
    }

    #[test]
    fn an_empty_query_finds_nothing() {
        let hierarchy = lists(&["Sprint 14", "Backlog"]);

        assert_eq!(hierarchy.search("").groups(), []);
        assert_eq!(hierarchy.search("  ").groups(), []);
    }

    #[test]
    fn matches_whatever_the_case() {
        let results = lists(&["Sprint 14", "BACKLOG"]).search("sPRINT");

        assert_eq!(names(&results, GroupKind::Lists), ["Sprint 14"]);
        let results = lists(&["Sprint 14", "BACKLOG"]).search("backlog");

        assert_eq!(names(&results, GroupKind::Lists), ["BACKLOG"]);
    }

    #[test]
    fn matches_whatever_the_accents() {
        let hierarchy = lists(&["Résumé", "Resume"]);

        let plain = hierarchy.search("resume");
        let accented = hierarchy.search("résumé");

        assert_eq!(names(&plain, GroupKind::Lists), ["Résumé", "Resume"]);
        assert_eq!(names(&accented, GroupKind::Lists), ["Résumé", "Resume"]);
    }

    #[test]
    fn folds_the_accents_of_latin_letters() {
        let accented = [
            "Élèves à Zürich",
            "Smörgåsbord",
            "Łódź",
            "Straße",
            "Cœur",
            "Señor Ñandú",
            "Çà et là",
            // An accent typed apart from its letter.
            "Cafe\u{301}",
        ];
        let plain = [
            "eleves a zurich",
            "smorgasbord",
            "lodz",
            "strasse",
            "coeur",
            "senor nandu",
            "ca et la",
            "cafe",
        ];
        let hierarchy = lists(&accented);

        for (query, name) in plain.into_iter().zip(accented) {
            let results = hierarchy.search(query);
            assert_eq!(names(&results, GroupKind::Lists), [name], "{query}");
        }
    }

    #[test]
    fn matches_when_every_word_of_the_query_appears_in_any_order() {
        let hierarchy = lists(&["Sprint 14 planning", "Sprint 15 planning", "Planning"]);

        let results = hierarchy.search("plan  14 sprint");

        assert_eq!(names(&results, GroupKind::Lists), ["Sprint 14 planning"]);
    }

    #[test]
    fn lists_come_in_the_order_of_the_hierarchy_with_where_they_sit() {
        let hierarchy = Hierarchy::default()
            .workspace("Northwind", &["Product", "Marketing"])
            .content(
                "Product",
                &[
                    ("Desktop app", &["Plan A", "Plan B"]),
                    ("Design system", &["Plan C"]),
                ],
                &["Plan D"],
            )
            .content("Marketing", &[], &["Plan E"]);

        let results = hierarchy.search("plan");

        let found: Vec<(&str, Option<String>)> = results
            .groups()
            .iter()
            .flat_map(|group| &group.results)
            .map(|result| (result.name(), result.location()))
            .collect();
        let sits = |location: &str| Some(location.to_owned());
        assert_eq!(
            found,
            [
                ("Plan A", sits("Product › Desktop app")),
                ("Plan B", sits("Product › Desktop app")),
                ("Plan C", sits("Product › Design system")),
                ("Plan D", sits("Product")),
                ("Plan E", sits("Marketing")),
            ]
        );
    }

    #[test]
    fn finds_only_the_lists_of_the_workspace_shown_whose_space_is_loaded() {
        let hierarchy = Hierarchy::default()
            .workspace("Northwind", &["Product", "Marketing"])
            .workspace("Side projects", &["Garden"])
            .content("Product", &[], &["Plan A"])
            // The content of Marketing is not loaded.
            .content("Garden", &[], &["Plan B"]);

        let results = hierarchy.search("plan");

        assert_eq!(names(&results, GroupKind::Lists), ["Plan A"]);
    }

    #[test]
    fn finds_the_workspaces_whose_name_matches_after_the_lists() {
        let hierarchy = Hierarchy::default()
            .workspace("Northwind", &["Product"])
            .workspace("Side projects", &[])
            .workspace("North star", &[])
            .content("Product", &[], &["North region"]);

        let results = hierarchy.search("north");

        let kinds: Vec<GroupKind> = results.groups().iter().map(|group| group.kind).collect();
        assert_eq!(kinds, [GroupKind::Lists, GroupKind::Workspaces]);
        assert_eq!(names(&results, GroupKind::Lists), ["North region"]);
        assert_eq!(
            names(&results, GroupKind::Workspaces),
            ["Northwind", "North star"]
        );
    }

    #[test]
    fn finds_the_folders_whose_name_matches_with_the_space_they_sit_in() {
        let hierarchy = Hierarchy::default()
            .workspace("Northwind", &["Product", "Marketing"])
            .content(
                "Product",
                &[("Desktop app", &["Sprint 14"]), ("Design system", &[])],
                &[],
            )
            .content("Marketing", &[("Desktop ads", &[])], &[]);

        let results = hierarchy.search("desktop");

        let found: Vec<(&str, Option<String>)> = results
            .groups()
            .iter()
            .filter(|group| group.kind == GroupKind::Folders)
            .flat_map(|group| &group.results)
            .map(|result| (result.name(), result.location()))
            .collect();
        assert_eq!(
            found,
            [
                ("Desktop app", Some("Product".to_owned())),
                ("Desktop ads", Some("Marketing".to_owned())),
            ]
        );
    }

    #[test]
    fn going_to_a_folder_reveals_its_row_under_its_space() {
        let hierarchy = Hierarchy::default()
            .workspace("Northwind", &["Product"])
            .content("Product", &[("Desktop app", &[])], &[]);

        let results = hierarchy.search("desktop");

        let Some(SearchResult::Folder(folder)) = results.get(0) else {
            panic!("expected a Folder, found {:?}", results.get(0));
        };
        assert_eq!(
            folder.row(),
            SidebarRow::Folder {
                space_id: "Product".to_owned(),
                folder_id: "Desktop app".to_owned(),
            }
        );
    }

    #[test]
    fn finds_the_spaces_of_the_workspace_shown_whether_or_not_their_content_is_loaded() {
        let hierarchy = Hierarchy::default()
            .workspace("Northwind", &["Product", "Production line", "Marketing"])
            .workspace("Side projects", &["Prototypes"])
            // The content of Production line is not loaded.
            .content("Product", &[], &["Backlog"]);

        let results = hierarchy.search("pro");

        assert_eq!(
            names(&results, GroupKind::Spaces),
            ["Product", "Production line"]
        );
    }

    #[test]
    fn a_space_shows_the_workspace_it_sits_in() {
        let hierarchy = Hierarchy::default()
            .workspace("Northwind", &["Product"])
            .workspace("Side projects", &[]);

        let results = hierarchy.search("product");

        let location = results.get(0).and_then(SearchResult::location);
        assert_eq!(location.as_deref(), Some("Northwind"));
    }

    #[test]
    fn the_groups_show_in_the_order_lists_folders_spaces_workspaces() {
        let hierarchy = Hierarchy::default()
            .workspace("Plans", &["Planning"])
            .content("Planning", &[("Plan archive", &["Plan A"])], &[]);

        let results = hierarchy.search("plan");

        let kinds: Vec<GroupKind> = results.groups().iter().map(|group| group.kind).collect();
        assert_eq!(
            kinds,
            [
                GroupKind::Lists,
                GroupKind::Folders,
                GroupKind::Spaces,
                GroupKind::Workspaces
            ]
        );
    }

    #[test]
    fn shows_at_most_three_folders_and_three_spaces_the_best_matches() {
        let hierarchy = Hierarchy::default()
            .workspace(
                "Northwind",
                &["Plans 1", "Our plans", "Plans 2", "Plans 3", "Plans 4"],
            )
            .content(
                "Plans 1",
                &[
                    ("Plan A", &[]),
                    ("My plan", &[]),
                    ("Plan B", &[]),
                    ("Plan C", &[]),
                    ("Plan D", &[]),
                ],
                &[],
            );

        let results = hierarchy.search("plan");

        assert_eq!(
            names(&results, GroupKind::Folders),
            ["Plan A", "Plan B", "Plan C"]
        );
        assert_eq!(
            names(&results, GroupKind::Spaces),
            ["Plans 1", "Plans 2", "Plans 3"]
        );
    }

    #[test]
    fn a_space_without_its_content_hides_its_folders_and_lists_and_nothing_else() {
        let hierarchy = Hierarchy::default()
            .workspace("Northwind", &["Plans", "Planning"])
            // The content of Planning failed to load: the Session has none for it.
            .content("Plans", &[("Plan archive", &["Plan A"])], &["Plan B"]);

        let results = hierarchy.search("plan");

        assert_eq!(names(&results, GroupKind::Lists), ["Plan A", "Plan B"]);
        assert_eq!(names(&results, GroupKind::Folders), ["Plan archive"]);
        assert_eq!(names(&results, GroupKind::Spaces), ["Plans", "Planning"]);
    }

    #[test]
    fn a_name_the_query_starts_comes_first_then_a_word_it_starts_then_the_rest() {
        let hierarchy = lists(&["Resprint", "Pre-sprint notes", "Design sprint", "Sprint 14"]);

        let results = hierarchy.search("sprint");

        assert_eq!(
            names(&results, GroupKind::Lists),
            ["Sprint 14", "Pre-sprint notes", "Design sprint", "Resprint"]
        );
    }

    #[test]
    fn a_query_of_several_words_ranks_on_the_whole_query_then_on_any_of_its_words() {
        let hierarchy = lists(&[
            "Redesign blueprint 14",
            "Blueprint 14 design",
            "Design 14 notes",
        ]);

        let results = hierarchy.search("design 14");

        assert_eq!(
            names(&results, GroupKind::Lists),
            [
                "Design 14 notes",
                "Redesign blueprint 14",
                "Blueprint 14 design",
            ]
        );
        let results = hierarchy.search("print sign");
        assert_eq!(
            names(&results, GroupKind::Lists),
            ["Redesign blueprint 14", "Blueprint 14 design"]
        );
    }

    #[test]
    fn equal_matches_keep_the_order_of_the_hierarchy() {
        let hierarchy = Hierarchy::default()
            .workspace("Zeta plans", &["Product"])
            .workspace("Alpha plans", &[])
            .content("Product", &[], &["Plan B", "Plan A", "Plan C"]);

        let results = hierarchy.search("plan");

        assert_eq!(
            names(&results, GroupKind::Lists),
            ["Plan B", "Plan A", "Plan C"]
        );
        assert_eq!(
            names(&results, GroupKind::Workspaces),
            ["Zeta plans", "Alpha plans"]
        );
    }

    #[test]
    fn shows_at_most_five_lists_and_three_workspaces_the_best_matches() {
        let hierarchy = Hierarchy::default()
            .workspace("Plans 1", &["Product"])
            .workspace("Plans 2", &[])
            .workspace("Plans 3", &[])
            .workspace("Our plans", &[])
            .workspace("Plans 4", &[])
            .content(
                "Product",
                &[],
                &[
                    "Plan 1", "Plan 2", "Plan 3", "Plan 4", "My plan", "Plan 5", "Plan 6",
                ],
            );

        let results = hierarchy.search("plan");

        assert_eq!(
            names(&results, GroupKind::Lists),
            ["Plan 1", "Plan 2", "Plan 3", "Plan 4", "Plan 5"]
        );
        assert_eq!(
            names(&results, GroupKind::Workspaces),
            ["Plans 1", "Plans 2", "Plans 3"]
        );
    }

    #[test]
    fn counts_the_results_shown_and_reads_them_across_groups() {
        let hierarchy = Hierarchy::default()
            .workspace("Northwind", &["Product"])
            .content("Product", &[], &["North region", "North pole", "South"]);

        let results = hierarchy.search("north");

        assert_eq!(results.count(), 3);
        let across: Vec<Option<&str>> = (0..4)
            .map(|index| results.get(index).map(|result| result.name()))
            .collect();
        assert_eq!(
            across,
            [
                Some("North region"),
                Some("North pole"),
                Some("Northwind"),
                None
            ]
        );
        assert_eq!(hierarchy.search("nothing").count(), 0);
    }

    /// A Workspace with the Space "Product", whose index has loaded `tasks`.
    fn tasks(tasks: Vec<WorkspaceTask>) -> Hierarchy {
        Hierarchy::default()
            .workspace("Northwind", &["Product"])
            .tasks(tasks)
    }

    /// The Tasks found, in the order shown.
    fn found_tasks(results: &Results) -> Vec<&FoundTask> {
        results
            .groups()
            .iter()
            .flat_map(|group| &group.results)
            .filter_map(|result| match result {
                SearchResult::Task(task) => Some(task),
                SearchResult::List(_)
                | SearchResult::Folder(_)
                | SearchResult::Space(_)
                | SearchResult::Workspace(_)
                | SearchResult::Action(_) => None,
            })
            .collect()
    }

    fn with_custom_id(custom_id: &str, task: WorkspaceTask) -> WorkspaceTask {
        WorkspaceTask {
            custom_id: Some(custom_id.to_owned()),
            ..task
        }
    }

    #[test]
    fn finds_the_tasks_whose_name_matches_before_the_lists_and_the_workspaces() {
        let hierarchy = Hierarchy::default()
            .workspace("Northwind", &["Product"])
            .content("Product", &[], &["North region"])
            .tasks(vec![task("Map the north", 20), task("Fix login", 10)]);

        let results = hierarchy.search("north");

        let kinds: Vec<GroupKind> = results.groups().iter().map(|group| group.kind).collect();
        assert_eq!(
            kinds,
            [GroupKind::Tasks, GroupKind::Lists, GroupKind::Workspaces]
        );
        assert_eq!(names(&results, GroupKind::Tasks), ["Map the north"]);
    }

    #[test]
    fn finds_a_task_by_its_custom_task_id() {
        let hierarchy = tasks(vec![
            with_custom_id("NW-142", task("Offline sync", 20)),
            with_custom_id("NW-151", task("Fix avatar flicker", 10)),
            task("Write docs", 5),
        ]);

        let whole = hierarchy.search("nw-142");
        let part = hierarchy.search("NW 15");

        assert_eq!(names(&whole, GroupKind::Tasks), ["Offline sync"]);
        assert_eq!(names(&part, GroupKind::Tasks), ["Fix avatar flicker"]);
    }

    #[test]
    fn a_task_matches_whatever_the_case_and_the_accents_of_its_name() {
        let hierarchy = tasks(vec![task("R\u{e9}diger le R\u{c9}SUM\u{c9}", 10)]);

        let results = hierarchy.search("resume redig");

        assert_eq!(
            names(&results, GroupKind::Tasks),
            ["R\u{e9}diger le R\u{c9}SUM\u{c9}"]
        );
    }

    #[test]
    fn tasks_that_match_as_well_go_to_the_most_recently_updated() {
        let hierarchy = tasks(vec![
            task("Plan the launch", 10),
            task("Replan", 40),
            task("Plan the sprint", 30),
            task("Plan the offsite", 20),
        ]);

        let results = hierarchy.search("plan");

        assert_eq!(
            names(&results, GroupKind::Tasks),
            [
                "Plan the sprint",
                "Plan the offsite",
                "Plan the launch",
                "Replan"
            ]
        );
    }

    #[test]
    fn a_task_found_by_its_custom_task_id_ranks_as_one_found_by_its_name() {
        let hierarchy = tasks(vec![
            task("Renew the NW-1 licence", 30),
            with_custom_id("NW-1", task("Offline sync", 20)),
        ]);

        let results = hierarchy.search("nw-1");

        assert_eq!(
            names(&results, GroupKind::Tasks),
            ["Offline sync", "Renew the NW-1 licence"]
        );
    }

    #[test]
    fn shows_at_most_five_tasks_the_best_matches() {
        let hierarchy = tasks(vec![
            task("Plan 1", 70),
            task("Our plan", 60),
            task("Plan 2", 50),
            task("Plan 3", 40),
            task("Plan 4", 30),
            task("Plan 5", 20),
            task("Plan 6", 10),
        ]);

        let results = hierarchy.search("plan");

        assert_eq!(
            names(&results, GroupKind::Tasks),
            ["Plan 1", "Plan 2", "Plan 3", "Plan 4", "Plan 5"]
        );
        assert_eq!(results.count(), 5);
    }

    #[test]
    fn a_task_shows_its_list_then_its_custom_task_id_when_it_has_one() {
        let hierarchy = tasks(vec![
            with_custom_id("NW-142", task("Offline sync", 20)),
            task("Offline mode", 10),
        ]);

        let results = hierarchy.search("offline");

        let shown: Vec<(&str, Option<String>)> = results
            .groups()
            .iter()
            .flat_map(|group| &group.results)
            .map(|result| (result.name(), result.location()))
            .collect();
        assert_eq!(
            shown,
            [
                ("Offline sync", Some("Sprint 14 \u{b7} NW-142".to_owned())),
                ("Offline mode", Some("Sprint 14".to_owned())),
            ]
        );
    }

    /// A Workspace whose Space 790 is named "Product".
    fn northwind() -> Hierarchy {
        let mut hierarchy = Hierarchy::default();
        hierarchy.workspaces.push(WorkspaceOverview {
            workspace: Workspace {
                id: "333".to_owned(),
                name: "Northwind".to_owned(),
                color: None,
                avatar_url: None,
            },
            spaces: Ok(vec![Space {
                id: "790".to_owned(),
                ..space("Product")
            }]),
        });
        hierarchy
    }

    /// The Task 9hx "Offline sync", in the List 900 "Sprint 14" of the Folder "Desktop app",
    /// in the Space `space_id`.
    fn offline_sync(space_id: &str) -> WorkspaceTask {
        WorkspaceTask {
            id: "9hx".to_owned(),
            list: List {
                id: "900".to_owned(),
                name: "Sprint 14".to_owned(),
                color: None,
            },
            folder: Some(TaskFolder {
                id: "457".to_owned(),
                name: "Desktop app".to_owned(),
            }),
            space_id: space_id.to_owned(),
            ..task("Offline sync", 20)
        }
    }

    fn sprint_14(space_name: &str, folder_name: Option<&str>) -> SelectedList {
        SelectedList {
            list: List {
                id: "900".to_owned(),
                name: "Sprint 14".to_owned(),
                color: None,
            },
            space_name: space_name.to_owned(),
            folder_name: folder_name.map(str::to_owned),
        }
    }

    #[test]
    fn a_task_found_tells_what_to_open_and_its_status() {
        let results = northwind().tasks(vec![offline_sync("790")]).search("sync");

        let expected = FoundTask {
            id: "9hx".to_owned(),
            custom_id: None,
            name: "Offline sync".to_owned(),
            status: offline_sync("790").status,
            list: sprint_14("Product", Some("Desktop app")),
        };
        assert_eq!(found_tasks(&results), [&expected]);
    }

    #[test]
    fn a_task_of_a_folderless_list_opens_a_list_in_no_folder() {
        let folderless = WorkspaceTask {
            folder: None,
            ..offline_sync("790")
        };

        let results = northwind().tasks(vec![folderless]).search("sync");

        let lists: Vec<&SelectedList> = found_tasks(&results)
            .into_iter()
            .map(|task| &task.list)
            .collect();
        assert_eq!(lists, [&sprint_14("Product", None)]);
    }

    #[test]
    fn a_task_whose_space_is_not_listed_is_found_without_the_name_of_its_space() {
        let results = northwind().tasks(vec![offline_sync("791")]).search("sync");

        let lists: Vec<&SelectedList> = found_tasks(&results)
            .into_iter()
            .map(|task| &task.list)
            .collect();
        assert_eq!(lists, [&sprint_14("", Some("Desktop app"))]);
    }

    /// A Workspace whose index has loaded three Tasks, and whose Space "Product" holds three
    /// Lists.
    fn worked_on() -> Hierarchy {
        lists(&["Sprint 14", "Backlog", "Roadmap"]).tasks(vec![
            task("Fix login", 30),
            task("Write docs", 20),
            task("Offline sync", 10),
        ])
    }

    #[test]
    fn an_empty_query_shows_the_tasks_then_the_lists_opened_most_recently() {
        let hierarchy = worked_on().recent(&["Write docs", "Fix login"], &["Backlog", "Sprint 14"]);

        let results = hierarchy.search("");

        let kinds: Vec<GroupKind> = results.groups().iter().map(|group| group.kind).collect();
        assert_eq!(kinds, [GroupKind::RecentTasks, GroupKind::Lists]);
        assert_eq!(
            names(&results, GroupKind::RecentTasks),
            ["Write docs", "Fix login"]
        );
        assert_eq!(names(&results, GroupKind::Lists), ["Backlog", "Sprint 14"]);
    }

    #[test]
    fn an_empty_query_shows_at_most_three_tasks_and_two_lists_the_most_recent() {
        let hierarchy = worked_on()
            .tasks(vec![
                task("Task 1", 40),
                task("Task 2", 30),
                task("Task 3", 20),
                task("Task 4", 10),
            ])
            .recent(
                &["Task 4", "Task 3", "Task 2", "Task 1"],
                &["Roadmap", "Backlog", "Sprint 14"],
            );

        let results = hierarchy.search(" ");

        assert_eq!(
            names(&results, GroupKind::RecentTasks),
            ["Task 4", "Task 3", "Task 2"]
        );
        assert_eq!(names(&results, GroupKind::Lists), ["Roadmap", "Backlog"]);
        assert_eq!(results.count(), 5);
    }

    #[test]
    fn a_recent_task_gone_from_the_index_is_not_shown() {
        let hierarchy = worked_on().recent(
            &["Write docs", "Closed since", "Fix login", "Offline sync"],
            &[],
        );

        let results = hierarchy.search("");

        assert_eq!(
            names(&results, GroupKind::RecentTasks),
            ["Write docs", "Fix login", "Offline sync"]
        );
    }

    #[test]
    fn a_group_of_recent_items_with_nothing_to_show_is_not_shown() {
        let only_lists = worked_on().recent(&["Closed since"], &["Backlog"]);
        let only_tasks = worked_on().recent(&["Fix login"], &[]);

        let kinds = |results: Results| -> Vec<GroupKind> {
            results.groups().iter().map(|group| group.kind).collect()
        };
        assert_eq!(kinds(only_lists.search("")), [GroupKind::Lists]);
        assert_eq!(kinds(only_tasks.search("")), [GroupKind::RecentTasks]);
    }

    #[test]
    fn a_recent_item_is_the_same_result_as_the_one_a_query_finds() {
        let hierarchy = worked_on().recent(&["Offline sync"], &["Backlog"]);

        let recent = hierarchy.search("");

        let found_task = hierarchy.search("offline sync");
        let found_list = hierarchy.search("backlog");
        assert_eq!(recent.get(0), found_task.get(0));
        assert_eq!(recent.get(1), found_list.get(0));
    }

    #[test]
    fn a_query_shows_its_results_in_place_of_the_recent_items() {
        let hierarchy = worked_on().recent(&["Write docs"], &["Backlog"]);

        let results = hierarchy.search("sprint");

        let kinds: Vec<GroupKind> = results.groups().iter().map(|group| group.kind).collect();
        assert_eq!(kinds, [GroupKind::Lists]);
        assert_eq!(names(&results, GroupKind::Lists), ["Sprint 14"]);
    }

    #[test]
    fn an_empty_query_shows_the_favorites_first_in_the_order_they_were_marked() {
        let hierarchy = worked_on()
            .recent(&["Write docs"], &["Backlog"])
            .favorites(vec![
                favorite_folder("JA_ELAMAP"),
                favorite_list("Sprint 14"),
            ]);

        let results = hierarchy.search("");

        assert_eq!(
            kinds(&results),
            [
                GroupKind::Favorites,
                GroupKind::RecentTasks,
                GroupKind::Lists
            ]
        );
        assert_eq!(
            names(&results, GroupKind::Favorites),
            ["JA_ELAMAP", "Sprint 14"]
        );
    }

    #[test]
    fn a_recent_list_that_is_a_favorite_shows_with_the_favorites_only() {
        let hierarchy = worked_on()
            .recent(&[], &["Sprint 14", "Backlog"])
            .favorites(vec![favorite_list("Sprint 14")]);

        let results = hierarchy.search("");

        assert_eq!(names(&results, GroupKind::Favorites), ["Sprint 14"]);
        assert_eq!(names(&results, GroupKind::Lists), ["Backlog"]);
    }

    #[test]
    fn a_query_finds_the_favorites_before_every_other_group() {
        let hierarchy = Hierarchy::default()
            .workspace("Plans", &["Product"])
            .content("Product", &[("Plan archive", &["Plan A"])], &["Plan B"])
            .tasks(vec![task("Plan the launch", 10)])
            .favorites(vec![favorite_list("Plan B")]);

        let results = hierarchy.search("plan");

        assert_eq!(kinds(&results)[0], GroupKind::Favorites);
        assert_eq!(names(&results, GroupKind::Favorites), ["Plan B"]);
    }

    #[test]
    fn a_favorite_found_does_not_show_again_among_the_lists_or_the_folders() {
        let hierarchy = Hierarchy::default()
            .workspace("Northwind", &["Product"])
            .content("Product", &[("JA_ELAMAP", &["JA QA"])], &["JA Sprint"])
            .favorites(vec![
                favorite_folder("JA_ELAMAP"),
                favorite_list("JA Sprint"),
            ]);

        let results = hierarchy.search("ja");

        assert_eq!(
            names(&results, GroupKind::Favorites),
            ["JA_ELAMAP", "JA Sprint"]
        );
        assert_eq!(names(&results, GroupKind::Lists), ["JA QA"]);
        assert_eq!(names(&results, GroupKind::Folders), [] as [&str; 0]);
    }

    #[test]
    fn a_favorite_is_found_before_the_content_of_its_space_loads() {
        let hierarchy = Hierarchy::default()
            .workspace("Northwind", &["Product"])
            .favorites(vec![favorite_folder("JA_ELAMAP")]);

        let results = hierarchy.search("elamap");

        assert_eq!(names(&results, GroupKind::Favorites), ["JA_ELAMAP"]);
    }

    #[test]
    fn a_favorite_folder_found_goes_to_its_folder_as_a_folder_found_does() {
        let hierarchy = Hierarchy::default()
            .workspace("Northwind", &["Product"])
            .favorites(vec![favorite_folder("JA_ELAMAP")]);

        let results = hierarchy.search("ja");

        let Some(SearchResult::Folder(folder)) = results.get(0) else {
            panic!("the Favorite is a Folder found");
        };
        assert_eq!(
            folder.row(),
            SidebarRow::Folder {
                space_id: "Product".to_owned(),
                folder_id: "JA_ELAMAP".to_owned(),
            }
        );
    }

    #[test]
    fn keeps_the_best_matches_first_up_to_the_limit_in_their_order() {
        let ranked = [
            (Rank::Elsewhere, "a"),
            (Rank::StartsName, "b"),
            (Rank::StartsWord, "c"),
            (Rank::StartsName, "d"),
            (Rank::StartsWord, "e"),
        ];

        let best: Vec<&str> = best_first(ranked.iter().map(|(rank, item)| (*rank, item)), 3)
            .copied()
            .collect();

        assert_eq!(best, ["b", "d", "c"]);
    }
}
