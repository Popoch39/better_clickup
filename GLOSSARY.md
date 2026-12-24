# Better ClickUp

A desktop client for ClickUp. This glossary fixes the words used for ClickUp concepts in this codebase.

## Language

**Workspace**:
The top-level ClickUp container that owns Spaces and members; a user can belong to several.
_Avoid_: Team (the legacy name still used by the ClickUp API v2), organization

**Space**:
A division of a Workspace that groups work for one area, such as a department or a product.
_Avoid_: Project, board

**Folder**:
An optional grouping of Lists inside a Space.
_Avoid_: Directory, project, category

**List**:
A container of tasks that sits in a Folder or directly in a Space; one that sits directly in a Space is a folderless List.
_Avoid_: Board, project, task list

**OAuth App**:
The app registered in ClickUp that identifies Better ClickUp when a user signs in: a client id, a client secret and a redirect URL.
_Avoid_: Integration, client

**Access Token**:
The secret ClickUp grants once a user has authorized the OAuth App; it acts as that user through the API and does not expire.
_Avoid_: API key, Personal API Token, password

**Personal API Token**:
A non-expiring secret, prefixed `pk_`, that a ClickUp user generates to act as themselves through the API; the other way to sign in.
_Avoid_: API key, Access Token, password

**Session**:
The state of being signed in, which holds an Access Token or a Personal API Token that ClickUp has accepted, together with its Authorized User. Signing out ends it.
_Avoid_: Login, connection

**Task**:
A unit of work that belongs to one List and sits at one Status of that List.
_Avoid_: Ticket, issue, card, item

**Subtask**:
A Task whose parent is another Task of the same List; it has its own Status.
_Avoid_: Child task, checklist item

**Checklist**:
A named list of items inside a Task, each ticked off or not, and possibly nested under another item; unlike a Subtask, an item has no Status of its own. A Task can have several Checklists.
_Avoid_: To-do list, subtask

**Status**:
A stage a Task can be at; each List has its own ordered Statuses, each with a name and a color. Moving a Task is changing its Status.
_Avoid_: Column, state, stage

**Start date**:
The day work on a Task starts, if anyone set one; with the Due date, it frames the days the Task takes. Both are changed in the date picker of the Task drawer or the Task sheet.
_Avoid_: Begin date, from date

**Due date**:
The day a Task should be done by, if anyone set one; past it, a Task not done is overdue.
_Avoid_: Deadline, end date

**Time estimate**:
How long a Task should take, if anyone set it; the time remaining is the estimate less the time tracked.
_Avoid_: Duration, effort

**Time tracked**:
The time ClickUp users recorded working on a Task; Better ClickUp reads it but does not record time.
_Avoid_: Time spent, time logged

**Sprint points**:
A number a team gives a Task to weigh its effort against other Tasks.
_Avoid_: Story points, score

**Tag**:
A word a Space defines and a Task can wear any number of, shown with the colour its Space gives it.
_Avoid_: Label (a kind of Custom Field), category

**Custom Field**:
A field a Workspace adds to the Tasks of a List beyond the ones ClickUp has, such as a dropdown, a number or a date; Better ClickUp shows their values, and changes those of a dropdown, labels, a text, a number, an amount or a checkbox.
_Avoid_: Extra field, property

**Attachment**:
A file a ClickUp user attached to a Task.
_Avoid_: File, upload, document

**Cover**:
The preview of the first image Attachment of a Task, shown at the top of its card in the Board view.
_Avoid_: Thumbnail, banner, preview image

**Comment**:
A message a ClickUp user posts on a Task; a Comment can receive replies, which are Comments too.
_Avoid_: Note, message, activity

**User group**:
A named set of members of a Workspace that can be mentioned or assigned as one.
_Avoid_: Team (what ClickUp's interface calls it, and the API's word for a Workspace), group (alone)

**Mention**:
A reference, inside a Comment, to a member of the Workspace or to a User group, which tells them the Comment concerns them.
_Avoid_: Tag (a word a Task wears), ping, @

**Assigned Comment**:
A Comment assigned to a member or a User group so that they act on it, until someone marks it resolved.
_Avoid_: Action item, assigned task, comment task

**Notification**:
Word given to the Authorized User of a new Comment that concerns them: one that Mentions them or a User group they belong to, one assigned to them, or a reply under a Comment they wrote. A Comment they wrote themselves never gives one, and editing a Comment gives none. Shown by the operating system as it arrives, and kept in the Inbox.
_Avoid_: Alert, toast, ping, inbox item

**Inbox**:
The page of the app, reached from the rail, that lists the Notifications of the last 30 days, newest first, each read or unread; read once its Task is opened from it or from the operating system, or all at once. Kept on this computer across launches and forgotten when the Session ends; unlike ClickUp's own Inbox, which the app cannot read, so what is read here stays unread there.
_Avoid_: Notification center, mentions, feed, activity

**Status history**:
The Statuses a Task went through, each with when it reached it, as ClickUp records them while the Total time in Status ClickApp of the Workspace is on; it does not say who moved the Task.
_Avoid_: Status log, transitions, time in status

**Activity**:
What happened to a Task, day by day under a divider that folds the day away: its creation, each Status of its Status history it moved to, and its Comments; shown in the Task drawer and the Task sheet.
_Avoid_: History, timeline, feed, log

**Board view**:
A way of showing the Tasks of a List in columns, one per Status.
_Avoid_: Kanban, board

**List view**:
A way of showing the Tasks of a List as rows, one per Task, grouped by Status; the dock switches between it and the Board view, and the choice is kept in the Preferences. After the name of each Task, its columns are those the user set for the List view of the List in ClickUp (which fields, in which order, how wide), or the assignees, the due date and the priority when ClickUp sets none.
_Avoid_: Table, ledger, list (alone)

**Bulk bar**:
The bar that takes the place of the dock while Tasks are checked in the List view, by the box at the start of their rows or of their group's header, and changes them all at once: their Status, assignees, dates, priority or tags, or deletes them. Escape unchecks them, and so does switching to the Board view.
_Avoid_: Bulk edit toolbar, selection bar, action bar

**Filter**:
What the search and the criteria of the open List keep of its Tasks, the same in the Board view and the List view: a Task is kept when its name holds the search, whatever the case and the accents, and it meets every criterion switched on: Assigned to me, Overdue, and the priorities, assignees and Tags picked in the Filter menu of the toolbar. Among those picked about one of these three, meeting one is enough; the menu also offers the Tasks with no priority, no assignee or no Tag. Each List keeps its Filter until the Session ends.
_Avoid_: Me mode, view settings, query, search (for the whole)

**Assigned to me**:
The criterion of the Filter that keeps only the Tasks the Authorized User is among the assignees of; a Task one of whose Subtasks only is assigned to them, or that they only watch, is left out.
_Avoid_: Me mode, my tasks, mine

**Overdue**:
Said of a Task whose Due date is a day already gone, while its Status is not a done one; it is also the criterion of the Filter that keeps only those Tasks, its count showing how many Tasks the Filter would keep with it on. A Task due today is not Overdue yet.
_Avoid_: Late, past due, expired

**Undo toast**:
The toast that confirms an action just done on Tasks or Comments and can undo it while it shows: archiving or deleting a Task, deleting a Comment, a move to another Status, or a change made in the Bulk bar. An archive or a deletion reaches ClickUp only once its Undo toast closes, so undoing it sends nothing; a move or a change reaches ClickUp at once, and undoing it sets back what it changed, unless the Task changed again since, which takes the Undo away. Several stack up, the last one in front.
_Avoid_: Snackbar, notification, confirmation, notice

**Task drawer**:
The panel that slides in over the right of the Board view with the Task opened, the board still in view.
_Avoid_: Side panel, details pane, inspector

**Task sheet**:
The panel laid over the window, a little under its top, which dims behind it, with the whole of the Task opened: its cover, properties, description, Subtasks, Checklists and Comments, and arrows to the Tasks before and after it on the board.
_Avoid_: Modal, popup, dialog, task page

**Theme**:
A set of colours and typefaces the whole interface draws in: the light one, or one of the dark ones (Carbon, Obsidian, Midnight, Ember, Spectral); chosen in the Preferences.
_Avoid_: Skin, color scheme, appearance

**Preferences**:
The choices the user makes about how the app behaves on this computer, such as whether a Task opens in the Task drawer or the Task sheet; kept across launches whichever user signs in, so they outlive every Session.
_Avoid_: Settings, options, config

**Folder page**:
The page of a Folder in the main area: its Lists as tiles, each a glance at its board, under what needs attention across them, such as the Tasks overdue or assigned to nobody.
_Avoid_: Folder view, dashboard, workspace view

**Home**:
The page the app opens on: the Tasks not done that are assigned to the Authorized User in the Workspace shown, sorted by their Due date into those overdue, those due today and those due in the next seven days, with the ones without a Due date apart.
_Avoid_: My tasks, dashboard, inbox, start page

**Command palette**:
The panel opened from the keyboard, over whatever the window shows, to find a Workspace, a Space, a Folder, a List or a Task by name and go to it.
_Avoid_: Search bar, spotlight, quick open, Ctrl K

**Task index**:
The Tasks of the Workspace shown that the Command palette searches, held in memory for as long as that Workspace is shown in the Session; it fills in the background and may be partial in a Workspace with many Tasks.
_Avoid_: Search index, cache, task list

**Favorite**:
A Folder or a List the user marked in a Workspace to find it again quickly, from the context menu of its row in the sidebar or the star its row shows under the pointer. The Favorites of the Workspace shown are listed in a section of the sidebar above the Spaces, and the Command palette offers them first, before anything is typed and among what a query finds. Kept on this computer across launches, whichever user signs in, like the Preferences.
_Avoid_: Bookmark, pin, starred, shortcut

**Recent items**:
The Tasks and the Lists the user opened most recently in the Session, however they were opened, which the Command palette offers before anything is typed; they end with the Session.
_Avoid_: History, recents, favorites

**Last List**:
The List the user opened last, kept on this computer so that the next launch opens it again as soon as the Workspaces have loaded, in its Workspace if that one is still listed; forgotten when the Session ends, like what was read with it.
_Avoid_: Last page, startup list, restored view

**Authorized User**:
The ClickUp user the credential of the Session acts for: who authorized the OAuth App, or who generated the Personal API Token.
_Avoid_: Account, current user, me

**Refresh**:
Bringing what the screen shows up to date with ClickUp without the user asking for it.
_Avoid_: Sync, polling, live update

**Remote change**:
A change to a Task or a Comment made in ClickUp outside this app, by another user or from another client.
_Avoid_: External edit, live update
