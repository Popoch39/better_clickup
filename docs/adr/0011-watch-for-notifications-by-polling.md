# Watch for Notifications by polling, even without focus

The app finds the Comments that give the Authorized User a Notification by asking ClickUp on a timer, apart from the Refresh of ADR 0003, and keeps doing it while the window has no focus, since that is when a Notification matters. ClickUp's public API has no Inbox, no read state and no search of Comments, so the app reads them itself. Each minute it asks every Workspace of the Session for its Tasks updated since the last cycle (`date_updated_gt`), then reads the newest Comments of each of those Tasks. A reply in a thread does not move the `date_updated` of its Task, so every two minutes or so it also reads the Comments of the Tasks the Authorized User commented on or was mentioned in over the last 7 days, and reads the replies of the threads whose reply count grew. At launch it reads again from when the app last ran, at most 24 hours back. Every one of these requests counts against the background budget of ADR 0008, so a burst of activity delays a Notification rather than slowing what the user looks at. Webhooks are still rejected, for the reason ADR 0006 gives: a relay server to host. Reading the Comments of every Task updated in the last day, to catch every reply, was rejected because a busy Workspace would spend the budget on it. Reading only the Tasks the user is assigned to or watches was rejected because a Mention can come from any Task.

## Consequences

- A Notification arrives within about a minute of its Comment, later during a burst of activity in the Workspaces.
- A reply that Mentions the Authorized User, on a Task they did not comment on or get mentioned in over the last 7 days, gives a Notification only once something else moves that Task.
- Editing a Comment gives no Notification. That includes adding a Mention to it, or assigning it to someone after it was posted.
- The Inbox is the app's own, kept on this computer: a Notification read here stays unread in ClickUp's Inbox, and the other way round.
- Unlike the Refresh, the watch keeps running while the window has no focus. Its cost at rest is about one request a minute for each Workspace.
