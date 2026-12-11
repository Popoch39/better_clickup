# Search Tasks in a local index of the shown Workspace

The Command palette finds a Task by name in an index kept in memory. When a Workspace becomes the one shown (sign-in, switching Workspace), the app pages through `GET /v2/team/{workspace_id}/task`, 100 Tasks per page, most recently updated first, without closed Tasks and without Subtasks, at about 40 pages per minute, and stops at 10,000 Tasks. Each opening of the Command palette then asks for the Tasks updated since the last pass (`date_updated_gt`, closed Tasks included, so that a Task closed or moved to another List is seen). The Folders and Lists of every Space of that Workspace are loaded in the background as well, instead of only when a Space is expanded. ClickUp API v2 has no text search: its Task endpoints filter by Space, List, Status, assignee and dates, never by name. Searching only the open List was rejected because it cannot find a Task that sits anywhere else. Asking ClickUp on every keystroke was rejected because, without a search endpoint, each keystroke would page through the Workspace again and exhaust the 100 requests per minute of a token. Indexing every Workspace of the Authorized User was rejected because it multiplies the requests for Workspaces nobody is looking at.

## Consequences

- A keystroke is answered from memory, without a request.
- Indexing 10,000 Tasks costs 100 requests, paced to leave the Refresh (ADR 0003, ADR 0004) and the board its share of the 100 per minute: the walk and the background loads of the Spaces send 40 requests a minute at most, together. After a 429 the indexing waits for the reset time.
- The index is partial while it loads, and stays partial for a Workspace of more than 10,000 open Tasks: the Tasks updated longest ago are missing. The Command palette says so.
- The index is rebuilt only when a Workspace becomes the one shown. A Task deleted or archived outside the app stays listed until then; choosing it opens its List with a notice, and drops it from the index.
- A Subtask cannot be found until the app can open one.
- The index is never written to disk, and ending the Session drops it.
- The Task walk and the delta go through the Gateway like every other request (ADR 0004): it forwards `GET /v2/team/{workspace_id}/task` with its query, and they count against its rate limit of the Session as well as ClickUp's limit of the token.
