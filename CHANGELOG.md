# Changelog

Every release of Better ClickUp, newest first. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the versions follow
[Semantic Versioning](https://semver.org/spec/v2.0.0.html); see [docs/releasing.md](docs/releasing.md).

## [Unreleased]

## [0.5.0] - 2026-12-24

### Added

- Attach files to a Task from its drawer and its sheet: with the paperclip of the Comment
  composer, by dropping them on the Task, or by pasting a screenshot or copied files with
  `⌘V` / `Ctrl V`.
- Filter the Tasks of a List by priority, assignee and tag, several at once, from the Filter menu
  of its toolbar, in the Board view and the List view. It also finds the Tasks without a priority,
  an assignee or a tag.

## [0.4.0] - 2026-12-20

### Added

- Spectral, a sixth Theme: violet dusk and flat inks, set in Geist, with Geist Mono for ids,
  dates and counts.
- The Lists of the sidebar show the colour ClickUp gives them, as a dot before their name.
- Edit the name and the description of a Task in place, from its drawer and its sheet: click
  the text, then Enter (`⌘↵` / `Ctrl ↵` in the description) or a click elsewhere saves it,
  and `Escape` gives it up. The description is edited in Markdown, so its formatting is kept.
- The images laid in the description of a Task show under its text, in its drawer and its
  sheet, as wide as the description allows: a tall one is cut short until "Expand" shows it
  whole, and "Collapse" folds it back. A click views one whole. A description of images alone
  no longer reads empty.
- Go through every image of a Task in full screen, those laid in its description, those attached
  to it and those of its Comments: with the arrows either side of the image, `←` / `→`, or a
  strip of thumbnails.
- Home, the page the app opens on: the Tasks assigned to you across every List of the Workspace,
  overdue, due today, upcoming and without a due date.
- Filter the Tasks of a List by a search, Assigned to me and Overdue, in the Board view and the
  List view. Each List keeps its own Filter until you sign out.
- Favorites: mark Folders and Lists from the sidebar, find them above the Spaces and first in
  the Command palette.
- The activity of a Task: its creation and each Status it moved to among its Comments, by day.
- Quick actions on the cards of the Board: mark done, add a Subtask, rename, and a menu to open
  the Task in ClickUp, copy its link or id, archive or delete it.
- The properties of a Task in its drawer and its sheet: time estimate, time tracked, Sprint
  points, tags and Custom Fields, which can be edited, and its Attachments, each as a tile with
  its preview.
- Check Tasks in the List view and change them all at once from a bulk bar.
- The List view shows the columns ClickUp shows in its own List view.
- Desktop Notifications when someone mentions you, one of your User groups or assigns you a
  Comment, or replies under a Comment of yours, also for what was written while the app was
  closed. Switch them off in the Preferences.
- An Inbox page, from the rail, that keeps every Notification and opens its Task scrolled to the
  Comment.
- Reply in the thread of a Comment, mention someone with `@` in a Comment or a reply, and edit
  your own Comments in place.
- Undo toasts: archiving, deleting, moving a Task to another Status and a change from the bulk
  bar can be undone for a few seconds, from the toast or with `Ctrl Z` (`⌘Z` on macOS) outside
  text fields. Archives and deletions reach ClickUp only once their toast closes.

### Changed

- The Comments of a Task show sooner: its newest 25 show as soon as ClickUp sends them, and
  the older ones load after them. A Task opened again on the same board shows its Comments at
  once while they load again, and the Covers of the cards no longer hold back the Comments of
  the Task opened. The Comments posted by others show as soon as the window regains focus.
- The sheet of a Task fills the window but for a margin, as ClickUp opens a Task, and no longer
  shows the first image of the Task as a cover above its name: the images show in the
  description instead.
- A new logo, Lightstack: four capsules of flat ink that rise into a lowercase b. It replaces the
  Check Bolt in every Theme, in the rail, on the sign-in page and as the icon of the app.
- The sign-in page sets the construction of the logo beside the form, in every Theme.
- While the app restores its session, while it waits on ClickUp at sign-in and while a List syncs,
  the logo rises and sinks in place of the dots.
- The full-screen image names its file, says where it stands among the images of the Task and
  where it is laid, and opens the original file in the browser.
- Each column of the Board is tinted with the colour of its Status.
- A Task opens in the centered sheet, until you choose the side drawer in the Preferences.
- The app reopens the List opened last at launch.
- Deleting a Task or a Comment no longer asks for confirmation: an Undo toast takes it back.
- Notices show as toasts at the bottom of the window, up to three stacked.
- Smoother List view and Board on large Lists: a frame draws only the rows and cards on screen,
  and a row under the pointer draws itself alone.

### Fixed

- The app no longer crashes while the priority, dates or assignee menu is open, when the card,
  row, drawer or sheet it opens from draws again.
- The Preferences page scrolls in a window too short for it.
- Long names in the List view and the assignee chip are cut short instead of spilling over.

## [0.3.0] - 2026-12-17

### Added

- Dark mode: four dark Themes, Carbon, Obsidian, Midnight and Ember, beside the light one. Pick
  one in the Preferences; the whole app draws in it at once, and the choice is kept.
- List view: the Tasks of a List as rows grouped by Status, the most urgent first. Switch to it
  from the dock.
- Create a Task from a sheet, with its description, Status, priority, dates and assignees: from
  the dock, the `N` key, the header of a column or the header of the List view.
- Change the start and due dates of a Task from a date picker in its sheet and drawer.
- Change the priority of a Task from its card and its List row, in a searchable menu with a
  shortcut per level (`Ctrl 1` to `Ctrl 4`, `Ctrl 0` to clear; `⌘` on macOS).
- Change the assignees of a Task from its card, its List row and its sheet and drawer, in a
  searchable menu that lists its assignees first and stays open to pick several people.
- Subtasks: listed in the sheet and the drawer of their parent, and nested as small cards on its
  card; open one from either.
- Checklists in the sheet and the drawer: tick items off, hide those done, and see how far each
  is.
- Images laid in Comments show in place, and a cover opens whole.

### Changed

- The app updates itself: it checks for a newer release at launch and every few hours, downloads
  and installs it in the background, then offers to restart into it. Before, it only opened the
  page of the release, to download and install by hand.
- The cards of each Board column are sorted by priority, the most urgent first.
- The Comments of a Task get more room and scroll on their own, as do the panes of its sheet.
- Smoother Board: only the column that changed draws again, and loading shimmers run on the GPU.

### Fixed

- Avatars no longer show a light fringe once their picture has loaded.
- Covers of every size fit their card, from an image downloaded once.

## [0.2.0] - 2026-12-13

### Added

- The app has its own logo, the Check Bolt, which strikes in as it appears, and its icon in the
  launcher on Linux, the Dock on macOS and the taskbar on Windows.
- The Workspace selector and the Command palette show the avatar of a Workspace.
- `Tab` and `Shift Tab` move the highlight in the Command palette.
- Install in one command: `curl` on Linux and macOS, `irm` on Windows.

### Fixed

- Busy boards no longer run into ClickUp's rate limit: every request is paced to the limit of the
  token, and Attachments are read again only when a Task changed.

## [0.1.0] - 2026-12-11

The first public preview.

### Added

- Board view of a List: one column per Status, with cover images, priorities, due dates, tags,
  assignees and Subtask progress on every card. Drag a card to another column to change its Status.
- Task drawer and Task sheet: edit the Status, priority and assignees of a Task, read and post its
  Comments.
- Command palette (`Ctrl K` / `⌘K`) over the Tasks, Lists and Folders of the Workspace.
- Folder page: every List of a Folder with what is overdue, unassigned and done.
- Live refresh by polling ClickUp while the window has the focus.
- Sign in with ClickUp (OAuth) or with a Personal API Token, kept in the system keyring.
- Check for updates from the Preferences: a newer release opens on GitHub, to download.
- Packages for Linux (x86-64 and ARM64), macOS (universal) and Windows (x86-64), published on
  GitHub Releases.
