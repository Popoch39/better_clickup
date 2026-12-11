//! The navigation of the shell: the rail and the sidebar, down the left of the window. A view of
//! its own, cached by the shell: what changes inside it, such as a row easing under the pointer,
//! draws it again and not the Board view, and what changes in the Board view reuses it.

use gpui_kit::component::h_flex;
use gpui_kit::{
    Context, Entity, IntoElement, ParentElement as _, Render, StyleRefinement, Styled as _,
    Subscription, Window, div, px,
};

use super::rail::Rail;
use super::sidebar::Sidebar;
use crate::session::{Session, SessionState};
use crate::theme::metrics::{RAIL_WIDTH, SHELL_GAP, SIDEBAR_WIDTH};

pub(super) struct Navigation {
    session: Entity<Session>,
    _session_changed: Subscription,
}

impl Navigation {
    pub(super) fn new(session: Entity<Session>, cx: &mut Context<Self>) -> Self {
        // A cached view draws again only once it is notified: reading the Session is not enough.
        let session_changed = cx.observe(&session, |_, _, cx| cx.notify());
        Self {
            session,
            _session_changed: session_changed,
        }
    }

    /// Where the navigation lies in the shell: as wide as the rail and the sidebar, as high as
    /// the window. A cached view is laid out from this style, not from its content.
    pub(super) fn layout() -> StyleRefinement {
        StyleRefinement::default()
            .flex_none()
            .w(px(RAIL_WIDTH + SIDEBAR_WIDTH))
            .h_full()
    }
}

impl Render for Navigation {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let SessionState::SignedIn { user, .. } = self.session.read(cx).state() else {
            // Only a Session has a shell; the root shows the sign-in screen meanwhile.
            return div().into_any_element();
        };
        h_flex()
            .size_full()
            .py(px(SHELL_GAP))
            .child(Rail::new(&self.session, user))
            .child(Sidebar::new(&self.session))
            .into_any_element()
    }
}
