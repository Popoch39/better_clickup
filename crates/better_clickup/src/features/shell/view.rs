//! The shell around the views of a Session: the rail and the sidebar on the left, the main area
//! on the right.

use gpui_kit::component::h_flex;
use gpui_kit::{
    AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    Subscription, Window, div, px, rgb,
};

use super::main_area::main_area;
use super::rail::Rail;
use super::sidebar::Sidebar;
use crate::features::board::BoardView;
use crate::session::{Session, SessionState};
use crate::theme::metrics::{RAIL_WIDTH, SHELL_GAP, SIDEBAR_WIDTH};
use crate::theme::palette::BACKGROUND;

pub struct ShellView {
    session: Entity<Session>,
    /// The Board view of the List selected in the Session. Selecting another List replaces it,
    /// and with it the load of the board it has in flight.
    board_view: Option<Entity<BoardView>>,
    _session_changed: Subscription,
}

impl ShellView {
    pub fn new(session: Entity<Session>, cx: &mut Context<Self>) -> Self {
        let session_changed = cx.observe(&session, |shell, _, cx| {
            shell.follow_selected_list(cx);
            cx.notify();
        });
        let mut shell = Self {
            session,
            board_view: None,
            _session_changed: session_changed,
        };
        shell.follow_selected_list(cx);
        shell
    }

    /// Opens the Board view of the List selected in the Session, unless it is open already, or
    /// closes it when no List is selected.
    fn follow_selected_list(&mut self, cx: &mut Context<Self>) {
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
            self.board_view = Some(cx.new(|cx| BoardView::new(selected, client, cx)));
        }
    }
}

impl Render for ShellView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let SessionState::SignedIn { user, .. } = self.session.read(cx).state() else {
            // Only a Session has a shell; the root shows the sign-in screen meanwhile.
            return div().into_any_element();
        };
        let navigation = h_flex()
            .flex_none()
            .w(px(RAIL_WIDTH + SIDEBAR_WIDTH))
            .h_full()
            .py(px(SHELL_GAP))
            .child(Rail::new(&self.session, user))
            .child(Sidebar::new(&self.session));
        h_flex()
            .size_full()
            .bg(rgb(BACKGROUND))
            .child(navigation)
            .child(main_area(self.board_view.as_ref(), cx))
            .into_any_element()
    }
}
