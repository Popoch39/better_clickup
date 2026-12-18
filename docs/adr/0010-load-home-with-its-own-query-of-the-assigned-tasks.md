# Load Home with its own query of the Tasks assigned to the Authorized User

Home shows the Tasks assigned to the Authorized User in the Workspace shown, Subtasks included, from a walk of its own through `GET /v2/team/{workspace_id}/task` filtered by `assignees[]` with the id of the Authorized User, 100 Tasks per page, with the Subtasks and without the closed Tasks. It loads them again, whole, when Home becomes the page shown, when the window regains focus, and every 60 seconds while Home is shown. Reading Home from the Task index (ADR 0005) was rejected: the index holds neither the assignees nor the Due date of a Task, leaves the Subtasks out, keeps only the 10,000 Tasks updated most recently, and fills at the pace of the background, so Home would stay partial for minutes after each sign-in and would miss a Task assigned long ago and not updated since. A delta every 5 seconds, as the board refreshes (ADR 0003), was rejected: a query filtered by assignee does not return a Task the Authorized User was unassigned from, so only a whole load sees it leave Home.

## Consequences

- A load costs one request per 100 Tasks assigned to the Authorized User: a few a minute while Home is shown, paced by the client like every request (ADR 0008). The load as Home is shown or the window regains focus counts as what the user looks at; the one every 60 seconds counts as work done in the background, within the 60 a minute it shares with the walk of the Task index.
- A Remote change shows on Home within about 60 seconds, or as soon as the window regains focus.
- Home is not refreshed while another page is shown or while the window has no focus.
- The Task index stays as ADR 0005 has it: the Command palette does not search by assignee or Due date.
- A Subtask on Home opens through its parent, since the app cannot open a Subtask alone (ADR 0005).
