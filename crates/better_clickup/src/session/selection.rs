//! What the user picked in the shell: the Workspace the sidebar shows, the Folders it expands and
//! the List the main area opens.

use std::collections::HashSet;

use clickup::{List, WorkspaceOverview};

/// The Workspace, the Folders and the List picked since the Session opened. Ending the Session
/// drops it.
#[derive(Default)]
pub struct Selection {
    /// The Workspace the user picked. Until then, or once it is gone, the first one is shown.
    workspace_id: Option<String>,
    /// Boxed, so that the Session state stays small while no List is open.
    list: Option<Box<OpenList>>,
    /// The Folders the user expanded in the sidebar, by identifier. A Folder is collapsed until
    /// then.
    expanded_folder_ids: HashSet<String>,
}

/// The List the main area opens, as the selection holds it.
struct OpenList {
    selected: SelectedList,
    /// The Task of the List whose drawer was asked for from outside its Board view, until that
    /// view takes it.
    task_to_open: Option<String>,
}

/// The List the main area opens, with the names of where it sits, for its path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectedList {
    pub list: List,
    pub space_name: String,
    /// The Folder of the List, for a List in a Folder.
    pub folder_name: Option<String>,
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

    /// Shows the Workspace `workspace_id` of `workspaces`. Switching to another Workspace than
    /// the one shown clears the selected List, which belongs to the one shown.
    pub fn select_workspace(&mut self, workspace_id: &str, workspaces: &[WorkspaceOverview]) {
        let listed = workspaces
            .iter()
            .any(|overview| overview.workspace.id == workspace_id);
        if !listed {
            return;
        }
        let shown = self
            .shown_workspace(workspaces)
            .map(|overview| overview.workspace.id.as_str());
        if shown != Some(workspace_id) {
            self.list = None;
        }
        self.workspace_id = Some(workspace_id.to_owned());
    }

    pub fn selected_list(&self) -> Option<&SelectedList> {
        self.list.as_deref().map(|open| &open.selected)
    }

    /// Opens `list` in the main area, with no Task of it to open.
    pub fn select_list(&mut self, list: SelectedList) {
        self.open(list, None);
    }

    /// Opens `list` in the main area, and asks its Board view for the drawer of its Task
    /// `task_id`.
    pub fn open_task(&mut self, list: SelectedList, task_id: &str) {
        self.open(list, Some(task_id.to_owned()));
    }

    fn open(&mut self, selected: SelectedList, task_to_open: Option<String>) {
        self.list = Some(Box::new(OpenList {
            selected,
            task_to_open,
        }));
    }

    /// The Task whose drawer was asked for, handed over once: to the Board view of the selected
    /// List.
    pub fn take_task_to_open(&mut self) -> Option<String> {
        self.list.as_mut()?.task_to_open.take()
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
    use clickup::{List, Workspace, WorkspaceOverview};

    use super::{SelectedList, Selection};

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
            },
            space_name: "Product".to_owned(),
            folder_name: Some("Desktop app".to_owned()),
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
        assert_eq!(selection.take_task_to_open().as_deref(), Some("9hx"));
    }

    #[test]
    fn opening_a_task_of_the_open_list_keeps_that_list_selected() {
        let mut selection = Selection::default();
        selection.select_list(sprint_14());

        selection.open_task(sprint_14(), "9hx");

        assert_eq!(selection.selected_list(), Some(&sprint_14()));
        assert_eq!(selection.take_task_to_open().as_deref(), Some("9hx"));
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
            },
            ..sprint_14()
        };

        selection.select_list(backlog);

        assert_eq!(selection.take_task_to_open(), None);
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
