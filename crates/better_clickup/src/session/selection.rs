//! What the user picked in the shell: the Workspace the sidebar shows, the Spaces and the Folders
//! it expands and the page the main area opens, a List or a Folder.

use std::collections::{HashMap, HashSet};

use clickup::{Folder, List, WorkspaceOverview};

/// The Workspace, the Spaces, the Folders and the page picked since the Session opened. Ending
/// the Session drops it.
#[derive(Default)]
pub struct Selection {
    /// The Workspace the user picked. Until then, or once it is gone, the first one is shown.
    workspace_id: Option<String>,
    /// The page the main area opens. Boxed, so that the Session state stays small while none
    /// is open.
    page: Option<Box<OpenPage>>,
    /// The Spaces expanded at least once in the sidebar, by identifier, with whether each one
    /// still is. A Space is collapsed until then.
    space_expansions: HashMap<String, bool>,
    /// The Folders the user expanded in the sidebar, by identifier. A Folder is collapsed until
    /// then.
    expanded_folder_ids: HashSet<String>,
}

/// A row of the tree of the sidebar that can be revealed: a Space, or a Folder under its Space.
/// A Space has no page of its own, so going to one shows where it is in the sidebar; going to a
/// Folder opens its Folder page as well.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SidebarRow {
    Space { space_id: String },
    Folder { space_id: String, folder_id: String },
}

impl SidebarRow {
    /// The Space of the row: the Space itself, or the one its Folder sits in.
    pub fn space_id(&self) -> &str {
        match self {
            Self::Space { space_id } | Self::Folder { space_id, .. } => space_id,
        }
    }
}

/// The page the main area opens: the Board view of a List, or the Folder page of a Folder.
enum OpenPage {
    List(OpenList),
    Folder(SelectedFolder),
}

/// The List the main area opens, as the selection holds it.
struct OpenList {
    selected: SelectedList,
    /// The Task of the List whose drawer was asked for from outside its Board view, until that
    /// view takes it.
    task_to_open: Option<TaskToOpen>,
}

/// A Task asked for from outside its Board view, such as from the Command palette, with the
/// Comment of it to bring into view, such as from a Notification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskToOpen {
    pub task_id: String,
    pub comment_id: Option<String>,
}

/// The List the main area opens, with the names of where it sits, for its path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectedList {
    pub list: List,
    pub space_name: String,
    /// The Folder of the List, for a List in a Folder.
    pub folder_name: Option<String>,
}

/// The Folder the main area opens, with its Lists as the content of its Space had them, and the
/// Space it sits in, for its path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectedFolder {
    pub folder: Folder,
    pub space_id: String,
    pub space_name: String,
}

impl Selection {
    /// The Workspace the sidebar shows among `workspaces`.
    pub fn shown_workspace<'a>(
        &self,
        workspaces: &'a [WorkspaceOverview],
    ) -> Option<&'a WorkspaceOverview> {
        let selected = self.workspace_id.as_deref().and_then(|id| {
            workspaces
                .iter()
                .find(|overview| overview.workspace.id == id)
        });
        selected.or_else(|| workspaces.first())
    }

    /// Shows the Workspace `workspace_id` of `workspaces`, and tells whether that switched
    /// to another Workspace than the one shown. Switching closes the open page, which belongs to
    /// the one shown.
    pub fn select_workspace(
        &mut self,
        workspace_id: &str,
        workspaces: &[WorkspaceOverview],
    ) -> bool {
        let listed = workspaces
            .iter()
            .any(|overview| overview.workspace.id == workspace_id);
        if !listed {
            return false;
        }
        let shown = self
            .shown_workspace(workspaces)
            .map(|overview| overview.workspace.id.as_str());
        let switched = shown != Some(workspace_id);
        if switched {
            self.page = None;
        }
        self.workspace_id = Some(workspace_id.to_owned());
        switched
    }

    pub fn selected_list(&self) -> Option<&SelectedList> {
        match self.page.as_deref()? {
            OpenPage::List(open) => Some(&open.selected),
            OpenPage::Folder(_) => None,
        }
    }

    pub fn selected_folder(&self) -> Option<&SelectedFolder> {
        match self.page.as_deref()? {
            OpenPage::Folder(folder) => Some(folder),
            OpenPage::List(_) => None,
        }
    }

    /// Opens the Folder page of `folder` in the main area, in place of the page open.
    pub fn select_folder(&mut self, folder: SelectedFolder) {
        self.page = Some(Box::new(OpenPage::Folder(folder)));
    }

    /// Opens `list` in the main area, with no Task of it to open.
    pub fn select_list(&mut self, list: SelectedList) {
        self.open(list, None);
    }

    /// Opens `list` in the main area, and asks its Board view for the drawer of its Task
    /// `task_id`.
    pub fn open_task(&mut self, list: SelectedList, task_id: &str) {
        self.open(
            list,
            Some(TaskToOpen {
                task_id: task_id.to_owned(),
                comment_id: None,
            }),
        );
    }

    /// Opens `list` in the main area, and asks its Board view for its Task `task_id` with its
    /// Comment `comment_id` in view.
    pub fn open_comment(&mut self, list: SelectedList, task_id: &str, comment_id: &str) {
        self.open(
            list,
            Some(TaskToOpen {
                task_id: task_id.to_owned(),
                comment_id: Some(comment_id.to_owned()),
            }),
        );
    }

    fn open(&mut self, selected: SelectedList, task_to_open: Option<TaskToOpen>) {
        self.page = Some(Box::new(OpenPage::List(OpenList {
            selected,
            task_to_open,
        })));
    }

    /// The Task whose drawer was asked for, handed over once: to the Board view of the selected
    /// List.
    pub fn take_task_to_open(&mut self) -> Option<TaskToOpen> {
        match self.page.as_deref_mut()? {
            OpenPage::List(open) => open.task_to_open.take(),
            OpenPage::Folder(_) => None,
        }
    }

    /// Whether the sidebar shows the content of the Space `space_id`: not until the user
    /// expands it.
    pub fn is_space_expanded(&self, space_id: &str) -> bool {
        self.space_expansions.get(space_id) == Some(&true)
    }

    /// Whether the Space `space_id` was expanded since the Session opened, be it collapsed
    /// again: the sidebar then keeps its content under its row, folded away.
    pub fn was_space_expanded(&self, space_id: &str) -> bool {
        self.space_expansions.contains_key(space_id)
    }

    /// Expands a collapsed Space, or collapses an expanded one.
    pub fn toggle_space(&mut self, space_id: &str) {
        let expanded = self.is_space_expanded(space_id);
        self.space_expansions.insert(space_id.to_owned(), !expanded);
    }

    /// Makes the sidebar show `row`: expands the Space of the row, and the Folder when the row
    /// is one. What is expanded already stays so.
    pub fn reveal(&mut self, row: &SidebarRow) {
        self.space_expansions
            .insert(row.space_id().to_owned(), true);
        if let SidebarRow::Folder { folder_id, .. } = row {
            self.expanded_folder_ids.insert(folder_id.clone());
        }
    }

    /// Whether the sidebar shows the Lists of the Folder `folder_id`: not until the user
    /// expands it.
    pub fn is_folder_expanded(&self, folder_id: &str) -> bool {
        self.expanded_folder_ids.contains(folder_id)
    }

    /// Expands a collapsed Folder, or collapses an expanded one.
    pub fn toggle_folder(&mut self, folder_id: &str) {
        if !self.expanded_folder_ids.remove(folder_id) {
            self.expanded_folder_ids.insert(folder_id.to_owned());
        }
    }
}

#[cfg(test)]
mod tests {
    use clickup::{Folder, List, Workspace, WorkspaceOverview};

    use super::{SelectedFolder, SelectedList, Selection, SidebarRow, TaskToOpen};

    fn workspace(id: &str) -> WorkspaceOverview {
        WorkspaceOverview {
            workspace: Workspace {
                id: id.to_owned(),
                name: format!("Workspace {id}"),
                color: None,
                avatar_url: None,
            },
            spaces: Ok(Vec::new()),
        }
    }

    fn sprint_14() -> SelectedList {
        SelectedList {
            list: List {
                id: "901".to_owned(),
                name: "Sprint 14".to_owned(),
                color: None,
            },
            space_name: "Product".to_owned(),
            folder_name: Some("Desktop app".to_owned()),
        }
    }

    fn desktop_app() -> SelectedFolder {
        SelectedFolder {
            folder: Folder {
                id: "457".to_owned(),
                name: "Desktop app".to_owned(),
                lists: vec![sprint_14().list],
            },
            space_id: "90".to_owned(),
            space_name: "Product".to_owned(),
        }
    }

    fn space_row(space_id: &str) -> SidebarRow {
        SidebarRow::Space {
            space_id: space_id.to_owned(),
        }
    }

    fn folder_row(space_id: &str, folder_id: &str) -> SidebarRow {
        SidebarRow::Folder {
            space_id: space_id.to_owned(),
            folder_id: folder_id.to_owned(),
        }
    }

    fn shown_id(selection: &Selection, workspaces: &[WorkspaceOverview]) -> Option<String> {
        selection
            .shown_workspace(workspaces)
            .map(|shown| shown.workspace.id.clone())
    }

    #[test]
    fn shows_the_first_workspace_until_one_is_selected() {
        let workspaces = [workspace("1"), workspace("2")];

        let selection = Selection::default();

        assert_eq!(shown_id(&selection, &workspaces).as_deref(), Some("1"));
    }

    #[test]
    fn shows_the_selected_workspace() {
        let workspaces = [workspace("1"), workspace("2")];
        let mut selection = Selection::default();

        selection.select_workspace("2", &workspaces);

        assert_eq!(shown_id(&selection, &workspaces).as_deref(), Some("2"));
    }

    #[test]
    fn falls_back_to_the_first_workspace_once_the_selected_one_is_gone() {
        let mut selection = Selection::default();
        selection.select_workspace("2", &[workspace("1"), workspace("2")]);

        let reloaded = [workspace("1"), workspace("3")];

        assert_eq!(shown_id(&selection, &reloaded).as_deref(), Some("1"));
    }

    #[test]
    fn shows_no_workspace_when_there_is_none() {
        assert!(Selection::default().shown_workspace(&[]).is_none());
    }

    #[test]
    fn switching_workspace_clears_the_selected_list() {
        let workspaces = [workspace("1"), workspace("2")];
        let mut selection = Selection::default();
        selection.select_list(sprint_14());

        selection.select_workspace("2", &workspaces);

        assert_eq!(selection.selected_list(), None);
    }

    #[test]
    fn selecting_the_workspace_already_shown_keeps_the_selected_list() {
        let workspaces = [workspace("1"), workspace("2")];
        let mut selection = Selection::default();
        selection.select_list(sprint_14());

        selection.select_workspace("1", &workspaces);

        assert_eq!(selection.selected_list(), Some(&sprint_14()));
    }

    #[test]
    fn tells_whether_selecting_a_workspace_switched_to_another_one() {
        let workspaces = [workspace("1"), workspace("2")];
        let mut selection = Selection::default();

        // The first Workspace is the one shown until another is selected.
        assert!(!selection.select_workspace("1", &workspaces));
        assert!(selection.select_workspace("2", &workspaces));
        assert!(!selection.select_workspace("2", &workspaces));
        assert!(!selection.select_workspace("3", &workspaces));
    }

    #[test]
    fn a_folder_is_collapsed_until_it_is_expanded() {
        let mut selection = Selection::default();
        assert!(!selection.is_folder_expanded("457"));

        selection.toggle_folder("457");

        assert!(selection.is_folder_expanded("457"));
        assert!(!selection.is_folder_expanded("458"));
    }

    #[test]
    fn toggling_an_expanded_folder_collapses_it() {
        let mut selection = Selection::default();
        selection.toggle_folder("457");

        selection.toggle_folder("457");

        assert!(!selection.is_folder_expanded("457"));
    }

    #[test]
    fn switching_workspace_keeps_the_expanded_folders() {
        let workspaces = [workspace("1"), workspace("2")];
        let mut selection = Selection::default();
        selection.toggle_folder("457");

        selection.select_workspace("2", &workspaces);
        selection.select_workspace("1", &workspaces);

        assert!(selection.is_folder_expanded("457"));
    }

    #[test]
    fn a_space_is_collapsed_until_it_is_expanded() {
        let mut selection = Selection::default();
        assert!(!selection.is_space_expanded("90"));

        selection.toggle_space("90");

        assert!(selection.is_space_expanded("90"));
        assert!(!selection.is_space_expanded("91"));
    }

    #[test]
    fn a_space_collapsed_again_is_remembered_as_expanded_once() {
        let mut selection = Selection::default();
        assert!(!selection.was_space_expanded("90"));
        selection.toggle_space("90");

        selection.toggle_space("90");

        assert!(!selection.is_space_expanded("90"));
        assert!(selection.was_space_expanded("90"));
        assert!(!selection.was_space_expanded("91"));
    }

    #[test]
    fn switching_workspace_keeps_the_expanded_spaces() {
        let workspaces = [workspace("1"), workspace("2")];
        let mut selection = Selection::default();
        selection.toggle_space("90");

        selection.select_workspace("2", &workspaces);
        selection.select_workspace("1", &workspaces);

        assert!(selection.is_space_expanded("90"));
    }

    #[test]
    fn revealing_a_space_expands_it() {
        let mut selection = Selection::default();

        selection.reveal(&space_row("90"));

        assert!(selection.is_space_expanded("90"));
        assert!(!selection.is_space_expanded("91"));
    }

    #[test]
    fn revealing_a_space_already_expanded_keeps_it_expanded() {
        let mut selection = Selection::default();
        selection.toggle_space("90");

        selection.reveal(&space_row("90"));

        assert!(selection.is_space_expanded("90"));
    }

    #[test]
    fn revealing_a_folder_expands_its_space_and_the_folder() {
        let mut selection = Selection::default();

        selection.reveal(&folder_row("90", "457"));

        assert!(selection.is_space_expanded("90"));
        assert!(selection.is_folder_expanded("457"));
        assert!(!selection.is_folder_expanded("458"));
    }

    #[test]
    fn revealing_a_folder_already_shown_keeps_its_space_and_the_folder_expanded() {
        let mut selection = Selection::default();
        selection.toggle_space("90");
        selection.toggle_folder("457");

        selection.reveal(&folder_row("90", "457"));

        assert!(selection.is_space_expanded("90"));
        assert!(selection.is_folder_expanded("457"));
    }

    #[test]
    fn revealing_a_row_leaves_what_else_is_expanded_as_it_is() {
        let mut selection = Selection::default();
        selection.toggle_space("91");
        selection.toggle_folder("458");

        selection.reveal(&folder_row("90", "457"));

        assert!(selection.is_space_expanded("91"));
        assert!(selection.is_folder_expanded("458"));
    }

    #[test]
    fn ignores_a_workspace_that_is_not_listed() {
        let workspaces = [workspace("1"), workspace("2")];
        let mut selection = Selection::default();
        selection.select_list(sprint_14());

        selection.select_workspace("3", &workspaces);

        assert_eq!(shown_id(&selection, &workspaces).as_deref(), Some("1"));
        assert_eq!(selection.selected_list(), Some(&sprint_14()));
    }

    #[test]
    fn opening_a_task_selects_its_list_and_keeps_the_task_for_its_board_view() {
        let mut selection = Selection::default();

        selection.open_task(sprint_14(), "9hx");

        assert_eq!(selection.selected_list(), Some(&sprint_14()));
        assert_eq!(
            selection.take_task_to_open(),
            Some(TaskToOpen {
                task_id: "9hx".to_owned(),
                comment_id: None,
            })
        );
    }

    #[test]
    fn opening_a_comment_keeps_its_task_and_the_comment_for_the_board_view() {
        let mut selection = Selection::default();

        selection.open_comment(sprint_14(), "9hx", "c1");

        assert_eq!(selection.selected_list(), Some(&sprint_14()));
        assert_eq!(
            selection.take_task_to_open(),
            Some(TaskToOpen {
                task_id: "9hx".to_owned(),
                comment_id: Some("c1".to_owned()),
            })
        );
    }

    #[test]
    fn opening_a_task_of_the_open_list_keeps_that_list_selected() {
        let mut selection = Selection::default();
        selection.select_list(sprint_14());

        selection.open_task(sprint_14(), "9hx");

        assert_eq!(selection.selected_list(), Some(&sprint_14()));
        let task_id = selection.take_task_to_open().map(|task| task.task_id);
        assert_eq!(task_id.as_deref(), Some("9hx"));
    }

    #[test]
    fn a_task_to_open_is_taken_once() {
        let mut selection = Selection::default();
        selection.open_task(sprint_14(), "9hx");
        selection.take_task_to_open();

        assert_eq!(selection.take_task_to_open(), None);
        assert_eq!(selection.selected_list(), Some(&sprint_14()));
    }

    #[test]
    fn selecting_a_list_forgets_the_task_to_open_in_another() {
        let mut selection = Selection::default();
        selection.open_task(sprint_14(), "9hx");
        let backlog = SelectedList {
            list: List {
                id: "902".to_owned(),
                name: "Backlog".to_owned(),
                color: None,
            },
            ..sprint_14()
        };

        selection.select_list(backlog);

        assert_eq!(selection.take_task_to_open(), None);
    }

    #[test]
    fn selecting_a_folder_opens_its_page_in_place_of_the_list() {
        let mut selection = Selection::default();
        selection.select_list(sprint_14());

        selection.select_folder(desktop_app());

        assert_eq!(selection.selected_folder(), Some(&desktop_app()));
        assert_eq!(selection.selected_list(), None);
    }

    #[test]
    fn selecting_a_list_closes_the_folder_page() {
        let mut selection = Selection::default();
        selection.select_folder(desktop_app());

        selection.select_list(sprint_14());

        assert_eq!(selection.selected_folder(), None);
        assert_eq!(selection.selected_list(), Some(&sprint_14()));
    }

    #[test]
    fn a_folder_page_has_no_task_to_open() {
        let mut selection = Selection::default();
        selection.open_task(sprint_14(), "9hx");

        selection.select_folder(desktop_app());

        assert_eq!(selection.take_task_to_open(), None);
    }

    #[test]
    fn switching_workspace_closes_the_folder_page() {
        let workspaces = [workspace("1"), workspace("2")];
        let mut selection = Selection::default();
        selection.select_folder(desktop_app());

        selection.select_workspace("2", &workspaces);

        assert_eq!(selection.selected_folder(), None);
    }

    #[test]
    fn switching_workspace_forgets_the_task_to_open() {
        let workspaces = [workspace("1"), workspace("2")];
        let mut selection = Selection::default();
        selection.open_task(sprint_14(), "9hx");

        selection.select_workspace("2", &workspaces);

        assert_eq!(selection.take_task_to_open(), None);
    }
}
