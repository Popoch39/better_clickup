//! The shell around the views of a Session: the rail and the sidebar on the left, the main area
//! on the right, and over them the sheet of the open Task and the Command palette while they are
//! open.

use gpui_kit::component::h_flex;
use gpui_kit::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    Subscription, Window, div, rgb,
};

use super::main_area::{MainArea, main_area};
use super::navigation::Navigation;
use super::page::{Page, go_to};
use super::update_toast::UpdateToast;
use crate::features::board::{
    BoardView, CommentAt, ImageViewer, NewTaskSheet, TaskGone, TaskOpened, TaskSheet,
};
use crate::features::command_palette::CommandPalette;
use crate::features::folder::FolderPage;
use crate::features::home::HomePage;
use crate::features::toasts::{ToastStack, Toasts};
use crate::features::{InboxPage, PreferencesView};
use crate::session::{FolderOpened, InSight, InboxOpened, ListOpened, Session, SessionState};
use crate::theme::motion::{Entrance, SHELL_ENTRANCE, enter};
use crate::theme::palette::colors;

/// The main area rises in after the rail and the sidebar as the shell first shows.
const MAIN_AREA_ENTRANCE: Entrance = Entrance::rise(14., SHELL_ENTRANCE, 120);

pub struct ShellView {
    session: Entity<Session>,
    navigation: Entity<Navigation>,
    /// The page the main area shows.
    page: Entity<Page>,
    /// Whether a Session is open, to open the next one on Home.
    signed_in: bool,
    home: Entity<HomePage>,
    preferences_view: Entity<PreferencesView>,
    inbox_page: Entity<InboxPage>,
    /// The Board view of the List selected in the Session. Selecting another List replaces it,
    /// and with it the load of the board it has in flight.
    board_view: Option<Entity<BoardView>>,
    /// The Folder page of the Folder selected in the Session, in place of a Board view.
    folder_page: Option<Entity<FolderPage>>,
    /// Notes in the Session each Task the drawer of that view opens on.
    _task_opened: Option<Subscription>,
    /// Tells the Command palette of a Task that Board view found gone.
    _task_gone: Option<Subscription>,
    command_palette: Entity<CommandPalette>,
    /// The image of a Task viewed on its own, over the sheet it was opened from.
    image_viewer: Entity<ImageViewer>,
    /// Tells a newer release is installed, and restarts into it.
    update_toast: Entity<UpdateToast>,
    /// The toasts of the app, which outlive the Board views they come from.
    toasts: Entity<Toasts>,
    /// Draws the toasts at the bottom of the main area.
    toast_stack: Entity<ToastStack>,
    _session_changed: Subscription,
    _page_changed: Subscription,
    /// Goes back to the Spaces as a List opens, from the sidebar or the Command palette.
    _list_opened: Subscription,
    /// Goes back to the Spaces as a Folder page opens, as for a List.
    _folder_opened: Subscription,
    /// Goes to the Inbox as the Command palette asks for it.
    _inbox_opened: Subscription,
}

impl ShellView {
    pub fn new(session: Entity<Session>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let session_changed = cx.observe_in(&session, window, |shell, _, window, cx| {
            shell.open_new_session_on_home(cx);
            shell.follow_selected_list(window, cx);
            shell.follow_selected_folder(cx);
            shell.tell_toasts_whether_list_shown(cx);
            cx.notify();
        });
        let page = cx.new(|_| Page::default());
        let home = cx.new(|cx| HomePage::new(session.clone(), window, cx));
        let page_changed = cx.observe(&page, |shell, _, cx| {
            shell.tell_home_whether_shown(cx);
            shell.tell_toasts_whether_list_shown(cx);
            cx.notify();
        });
        let list_opened = cx.subscribe(&session, |shell, _, _: &ListOpened, cx| {
            go_to(&shell.page, Page::Spaces, cx);
        });
        let folder_opened = cx.subscribe(&session, |shell, _, _: &FolderOpened, cx| {
            go_to(&shell.page, Page::Spaces, cx);
        });
        let inbox_opened = cx.subscribe(&session, |shell, _, _: &InboxOpened, cx| {
            go_to(&shell.page, Page::Inbox, cx);
        });
        let navigation = cx.new(|cx| Navigation::new(session.clone(), page.clone(), cx));
        let preferences_view = cx.new(PreferencesView::new);
        let inbox_page = cx.new(|cx| InboxPage::new(session.clone(), cx));
        let command_palette = cx.new(|cx| CommandPalette::new(session.clone(), window, cx));
        let image_viewer = ImageViewer::global(cx);
        let update_toast = cx.new(UpdateToast::new);
        let toasts = Toasts::global(cx);
        let toast_stack = cx.new(|cx| ToastStack::new(toasts.clone(), cx));
        let signed_in = is_signed_in(&session, cx);
        let mut shell = Self {
            session,
            navigation,
            page,
            signed_in,
            home,
            preferences_view,
            inbox_page,
            board_view: None,
            folder_page: None,
            _task_opened: None,
            _task_gone: None,
            command_palette,
            image_viewer,
            update_toast,
            toasts,
            toast_stack,
            _session_changed: session_changed,
            _page_changed: page_changed,
            _list_opened: list_opened,
            _folder_opened: folder_opened,
            _inbox_opened: inbox_opened,
        };
        shell.tell_home_whether_shown(cx);
        shell.follow_selected_list(window, cx);
        shell.follow_selected_folder(cx);
        shell.tell_toasts_whether_list_shown(cx);
        shell.tell_task_in_sight(window, cx);
        shell
    }

    /// Tells the Session what the user is looking at as a Notification comes: the Task open on
    /// the Spaces page, while the window has the focus, and which of its Comments are in view.
    fn tell_task_in_sight(&self, window: &Window, cx: &mut Context<Self>) {
        let window = window.window_handle();
        let shell = cx.weak_entity();
        self.session.update(cx, |session, _| {
            session.look_for_task_in_sight(move |cx| {
                let focused = window
                    .update(cx, |_, window, _| window.is_window_active())
                    .ok()?;
                if !focused {
                    return None;
                }
                shell.upgrade()?.read(cx).task_in_sight(cx)
            });
        });
    }

    /// What the user sees of the Task open in the drawer or the sheet, while the main area shows
    /// the Spaces.
    fn task_in_sight(&self, cx: &App) -> Option<InSight> {
        if *self.page.read(cx) != Page::Spaces {
            return None;
        }
        self.board_view.as_ref()?.read(cx).in_sight(cx)
    }

    /// Shows Home as a Session opens: after a sign-in, and at launch with a Session kept.
    fn open_new_session_on_home(&mut self, cx: &mut Context<Self>) {
        let signed_in = is_signed_in(&self.session, cx);
        if signed_in && !self.signed_in {
            go_to(&self.page, Page::Home, cx);
        }
        self.signed_in = signed_in;
    }

    /// Tells Home whether the main area shows it, which it loads its Tasks on.
    fn tell_home_whether_shown(&self, cx: &mut Context<Self>) {
        let shown = *self.page.read(cx) == Page::Home;
        self.home.update(cx, |home, cx| home.set_shown(shown, cx));
    }

    /// Tells the toasts whether the main area shows a List, whose dock they float over.
    fn tell_toasts_whether_list_shown(&self, cx: &mut Context<Self>) {
        let shown = *self.page.read(cx) == Page::Spaces && self.board_view.is_some();
        self.toasts
            .update(cx, |toasts, cx| toasts.set_list_shown(shown, cx));
    }

    /// Opens the Folder page of the Folder selected in the Session, unless it is open already,
    /// or closes it when no Folder is selected.
    fn follow_selected_folder(&mut self, cx: &mut Context<Self>) {
        let session = self.session.read(cx);
        let selected = match session.state() {
            SessionState::SignedIn { selection, .. } => selection.selected_folder().cloned(),
            SessionState::SignedOut { .. } | SessionState::SigningIn { .. } => None,
        };
        let (Some(selected), Some(client)) = (selected, session.client()) else {
            self.folder_page = None;
            return;
        };
        let open_folder_id = self
            .folder_page
            .as_ref()
            .map(|page| page.read(cx).folder_id());
        if open_folder_id != Some(selected.folder.id.as_str()) {
            let session = self.session.clone();
            self.folder_page = Some(cx.new(|cx| FolderPage::new(selected, client, &session, cx)));
        }
    }

    /// Opens the Board view of the List selected in the Session, unless it is open already, or
    /// closes it when no List is selected. That view then opens the Task the Session asks for.
    fn follow_selected_list(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let session = self.session.read(cx);
        let selected = match session.state() {
            SessionState::SignedIn {
                selection, user, ..
            } => selection
                .selected_list()
                .cloned()
                .map(|selected| (selected, user.clone())),
            SessionState::SignedOut { .. } | SessionState::SigningIn { .. } => None,
        };
        let (Some((selected, user)), Some(client)) = (selected, session.client()) else {
            self.board_view = None;
            self._task_opened = None;
            self._task_gone = None;
            return;
        };
        let open_list_id = self.board_view.as_ref().map(|view| view.read(cx).list_id());
        if open_list_id != Some(selected.list.id.as_str()) {
            let session = self.session.clone();
            let board_view =
                cx.new(|cx| BoardView::new(selected, client, user, &session, window, cx));
            self._task_opened = Some(cx.subscribe(&board_view, Self::remember_opened_task));
            self._task_gone = Some(cx.subscribe(&board_view, Self::drop_gone_task));
            self.board_view = Some(board_view);
        }
        self.open_requested_task(window, cx);
    }

    /// A Task counts as recent however its drawer opened: from its card or from the Command
    /// palette.
    fn remember_opened_task(
        &mut self,
        _: Entity<BoardView>,
        opened: &TaskOpened,
        cx: &mut Context<Self>,
    ) {
        self.session.update(cx, |session, _| {
            session.remember_opened_task(&opened.task_id)
        });
    }

    /// Hands the Task whose drawer the Session was asked for, from the Command palette or a
    /// Notification, to the Board view of its List, with the thread to unfold for a reply.
    fn open_requested_task(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let requested = self
            .session
            .update(cx, |session, _| session.take_task_to_open());
        if let (Some(task), Some(board_view)) = (requested, &self.board_view) {
            board_view.update(cx, |view, cx| {
                let comment = task.comment_id.as_deref().map(|comment_id| CommentAt {
                    comment_id,
                    thread_id: task.thread_id.as_deref(),
                });
                view.open_task(&task.task_id, comment, window, cx);
            });
        }
    }

    /// The sheet of the Task open in the Board view, laid over the whole window, while the main
    /// area shows the Spaces.
    fn task_sheet(&self, page: Page, cx: &Context<Self>) -> Option<Entity<TaskSheet>> {
        let board_view = self.board_view.as_ref().filter(|_| page == Page::Spaces)?;
        Some(board_view.read(cx).task_sheet().clone())
    }

    /// The sheet a new Task is filled in on, from the Board view, laid over the whole window
    /// while the main area shows the Spaces.
    fn new_task_sheet(&self, page: Page, cx: &Context<Self>) -> Option<Entity<NewTaskSheet>> {
        let board_view = self.board_view.as_ref().filter(|_| page == Page::Spaces)?;
        Some(board_view.read(cx).new_task_sheet().clone())
    }

    /// A Task the Board view found gone is no longer offered by the Command palette.
    fn drop_gone_task(&mut self, _: Entity<BoardView>, gone: &TaskGone, cx: &mut Context<Self>) {
        self.command_palette
            .update(cx, |palette, cx| palette.drop_gone_task(&gone.task_id, cx));
    }
}

impl Render for ShellView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !matches!(self.session.read(cx).state(), SessionState::SignedIn { .. }) {
            // Only a Session has a shell; the root shows the sign-in screen meanwhile.
            return div().into_any_element();
        }
        let page = *self.page.read(cx);
        let area = MainArea {
            page,
            home: &self.home,
            board_view: self.board_view.as_ref(),
            folder_page: self.folder_page.as_ref(),
            inbox: &self.inbox_page,
            preferences: &self.preferences_view,
        };
        // Cached: a frame of the Board view reuses the navigation as it was drawn.
        h_flex()
            .relative()
            .size_full()
            .bg(rgb(colors().background))
            .child(self.navigation.clone().cached(Navigation::layout()))
            // Comes in after the navigation, as the shell first shows.
            .child(enter(
                main_area(area),
                "main-area-entrance",
                MAIN_AREA_ENTRANCE,
            ))
            // Over the shell, under the palette; cached, so a frame of the sheet draws the sheet
            // again and reuses the board under it.
            .children(
                self.task_sheet(page, cx)
                    .map(|sheet| sheet.cached(TaskSheet::layout())),
            )
            // Over the sheet of a Task, under the palette; cached for the same reason.
            .children(
                self.new_task_sheet(page, cx)
                    .map(|sheet| sheet.cached(NewTaskSheet::layout())),
            )
            // Over the sheet it is opened from; cached, so a frame of the viewer draws the
            // viewer again and reuses the sheet under it.
            .child(self.image_viewer.clone().cached(ImageViewer::layout()))
            // Over the sheets, so that what goes wrong in them shows; cached, so a frame of a toast
            // draws the stack again and reuses the rest.
            .child(self.toast_stack.clone().cached(ToastStack::layout()))
            // Cached, so its animation draws the toast again and reuses the shell under it.
            .child(self.update_toast.clone().cached(UpdateToast::layout()))
            // Last, so over the rest; cached, so a frame of the palette, as it opens or as a
            // query is typed, draws the palette again and reuses the navigation.
            .child(
                self.command_palette
                    .clone()
                    .cached(CommandPalette::layout()),
            )
            .into_any_element()
    }
}

/// Whether `session` is open.
fn is_signed_in(session: &Entity<Session>, cx: &App) -> bool {
    matches!(session.read(cx).state(), SessionState::SignedIn { .. })
}
