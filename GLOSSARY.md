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

**Personal API Token**:
A non-expiring secret, prefixed `pk_`, that a ClickUp user generates to act as themselves through the API.
_Avoid_: API key, password

**Session**:
The state of being signed in: a Personal API Token that ClickUp has accepted, together with its Authorized User. Signing out ends it.
_Avoid_: Login, connection

**Authorized User**:
The ClickUp user a Personal API Token belongs to.
_Avoid_: Account, current user, me
