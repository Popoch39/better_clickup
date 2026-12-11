//! The shell around the views of a Session: the rail and the sidebar on the left, the main area
//! on the right.

use gpui_kit::component::h_flex;
use gpui_kit::{
    AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    Subscription, Window, div, rgb,
};

use super::main_area::main_area;
use super::navigation::Navigation;
use crate::features::board::BoardView;
use crate::services::ChangeNoticeStream;
use crate::session::{Overview, Session, SessionState};
use crate::theme::palette::BACKGROUND;

pub struct ShellView {
    session: Entity<Session>,
    navigation: Entity<Navigation>,
    /// The Board view of the List selected in the Session. Selecting another List replaces it,
    /// and with it the load of the board it has in flight.
    board_view: Option<Entity<BoardView>>,
    /// The stream of Change notices of the Workspace the sidebar shows, which the Board view
    /// refreshes on.
    change_notices: Entity<ChangeNoticeStream>,
    _session_changed: Subscription,
}

impl ShellView {
    pub fn new(session: Entity<Session>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let session_changed = cx.observe_in(&session, window, |shell, _, window, cx| {
            shell.follow_workspace(cx);
            shell.follow_selected_list(window, cx);
            cx.notify();
        });
        let navigation = cx.new(|cx| Navigation::new(session.clone(), cx));
        let mut shell = Self {
            session,
            navigation,
            board_view: None,
            change_notices: cx.new(|_| ChangeNoticeStream::default()),
            _session_changed: session_changed,
        };
        shell.follow_workspace(cx);
        shell.follow_selected_list(window, cx);
        shell
    }

    /// Keeps the stream of Change notices on the Workspace the sidebar shows, while a Session is
    /// signed in. It stays where it is while the Workspaces load again.
    fn follow_workspace(&mut self, cx: &mut Context<Self>) {
        let session = self.session.read(cx);
        let workspace_id = match session.state() {
            SessionState::SignedIn {
                overview: Overview::Loaded(workspaces),
                selection,
                ..
            } => selection
                .shown_workspace(workspaces)
                .map(|shown| shown.workspace.id.clone()),
            SessionState::SignedIn { .. } => return,
            SessionState::SignedOut { .. } | SessionState::SigningIn { .. } => None,
        };
        let client = session.client();
        let workspace = workspace_id.as_deref().zip(client.as_ref());
        self.change_notices
            .update(cx, |stream, cx| stream.follow(workspace, cx));
    }

    /// Opens the Board view of the List selected in the Session, unless it is open already, or
    /// closes it when no List is selected.
    fn follow_selected_list(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let session = self.session.read(cx);
        let selected = match session.state() {
            SessionState::SignedIn { selection, .. } => selection.selected_list().cloned(),
            SessionState::SignedOut { .. } | SessionState::SigningIn { .. } => None,
        };
        let (Some(selected), Some(client)) = (selected, session.client()) else {
            self.board_view = None;
            return;
        };
        let open_list_id = self.board_view.as_ref().map(|view| view.read(cx).list_id());
        if open_list_id != Some(selected.list.id.as_str()) {
            let (session, change_notices) = (self.session.clone(), self.change_notices.clone());
            self.board_view =
                Some(cx.new(|cx| {
                    BoardView::new(selected, client, &session, &change_notices, window, cx)
                }));
        }
    }
}

impl Render for ShellView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !matches!(self.session.read(cx).state(), SessionState::SignedIn { .. }) {
            // Only a Session has a shell; the root shows the sign-in screen meanwhile.
            return div().into_any_element();
        }
        // Cached: a frame of the Board view reuses the navigation as it was drawn.
        h_flex()
            .size_full()
            .bg(rgb(BACKGROUND))
            .child(self.navigation.clone().cached(Navigation::layout()))
            .child(main_area(self.board_view.as_ref(), cx))
            .into_any_element()
    }
}
