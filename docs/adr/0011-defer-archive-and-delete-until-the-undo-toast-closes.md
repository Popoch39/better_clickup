# Defer archiving and deleting a Task or a Comment until its Undo toast closes

Archiving or deleting a Task, or deleting a Comment, takes it off the screen at once, but the request to ClickUp (`PUT /v2/task/{id}` with `archived: true`, `DELETE /v2/task/{id}`, `DELETE /v2/comment/{id}`) is sent only once its Undo toast closes: when it times out, is closed, or is pushed out of the stack by a newer one. Undoing it sends nothing. The ClickUp API v2 has no way to restore a deleted Task or Comment (its trash is reachable from the ClickUp app only), so a deletion could not be undone once sent. Archiving at once and undoing with `archived: false` was rejected so that both removals work one way, and so that a read of the board never sees a Task leave and come back. A move to another Status or a change made in the Bulk bar is still sent at once, and undone by sending back what it changed: ClickUp can set any of those back, and other clients see the change without waiting.

## Consequences

- Other clients see an archive or a deletion up to the lifetime of its Undo toast later.
- Quitting the app or signing out sends every archive and deletion still waiting first, and waits for ClickUp to answer, up to a few seconds; a crash in the meantime loses them: the Task or the Comment stays in ClickUp.
- A refresh of the board keeps a Task waiting to be archived or deleted off the board, as it does for a Task moved here that ClickUp has not confirmed yet.
- Deleting a Task no longer asks for confirmation first: its Undo toast takes the place of the dialog.
