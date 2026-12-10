//! The shell around the views of a Session: the rail and the sidebar on the left, the main area
//! on the right.

use gpui_kit::component::h_flex;
use gpui_kit::{
    Context, Entity, IntoElement, ParentElement as _, Render, Styled as _, Subscription, Window,
    div, px, rgb,
};

use super::main_area::main_area;
use super::rail::Rail;
use super::sidebar::Sidebar;
use crate::session::{Session, SessionState};
use crate::theme::metrics::{RAIL_WIDTH, SHELL_GAP, SIDEBAR_WIDTH};
use crate::theme::palette::BACKGROUND;

pub struct ShellView {
    session: Entity<Session>,
    _session_changed: Subscription,
}

impl ShellView {
    pub fn new(session: Entity<Session>, cx: &mut Context<Self>) -> Self {
        let session_changed = cx.observe(&session, |_, _, cx| cx.notify());
        Self {
            session,
            _session_changed: session_changed,
        }
    }
}

impl Render for ShellView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let SessionState::SignedIn {
            user, selection, ..
        } = self.session.read(cx).state()
        else {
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
            .child(main_area(selection.selected_list()))
            .into_any_element()
    }
}
